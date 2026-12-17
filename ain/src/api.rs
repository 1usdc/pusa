//! AI-N Workers（ain-api）数据层（Android / iOS 原生，非 wasm）。
//!
//! 访客/邮箱登录 + OpenAI 兼容 SSE 聊天，走 reqwest（rustls）。

use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{Client, StatusCode};

// ─────────────────────────── AI-N Workers（ain-api）客户端 ───────────────────────────

/// AI-N 云端中转服务（Cloudflare Workers）：访客/邮箱登录 + OpenAI 兼容聊天。
pub const WORKERS_BASE: &str = "https://ain-api.17ai.workers.dev";

/// 登录结果：JWT + 展示名。
pub struct WorkersAuth {
    pub token: String,
    pub username: String,
}

/// 一条待发消息：文本 + 可选图片（data URL，走 OpenAI 多模态 content 数组）。
#[derive(Clone, Default)]
pub struct ChatMessage {
    pub role: String,
    pub text: String,
    pub images: Vec<String>,
}

impl ChatMessage {
    fn to_json(&self) -> serde_json::Value {
        if self.images.is_empty() {
            serde_json::json!({ "role": self.role, "content": self.text })
        } else {
            let mut parts = vec![serde_json::json!({ "type": "text", "text": self.text })];
            for img in &self.images {
                parts.push(serde_json::json!({
                    "type": "image_url",
                    "image_url": { "url": img },
                }));
            }
            serde_json::json!({ "role": self.role, "content": parts })
        }
    }
}

#[derive(Clone)]
pub struct WorkersClient {
    token: String,
    http: Client,
}

/// workers 错误格式为 { error: { message } }，单独提取。
fn workers_error(action: &str, status: StatusCode, body: &str) -> String {
    let detail = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .and_then(|m| m.as_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| body.trim().chars().take(200).collect());
    if detail.is_empty() {
        format!("{action}失败（HTTP {}）", status.as_u16())
    } else {
        format!("{action}失败（HTTP {}）：{detail}", status.as_u16())
    }
}

/// 邀请返利概览（GET /invite/me）：金额单位均为分。
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
pub struct InviteInfo {
    /// 我的邀请码。
    #[serde(default)]
    pub code: String,
    /// 邀请落地页链接（https://ain-web.pages.dev/invite/<code>）。
    #[serde(default)]
    pub link: String,
    /// 返利比例（0.2 = 20%）。
    #[serde(default)]
    pub rate: f64,
    /// 已邀请人数。
    #[serde(default)]
    pub invited: i64,
    /// 累计返利（分）。
    #[serde(default)]
    pub total_amount_cents: i64,
    /// 待结算返利（分）。
    #[serde(default)]
    pub pending_amount_cents: i64,
    /// 已结算返利（分）。
    #[serde(default)]
    #[allow(dead_code)]
    pub settled_amount_cents: i64,
}

/// 邀请接口错误：401/404/409/400 优先给中文文案，其余沿用 workers 错误格式。
fn invite_error(action: &str, status: StatusCode, body: &str) -> String {
    let detail = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .and_then(|m| m.as_str())
                .map(str::to_owned)
        })
        .filter(|d| !d.trim().is_empty());
    if let Some(detail) = detail {
        return detail;
    }
    match status {
        StatusCode::UNAUTHORIZED => "请先登录".to_string(),
        StatusCode::NOT_FOUND => "邀请码不存在".to_string(),
        StatusCode::CONFLICT => "你已经绑定过邀请人了".to_string(),
        StatusCode::BAD_REQUEST => "不能绑定自己的邀请码".to_string(),
        _ => workers_error(action, status, body),
    }
}

impl WorkersClient {
    pub fn new(token: &str) -> Self {
        Self {
            token: token.to_string(),
            // SSE 长连接：只限制连接超时，读超时放宽到 60s（模型首 token 可能较慢）。
            http: Client::builder()
                .connect_timeout(Duration::from_secs(8))
                .read_timeout(Duration::from_secs(60))
                .build()
                .expect("reqwest client build should not fail"),
        }
    }

    fn authed(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.token.is_empty() {
            req
        } else {
            req.header("Authorization", format!("Bearer {}", self.token))
        }
    }

