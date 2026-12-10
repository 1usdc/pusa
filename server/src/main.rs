//! claw-rs HTTP API：Web 端通过此进程调用 [`shared::RuntimeContext`]。
#![forbid(unsafe_code)]

mod auth;
mod plugins;

use auth::{PluginTicketStore, SessionStore, UserStore};
use axum::extract::{ConnectInfo, Extension, Path, Query, Request, State};
use axum::http::Method;
use axum::http::StatusCode;
use axum::http::{HeaderMap, HeaderValue};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, post, put};
use axum::{Json, Router};
use protocol::{
    AboutInfoDto, ActiveAgentRunDto, AgentRunDetailDto, AvailableToolsResponse,
    ChangePasswordRequest, ChangePasswordResponse, ChatTurnRequest, ConversationEventDto,
    ConversationSummaryDto, ConversationTitleBody, CredentialStatusDto, CredentialUpsertRequest,
    EquippedSkillsDto, InstalledSkillsResponse, LiveAssetTradeHistoryDto, LiveAssetsDashboardDto,
    LlmConfigDto, LlmConfigUpsertBody, LlmCredentialUpsertBody, LlmStatusBody,
    LocalPluginListResponse, LoginRequest, LoginResponse, MeResponse, PersonaBody,
    PersonaPolishRequest, PersonaPolishResponse, PluginAccessResponse, RoleCreateRequest, RoleDto,
    RoleUpdateRequest,
    ServerIpDto, SkillEquipToggleRequest, SkillInstallRequest, SkillInstallResponse,
    SkillMarketQuery, SkillMarketResponse, SseEvent, SseFrame, StoredChatMessageDto,
    StrategyCreateRequest, StrategyDto, StrategyEvent, StrategyRunDto,
    StrategySemanticParseRequest, StrategyUpdateRequest, UserCreateRequest, UserCreateResponse,
    UserDto, UserListResponse, UserRole, UserToolsUpdateRequest, ALL_TOOLS, DEFAULT_USER_TOOLS,
};
use serde::Deserialize;
use serde_json::Value;
use shared::{RuntimeContext, ERR_MODEL_REQUIRED};
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio_stream::wrappers::UnboundedReceiverStream;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tracing::{info, instrument, warn};

/// 共享服务状态：所有请求通过租户目录拿到「自己那一份」RuntimeContext。
#[derive(Clone)]
struct AppState {
    hub: Arc<TenantHub>,
    /// 插件常驻服务（daemon）管理器。
    daemons: plugins::PluginDaemonManager,
    /// 插件 UI 短票据：只用于同源代理，不替代 Pusa 会话。
    tickets: PluginTicketStore,
}

/// 多租户目录：`user_id` → 独立 `RuntimeContext`。
///
/// 每租户一个 sqlite 文件（`{root}/{user}/pusa.db`），而不是加租户列：
/// pusa-core 是闭源 dylib，SQL 里没有租户维度，文件级隔离是唯一可靠做法；
/// 顺带把「一个人把库弄坏 = 全员不可用」降级成「只影响他自己」。
struct TenantHub {
    root: PathBuf,
    openai: Option<String>,
    /// 账号密码用户与会话。
    users: UserStore,
    sessions: SessionStore,
    /// 仅供本机开发：关闭全部认证。生产环境切勿开启。
    auth_disabled: bool,
    /// 兼容旧部署：显式设置 `DATABASE_PATH` 时所有人共用一个库。
    legacy_db: Option<PathBuf>,
    tenants: StdMutex<HashMap<String, RuntimeContext>>,
    scheduled: StdMutex<HashSet<String>>,
    /// Web 文件浏览器的 jail 根目录；Arc<Mutex<>> 支持运行时动态切换（Admin-only）。
    fs_root: Arc<StdMutex<PathBuf>>,
}

impl TenantHub {
    /// 取（必要时创建）该用户的运行时。创建后按租户启动一个策略调度器。
    fn ctx_for(&self, user: &str) -> anyhow::Result<RuntimeContext> {
        if let Some(c) = self.tenants.lock().unwrap().get(user) {
            return Ok(c.clone());
        }
        let (ctx, key) = match &self.legacy_db {
            Some(db) => (
                RuntimeContext::open(db, self.openai.clone())?,
                "__legacy__".to_string(),
            ),
            None => {
                let dir = self.root.join(user);
                std::fs::create_dir_all(&dir)?;
                info!(user = %user, dir = %dir.display(), "opening tenant runtime");
                let ctx = RuntimeContext::open(dir.join("pusa.db"), self.openai.clone())?;
                info!(user = %user, "tenant runtime ready");
                (ctx, user.to_string())
            }
        };
        if self.scheduled.lock().unwrap().insert(key) {
            shared::strategy_scheduler::spawn_strategy_scheduler(ctx.clone());
        }
        self.tenants
            .lock()
            .unwrap()
            .insert(user.to_string(), ctx.clone());
        Ok(ctx)
    }
}

/// 请求级身份：中间件注入，handler 用 `Extension<UserCtx>` 取。
#[derive(Clone)]
struct UserCtx {
    user: String,
    role: UserRole,
    ctx: RuntimeContext,
}

#[derive(Debug, Deserialize)]
struct EnabledBody {
    enabled: bool,
}

#[derive(Debug, Deserialize)]
struct MessagesQuery {
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct StrategyRunsQuery {
    limit: Option<usize>,
}

/// `/v1/chat/conversations/:id/events` 的查询参数。
#[derive(Debug, Default, Deserialize)]
struct ConversationEventsQuery {
    #[serde(default)]
    after_seq: Option<u64>,
    #[serde(default)]
    limit: Option<usize>,
}

impl ConversationEventsQuery {
    fn after_seq(&self) -> u64 {
        self.after_seq.unwrap_or(0)
    }

