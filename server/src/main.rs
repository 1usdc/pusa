//! claw-rs HTTP API：Web 端通过此进程调用 [`shared::RuntimeContext`]。
#![forbid(unsafe_code)]

mod auth;

use axum::extract::{ConnectInfo, Extension, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue};
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, post, put};
use tower_http::services::{ServeDir, ServeFile};
use axum::{Json, Router};
use auth::{SessionStore, UserStore};
use protocol::{
    AboutInfoDto, ActiveAgentRunDto, AgentRunDetailDto, ChangePasswordRequest,
    ChangePasswordResponse, ChatTurnRequest, ConversationEventDto, ConversationSummaryDto,
    ConversationTitleBody, CredentialStatusDto, CredentialUpsertRequest, EquippedSkillsDto,
    InstalledSkillsResponse, LiveAssetTradeHistoryDto, LiveAssetsDashboardDto, LlmConfigDto,
    LlmConfigUpsertBody, LlmCredentialUpsertBody, LlmStatusBody, LoginRequest, LoginResponse,
    MeResponse, PersonaBody, PersonaPolishRequest, PersonaPolishResponse, RoleCreateRequest, RoleDto,
    RoleUpdateRequest, ServerIpDto, SkillEquipToggleRequest, SkillInstallRequest,
    SkillInstallResponse, SkillMarketQuery, SkillMarketResponse, SseEvent, SseFrame,
    StoredChatMessageDto, StrategyCreateRequest, StrategyDto, StrategyEvent, StrategyRunDto,
    StrategySemanticParseRequest, StrategyUpdateRequest, UserCreateRequest, UserCreateResponse,
    UserListResponse, UserRole,
};
use serde::Deserialize;
use shared::{RuntimeContext, ERR_MODEL_REQUIRED};
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::sync::{Arc, Mutex as StdMutex};
use std::net::SocketAddr;
use std::path::PathBuf;
use tokio_stream::wrappers::UnboundedReceiverStream;
use tower_http::cors::{Any, CorsLayer};
use tracing::{info, instrument, warn};

/// 共享服务状态：所有请求通过租户目录拿到「自己那一份」RuntimeContext。
#[derive(Clone)]
struct AppState {
    hub: Arc<TenantHub>,
}

/// 多租户目录：`user_id` → 独立 `RuntimeContext`。
///
/// 每租户一个 sqlite 文件（`{root}/{user}/pusa.db`），而不是加租户列：
/// pusa-core 是闭源 dylib，SQL 里没有租户维度，文件级隔离是唯一可靠做法；
/// 顺带把「一个人把库弄坏 = 全员不可用」降级成「只影响他自己」。
struct TenantHub {
    root: PathBuf,
    openai: Option<String>,
    /// 兼容旧部署的静态令牌 → 用户（`PUSA_USERS`）。
    tokens: HashMap<String, String>,
    /// 账号密码用户与会话。
    users: UserStore,
    sessions: SessionStore,
    /// 仅供本机开发：关闭全部认证。生产环境切勿开启。
    auth_disabled: bool,
    /// 兼容旧部署：显式设置 `DATABASE_PATH` 时所有人共用一个库。
    legacy_db: Option<PathBuf>,
    tenants: StdMutex<HashMap<String, RuntimeContext>>,
    scheduled: StdMutex<HashSet<String>>,
}