    /// 解析登录响应 { token, user: { display_name, email } }。
    fn parse_auth(body: &str) -> Result<WorkersAuth, String> {
        let v: serde_json::Value =
            serde_json::from_str(body).map_err(|e| format!("登录响应解析失败：{e}"))?;
        let token = v
            .get("token")
            .and_then(|t| t.as_str())
            .ok_or_else(|| "登录响应缺少 token".to_string())?
            .to_string();
        let username = v
            .pointer("/user/display_name")
            .or_else(|| v.pointer("/user/email"))
            .and_then(|n| n.as_str())
            .unwrap_or("用户")
            .to_string();
        Ok(WorkersAuth { token, username })
    }

    /// 访客免登录：POST /auth/guest
    pub async fn guest_login() -> Result<WorkersAuth, String> {
        let resp = Self::new("")
            .http
            .post(format!("{WORKERS_BASE}/auth/guest"))
            .send()
            .await
            .map_err(|e| format!("连不上 AI-N 云服务：{e}"))?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(workers_error("访客登录", status, &body));
        }
        Self::parse_auth(&body)
    }

    /// 邮箱密码登录：POST /auth/login
    pub async fn login(email: &str, password: &str) -> Result<WorkersAuth, String> {
        let resp = Self::new("")
            .http
            .post(format!("{WORKERS_BASE}/auth/login"))
            .json(&serde_json::json!({ "email": email.trim(), "password": password }))
            .send()
            .await
            .map_err(|e| format!("连不上 AI-N 云服务：{e}"))?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if status == StatusCode::UNAUTHORIZED {
            return Err("邮箱或密码不对".to_string());
        }
        if !status.is_success() {
            return Err(workers_error("登录", status, &body));
        }
        Self::parse_auth(&body)
    }

    /// 校验 token 有效并取展示名（启动恢复会话用）。
    pub async fn me(&self) -> Result<String, String> {
        let resp = self
            .authed(self.http.get(format!("{WORKERS_BASE}/v1/me")))
            .send()
            .await
            .map_err(|e| format!("连不上 AI-N 云服务：{e}"))?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(workers_error("校验登录态", status, &body));
        }
        let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        Ok(v.pointer("/user/display_name")
            .or_else(|| v.pointer("/user/email"))
            .and_then(|n| n.as_str())
            .unwrap_or("用户")
            .to_string())
    }

    /// 我的邀请码与返利数据：GET /invite/me
    pub async fn invite_me(&self) -> Result<InviteInfo, String> {
        let resp = self
            .authed(self.http.get(format!("{WORKERS_BASE}/invite/me")))
            .send()
            .await
            .map_err(|e| format!("连不上 AI-N 云服务：{e}"))?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(invite_error("加载邀请信息", status, &body));
        }
        serde_json::from_str::<InviteInfo>(&body).map_err(|e| format!("邀请信息解析失败：{e}"))
    }

    /// 绑定邀请码（被邀请人）：POST /invite/bind，成功返回邀请人展示名。
    pub async fn invite_bind(&self, code: &str) -> Result<String, String> {
        let resp = self
            .authed(self.http.post(format!("{WORKERS_BASE}/invite/bind")))
            .json(&serde_json::json!({ "code": code.trim() }))
            .send()
            .await
            .map_err(|e| format!("连不上 AI-N 云服务：{e}"))?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(invite_error("绑定邀请码", status, &body));
        }
        let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        // inviter 可能是展示名字符串，也可能是用户对象。
        let inviter = match v.get("inviter") {
            Some(serde_json::Value::String(name)) => name.clone(),
            Some(user) => user
                .get("display_name")
                .or_else(|| user.get("email"))
                .or_else(|| user.get("username"))
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string(),
            None => String::new(),
        };
        Ok(inviter)
    }

    /// 当前用户可用模型列表（已授权 + 公开供应商合集）。
    pub async fn models(&self) -> Result<Vec<String>, String> {
        let resp = self
            .authed(self.http.get(format!("{WORKERS_BASE}/v1/models")))
            .send()
            .await
            .map_err(|e| format!("连不上 AI-N 云服务：{e}"))?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(workers_error("拉取模型列表", status, &body));
        }
        let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        Ok(v.get("data")
            .and_then(|d| d.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m.get("id").and_then(|id| id.as_str()).map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// 发起聊天（OpenAI 兼容 SSE），on_delta 回调每个文本增量。
    /// messages 包含完整历史（workers 无会话状态），带图片的消息会转成多模态 content。
    pub async fn chat_stream<F>(
        &self,
        model: &str,
        messages: &[ChatMessage],
        mut on_delta: F,
    ) -> Result<(), String>
    where
        F: FnMut(&str),
    {
        let msgs: Vec<serde_json::Value> = messages.iter().map(ChatMessage::to_json).collect();
        let resp = self
            .authed(
                self.http
                    .post(format!("{WORKERS_BASE}/v1/chat/completions")),
            )
            .json(&serde_json::json!({
                "model": model,
                "messages": msgs,
                "stream": true,
            }))
            .send()
            .await
            .map_err(|e| format!("连不上 AI-N 云服务：{e}"))?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(workers_error("发送消息", status, &body));
        }

        // OpenAI SSE：data: {"choices":[{"delta":{"content":"..."}}]}，结束标记 data: [DONE]
        let mut stream = resp.bytes_stream();
        let mut buf = String::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| format!("连接中断：{e}"))?;
            buf.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buf.find('\n') {
                let line = buf[..pos].trim_end_matches('\r').to_string();
                buf.drain(..=pos);
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data.is_empty() {
                    continue;
                }
                if data == "[DONE]" {
                    return Ok(());
                }
                let Ok(v) = serde_json::from_str::<serde_json::Value>(data) else {
                    continue; // 心跳/注释行不阻断
                };
                if let Some(text) = v
                    .pointer("/choices/0/delta/content")
                    .and_then(|t| t.as_str())
                {
                    on_delta(text);
                }
            }
        }
        Ok(())
    }
}