    /// 单次最多回 500 条：重连一次拉太多会直接卡住 UI。
    fn limit(&self) -> usize {
        self.limit.unwrap_or(200).clamp(1, 500)
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let openai = std::env::var("OPENAI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());

    // 数据根目录：每个员工一个子目录 + 独立 sqlite。
    let data_root =
        PathBuf::from(std::env::var("PUSA_DATA_DIR").unwrap_or_else(|_| "./data".into()));
    std::fs::create_dir_all(&data_root)?;

    // 旧部署兼容：显式给 DATABASE_PATH 时所有人共用一个库。
    let legacy_db = std::env::var("DATABASE_PATH")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    if let Some(p) = &legacy_db {
        std::fs::create_dir_all(p.parent().unwrap_or(std::path::Path::new(".")))?;
        warn!(db = %p.display(), "DATABASE_PATH 已设置：所有用户共用一个库，租户隔离失效");
    }

    let auth_disabled = std::env::var("PUSA_AUTH_DISABLED")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if auth_disabled {
        warn!("PUSA_AUTH_DISABLED 已开启：所有接口免鉴权，仅限本机开发！");
    }

    // 用户配置与会话：首次启动自动生成 admin + 随机密码写入 0600 文件。
    let users_path = PathBuf::from(
        std::env::var("PUSA_USERS_FILE")
            .unwrap_or_else(|_| data_root.join("users.json").to_string_lossy().into_owned()),
    );
    let bootstrap_password = std::env::var("PUSA_ADMIN_PASSWORD")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let users = UserStore::load(users_path, bootstrap_password.as_deref())?;
    let ttl_secs = std::env::var("PUSA_SESSION_TTL_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(auth::DEFAULT_SESSION_TTL_SECS);
    let sessions = SessionStore::new(ttl_secs);

    let state = AppState {
        hub: Arc::new(TenantHub {
            root: data_root.clone(),
            openai: openai.clone(),
            users,
            sessions,
            auth_disabled,
            legacy_db,
            tenants: StdMutex::new(HashMap::new()),
            scheduled: StdMutex::new(HashSet::new()),
            fs_root: Arc::new(StdMutex::new(PathBuf::from(
                std::env::var("PUSA_FS_ROOT").unwrap_or_else(|_| String::from("/")),
            ))),
        }),
        daemons: plugins::PluginDaemonManager::new(),
        tickets: PluginTicketStore::default(),
    };

    // 预热/自检：在主线程打开一次核心库，避免「首个请求时才加载 dylib」把问题推迟到线上。
    if let Ok(warm) = std::env::var("PUSA_PREOPEN_USER") {
        if !warm.trim().is_empty() {
            info!(user = %warm, "pre-opening tenant runtime on main thread");
            match state.hub.ctx_for(warm.trim()) {
                Ok(_) => info!("pre-open ok"),
                Err(e) => warn!(error = %e, "pre-open failed"),
            }
        }
    }

    info!(
        data_root = %data_root.display(),
        openai_configured = openai.is_some(),
        "claw-rs-api-server starting"
    );

    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health))
        .route("/v1/auth/login", post(auth_login))
        .route("/v1/auth/logout", post(auth_logout))
        .route("/v1/about", get(about_info))
        .route("/v1/me", get(me))
        .route("/v1/plugins/local", get(local_plugins_list))
        .route("/v1/plugins/:id/access", post(plugin_ui_access))
        .route("/v1/plugins/:id/ui", any(plugin_ui_proxy))
        .route("/v1/plugins/:id/ui/", any(plugin_ui_proxy))
        .route("/v1/plugins/:id/ui/*path", any(plugin_ui_proxy))
        .route("/v1/plugins/:id/daemon/start", post(plugin_daemon_start))
        .route("/v1/plugins/:id/daemon/stop", post(plugin_daemon_stop))
        .route("/v1/plugins/:id/daemon/status", get(plugin_daemon_status))
        .route("/v1/plugins/:id/daemon/logs", get(plugin_daemon_logs))
        // Web 文件浏览器：按 role + allowed_tools 鉴权。管理员任意；普通用户需 Read / Write 权限。
        .route("/v1/fs/list", get(fs_list))
        .route("/v1/fs/read", get(fs_read))
        .route("/v1/fs/write", put(fs_write))
        .route("/v1/fs/create", post(fs_create))
        .route("/v1/fs/rename", post(fs_rename))
        .route("/v1/fs/delete", delete(fs_delete))
        .route("/v1/fs/root", get(fs_root_get).post(fs_root_set))
        .route("/v1/admin/tools", get(admin_tools))
        .route(
            "/v1/admin/users",
            get(admin_users_list).post(admin_user_create),
        )
        .route("/v1/admin/users/:username", delete(admin_user_delete))
        .route("/v1/admin/users/:username/tools", put(admin_user_tools))
        .route(
            "/v1/admin/users/:username/password",
            put(admin_user_password),
        )
        .route("/v1/admin/users/:username/enabled", put(admin_user_enabled))
        .route("/v1/llm/status", get(llm_status))
        .route("/v1/llm/config", get(llm_config_get).put(llm_config_put))
        .route("/v1/llm/credentials", post(llm_credential_upsert))
        .route("/v1/llm/credentials/:id", delete(llm_credential_delete))
        .route(
            "/v1/llm/credentials/:id/activate",
            post(llm_credential_activate),
        )
        .route("/v1/persona", get(persona_get).put(persona_put))
        .route("/v1/persona/polish", post(persona_polish))
        .route("/v1/roles", get(roles_list).post(roles_create))
        .route("/v1/roles/:id", put(roles_update).delete(roles_delete))
        /* Web WASM 用 POST 规避部分宿主对 DELETE 的 405；与 `transport_wasm::delete_role` 对齐 */
        .route("/v1/roles/:id/delete", post(roles_delete))
        .route("/v1/roles/:id/activate", put(roles_activate))
        .route(
            "/v1/chat/conversations",
            get(chat_conversations_list).post(chat_conversation_create),
        )
        .route(
            "/v1/chat/conversations/:id/messages",
            get(chat_conversation_messages),
        )
        .route(
            "/v1/chat/conversations/:id",
            delete(chat_conversation_delete),
        )
        .route(
            "/v1/chat/conversations/:id/title",
            put(chat_conversation_title_update),
        )
        .route("/v1/chat/agent-runs/:id", get(chat_agent_run_detail))
        .route(
            "/v1/chat/agent-runs/:id/cancel",
            post(chat_agent_run_cancel),
        )
        .route(
            "/v1/chat/conversations/:id/active-run",
            get(chat_conversation_active_run),
        )
        .route(
            "/v1/chat/conversations/:id/events",
            get(chat_conversation_events),
        )
        .route(
            "/v1/chat/conversations/:id/cancel",
            post(chat_conversation_cancel),
        )
        .route("/v1/chat/stream", post(chat_stream))
        .route("/v1/system/server-ip", get(system_server_ip))
        .route("/v1/skills/market", get(skills_market))
        .route("/v1/skills/install", post(skills_install))
        .route(
            "/v1/skills/equipped",
            get(skills_equipped_get).post(skills_equipped_post),
        )
        .route(
            "/v1/skills/installed/:slug",
            delete(skills_installed_delete),
        )
        .route("/v1/skills/installed", get(skills_installed_get))
        .route("/v1/credentials", post(credentials_upsert))
        .route(
            "/v1/credentials/:exchange",
            get(credentials_get).delete(credentials_delete),
        )
        .route("/v1/assets/:exchange", get(assets_get))
        .route("/v1/assets/:exchange/trades", get(asset_trades_get))
        .route(
            "/v1/strategies/semantic-parse",
            post(strategies_semantic_parse),
        )
        .route(
            "/v1/strategies",
            get(strategies_list).post(strategies_create),
        )
        .route(
            "/v1/strategies/:id",
            put(strategies_update).delete(strategies_delete),
        )
        .route("/v1/strategy-runs", get(strategy_runs_list))
        .route("/v1/strategies/events", get(strategy_events_sse))
        // `/v1` 下未命中的路径必须回 JSON 404，不能被下面的 SPA 回退吞成 index.html。
        .route("/v1/*rest", any(api_not_found))
        // 安全头必须在最外层（最后 layer）：这样鉴权中间件自己返回的 401 也会带上。
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ))
        .layer(cors)
        .layer(middleware::from_fn(security_headers))
        .with_state(state.clone());

    // 静态托管：`PUSA_WEB_DIR`（默认 `./web`）放 dx build 产出的 wasm 站点。
    // 未命中路由一律回 index.html，交给前端路由器处理深链接。
    let web_dir = PathBuf::from(std::env::var("PUSA_WEB_DIR").unwrap_or_else(|_| "./web".into()));
    let app = if web_dir.join("index.html").is_file() {
        info!(web_dir = %web_dir.display(), "serving static web assets");
        app.fallback_service(
            ServeDir::new(&web_dir).not_found_service(ServeFile::new(web_dir.join("index.html"))),
        )
    } else {
        warn!(
            web_dir = %web_dir.display(),
            "未找到 index.html：只提供 API，不托管前端（可用 PUSA_WEB_DIR 指定）"
        );
        app
    };

    let addr: SocketAddr = std::env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8500".into())
        .parse()?;
    info!("listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

async fn health() -> &'static str {
    "ok"
}

/// GET `/v1/me`：回显中间件解析出的身份，前端用它判断登录态与是否管理员。
async fn me(Extension(user): Extension<UserCtx>) -> Json<MeResponse> {
    Json(MeResponse {
        user: user.user,
        role: user.role,
        is_admin: user.role.is_admin(),
    })
}

fn api_error(status: StatusCode, code: &str) -> (StatusCode, Json<serde_json::Value>) {
    (status, Json(serde_json::json!({ "error": code })))
}

fn bearer_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// POST `/v1/auth/login`：校验账号密码，签发 24h 会话令牌。
/// 同一 IP 或「IP + 账号」连续失败 5 次后锁定 15 分钟。
async fn auth_login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, (StatusCode, Json<serde_json::Value>)> {
    let username = auth::normalize_username(&body.username)
        .map_err(|_| api_error(StatusCode::BAD_REQUEST, "invalid_credentials"))?;
    let ip = peer.ip().to_string();

    let retry_after = state.hub.sessions.lockout_remaining(&ip, &username);
    if retry_after > 0 {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({ "error": "too_many_attempts", "retry_after": retry_after })),
        ));
    }

    let Some(user) = state.hub.users.authenticate(&username, &body.password) else {
        state.hub.sessions.record_failure(&ip, &username);
        // 不区分「用户不存在」与「密码错误」，避免账号枚举。
        return Err(api_error(StatusCode::UNAUTHORIZED, "invalid_credentials"));
    };

    state.hub.sessions.clear_failures(&ip, &username);
    let (token, session) = state.hub.sessions.issue(&user.username, user.role);
    Ok(Json(LoginResponse {
        token,
        username: session.username,
        role: session.role,
        expires_at: session.expires_at,
    }))
}

/// POST `/v1/auth/logout`：撤销当前会话令牌。
async fn auth_logout(State(state): State<AppState>, headers: HeaderMap) -> Json<serde_json::Value> {
    if let Some(token) = bearer_from_headers(&headers) {
        state.hub.sessions.revoke(&token);
        state.tickets.revoke_session(&token);
    }
    Json(serde_json::json!({ "ok": true }))
}

fn require_admin(user: &UserCtx) -> Result<(), Response> {
    if user.role.is_admin() {
        Ok(())
    } else {
        Err(api_error(StatusCode::FORBIDDEN, "forbidden").into_response())
    }
}

fn admin_error(err: anyhow::Error) -> Response {
    let code = err.to_string();
    let status = match code.as_str() {
        "user_exists" => StatusCode::CONFLICT,
        "user_not_found" => StatusCode::NOT_FOUND,
        "invalid_username" | "invalid_tool" | "password_too_short" | "password_too_long" => {
            StatusCode::BAD_REQUEST
        }
        "last_admin" => StatusCode::CONFLICT,
        _ => {
            warn!(error = %code, "user management failed");
            return api_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error").into_response();
        }
    };
    api_error(status, &code).into_response()
}