impl TenantHub {
    /// 取（必要时创建）该用户的运行时。创建后按租户启动一个策略调度器。
    fn ctx_for(&self, user: &str) -> anyhow::Result<RuntimeContext> {
        if let Some(c) = self.tenants.lock().unwrap().get(user) {
            return Ok(c.clone());
        }
        let (ctx, key) = match &self.legacy_db {
            Some(db) => (RuntimeContext::open(db, self.openai.clone())?, "__legacy__".to_string()),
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

    // 服务器版默认关掉 exec_bash：没有沙箱时它等于把宿主的任意命令执行交给模型。
    // 需要时显式设置 `PUSA_DISABLED_TOOLS=`（空）或换成容器隔离方案。
    if std::env::var("PUSA_DISABLED_TOOLS").is_err() {
        std::env::set_var("PUSA_DISABLED_TOOLS", "exec_bash");
        warn!("PUSA_DISABLED_TOOLS 未设置，已默认禁用 exec_bash");
    }

    let openai = std::env::var("OPENAI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());

    // 数据根目录：每个员工一个子目录 + 独立 sqlite。
    let data_root = PathBuf::from(
        std::env::var("PUSA_DATA_DIR").unwrap_or_else(|_| "./data".into()),
    );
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

    // 兼容旧部署的静态令牌（`PUSA_USERS`）；新部署请用账号密码登录。
    let tokens: HashMap<String, String> = std::env::var("PUSA_USERS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|pair| {
            let (user, tok) = pair.split_once(':')?;
            let user = sanitize_user(user)?;
            let tok = tok.trim();
            if tok.is_empty() {
                return None;
            }
            Some((tok.to_string(), user))
        })
        .collect();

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
            tokens,
            users,
            sessions,
            auth_disabled,
            legacy_db,
            tenants: StdMutex::new(HashMap::new()),
            scheduled: StdMutex::new(HashSet::new()),
        }),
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
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health))
        .route("/v1/auth/login", post(auth_login))
        .route("/v1/auth/logout", post(auth_logout))
        .route("/v1/about", get(about_info))
        .route("/v1/me", get(me))
        .route("/v1/admin/users", get(admin_users_list).post(admin_user_create))
        .route("/v1/admin/users/:username", delete(admin_user_delete))
        .route(
            "/v1/admin/users/:username/password",
            put(admin_user_password),
        )
        .route(
            "/v1/admin/users/:username/enabled",
            put(admin_user_enabled),
        )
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
        .route("/v1/chat/agent-runs/:id/cancel", post(chat_agent_run_cancel))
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
        .with_state(state);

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
    (
        status,
        Json(serde_json::json!({ "error": code })),
    )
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
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
        ));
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
async fn auth_logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<serde_json::Value> {
    if let Some(token) = bearer_from_headers(&headers) {
        state.hub.sessions.revoke(&token);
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
        "invalid_username" | "password_too_short" | "password_too_long" => {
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
        .create(&body.username, body.role, password)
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
    }
    Ok(Json(serde_json::json!({ "ok": true })))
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

    if let Some(user) = hub.tokens.get(&token) {
        let role = hub
            .users
            .find(user)
            .filter(|u| u.enabled)
            .map(|u| u.role)
            .unwrap_or(UserRole::User);
        return Ok((user.clone(), role));
    }

    Err("invalid token")
}

/// 认证 + 租户解析：验证令牌 → 定位（必要时创建）该用户的 RuntimeContext。
async fn auth_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    // CORS 预检必须先于鉴权放行，否则跨域请求拿不到许可。
    if req.method() == Method::OPTIONS || path == "/health" || path == "/v1/auth/login" {
        return next.run(req).await;
    }

    let (user, role) = match resolve_user(&state.hub, &req) {
        Ok(identity) => identity,
        Err(msg) => return api_error(StatusCode::UNAUTHORIZED, msg).into_response(),
    };

    match state.hub.ctx_for(&user) {
        Ok(ctx) => {
            req.extensions_mut().insert(UserCtx {
                user,
                role,
                ctx,
            });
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
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers.insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        axum::http::header::X_FRAME_OPTIONS,
        HeaderValue::from_static("DENY"),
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
async fn system_server_ip(State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<ServerIpDto>, StatusCode> {
    match user.ctx.server_public_ip().await {
        Ok(ip) => Ok(Json(ServerIpDto { ip })),
        Err(e) => {
            warn!(error = %e, "server_public_ip 查询失败");
            Err(StatusCode::BAD_GATEWAY)
        }
    }
}

#[instrument(skip_all)]
async fn llm_status(State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<LlmStatusBody>, StatusCode> {
    let db_cfg = user.ctx
        .llm_config_get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(LlmStatusBody {
        server_openai_configured: db_cfg.api_key_configured,
    }))
}

#[instrument(skip_all)]
async fn llm_config_get(State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user.ctx
        .llm_config_get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn llm_config_put(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Json(body): Json<LlmConfigUpsertBody>) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user.ctx
        .llm_config_upsert(body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn llm_credential_upsert(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Json(body): Json<LlmCredentialUpsertBody>) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user.ctx
        .llm_credential_upsert(body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn llm_credential_delete(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<String>) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user.ctx
        .llm_credential_delete(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn llm_credential_activate(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<String>) -> Result<Json<LlmConfigDto>, StatusCode> {
    let cfg = user.ctx
        .llm_credential_activate(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(cfg))
}

#[instrument(skip_all)]
async fn persona_get(State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<PersonaBody>, StatusCode> {
    let text = user.ctx
        .persona_get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(PersonaBody {
        system_prompt: text,
    }))
}

#[instrument(skip_all)]
async fn persona_put(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Json(body): Json<PersonaBody>) -> Result<Json<serde_json::Value>, StatusCode> {
    user.ctx
        .persona_set(&body.system_prompt)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({"ok": true})))
}

#[instrument(skip_all)]
async fn persona_polish(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Json(body): Json<PersonaPolishRequest>) -> Result<Json<PersonaPolishResponse>, (StatusCode, Json<serde_json::Value>)> {
    match user.ctx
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
async fn roles_list(State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<Vec<RoleDto>>, StatusCode> {
    let roles = user.ctx
        .roles_list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(roles))
}

#[instrument(skip_all)]
async fn roles_create(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Json(body): Json<RoleCreateRequest>) -> Result<Json<RoleDto>, StatusCode> {
    let role = user.ctx
        .role_create(body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(role))
}

#[instrument(skip_all)]
async fn roles_update(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<Vec<ConversationSummaryDto>>, StatusCode> {
    let conversations = user.ctx
        .conversations_list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(conversations))
}

#[instrument(skip_all)]
async fn chat_conversation_create(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<ConversationSummaryDto>, StatusCode> {
    let conversation = user.ctx
        .conversation_create()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(conversation))
}

#[instrument(skip_all)]
async fn chat_conversation_messages(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
    Query(query): Query<MessagesQuery>) -> Result<Json<Vec<StoredChatMessageDto>>, StatusCode> {
    let messages = user.ctx
        .conversation_messages(&id, query.limit.unwrap_or(200).min(500))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(messages))
}

#[instrument(skip_all)]
async fn chat_conversation_title_update(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
    Json(body): Json<ConversationTitleBody>) -> Result<Json<ConversationSummaryDto>, StatusCode> {
    let conversation = user.ctx
        .conversation_title_update(&id, &body.title)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(conversation))
}

#[instrument(skip_all)]
async fn chat_conversation_delete(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<String>) -> Result<Json<serde_json::Value>, StatusCode> {
    user.ctx
        .conversation_delete(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({"ok": true})))
}

#[instrument(skip_all)]
async fn chat_agent_run_detail(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>) -> Result<Json<AgentRunDetailDto>, StatusCode> {
    let detail = user.ctx
        .agent_run_detail(id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(detail))
}

/// POST `/v1/chat/agent-runs/:id/cancel`：取消指定 run（跨进程也生效）。
#[instrument(skip_all)]
async fn chat_agent_run_cancel(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<i64>) -> Result<Json<serde_json::Value>, StatusCode> {
    let cancelled = user.ctx
        .cancel_agent_run(id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true, "cancel_requested": cancelled })))
}

/// POST `/v1/chat/conversations/:id/cancel`：按会话取消（UI 只知道会话 ID 时用）。
#[instrument(skip_all)]
async fn chat_conversation_cancel(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<String>) -> Result<Json<serde_json::Value>, StatusCode> {
    let hit = user.ctx
        .cancel_conversation_run(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "ok": true, "in_process_hit": hit })))
}

