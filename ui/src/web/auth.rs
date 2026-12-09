//! Web 端会话令牌与登录 API。
//!
//! 正常入口是账号密码登录，成功后把会话令牌写入 `localStorage.pusa_auth_token`；
//! 旧版一次性链接 `?token=xxx` 仍然兼容。所有请求统一经 [`with_auth`] 携带 Bearer。
//!
//! 桌面端（非 wasm）恒为 `None`：进程内直连 core，不需要经过 HTTP 认证。

/// 读取令牌；`?token=` 存在时先落盘再返回，并清理地址栏。
#[cfg(target_arch = "wasm32")]
pub fn token_get() -> Option<String> {
    let w = web_sys::window()?;
    let storage = w.local_storage().ok()??;

    // 1) 一次性链接引导：?token=xxx
    if let Some(search) = w.location().search().ok() {
        if let Some(tok) = search
            .trim_start_matches('?')
            .split('&')
            .find_map(|kv| kv.strip_prefix("token="))
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let tok = tok.to_string();
            let _ = storage.set_item("pusa_auth_token", &tok);
            // 只把 token 从地址栏去掉，避免被截图/日志/Referer 带出去；
            // 其它参数（如深链 ?path=）必须保留，否则一次性登录链接无法同时导航。
            if let Ok(history) = w.history() {
                if let (Ok(path), Ok(search)) = (w.location().pathname(), w.location().search()) {
                    let rest: Vec<&str> = search
                        .trim_start_matches('?')
                        .split('&')
                        .filter(|kv| !kv.is_empty() && !kv.starts_with("token="))
                        .collect();
                    let url = if rest.is_empty() {
                        path
                    } else {
                        format!("{path}?{}", rest.join("&"))
                    };
                    let _ =
                        history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url));
                }
            }
            return Some(tok);
        }
    }

    // 2) 已保存的令牌
    storage
        .get_item("pusa_auth_token")
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn token_get() -> Option<String> {
    None
}