async fn admin_users_list(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<UserListResponse>, Response> {
    require_admin(&user)?;
    Ok(Json(UserListResponse {
        users: state.hub.users.list(),
    }))
}

async fn admin_user_create(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<UserCreateRequest>,
) -> Result<Json<UserCreateResponse>, Response> {
    require_admin(&user)?;
    let password = body.password.filter(|p| !p.trim().is_empty());
    let (dto, generated) = state
        .hub
        .users
        .create(
            &body.username,
            body.role,
            password,
            body.allowed_tools.as_deref(),
        )
        .map_err(admin_error)?;
    info!(admin = %user.user, username = %dto.username, "user created");
    Ok(Json(UserCreateResponse {
        user: dto,
        generated_password: generated,
    }))
}

async fn admin_user_delete(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(username): Path<String>,
) -> Result<Json<serde_json::Value>, Response> {
    require_admin(&user)?;
    state.hub.users.delete(&username).map_err(admin_error)?;
    state.hub.sessions.revoke_user(&username);
    state.tickets.revoke_user(&username);
    info!(admin = %user.user, username = %username, "user deleted");
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn admin_user_password(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(username): Path<String>,
    Json(body): Json<ChangePasswordRequest>,
) -> Result<Json<ChangePasswordResponse>, Response> {
    require_admin(&user)?;
    let password = body.password.filter(|p| !p.trim().is_empty());
    let generated = state
        .hub
        .users
        .set_password(&username, password)
        .map_err(admin_error)?;
    state.hub.sessions.revoke_user(&username);
    state.tickets.revoke_user(&username);
    info!(admin = %user.user, username = %username, "user password reset");
    Ok(Json(ChangePasswordResponse {
        generated_password: generated,
    }))
}

async fn admin_user_enabled(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(username): Path<String>,
    Json(body): Json<EnabledBody>,
) -> Result<Json<serde_json::Value>, Response> {
    require_admin(&user)?;
    state
        .hub
        .users
        .set_enabled(&username, body.enabled)
        .map_err(admin_error)?;
    if !body.enabled {
        state.hub.sessions.revoke_user(&username);
        state.tickets.revoke_user(&username);
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// GET `/v1/admin/tools`：供管理后台勾选可授权工具。
async fn admin_tools(
    Extension(user): Extension<UserCtx>,
) -> Result<Json<AvailableToolsResponse>, Response> {
    require_admin(&user)?;
    Ok(Json(AvailableToolsResponse {
        tools: ALL_TOOLS.iter().map(|t| (*t).to_string()).collect(),
        default_user_tools: DEFAULT_USER_TOOLS
            .iter()
            .map(|t| (*t).to_string())
            .collect(),
    }))
}

/// PUT `/v1/admin/users/:username/tools`：设置普通用户的工具白名单。
async fn admin_user_tools(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(username): Path<String>,
    Json(body): Json<UserToolsUpdateRequest>,
) -> Result<Json<UserDto>, Response> {
    require_admin(&user)?;
    let dto = state
        .hub
        .users
        .set_allowed_tools(&username, Some(&body.tools))
        .map_err(admin_error)?;
    info!(admin = %user.user, username = %username, tools = ?dto.allowed_tools, "user tools updated");
    Ok(Json(dto))
}

/// GET `/v1/plugins/local`：扫描容器内用户插件目录（web 端「我的扩展」）。
async fn local_plugins_list(State(state): State<AppState>) -> Json<LocalPluginListResponse> {
    let root = plugins::extensions_root(&state.hub.root);
    let found = plugins::list_local_plugins(&root);
    plugins::log_scan(&root, found.len());
    Json(LocalPluginListResponse { plugins: found })
}

// ============ 插件同源代理（短票据 + HttpOnly Cookie） ============

const PLUGIN_TICKET_COOKIE: &str = "pusa_plugin_ticket";
/// 插件代理注入的可信身份头；客户端自带同名头一律剥离。
const PLUGIN_USER_HEADER: &str = "x-pusa-user";
const PLUGIN_ROLES_HEADER: &str = "x-pusa-roles";
const PLUGIN_TOKEN_HEADER: &str = "x-pusa-plugin-token";
const PLUGIN_PROXY_MAX_BODY: usize = 2 * 1024 * 1024;

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(axum::http::header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            (k == name).then(|| v.to_string())
        })
}

fn plugin_ticket_from_headers(headers: &HeaderMap) -> Option<String> {
    cookie_value(headers, PLUGIN_TICKET_COOKIE)
}

fn plugin_id_from_ui_path(path: &str) -> Option<&str> {
    let mut parts = path.trim_start_matches('/').split('/');
    if parts.next()? != "v1" || parts.next()? != "plugins" {
        return None;
    }
    let id = parts.next()?;
    if parts.next()? != "ui" || id.is_empty() {
        return None;
    }
    Some(id)
}

fn cookie_secure_from_headers(headers: &HeaderMap) -> bool {
    if let Ok(v) = std::env::var("PUSA_COOKIE_SECURE") {
        return matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes");
    }
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("https"))
}

/// POST `/v1/plugins/:id/access`：校验 Pusa 会话后签发短票据并写入 HttpOnly Cookie。
async fn plugin_ui_access(
    State(state): State<AppState>,
    Path(id): Path<String>,
    req: Request,
) -> Result<Response, Response> {
    let (user, role) = resolve_user(&state.hub, &req).map_err(|e| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": e})),
        )
            .into_response()
    })?;

    let root = plugins::extensions_root(&state.hub.root);
    let access = plugins::plugin_access(&root, &id).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "plugin_ui_not_available"})),
        )
            .into_response()
    })?;
    if access.admin_only && !role.is_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error": "forbidden"})),
        )
            .into_response());
    }

    let session_token = bearer_from_headers(req.headers()).ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "missing bearer token"})),
        )
            .into_response()
    })?;
    let ticket = state.tickets.issue(&user, &id, &session_token);
    let secure = if cookie_secure_from_headers(req.headers()) {
        "; Secure"
    } else {
        ""
    };
    // Cookie 路径放宽到插件根，兼容 /ui 无尾斜杠及其它子路径。
    let cookie_path = format!("/v1/plugins/{id}/");
    let cookie = format!(
        "{}={}; Path={}; HttpOnly; SameSite=Lax; Max-Age={}{}",
        PLUGIN_TICKET_COOKIE,
        ticket,
        cookie_path,
        auth::PLUGIN_TICKET_TTL_SECS,
        secure
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        axum::http::header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": format!("bad cookie: {e}")})),
            )
                .into_response()
        })?,
    );
    let mcp = plugins::discover_plugin_mcp_preview(&root, &id, &user, role.is_admin()).await;
    Ok((headers, Json(PluginAccessResponse {
        url: format!("{}/", access.base_path),
        expires_in: auth::PLUGIN_TICKET_TTL_SECS as u64,
        mcp,
    })).into_response())
}

/// 插件页面注入的输入框桥：插件只能调用 `window.pusa.sendToComposer(text)`。
/// 没有 submit 参数，宿主收到后只填输入框、不自动发送。
const PLUGIN_COMPOSER_BRIDGE_TEMPLATE: &str = r#"<script id="pusa-plugin-composer-bridge">
(function () {
  var PID = __PLUGIN_ID_JSON__;
  if (window.pusa && window.pusa.__composerBridge) return;
  window.pusa = window.pusa || {};
  window.pusa.__composerBridge = true;
  window.pusa.sendToComposer = function (text) {
    parent.postMessage({
      channel: "pusa-plugin-host",
      type: "composer.insert",
      pluginId: PID,
      text: String(text == null ? "" : text)
    }, "*");
    return true;
  };
})();
</script>
"#;

fn plugin_composer_bridge_html(plugin_id: &str) -> String {
    let json = serde_json::to_string(plugin_id).unwrap_or_else(|_| "\"\"".to_string());
    PLUGIN_COMPOSER_BRIDGE_TEMPLATE.replace("__PLUGIN_ID_JSON__", &json)
}

/// 把输入框桥脚本塞到 HTML 里：优先紧跟 `<head>`，其次 `<body>`，都没有就放最前面。
fn inject_plugin_composer_bridge(html: &[u8], plugin_id: &str) -> Vec<u8> {
    if html.is_empty() {
        return Vec::new();
    }
    let lower = String::from_utf8_lossy(html).to_ascii_lowercase();
    let at = ["<head", "<body"]
        .iter()
        .filter_map(|tag| lower.find(tag))
        .min()
        .and_then(|idx| lower[idx..].find('>').map(|end| idx + end + 1));
    let anchor = at.unwrap_or(0);
    let mut out = Vec::with_capacity(html.len() + 1024);
    out.extend_from_slice(&html[..anchor]);
    out.extend_from_slice(plugin_composer_bridge_html(plugin_id).as_bytes());
    out.extend_from_slice(&html[anchor..]);
    out
}

