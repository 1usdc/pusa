//! Web 端访问令牌：服务器版用「一人一令牌」做薄认证 + 租户定位。
//!
//! 取法优先级：
//! 1. URL `?token=xxx`：首次进站时写入 localStorage 并从地址栏抹掉，方便发一次性链接；
//! 2. `localStorage.pusa_auth_token`：之后每次请求都带 `Authorization: Bearer`。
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
            // 把 token 从地址栏去掉，避免被截图/日志/Referer 带出去。
            if let Ok(history) = w.history() {
                if let Ok(path) = w.location().pathname() {
                    let _ = history.replace_state_with_url(
                        &wasm_bindgen::JsValue::NULL,
                        "",
                        Some(&path),
                    );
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