/// GET `/v1/chat/conversations/:id/active-run`：该会话当前是否被 run 占用。
#[instrument(skip_all)]
async fn chat_conversation_active_run(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<String>) -> Result<Json<Option<ActiveAgentRunDto>>, StatusCode> {
    let run = user.ctx
        .active_agent_run(&id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(run))
}

/// GET `/v1/chat/conversations/:id/events?after_seq=N`：断线续传的事件日志。
#[instrument(skip_all)]
async fn chat_conversation_events(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(id): Path<String>,
    Query(query): Query<ConversationEventsQuery>) -> Result<Json<Vec<ConversationEventDto>>, StatusCode> {
    let events = user.ctx
        .conversation_events(&id, query.after_seq(), query.limit())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(events))
}

#[instrument(skip_all)]
async fn skills_market(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Query(query): Query<SkillMarketQuery>) -> Result<Json<SkillMarketResponse>, StatusCode> {
    let market = user.ctx
        .skill_market_search(query.q)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok(Json(market))
}

#[instrument(skip_all)]
async fn skills_install(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Json(body): Json<SkillInstallRequest>) -> Result<Json<SkillInstallResponse>, StatusCode> {
    let installed = user.ctx
        .skill_install(body)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok(Json(installed))
}

async fn skills_equipped_get(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<EquippedSkillsDto>, StatusCode> {
    let dto = user.ctx
        .equipped_skills_get()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(dto))
}

async fn skills_equipped_post(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Json(body): Json<SkillEquipToggleRequest>) -> Result<Json<EquippedSkillsDto>, StatusCode> {
    let dto = user.ctx
        .equipped_skills_toggle(body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(dto))
}

async fn skills_installed_get(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<InstalledSkillsResponse>, StatusCode> {
    let dto = user.ctx
        .installed_skills_list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(dto))
}

async fn skills_installed_delete(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(slug): Path<String>) -> Result<StatusCode, (StatusCode, String)> {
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(exchange): Path<String>) -> Result<Json<CredentialStatusDto>, (StatusCode, String)> {
    let dto = user.ctx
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Path(exchange): Path<String>) -> Result<Json<LiveAssetTradeHistoryDto>, (StatusCode, String)> {
    let dto = user.ctx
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>) -> Result<Json<Vec<StrategyDto>>, StatusCode> {
    let list = user.ctx
        .strategies_list()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(list))
}

async fn strategies_create(
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    Query(q): Query<StrategyRunsQuery>) -> Result<Json<Vec<StrategyRunDto>>, StatusCode> {
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    let list = user.ctx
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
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
    State(_state): State<AppState>, Extension(user): Extension<UserCtx>,
    headers: HeaderMap,
    Json(req): Json<ChatTurnRequest>,
) -> Sse<UnboundedReceiverStream<Result<Event, Infallible>>> {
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
            let data = serde_json::to_string(&frame.to_json_value())
                .unwrap_or_else(|_| "{}".to_string());
            // `id:` 写会话内 seq：客户端用 `Last-Event-ID` + `/events?after_seq` 精确续传。
            let event = Event::default().id(frame.seq.to_string()).data(data);
            if event_tx.send(Ok(event)).is_err() {
                break;
            }
        }
    });

    Sse::new(UnboundedReceiverStream::new(event_rx)).keep_alive(KeepAlive::default())
}