fn is_html_content_type(value: Option<&HeaderValue>) -> bool {
    value
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("text/html"))
}

/// `/v1/plugins/:id/ui/*`：短票据鉴权后反向代理到内网插件容器。
async fn plugin_ui_proxy(
    State(state): State<AppState>,
    req: Request,
) -> Result<Response, Response> {
    let id = plugin_id_from_ui_path(req.uri().path()).ok_or_else(|| {
        (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "invalid plugin ui path"})))
            .into_response()
    })?.to_string();
    let ticket = plugin_ticket_from_headers(req.headers()).ok_or_else(|| {
        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "missing plugin ticket"}))).into_response()
    })?;
    let info = state.tickets.resolve(&ticket, &id).ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "invalid plugin ticket"})),
        )
            .into_response()
    })?;
    let session = state
        .hub
        .sessions
        .resolve(&info.session_token)
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "session expired"})),
            )
                .into_response()
        })?;
    let user = state
        .hub
        .users
        .find(&session.username)
        .filter(|u| u.enabled)
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "invalid user"})),
            )
                .into_response()
        })?;

    let root = plugins::extensions_root(&state.hub.root);
    let access = plugins::plugin_access(&root, &id).ok_or_else(|| {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "plugin_ui_not_available"}))).into_response()
    })?;
    let prefix = format!("{}/", access.base_path);
    let suffix = req
        .uri()
        .path()
        .strip_prefix(&prefix)
        .unwrap_or("")
        .trim_start_matches('/')
        .to_string();
    // MCP 工具可由所有登录用户调用；插件页面其它路径仍沿用 manifest 的管理员限制。
    let is_mcp_call = access.mcp_enabled
        && access.mcp_allow_all_users
        && suffix.trim_end_matches('/') == access.mcp_path;
    if access.admin_only && !user.role.is_admin() && !is_mcp_call {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error": "forbidden"})),
        )
            .into_response());
    }
    let query = req
        .uri()
        .query()
        .map(|q| format!("?{q}"))
        .unwrap_or_default();
    let target = format!("http://{}/{}{}", access.upstream, suffix, query);

    let method = req.method().clone();
    let headers_snapshot: Vec<(String, String)> = req
        .headers()
        .iter()
        .filter_map(|(n, v)| Some((n.as_str().to_string(), v.to_str().ok()?.to_string())))
        .collect();
    let body = axum::body::to_bytes(req.into_body(), PLUGIN_PROXY_MAX_BODY)
        .await
        .map_err(|e| {
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({"error": format!("read body: {e}")})),
            )
                .into_response()
        })?;

    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": format!("build client: {e}")})),
        )
            .into_response()
    })?;
    let mut upstream = client.request(
        reqwest::Method::from_bytes(method.as_str().as_bytes()).unwrap_or(reqwest::Method::GET),
        &target,
    );
    static STRIP: &[&str] = &[
        "host", "connection", "keep-alive", "proxy-authenticate", "proxy-authorization",
        "te", "trailers", "transfer-encoding", "upgrade", "content-length",
        "authorization", "cookie", "set-cookie", "x-openai-api-key", "x-openai-base-url",
        PLUGIN_USER_HEADER, PLUGIN_ROLES_HEADER, PLUGIN_TOKEN_HEADER,
    ];
    for (name, value) in &headers_snapshot {
        if STRIP.iter().any(|h| name.eq_ignore_ascii_case(h)) {
            continue;
        }
        upstream = upstream.header(name, value);
    }
    // 只由服务端注入身份，插件回调 Pusa 时才能证明「当前登录用户」。
    upstream = upstream.header(PLUGIN_USER_HEADER, &session.username);
    upstream = upstream.header(
        PLUGIN_ROLES_HEADER,
        if user.role.is_admin() { "admin" } else { "user" },
    );
    info!(plugin = %id, user = %session.username, path = %suffix, "plugin proxy request");
    let up_resp = upstream.body(body).send().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({"error": format!("plugin unreachable: {e}")})),
        )
            .into_response()
    })?;

    let status = up_resp.status();
    let mut resp_headers = HeaderMap::new();
    for (name, value) in up_resp.headers() {
        let n = name.as_str();
        if STRIP.iter().any(|h| n.eq_ignore_ascii_case(h))
            || n.eq_ignore_ascii_case("access-control-allow-origin")
            || n.eq_ignore_ascii_case("x-frame-options")
        {
            continue;
        }
        if let Ok(v) = value.to_str() {
            if let Ok(hv) = HeaderValue::from_str(v) {
                resp_headers.insert(name.clone(), hv);
            }
        }
    }
    resp_headers.insert(
        axum::http::header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("frame-ancestors 'self'"),
    );
    resp_headers.insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    let bytes = up_resp.bytes().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({"error": format!("read plugin response: {e}")})),
        )
            .into_response()
    })?;
    let should_inject = status == StatusCode::OK
        && is_html_content_type(resp_headers.get(axum::http::header::CONTENT_TYPE));
    let bytes = if should_inject {
        inject_plugin_composer_bridge(&bytes, &id)
    } else {
        bytes.to_vec()
    };
    let mut resp = Response::new(axum::body::Body::from(bytes));
    *resp.status_mut() = status;
    *resp.headers_mut() = resp_headers;
    Ok(resp)
}

// ============ 插件常驻服务（daemon）管理 ============
// 注意：daemon 的启动/停止是 admin-only。所有路由都需要 admin 鉴权。

/// POST `/v1/plugins/:id/daemon/start`：启动插件常驻服务。
async fn plugin_daemon_start(
    State(state): State<AppState>,
    Path(id): Path<String>,
    req: Request,
) -> Result<Json<plugins::DaemonStatus>, Response> {
    let (user, role) = resolve_user(&state.hub, &req).map_err(|e| {
        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": e}))).into_response()
    })?;
    if !role.is_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error": "admin_required"})),
        )
            .into_response());
    }
    let extensions_dir = plugins::extensions_root(&state.hub.root);
    match state.daemons.start(&extensions_dir, &id) {
        Ok(status) => Ok(Json(status)),
        Err(e) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response()),
    }
}

/// POST `/v1/plugins/:id/daemon/stop`：停止插件常驻服务。
async fn plugin_daemon_stop(
    State(state): State<AppState>,
    Path(id): Path<String>,
    req: Request,
) -> Result<Json<plugins::DaemonStatus>, Response> {
    let (user, role) = resolve_user(&state.hub, &req).map_err(|e| {
        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": e}))).into_response()
    })?;
    if !role.is_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error": "admin_required"})),
        )
            .into_response());
    }
    match state.daemons.stop(&id) {
        Ok(status) => Ok(Json(status)),
        Err(e) => {
            Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": e}))).into_response())
        }
    }
}

/// GET `/v1/plugins/:id/daemon/status`：查询运行状态。
async fn plugin_daemon_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
    req: Request,
) -> Result<Json<plugins::DaemonStatus>, Response> {
    let (user, role) = resolve_user(&state.hub, &req).map_err(|e| {
        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": e}))).into_response()
    })?;
    if !role.is_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error": "admin_required"})),
        )
            .into_response());
    }
    let status = state
        .daemons
        .status(&id)
        .unwrap_or(plugins::DaemonStatus {
            running: false,
            port: None,
            pid: None,
            uptime_secs: None,
            health_ok: None,
        });
    Ok(Json(status))
}

#[derive(Debug, Deserialize)]
struct DaemonLogsQuery {
    #[serde(default = "default_log_lines")]
    lines: usize,
}
fn default_log_lines() -> usize {
    200
}

/// GET `/v1/plugins/:id/daemon/logs?lines=200`：读 daemon 日志（最后 N 行）。
async fn plugin_daemon_logs(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<DaemonLogsQuery>,
    req: Request,
) -> Result<Json<serde_json::Value>, Response> {
    let (user, role) = resolve_user(&state.hub, &req).map_err(|e| {
        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": e}))).into_response()
    })?;
    if !role.is_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error": "admin_required"})),
        )
            .into_response());
    }
    match state.daemons.logs(&id, q.lines.max(10).min(2000)) {
        Ok(logs) => Ok(Json(serde_json::json!({"logs": logs}))),
        Err(e) => {
            Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": e}))).into_response())
        }
    }
}