/// 清除本地令牌（退出登录 / 令牌失效时调用）。
#[cfg(target_arch = "wasm32")]
pub fn token_clear() {
    if let Some(w) = web_sys::window() {
        if let Ok(Some(storage)) = w.local_storage() {
            let _ = storage.remove_item("pusa_auth_token");
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn token_clear() {}

/// 给发往 pusa server 的请求挂上 Bearer 令牌。
///
/// 服务端除 `/health` 与 `/v1/auth/login` 外的所有 `/v1/*` 路由都要求令牌；
/// 任何新增的 web 请求都应经过这里，避免漏带导致 401。
#[cfg(target_arch = "wasm32")]
pub fn with_auth(builder: gloo_net::http::RequestBuilder) -> gloo_net::http::RequestBuilder {
    match token_get() {
        Some(tok) => builder.header("Authorization", &format!("Bearer {}", tok)),
        None => builder,
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn with_auth(builder: gloo_net::http::RequestBuilder) -> gloo_net::http::RequestBuilder {
    builder
}

// ============ 登录、会话与用户管理 API（仅 WASM） ============

#[cfg(target_arch = "wasm32")]
const TOKEN_KEY: &str = "pusa_auth_token";

/// 登录成功后保存会话令牌。
#[cfg(target_arch = "wasm32")]
pub fn session_store(token: &str) {
    if let Some(w) = web_sys::window() {
        if let Ok(Some(storage)) = w.local_storage() {
            let _ = storage.set_item(TOKEN_KEY, token.trim());
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn api_url(path: &str) -> String {
    let base = crate::chat::api_base_url();
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

#[cfg(target_arch = "wasm32")]
async fn error_message(resp: gloo_net::http::Response) -> String {
    match resp.json::<protocol::ApiErrorBody>().await {
        Ok(body) => match body.error.as_str() {
            "invalid_credentials" => "账号或密码错误".to_string(),
            "missing bearer token" => "登录已过期，请重新登录".to_string(),
            "too_many_attempts" => format!(
                "尝试次数过多，请 {} 秒后重试",
                body.retry_after.unwrap_or(900)
            ),
            "forbidden" => "需要管理员权限".to_string(),
            "user_exists" => "用户名已存在".to_string(),
            "user_not_found" => "用户不存在".to_string(),
            "last_admin" => "不能删除或禁用最后一个管理员".to_string(),
            "invalid_username" => "用户名只能包含小写字母、数字、- 和 _".to_string(),
            "password_too_short" => "密码至少需要 12 个字符".to_string(),
            "password_too_long" => "密码过长".to_string(),
            other => format!("请求失败：{other}"),
        },
        Err(_) => format!("请求失败（HTTP {}）", resp.status()),
    }
}

#[cfg(target_arch = "wasm32")]
pub async fn login(username: &str, password: &str) -> Result<protocol::LoginResponse, String> {
    let url = api_url("/v1/auth/login");
    let resp = gloo_net::http::Request::post(&url)
        .json(&protocol::LoginRequest {
            username: username.to_string(),
            password: password.to_string(),
        })
        .map_err(|e| format!("无法构造登录请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    let body: protocol::LoginResponse = resp
        .json()
        .await
        .map_err(|e| format!("解析登录响应失败：{e}"))?;
    session_store(&body.token);
    Ok(body)
}

#[cfg(target_arch = "wasm32")]
pub async fn logout() {
    let url = api_url("/v1/auth/logout");
    let builder = with_auth(gloo_net::http::Request::post(&url));
    let _ = builder.send().await;
    token_clear();
}

/// 读取当前登录态；令牌失效时顺手清掉本地残留。
#[cfg(target_arch = "wasm32")]
pub async fn fetch_me() -> Option<protocol::MeResponse> {
    if token_get().is_none() {
        return None;
    }
    let url = api_url("/v1/me");
    let resp = with_auth(gloo_net::http::Request::get(&url))
        .send()
        .await
        .ok()?;
    if resp.status() == 401 {
        token_clear();
        return None;
    }
    if !resp.ok() {
        return None;
    }
    resp.json::<protocol::MeResponse>().await.ok()
}

#[cfg(target_arch = "wasm32")]
pub async fn fetch_users() -> Result<protocol::UserListResponse, String> {
    let url = api_url("/v1/admin/users");
    let resp = with_auth(gloo_net::http::Request::get(&url))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    resp.json::<protocol::UserListResponse>()
        .await
        .map_err(|e| format!("解析用户列表失败：{e}"))
}

#[cfg(target_arch = "wasm32")]
pub async fn fetch_available_tools() -> Result<protocol::AvailableToolsResponse, String> {
    let url = api_url("/v1/admin/tools");
    let resp = with_auth(gloo_net::http::Request::get(&url))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    resp.json::<protocol::AvailableToolsResponse>()
        .await
        .map_err(|e| format!("解析工具列表失败：{e}"))
}

#[cfg(target_arch = "wasm32")]
pub async fn set_user_tools(
    username: &str,
    tools: Vec<String>,
) -> Result<protocol::UserDto, String> {
    let url = api_url(&format!("/v1/admin/users/{username}/tools"));
    let resp = with_auth(gloo_net::http::Request::put(&url))
        .json(&protocol::UserToolsUpdateRequest { tools })
        .map_err(|e| format!("无法构造请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    resp.json::<protocol::UserDto>()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))
}

#[cfg(target_arch = "wasm32")]
pub async fn create_user(
    username: &str,
    role: protocol::UserRole,
    password: Option<String>,
) -> Result<protocol::UserCreateResponse, String> {
    let url = api_url("/v1/admin/users");
    let resp = with_auth(gloo_net::http::Request::post(&url))
        .json(&protocol::UserCreateRequest {
            username: username.to_string(),
            role,
            password,
            allowed_tools: None,
        })
        .map_err(|e| format!("无法构造请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    resp.json::<protocol::UserCreateResponse>()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))
}

#[cfg(target_arch = "wasm32")]
pub async fn delete_user(username: &str) -> Result<(), String> {
    let url = api_url(&format!("/v1/admin/users/{username}"));
    let resp = with_auth(gloo_net::http::Request::delete(&url))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if resp.ok() {
        Ok(())
    } else {
        Err(error_message(resp).await)
    }
}

#[cfg(target_arch = "wasm32")]
pub async fn reset_password(username: &str) -> Result<String, String> {
    let url = api_url(&format!("/v1/admin/users/{username}/password"));
    let resp = with_auth(gloo_net::http::Request::put(&url))
        .json(&protocol::ChangePasswordRequest { password: None })
        .map_err(|e| format!("无法构造请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    let body: protocol::ChangePasswordResponse = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))?;
    Ok(body.generated_password)
}

/// 读取服务器本地插件目录（由 server 扫描挂载的 extensions 目录）。
#[cfg(target_arch = "wasm32")]
pub async fn fetch_local_plugins() -> Result<Vec<protocol::LocalPluginDto>, String> {
    let url = api_url("/v1/plugins/local");
    let resp = with_auth(gloo_net::http::Request::get(&url))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    let body: protocol::LocalPluginListResponse = resp
        .json()
        .await
        .map_err(|e| format!("解析插件列表失败：{e}"))?;
    Ok(body.plugins)
}

/// 申请插件 UI 短票据：服务端写入 HttpOnly Cookie，返回同源代理 URL。
#[cfg(target_arch = "wasm32")]
pub async fn plugin_access(plugin_id: &str) -> Result<protocol::PluginAccessResponse, String> {
    let url = api_url(&format!("/v1/plugins/{plugin_id}/access"));
    let resp = with_auth(gloo_net::http::Request::post(&url))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    resp.json::<protocol::PluginAccessResponse>()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))
}

// ———————————————————— 插件常驻服务（daemon）API ————————————————————

/// 启动插件常驻服务（admin-only）。
#[cfg(target_arch = "wasm32")]
pub async fn plugin_daemon_start(plugin_id: &str) -> Result<serde_json::Value, String> {
    let url = api_url(&format!("/v1/plugins/{plugin_id}/daemon/start"));
    let resp = with_auth(gloo_net::http::Request::post(&url))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    resp.json().await.map_err(|e| format!("解析响应失败：{e}"))
}

/// 停止插件常驻服务（admin-only）。
#[cfg(target_arch = "wasm32")]
pub async fn plugin_daemon_stop(plugin_id: &str) -> Result<serde_json::Value, String> {
    let url = api_url(&format!("/v1/plugins/{plugin_id}/daemon/stop"));
    let resp = with_auth(gloo_net::http::Request::post(&url))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    resp.json().await.map_err(|e| format!("解析响应失败：{e}"))
}

/// 查询插件常驻服务运行状态（admin-only）。
#[cfg(target_arch = "wasm32")]
pub async fn plugin_daemon_status(plugin_id: &str) -> Result<serde_json::Value, String> {
    let url = api_url(&format!("/v1/plugins/{plugin_id}/daemon/status"));
    let resp = with_auth(gloo_net::http::Request::get(&url))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(error_message(resp).await);
    }
    resp.json().await.map_err(|e| format!("解析响应失败：{e}"))
}

#[cfg(target_arch = "wasm32")]
pub async fn set_enabled(username: &str, enabled: bool) -> Result<(), String> {
    let url = api_url(&format!("/v1/admin/users/{username}/enabled"));
    let resp = with_auth(gloo_net::http::Request::put(&url))
        .json(&serde_json::json!({ "enabled": enabled }))
        .map_err(|e| format!("无法构造请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if resp.ok() {
        Ok(())
    } else {
        Err(error_message(resp).await)
    }
}
