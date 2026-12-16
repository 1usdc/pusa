//! 登录态与偏好持久化。
//!
//! Dioxus mobile 的页面本身跑在 WebView 里，所以直接用 `document::eval`
//! 读写 localStorage 即可，省去 Android/iOS 各自的应用私有目录适配。
//! 读失败（例如 WebView 禁用 storage）时退回默认值，App 仍可用，只是不记住登录。

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

const STORAGE_KEY: &str = "pusa_mobile_prefs";

/// 需要跨启动保留的字段：服务器、账号、token、默认模型。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub server: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub model: String,
}

impl Prefs {
    pub const DEFAULT_MODEL: &'static str = "gpt-4o-mini";

    pub fn model_or_default(&self) -> String {
        if self.model.trim().is_empty() {
            Self::DEFAULT_MODEL.to_string()
        } else {
            self.model.trim().to_string()
        }
    }
}

/// 启动时读一次；JSON 解析失败等价于没有偏好。
/// 带 1.5s 超时：WebView 的 JS 求值迟迟不返回时直接退回默认值，不卡启动画面。
pub async fn load() -> Prefs {
    let js = format!(
        "(function(){{try{{return localStorage.getItem({})||'';}}catch(e){{return '';}}}})()",
        serde_json::to_string(STORAGE_KEY).unwrap()
    );
    let mut eval = document::eval(&js);
    match tokio::time::timeout(std::time::Duration::from_millis(1500), eval.recv::<String>()).await {
        Ok(Ok(raw)) if !raw.trim().is_empty() => {
            serde_json::from_str::<Prefs>(&raw).unwrap_or_default()
        }
        _ => Prefs::default(),
    }
}

/// 写入失败不影响主流程（fire-and-forget）。
pub fn save(prefs: &Prefs) {
    let raw = serde_json::to_string(prefs).unwrap_or_else(|_| "{}".to_string());
    let js = format!(
        "(function(){{try{{localStorage.setItem({}, {});}}catch(e){{}}}})()",
        serde_json::to_string(STORAGE_KEY).unwrap(),
        serde_json::to_string(&raw).unwrap()
    );
    let _ = document::eval(&js);
}

/// 退出登录：只清 token，保留服务器/账号/模型便于下次登录。
pub fn clear_token(prefs: &mut Prefs) {
    prefs.token.clear();
    save(prefs);
}
