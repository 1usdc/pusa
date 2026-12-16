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
            .authed(self.http.post(format!("{WORKERS_BASE}/v1/chat/completions")))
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
