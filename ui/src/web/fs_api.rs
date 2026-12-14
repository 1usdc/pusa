//! Web 端文件浏览器 API 封装（走 `/v1/fs/*`）。
//!
//! 这些函数返回 `Result<..., String>`，与 `shell::files` 里的 Web stub 签名对齐。
//! 仅在 WASM + web feature 下可用。

use gloo_net::http::Request;

use super::auth::{api_url, with_auth};

fn api_get(path: &str) -> gloo_net::http::RequestBuilder {
    with_auth(Request::get(&api_url(path)))
}
fn api_put(path: &str) -> gloo_net::http::RequestBuilder {
    with_auth(Request::put(&api_url(path)))
}
fn api_post(path: &str) -> gloo_net::http::RequestBuilder {
    with_auth(Request::post(&api_url(path)))
}
fn api_delete(path: &str) -> gloo_net::http::RequestBuilder {
    with_auth(Request::delete(&api_url(path)))
}

async fn http_err(resp: gloo_net::http::Response) -> String {
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(v) => v["error"].as_str().map(|s| s.to_string()).unwrap_or(text),
        Err(_) => format!("HTTP {}: {}", status, text),
    }
}

pub async fn fs_list(path: &str) -> Result<Vec<crate::shell::files::FsEntryDto>, String> {
    let resp = api_get(&format!("/v1/fs/list?path={}", url_encode(path)))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(http_err(resp).await);
    }
    let items: Vec<serde_json::Value> = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))?;
    Ok(items
        .into_iter()
        .filter_map(|v| {
            let name = v["name"].as_str()?.to_string();
            let path = v["path"].as_str()?.to_string();
            let is_dir = v["is_dir"].as_bool().unwrap_or(false);
            Some(crate::shell::files::FsEntryDto { name, path, is_dir })
        })
        .collect())
}

pub async fn fs_read(path: &str) -> Result<String, String> {
    let resp = api_get(&format!("/v1/fs/read?path={}", url_encode(path)))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(http_err(resp).await);
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))?;
    Ok(body["content"].as_str().unwrap_or("").to_string())
}

pub async fn fs_write(path: &str, content: &str) -> Result<(), String> {
    let resp = api_put("/v1/fs/write")
        .json(&serde_json::json!({ "path": path, "content": content }))
        .map_err(|e| format!("无法构造请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if resp.ok() {
        Ok(())
    } else {
        Err(http_err(resp).await)
    }
}

pub async fn fs_create(parent: &str, name: &str, folder: bool) -> Result<String, String> {
    let path = format!("{}/{}", parent.trim_end_matches('/'), name);
    let kind = if folder { "folder" } else { "file" };
    let resp = api_post("/v1/fs/create")
        .json(&serde_json::json!({ "path": path, "kind": kind }))
        .map_err(|e| format!("无法构造请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(http_err(resp).await);
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))?;
    Ok(body["path"].as_str().unwrap_or("").to_string())
}

pub async fn fs_rename(path: &str, new_name: &str) -> Result<String, String> {
    let resp = api_post("/v1/fs/rename")
        .json(&serde_json::json!({ "path": path, "new_name": new_name }))
        .map_err(|e| format!("无法构造请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(http_err(resp).await);
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))?;
    Ok(body["path"].as_str().unwrap_or("").to_string())
}

pub async fn fs_delete(path: &str) -> Result<(), String> {
    let resp = api_delete(&format!("/v1/fs/delete?path={}", url_encode(path)))
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if resp.ok() {
        Ok(())
    } else {
        Err(http_err(resp).await)
    }
}

/// 单条命中（行号 + 行内容 + 高亮区间，偏移是 UTF-8 字节）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsSearchHitDto {
    pub line_no: u32,
    pub line: String,
    pub start: usize,
    pub end: usize,
}

/// 单个文件的所有命中。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsSearchFileDto {
    pub path: String,
    pub rel: String,
    pub hits: Vec<FsSearchHitDto>,
}

/// 内容搜索结果；`error` 非空表示服务端给出的提示（如缺 rg）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FsSearchResultDto {
    pub files: Vec<FsSearchFileDto>,
    pub match_count: usize,
    pub truncated: bool,
    pub error: Option<String>,
}

/// GET `/v1/fs/search`：服务端在 jail 内搜索文件内容（需要 Read 权限）。
pub async fn fs_search(
    root: &str,
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    regex: bool,
    include: &str,
    exclude: &str,
) -> Result<FsSearchResultDto, String> {
    let url = format!(
        "/v1/fs/search?path={}&q={}&case={}&whole={}&regex={}&include={}&exclude={}",
        url_encode(root),
        url_encode(query),
        case_sensitive,
        whole_word,
        regex,
        url_encode(include),
        url_encode(exclude),
    );
    let resp = api_get(&url)
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(http_err(resp).await);
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))?;
    let mut files = Vec::new();
    for f in body["files"].as_array().cloned().unwrap_or_default() {
        let hits = f["hits"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|h| FsSearchHitDto {
                line_no: h["line_no"].as_u64().unwrap_or(0) as u32,
                line: h["line"].as_str().unwrap_or("").to_string(),
                start: h["start"].as_u64().unwrap_or(0) as usize,
                end: h["end"].as_u64().unwrap_or(0) as usize,
            })
            .collect();
        files.push(FsSearchFileDto {
            path: f["path"].as_str().unwrap_or("").to_string(),
            rel: f["rel"].as_str().unwrap_or("").to_string(),
            hits,
        });
    }
    Ok(FsSearchResultDto {
        files,
        match_count: body["match_count"].as_u64().unwrap_or(0) as usize,
        truncated: body["truncated"].as_bool().unwrap_or(false),
        error: body["error"].as_str().map(|s| s.to_string()),
    })
}

/// GET `/v1/fs/root`：读取当前工作区根目录。
pub async fn fs_get_root() -> Result<String, String> {
    let resp = api_get("/v1/fs/root")
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(http_err(resp).await);
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))?;
    Ok(body["root"].as_str().unwrap_or("").to_string())
}

/// POST `/v1/fs/root`：Admin-only，设置工作区根目录。成功返回新 root。
pub async fn fs_set_root(root: &str) -> Result<String, String> {
    let resp = api_post("/v1/fs/root")
        .json(&serde_json::json!({ "root": root }))
        .map_err(|e| format!("无法构造请求：{e}"))?
        .send()
        .await
        .map_err(|e| format!("无法连接服务器：{e}"))?;
    if !resp.ok() {
        return Err(http_err(resp).await);
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败：{e}"))?;
    Ok(body["root"].as_str().unwrap_or("").to_string())
}

/// URL encode 路径（RFC 3986 path segment safe）。
fn url_encode(s: &str) -> String {
    js_sys::encode_uri_component(s)
        .as_string()
        .unwrap_or_else(|| s.replace(' ', "%20"))


}