// ─────────────────────────── 全球市场行情（网页端同源接口） ───────────────────────────

/// AI-N 网页端行情聚合接口，原生 App 与网页共用同一份真实数据。
pub const MARKET_ENDPOINT: &str = "https://ain-web.pages.dev/api/market";

/// 单个市场资产（价格与涨跌幅为真实行情，延迟数据）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarketAsset {
    pub symbol: String,
    pub name: String,
    pub category: String,
    pub price: f64,
    pub change: f64,
    pub change_pct: f64,
}

/// 行情快照：更新时间、来源与资产列表。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarketSnapshot {
    pub updated_at: String,
    pub source: String,
    pub delayed: bool,
    pub assets: Vec<MarketAsset>,
}

/// 拉取真实行情；失败时返回可展示的中文原因，由界面显示重试。
pub async fn load_market() -> Result<MarketSnapshot, String> {
    let http = Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .read_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("初始化网络失败：{e}"))?;
    let resp = http
        .get(MARKET_ENDPOINT)
        .send()
        .await
        .map_err(|e| format!("连不上行情服务：{e}"))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        let detail = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_owned))
            .unwrap_or_else(|| body.trim().chars().take(160).collect());
        return Err(if detail.is_empty() {
            format!("行情服务返回 HTTP {}", status.as_u16())
        } else {
            format!("行情服务返回 HTTP {}：{detail}", status.as_u16())
        });
    }
    let v: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("行情响应解析失败：{e}"))?;
    let assets: Vec<MarketAsset> = v
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    Some(MarketAsset {
                        symbol: a.get("symbol")?.as_str()?.to_string(),
                        name: a.get("name")?.as_str()?.to_string(),
                        category: a.get("category")?.as_str()?.to_string(),
                        price: a.get("price")?.as_f64()?,
                        change: a.get("change").and_then(|c| c.as_f64()).unwrap_or(0.0),
                        change_pct: a.get("changePct").and_then(|c| c.as_f64()).unwrap_or(0.0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if assets.is_empty() {
        return Err("行情服务暂时没有返回数据".to_string());
    }
    Ok(MarketSnapshot {
        updated_at: v
            .get("updatedAt")
            .and_then(|u| u.as_str())
            .unwrap_or("")
            .to_string(),
        source: v
            .get("source")
            .and_then(|s| s.as_str())
            .unwrap_or("公开行情源")
            .to_string(),
        delayed: v.get("delayed").and_then(|d| d.as_bool()).unwrap_or(true),
        assets,
    })
}