/// 反向代理 `/v1/plugins/:id/daemon/proxy/*path` → daemon 的 `http://127.0.0.1:<port>/*path`。
/// Web 端浏览器无法直接访问容器内的 localhost，通过这个桥接。
#[cfg(any())]
async fn plugin_daemon_proxy(
    State(state): State<AppState>,
    Path((id, path)): Path<(String, String)>,
    req: Request,
) -> Result<Response, Response> {
    // 鉴权：登录用户即可访问自己启动的 daemon
    let _ = resolve_user(&state.hub, &req).map_err(|e| {
        (StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": e}))).into_response()
    })?;

    let Some(port) = state.daemons.port_of(&id) else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("「{id}」未运行")})),
        )
            .into_response());
    };

    // 提取 req 里需要的东西，再整体 move
    let method = req.method().clone();
    let headers_snapshot: Vec<(String, String)> = req.headers()
        .iter()
        .filter_map(|(n, v)| Some((n.as_str().to_string(), v.to_str().ok()?.to_string())))
        .collect();

    // 拼上游 URL：保留原始 query string
    let target = format!(
        "http://127.0.0.1:{port}/{path}{}",
        req.uri().query().map(|q| format!("?{q}")).unwrap_or_default()
    );

    // 用 reqwest 转发（只代理 localhost，不走网络，所以自建 client 就行）
    let client = reqwest::Client::builder()
        .no_proxy()
        .build()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": format!("build client: {e}")})),
            )
                .into_response()
        })?;

    let body_bytes = reqwest::Body::from(
        axum::body::to_bytes(req.into_body(), usize::MAX)
            .await
            .map_err(|e| {
                (
                    StatusCode::BAD_GATEWAY,
                    Json(serde_json::json!({"error": format!("read body: {e}")})),
                )
                    .into_response()
            })?
            .to_vec(),
    );

    let mut rb = client.request(
        reqwest::Method::from_bytes(method.as_str().as_bytes()).unwrap_or(reqwest::Method::GET),
        &target,
    );

    // 转发请求头（跳过 hop-by-hop）
    static HOP_BY_HOP: &[&str] = &[
        "host", "connection", "keep-alive", "proxy-authenticate",
        "proxy-authorization", "te", "trailers", "transfer-encoding", "upgrade",
        "content-length",
    ];
    for (name, value) in &headers_snapshot {
        if HOP_BY_HOP.contains(&name.as_str()) { continue; }
        rb = rb.header(name, value);
    }
    rb = rb.body(body_bytes);

    let up_resp = rb.send().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({"error": format!("daemon unreachable: {e}")})),
        )
            .into_response()
    })?;

    let status = up_resp.status();
    let mut resp_headers = HeaderMap::new();
    for (name, value) in up_resp.headers() {
        if HOP_BY_HOP.contains(&name.as_str()) { continue; }
        if let Ok(v) = value.to_str() {
            if let Ok(hv) = HeaderValue::from_str(v) {
                resp_headers.insert(name, hv);
            }
        }
    }
    // 确保浏览器能跨源访问（Web 前端调我们就是同源，所以主要是 daemon 自己设置时）
    resp_headers.entry(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .or_insert_with(|| HeaderValue::from_static("*"));

    let body = up_resp.bytes().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({"error": format!("read resp: {e}")})),
        )
            .into_response()
    })?;

    let mut resp = Response::new(body.into());
    *resp.status_mut() = status;
    *resp.headers_mut() = resp_headers;
    Ok(resp)
}

async fn api_not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({ "error": "not_found" })),
    )
}

/// 用户名要拿来当目录名，必须收敛字符集，否则 `../` 就能跳出数据根目录。
fn sanitize_user(raw: &str) -> Option<String> {
    let u = raw.trim().to_ascii_lowercase();
    if u.is_empty() || u.len() > 64 {
        return None;
    }
    if !u
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    Some(u)
}

/// 从请求里解析身份：优先会话令牌，其次兼容 `PUSA_USERS` 静态令牌与 `?token=`。
fn resolve_user(hub: &TenantHub, req: &Request) -> Result<(String, UserRole), &'static str> {
    let token = bearer_from_headers(req.headers()).or_else(|| {
        req.uri().query().and_then(|q| {
            q.split('&')
                .find_map(|kv| kv.strip_prefix("token="))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        })
    });

    if hub.auth_disabled {
        let explicit = req
            .headers()
            .get("x-user-id")
            .and_then(|v| v.to_str().ok())
            .and_then(sanitize_user);
        return Ok((
            explicit.unwrap_or_else(|| "default".to_string()),
            UserRole::Admin,
        ));
    }

    let Some(token) = token else {
        return Err("missing bearer token");
    };

    if let Some(session) = hub.sessions.resolve(&token) {
        // 用户可能已被删除或禁用，每次请求重新核对。
        return match hub.users.find(&session.username) {
            Some(user) if user.enabled => Ok((session.username, user.role)),
            _ => Err("invalid token"),
        };
    }

    Err("invalid token")
}

/// 认证 + 租户解析：验证令牌 → 定位（必要时创建）该用户的 RuntimeContext。
async fn auth_middleware(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let path = req.uri().path();
    // CORS 预检必须先于鉴权放行，否则跨域请求拿不到许可。
    // 插件 UI 走 HttpOnly 短票据 Cookie（iframe 无法携带 Bearer），由 plugin_ui_proxy 自行校验。
    if req.method() == Method::OPTIONS
        || path == "/health"
        || path == "/v1/auth/login"
        || plugin_id_from_ui_path(path).is_some()
    {
        return next.run(req).await;
    }

    let (user, role) = match resolve_user(&state.hub, &req) {
        Ok(identity) => identity,
        Err(msg) => return api_error(StatusCode::UNAUTHORIZED, msg).into_response(),
    };

    match state.hub.ctx_for(&user) {
        Ok(ctx) => {
            req.extensions_mut().insert(UserCtx { user, role, ctx });
            next.run(req).await
        }
        Err(e) => {
            warn!(user = %user, error = %e, "open tenant runtime failed");
            api_error(StatusCode::INTERNAL_SERVER_ERROR, "tenant_init_failed").into_response()
        }
    }
}

/// 统一安全响应头；`no-store` 防止令牌与用户数据落进浏览器/代理缓存。
async fn security_headers(req: Request, next: Next) -> Response {
    let plugin_ui = plugin_id_from_ui_path(req.uri().path()).is_some();
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers.insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        axum::http::header::X_FRAME_OPTIONS,
        HeaderValue::from_static(if plugin_ui { "SAMEORIGIN" } else { "DENY" }),
    );
    headers.insert(
        axum::http::header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    resp
}

fn read_deploy_version() -> String {
    if let Ok(path) = std::env::var("VERSION_FILE") {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let v = raw.trim();
            if !v.is_empty() {
                // 纯版本字符串（历史兼容）或 Cargo.toml
                if v.contains("[package]") {
                    if let Some(parsed) = parse_cargo_package_version(v) {
                        return parsed;
                    }
                } else {
                    return v.to_string();
                }
            }
        }
    }
    parse_cargo_package_version(include_str!("../../desktop/Cargo.toml"))
        .unwrap_or_else(|| "unknown".to_string())
}

fn parse_cargo_package_version(toml: &str) -> Option<String> {
    let mut in_package = false;
    for line in toml.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some(rest) = line.strip_prefix("version") else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let v = rest.trim().trim_matches('"').trim();
        if !v.is_empty() {
            return Some(v.to_string());
        }
    }
    None
}

async fn about_info() -> Json<AboutInfoDto> {
    Json(AboutInfoDto {
        version: read_deploy_version(),
        runtime_os: std::env::consts::OS.to_string(),
        runtime_arch: std::env::consts::ARCH.to_string(),
    })
}

/// GET `/v1/system/server-ip`：返回当前部署服务器公网 IP（10 分钟内存缓存）。
///
/// 用于「配置 API」弹窗提示用户把该 IP 加到交易所 API 密钥的 IP 白名单。
/// 上游探测失败统一返回 502，前端据此展示降级提示。
#[instrument(skip_all)]
async fn system_server_ip(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<ServerIpDto>, StatusCode> {
    match user.ctx.server_public_ip().await {
        Ok(ip) => Ok(Json(ServerIpDto { ip })),
        Err(e) => {
            warn!(error = %e, "server_public_ip 查询失败");
            Err(StatusCode::BAD_GATEWAY)
        }
    }
}

#[instrument(skip_all)]
async fn llm_status(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<LlmStatusBody>, StatusCode> {
    let db_cfg = user
        .ctx
        .llm_config_get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(LlmStatusBody {
        server_openai_configured: db_cfg.api_key_configured,
    }))
}

#[instrument(skip_all)]
async fn llm_config_get(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user
        .ctx
        .llm_config_get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn llm_config_put(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<LlmConfigUpsertBody>,
) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user
        .ctx
        .llm_config_upsert(body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn llm_credential_upsert(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<LlmCredentialUpsertBody>,
) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user
        .ctx
        .llm_credential_upsert(body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn llm_credential_delete(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user
        .ctx
        .llm_credential_delete(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn llm_credential_activate(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user
        .ctx
        .llm_credential_activate(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn persona_get(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<PersonaBody>, StatusCode> {
    let text = user
        .ctx
        .persona_get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(PersonaBody {
        system_prompt: text,
    }))
}

#[instrument(skip_all)]
async fn persona_put(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<PersonaBody>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    user.ctx
        .persona_set(&body.system_prompt)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({"ok": true})))
}

#[instrument(skip_all)]
async fn persona_polish(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<PersonaPolishRequest>,
) -> Result<Json<PersonaPolishResponse>, (StatusCode, Json<serde_json::Value>)> {
    match user
        .ctx
        .persona_polish(&body.system_prompt, &body.model)
        .await
    {
        Ok(polished) => Ok(Json(PersonaPolishResponse {
            system_prompt: polished,
        })),
        Err(e) => {
            let msg = e.to_string();
            warn!(%msg, model = %body.model, "persona_polish failed");
            let status = if msg.contains(ERR_MODEL_REQUIRED)
                || msg.contains("openai_api_key_missing")
                || msg.contains("persona_prompt_empty")
            {
                StatusCode::BAD_REQUEST
            } else if msg.contains("上游 API HTTP") {
                StatusCode::BAD_GATEWAY
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            Err((status, Json(serde_json::json!({ "error": msg }))))
        }
    }
}

#[instrument(skip_all)]
async fn roles_list(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<Vec<RoleDto>>, StatusCode> {
    let roles = user
        .ctx
        .roles_list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(roles))
}

#[instrument(skip_all)]
async fn roles_create(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<RoleCreateRequest>,
) -> Result<Json<RoleDto>, StatusCode> {
    let role = user
        .ctx
        .role_create(body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(role))
}

#[instrument(skip_all)]
async fn roles_update(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>,
    Json(body): Json<RoleUpdateRequest>,
) -> Result<Json<RoleDto>, StatusCode> {
    let role = user.ctx.role_update(id, body).await.map_err(|e| {
        if e.to_string().contains("role not found") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;
    Ok(Json(role))
}

#[instrument(skip_all)]
async fn roles_activate(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>,
) -> Result<Json<RoleDto>, StatusCode> {
    let role = user.ctx.role_activate(id).await.map_err(|e| {
        if e.to_string().contains("role not found") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;
    Ok(Json(role))
}

#[instrument(skip_all)]
async fn roles_delete(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    user.ctx.role_delete(id).await.map_err(|e| {
        let msg = e.to_string();
        if msg.contains("role not found") {
            StatusCode::NOT_FOUND
        } else if msg.contains("role_delete:last_role") {
            StatusCode::CONFLICT
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;
    Ok(Json(serde_json::json!({"ok": true})))
}

#[instrument(skip_all)]
async fn chat_conversations_list(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<Vec<ConversationSummaryDto>>, StatusCode> {
    let conversations = user
        .ctx
        .conversations_list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(conversations))
}

#[instrument(skip_all)]
async fn chat_conversation_create(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<ConversationSummaryDto>, StatusCode> {
    let conversation = user
        .ctx
        .conversation_create()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(conversation))
}

#[instrument(skip_all)]
async fn chat_conversation_messages(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
    Query(query): Query<MessagesQuery>,
) -> Result<Json<Vec<StoredChatMessageDto>>, StatusCode> {
    let messages = user
        .ctx
        .conversation_messages(&id, query.limit.unwrap_or(200).min(500))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(messages))
}

#[instrument(skip_all)]
async fn chat_conversation_title_update(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
    Json(body): Json<ConversationTitleBody>,
) -> Result<Json<ConversationSummaryDto>, StatusCode> {
    let conversation = user
        .ctx
        .conversation_title_update(&id, &body.title)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(conversation))
}

#[instrument(skip_all)]
async fn chat_conversation_delete(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    user.ctx
        .conversation_delete(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({"ok": true})))
}

#[instrument(skip_all)]
async fn chat_agent_run_detail(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>,
) -> Result<Json<AgentRunDetailDto>, StatusCode> {
    let detail = user
        .ctx
        .agent_run_detail(id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(detail))
}

/// POST `/v1/chat/agent-runs/:id/cancel`：取消指定 run（跨进程也生效）。
#[instrument(skip_all)]
async fn chat_agent_run_cancel(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let cancelled = user
        .ctx
        .cancel_agent_run(id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(
        serde_json::json!({ "ok": true, "cancel_requested": cancelled }),
    ))
}

/// POST `/v1/chat/conversations/:id/cancel`：按会话取消（UI 只知道会话 ID 时用）。
#[instrument(skip_all)]
async fn chat_conversation_cancel(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let hit = user
        .ctx
        .cancel_conversation_run(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(
        serde_json::json!({ "ok": true, "in_process_hit": hit }),
    ))
}

/// GET `/v1/chat/conversations/:id/active-run`：该会话当前是否被 run 占用。
#[instrument(skip_all)]
async fn chat_conversation_active_run(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
) -> Result<Json<Option<ActiveAgentRunDto>>, StatusCode> {
    let run = user
        .ctx
        .active_agent_run(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(run))
}

/// GET `/v1/chat/conversations/:id/events?after_seq=N`：断线续传的事件日志。
#[instrument(skip_all)]
async fn chat_conversation_events(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
    Query(query): Query<ConversationEventsQuery>,
) -> Result<Json<Vec<ConversationEventDto>>, StatusCode> {
    let events = user
        .ctx
        .conversation_events(&id, query.after_seq(), query.limit())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(events))
}

#[instrument(skip_all)]
async fn skills_market(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Query(query): Query<SkillMarketQuery>,
) -> Result<Json<SkillMarketResponse>, StatusCode> {
    let market = user
        .ctx
        .skill_market_search(query.q)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok(Json(market))
}

#[instrument(skip_all)]
async fn skills_install(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<SkillInstallRequest>,
) -> Result<Json<SkillInstallResponse>, StatusCode> {
    let installed = user
        .ctx
        .skill_install(body)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok(Json(installed))
}

async fn skills_equipped_get(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<EquippedSkillsDto>, StatusCode> {
    let dto = user
        .ctx
        .equipped_skills_get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(dto))
}

async fn skills_equipped_post(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<SkillEquipToggleRequest>,
) -> Result<Json<EquippedSkillsDto>, StatusCode> {
    let dto = user
        .ctx
        .equipped_skills_toggle(body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(dto))
}

async fn skills_installed_get(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<InstalledSkillsResponse>, StatusCode> {
    let dto = user
        .ctx
        .installed_skills_list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(dto))
}

async fn skills_installed_delete(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(slug): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    user.ctx
        .installed_skill_uninstall(&slug)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("无效的技能") || msg.contains("不存在") {
                (StatusCode::BAD_REQUEST, msg)
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, msg)
            }
        })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn credentials_upsert(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<CredentialUpsertRequest>,
) -> Result<Json<CredentialStatusDto>, (StatusCode, String)> {
    let dto = user.ctx.credential_upsert(body).await.map_err(|e| {
        let msg = e.to_string();
        if msg.contains("不支持的交易所") || msg.contains("不能为空") {
            (StatusCode::BAD_REQUEST, msg)
        } else if msg.contains("base64 解析失败") || msg.contains("长度必须为 32") {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "cred:master_key_invalid".to_string(),
            )
        } else {
            (StatusCode::INTERNAL_SERVER_ERROR, msg)
        }
    })?;
    Ok(Json(dto))
}

async fn credentials_get(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(exchange): Path<String>,
) -> Result<Json<CredentialStatusDto>, (StatusCode, String)> {
    let dto = user
        .ctx
        .credential_status_get(&exchange)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("不支持的交易所") {
                (StatusCode::BAD_REQUEST, msg)
            } else if msg.contains("base64 解析失败") || msg.contains("长度必须为 32") {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "cred:master_key_invalid".to_string(),
                )
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, msg)
            }
        })?;
    Ok(Json(dto))
}

async fn credentials_delete(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(exchange): Path<String>,
) -> Result<Json<CredentialStatusDto>, (StatusCode, String)> {
    let dto = user.ctx.credential_delete(&exchange).await.map_err(|e| {
        let msg = e.to_string();
        if msg.contains("不支持的交易所") {
            (StatusCode::BAD_REQUEST, msg)
        } else {
            (StatusCode::INTERNAL_SERVER_ERROR, msg)
        }
    })?;
    Ok(Json(dto))
}

async fn assets_get(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(exchange): Path<String>,
) -> Result<Json<LiveAssetsDashboardDto>, (StatusCode, String)> {
    let dto = user.ctx.live_assets(&exchange).await.map_err(|e| {
        let msg = e.to_string();
        if msg.contains("不支持的交易所")
            || msg.contains("尚未配置凭证")
            || msg.contains("缺少凭证字段")
            || msg.contains("401")
            || msg.contains("Unauthorized")
            || msg.contains("Invalid")
            || msg.contains("签名")
        {
            (StatusCode::BAD_REQUEST, msg)
        } else {
            (StatusCode::BAD_GATEWAY, msg)
        }
    })?;
    Ok(Json(dto))
}

async fn asset_trades_get(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(exchange): Path<String>,
) -> Result<Json<LiveAssetTradeHistoryDto>, (StatusCode, String)> {
    let dto = user
        .ctx
        .live_asset_trade_history(&exchange)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("不支持的交易所")
                || msg.contains("尚未配置凭证")
                || msg.contains("缺少凭证字段")
                || msg.contains("401")
                || msg.contains("Unauthorized")
                || msg.contains("Invalid")
                || msg.contains("签名")
            {
                (StatusCode::BAD_REQUEST, msg)
            } else {
                (StatusCode::BAD_GATEWAY, msg)
            }
        })?;
    Ok(Json(dto))
}

async fn strategies_semantic_parse(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<StrategySemanticParseRequest>,
) -> Sse<UnboundedReceiverStream<Result<Event, Infallible>>> {
    let (event_tx, event_rx) = tokio::sync::mpsc::unbounded_channel::<Result<Event, Infallible>>();
    let ctx = user.ctx.clone();

    tokio::spawn(async move {
        let (sse_tx, mut sse_rx) = tokio::sync::mpsc::unbounded_channel::<SseEvent>();
        tokio::spawn(async move {
            let _ = ctx.strategy_semantic_parse_stream(body, sse_tx).await;
        });

        while let Some(ev) = sse_rx.recv().await {
            let data = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".to_string());
            if event_tx.send(Ok(Event::default().data(data))).is_err() {
                break;
            }
        }
    });

    Sse::new(UnboundedReceiverStream::new(event_rx)).keep_alive(KeepAlive::default())
}

async fn strategies_list(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Result<Json<Vec<StrategyDto>>, StatusCode> {
    let list = user
        .ctx
        .strategies_list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(list))
}

async fn strategies_create(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<StrategyCreateRequest>,
) -> Result<Json<StrategyDto>, (StatusCode, Json<serde_json::Value>)> {
    match user.ctx.strategy_create(body).await {
        Ok(created) => Ok(Json(created)),
        Err(e) => {
            let msg = e.to_string();
            let status = if msg.contains(ERR_MODEL_REQUIRED) {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            Err((status, Json(serde_json::json!({ "error": msg }))))
        }
    }
}

async fn strategies_update(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>,
    Json(body): Json<StrategyUpdateRequest>,
) -> Result<Json<StrategyDto>, StatusCode> {
    let updated = user.ctx.strategy_update(id, body).await.map_err(|e| {
        if e.to_string().contains("strategy not found") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;
    Ok(Json(updated))
}

async fn strategies_delete(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    user.ctx.strategy_delete(id).await.map_err(|e| {
        if e.to_string().contains("strategy not found") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn strategy_runs_list(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Query(q): Query<StrategyRunsQuery>,
) -> Result<Json<Vec<StrategyRunDto>>, StatusCode> {
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    let list = user
        .ctx
        .strategy_runs_list(limit)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(list))
}

/// GET `/v1/strategies/events`：SSE 推送策略事件，UI 据此触发增量拉取，替代 30s 整页轮询。
///
/// 工作流：把 `RuntimeContext::subscribe_strategy_events()` 的 broadcast 接收端转成 SSE。
/// 若接收端落后（broadcast `Lagged`），转发一条 `StrategyEvent::Resync` 让客户端做一次全量拉取。
async fn strategy_events_sse(
    State(_state): State<AppState>,
    Extension(user): Extension<UserCtx>,
) -> Sse<UnboundedReceiverStream<Result<Event, Infallible>>> {
    let mut rx = user.ctx.subscribe_strategy_events();
    let (event_tx, event_rx) = tokio::sync::mpsc::unbounded_channel::<Result<Event, Infallible>>();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let data = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".to_string());
                    if event_tx.send(Ok(Event::default().data(data))).is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_n)) => {
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs() as i64;
                    let resync = StrategyEvent::Resync { ts };
                    let data = serde_json::to_string(&resync).unwrap_or_else(|_| "{}".to_string());
                    if event_tx.send(Ok(Event::default().data(data))).is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });
    Sse::new(UnboundedReceiverStream::new(event_rx)).keep_alive(KeepAlive::default())
}

fn optional_header_string(headers: &HeaderMap, name: &'static str) -> Option<String> {
    headers
        .get(name)?
        .to_str()
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

async fn chat_stream(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    headers: HeaderMap,
    Json(req): Json<ChatTurnRequest>,
) -> Sse<UnboundedReceiverStream<Result<Event, Infallible>>> {
    // 管理员全开；普通用户按后台白名单禁用工具。请求级禁用只会被并集，不会被解禁。
    let mut req = req;
    let user_disabled = state.hub.users.disabled_tools_for(user.role, &user.user);
    if !user_disabled.is_empty() {
        let mut merged = req.disabled_tools.take().unwrap_or_default();
        for tool in user_disabled {
            if !merged.iter().any(|t| t == &tool) {
                merged.push(tool);
            }
        }
        req.disabled_tools = Some(merged);
    }

    // MCP 工具只由服务端按插件 manifest 发现；覆盖客户端传值，避免伪造工具或身份。
    // preview_plugin_id 仅作为排序提示；非法 id 会被发现逻辑自然忽略。
    let plugin_root = plugins::extensions_root(&state.hub.root);
    let preferred = req.preview_plugin_id.clone();
    req.mcp = Some(protocol::ChatMcpContext {
        user: user.user.clone(),
        tools: plugins::discover_mcp_tools_preferred(
            &plugin_root,
            &user.user,
            user.role.is_admin(),
            preferred.as_deref(),
        )
        .await,
        preferred_plugin_id: preferred,
    });

    let client_openai_key = optional_header_string(&headers, "x-openai-api-key");
    let client_openai_base = optional_header_string(&headers, "x-openai-base-url");
    // 客户端可经头注入临时 key / base；缺省则走服务端数据库或环境变量。
    // 不打印 key 明文，只看「有没有」。
    let client_key_present = client_openai_key.is_some();
    let client_base_present = client_openai_base.is_some();
    tracing::debug!(
        client_openai_key_present = client_key_present,
        client_openai_base_present = client_base_present,
        "chat_stream got request"
    );
    let (event_tx, event_rx) = tokio::sync::mpsc::unbounded_channel::<Result<Event, Infallible>>();
    let ctx = user.ctx.clone();

    tokio::spawn(async move {
        let (sse_tx, mut sse_rx) = tokio::sync::mpsc::unbounded_channel::<SseFrame>();
        let run_ctx = ctx.clone();
        tokio::spawn(async move {
            let _ = run_ctx
                .run_chat_turn_with_client_headers(
                    req,
                    sse_tx,
                    client_openai_key,
                    client_openai_base,
                )
                .await;
        });

        while let Some(frame) = sse_rx.recv().await {
            let data =
                serde_json::to_string(&frame.to_json_value()).unwrap_or_else(|_| "{}".to_string());
            // `id:` 写会话内 seq：客户端用 `Last-Event-ID` + `/events?after_seq` 精确续传。
            let event = Event::default().id(frame.seq.to_string()).data(data);
            if event_tx.send(Ok(event)).is_err() {
                break;
            }
        }
    });

    Sse::new(UnboundedReceiverStream::new(event_rx)).keep_alive(KeepAlive::default())
}

// ============ Web 文件浏览器（/v1/fs/*） ============

/// `/v1/fs/*` 请求的 `?path=` 查询参数解析。
#[derive(Debug, Deserialize)]
struct FsPathQuery {
    path: String,
}

/// 创建请求体：`path` = 完整路径；`kind` = "file" | "folder"。
#[derive(Debug, Deserialize)]
struct FsCreateBody {
    path: String,
    #[serde(default)]
    kind: String,
}

/// 重命名请求体：`path` = 源路径；`new_name` = 新名称（只改最后一段）。
#[derive(Debug, Deserialize)]
struct FsRenameBody {
    path: String,
    new_name: String,
}

/// 写文件请求体。
#[derive(Debug, Deserialize)]
struct FsWriteBody {
    path: String,
    content: String,
}

/// 按用户 `role + allowed_tools` 检查文件浏览器需要的权限。
/// 管理员（Admin）直接放行；普通用户需对应工具在白名单中。
fn fs_require_tool(hub: &TenantHub, user: &UserCtx, tool: &str) -> Result<(), Response> {
    if user.role.is_admin() {
        return Ok(());
    }
    let disabled = hub.users.disabled_tools_for(user.role, &user.user);
    if disabled.iter().any(|t| t == tool) {
        return Err(api_error(StatusCode::FORBIDDEN, "forbidden").into_response());
    }
    Ok(())
}

/// 把用户给出的 `?path=` 解析为真实绝对路径，确保不逃出 jail。
///
/// - 如果是绝对路径 → 直接 canonicalize；若设置了 `PUSA_FS_ROOT` 则验证在 jail 内
/// - 如果是相对路径 → 拼到 fs_root 后面再 canonicalize
fn fs_resolve_path(hub: &TenantHub, raw: &str) -> anyhow::Result<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(anyhow::anyhow!("path_empty"));
    }
    // 先挡掉非法字符；canonicalize 会消掉 ..，但提前返回对日志友好。
    if trimmed.contains('\0') {
        return Err(anyhow::anyhow!("invalid_path"));
    }

    // clone 出来避免长期持锁
    let fs_root = hub.fs_root.lock().unwrap().clone();

    let p = PathBuf::from(trimmed);
    let candidate = if p.is_absolute() {
        p
    } else {
        fs_root.join(trimmed)
    };

    // 只有真实存在的路径才能 canonicalize；不存在时用 normalize（消掉 .. 和 ./）代替。
    let resolved = match candidate.canonicalize() {
        Ok(p) => p,
        Err(_) => normalize_path(&candidate),
    };

    // 若 fs_root 非空（显式设置了 jail），检查结果不逃出。
    if !fs_root.as_os_str().is_empty() && fs_root != PathBuf::from("/") {
        let jail = match fs_root.canonicalize() {
            Ok(p) => p,
            Err(_) => fs_root.clone(),
        };
        if resolved != jail && !resolved.starts_with(&jail) {
            return Err(anyhow::anyhow!("path_outside_root"));
        }
    }
    Ok(resolved)
}

/// 纯字符串级 normalize：消掉 `a/b/../c` → `a/c`，`./` → 空。
/// 不要求路径存在；与 `std::path::Path::components` 行为一致。
fn normalize_path(p: &std::path::Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

fn fs_err<E: std::fmt::Display>(err: E) -> Response {
    let msg = err.to_string();
    let (status, code) = if msg.contains("path_empty") {
        (StatusCode::BAD_REQUEST, "path_empty")
    } else if msg.contains("invalid_path") {
        (StatusCode::BAD_REQUEST, "invalid_path")
    } else if msg.contains("path_outside_root") {
        (StatusCode::BAD_REQUEST, "path_outside_root")
    } else if msg.contains("not found") || msg.contains("No such file") {
        (StatusCode::NOT_FOUND, "not_found")
    } else {
        (StatusCode::INTERNAL_SERVER_ERROR, "fs_error")
    };
    api_error(status, code).into_response()
}

/// GET `/v1/fs/list?path=...`：列出目录内容。需要 "Read" 权限。
async fn fs_list(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Query(q): Query<FsPathQuery>,
) -> Result<Json<Vec<Value>>, Response> {
    fs_require_tool(&state.hub, &user, "Read")?;
    let dir = fs_resolve_path(&state.hub, &q.path).map_err(fs_err)?;
    let mut out: Vec<Value> = Vec::new();
    let rd = std::fs::read_dir(&dir).map_err(fs_err)?;
    for entry in rd {
        let entry = entry.map_err(fs_err)?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let path = entry.path();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let path_str = path.to_string_lossy().into_owned();
        out.push(serde_json::json!({
            "name": name,
            "path": path_str,
            "is_dir": is_dir,
        }));
    }
    // 目录在前，然后按 name 排序，提升用户体验
    out.sort_by(|a, b| {
        let ad = a["is_dir"].as_bool().unwrap_or(false);
        let bd = b["is_dir"].as_bool().unwrap_or(false);
        match bd.cmp(&ad) {
            std::cmp::Ordering::Equal => {
                let an = a["name"].as_str().unwrap_or("");
                let bn = b["name"].as_str().unwrap_or("");
                an.cmp(bn)
            }
            other => other,
        }
    });
    Ok(Json(out))
}

/// GET `/v1/fs/read?path=...`：读取文本文件。需要 "Read" 权限。
async fn fs_read(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Query(q): Query<FsPathQuery>,
) -> Result<Json<Value>, Response> {
    fs_require_tool(&state.hub, &user, "Read")?;
    let path = fs_resolve_path(&state.hub, &q.path).map_err(fs_err)?;
    let content = std::fs::read_to_string(&path).map_err(fs_err)?;
    Ok(Json(serde_json::json!({ "content": content })))
}

/// PUT `/v1/fs/write`：写入文本文件。需要 "Write" 权限。
async fn fs_write(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<FsWriteBody>,
) -> Result<Json<Value>, Response> {
    fs_require_tool(&state.hub, &user, "Write")?;
    let path = fs_resolve_path(&state.hub, &body.path).map_err(fs_err)?;
    std::fs::write(&path, &body.content).map_err(fs_err)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// POST `/v1/fs/create`：新建文件或文件夹。需要 "Write" 权限。
async fn fs_create(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<FsCreateBody>,
) -> Result<Json<Value>, Response> {
    fs_require_tool(&state.hub, &user, "Write")?;
    let path = fs_resolve_path(&state.hub, &body.path).map_err(fs_err)?;
    let is_folder = body.kind.eq_ignore_ascii_case("folder");
    if is_folder {
        std::fs::create_dir_all(&path).map_err(fs_err)?;
    } else {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(fs_err)?;
        }
        std::fs::File::create(&path).map_err(fs_err)?;
    }
    Ok(Json(serde_json::json!({
        "path": path.to_string_lossy().into_owned(),
        "is_dir": is_folder,
    })))
}

/// POST `/v1/fs/rename`：重命名（只改最后一段名字）。需要 "Write" 权限。
async fn fs_rename(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<FsRenameBody>,
) -> Result<Json<Value>, Response> {
    fs_require_tool(&state.hub, &user, "Write")?;
    let path = fs_resolve_path(&state.hub, &body.path).map_err(fs_err)?;
    let parent = path
        .parent()
        .ok_or_else(|| fs_err(anyhow::anyhow!("rename_invalid_path")))
        .map_err(|resp| resp)?;
    let new_path = parent.join(&body.new_name);
    std::fs::rename(&path, &new_path).map_err(fs_err)?;
    Ok(Json(serde_json::json!({
        "path": new_path.to_string_lossy().into_owned(),
    })))
}

/// DELETE `/v1/fs/delete?path=...`：删除文件或目录（含内容）。需要 "Write" 权限。
async fn fs_delete(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Query(q): Query<FsPathQuery>,
) -> Result<Json<Value>, Response> {
    fs_require_tool(&state.hub, &user, "Write")?;
    let path = fs_resolve_path(&state.hub, &q.path).map_err(fs_err)?;
    let meta = std::fs::metadata(&path).map_err(fs_err)?;
    if meta.is_dir() {
        std::fs::remove_dir_all(&path).map_err(fs_err)?;
    } else {
        std::fs::remove_file(&path).map_err(fs_err)?;
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// GET `/v1/fs/root`：返回当前工作区根目录。所有登录用户可读。
async fn fs_root_get(
    State(state): State<AppState>,
) -> Result<Json<Value>, Response> {
    let root = state.hub.fs_root.lock().unwrap().clone();
    Ok(Json(serde_json::json!({
        "root": root.to_string_lossy().to_string(),
    })))
}

#[derive(Deserialize)]
struct FsRootBody {
    root: String,
}

/// POST `/v1/fs/root`：Admin-only，动态切换 Web 文件浏览器的 jail 根目录。
async fn fs_root_set(
    State(state): State<AppState>,
    Extension(user): Extension<UserCtx>,
    Json(body): Json<FsRootBody>,
) -> Result<Json<Value>, Response> {
    // Admin-only 鉴权
    if !user.role.is_admin() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({"error": "admin_required"})),
        )
            .into_response());
    }

    // 验证新路径存在且是目录
    let new_root = PathBuf::from(body.root.trim());
    if new_root.as_os_str().is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "root_empty"})),
        )
            .into_response());
    }
    match std::fs::metadata(&new_root) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "not_a_directory"})),
            )
                .into_response());
        }
        Err(_) => {
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({"error": "directory_not_found"})),
            )
                .into_response());
        }
    }

    let mut guard = state.hub.fs_root.lock().unwrap();
    let old = guard.clone();
    *guard = new_root.clone();
    drop(guard);

    info!(
        old = %old.display(),
        new = %new_root.display(),
        actor = %user.user,
        "fs_root changed"
    );

    Ok(Json(serde_json::json!({
        "ok": true,
        "root": new_root.to_string_lossy().to_string(),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_ui_paths_extract_plugin_id() {
        assert_eq!(
            plugin_id_from_ui_path("/v1/plugins/factory-erp-ai/ui"),
            Some("factory-erp-ai")
        );
        assert_eq!(
            plugin_id_from_ui_path("/v1/plugins/factory-erp-ai/ui/"),
            Some("factory-erp-ai")
        );
        assert_eq!(
            plugin_id_from_ui_path("/v1/plugins/factory-erp-ai/ui/api/orders?q=1"),
            Some("factory-erp-ai")
        );
        assert_eq!(plugin_id_from_ui_path("/v1/plugins/factory-erp-ai/access"), None);
        assert_eq!(plugin_id_from_ui_path("/v1/plugins//ui"), None);
    }
}
