//! 账号密码认证：用户配置文件、Argon2 哈希、会话令牌、登录限流。
//!
//! 用户配置默认 `{PUSA_DATA_DIR}/users.json`，权限 0600：管理员忘记密码时可直接在
//! 服务器查看该文件找回。密码字段永不会通过任何 HTTP API 返回；内存里只保留哈希。

use anyhow::{anyhow, Context};
use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use protocol::{UserDto, UserRole, ALL_TOOLS, DEFAULT_USER_TOOLS};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tracing::info;

/// 会话默认有效期（秒），可用 `PUSA_SESSION_TTL_SECS` 覆盖。
pub const DEFAULT_SESSION_TTL_SECS: u64 = 24 * 60 * 60;
/// 「IP + 账号」连续失败 5 次锁定；同一 IP 整体容忍度更高，避免 NAT 出口误伤他人。
const MAX_FAILED_ATTEMPTS_PER_ACCOUNT: u32 = 5;
const MAX_FAILED_ATTEMPTS_PER_IP: u32 = 20;
const LOCKOUT_SECS: u64 = 15 * 60;
const PASSWORD_CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789!@#$%^&*";

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| anyhow!("密码哈希失败: {e}"))
}

fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// 生成 20 位随机密码（剔除易混淆的 `0/O/1/l/I`）。
pub fn generate_password() -> String {
    let mut rng = OsRng;
    let mut out = String::with_capacity(20);
    for _ in 0..20 {
        let mut b = [0u8; 1];
        rng.fill_bytes(&mut b);
        out.push(PASSWORD_CHARS[(b[0] as usize) % PASSWORD_CHARS.len()] as char);
    }
    out
}

fn validate_password(password: &str) -> anyhow::Result<()> {
    if password.chars().count() < 12 {
        return Err(anyhow!("password_too_short"));
    }
    if password.len() > 256 {
        return Err(anyhow!("password_too_long"));
    }
    Ok(())
}

/// 只接受已知工具名，拒绝未知项，避免前端绕过白名单。
fn normalize_allowed_tools(raw: Option<&[String]>) -> anyhow::Result<Option<Vec<String>>> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let mut out = Vec::with_capacity(raw.len());
    for tool in raw {
        let trimmed = tool.trim();
        if !ALL_TOOLS.iter().any(|known| *known == trimmed) {
            return Err(anyhow!("invalid_tool"));
        }
        if !out.iter().any(|t| t == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    Ok(Some(out))
}

fn effective_allowed_tools(role: UserRole, stored: Option<&Vec<String>>) -> Vec<String> {
    if role.is_admin() {
        return ALL_TOOLS.iter().map(|t| (*t).to_string()).collect();
    }
    stored.cloned().unwrap_or_else(|| {
        DEFAULT_USER_TOOLS
            .iter()
            .map(|t| (*t).to_string())
            .collect()
    })
}

/// 用户名与租户目录名共用同一套白名单，杜绝 `../` 穿越。
pub fn normalize_username(raw: &str) -> anyhow::Result<String> {
    let u = raw.trim().to_ascii_lowercase();
    if u.is_empty()
        || u.len() > 64
        || !u
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(anyhow!("invalid_username"));
    }
    Ok(u)
}

/// 配置文件中的一条用户记录。`password` 是明文，仅存于 0600 文件供管理员找回。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub username: String,
    pub password: String,
    pub role: UserRole,
    pub enabled: bool,
    pub created_at: i64,
    /// 允许使用的工具白名单；None 表示按默认普通用户权限。管理员恒为全部工具。
    #[serde(default)]
    pub allowed_tools: Option<Vec<String>>,
    /// 运行时由 `password` 计算，不落盘。
    #[serde(skip)]
    pub password_hash: String,
}

impl UserRecord {
    fn dto(&self) -> UserDto {
        UserDto {
            username: self.username.clone(),
            role: self.role,
            enabled: self.enabled,
            created_at: self.created_at,
            allowed_tools: effective_allowed_tools(self.role, self.allowed_tools.as_ref()),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct UserFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    users: Vec<UserRecord>,
}

/// 用户存储：内存缓存 + 配置文件持久化，所有写操作原子替换且保持 0600。
pub struct UserStore {
    path: PathBuf,
    users: StdMutex<Vec<UserRecord>>,
}

impl UserStore {
    /// 加载配置；文件不存在或没有任何用户时，创建默认管理员 `admin`。
    pub fn load(path: PathBuf, bootstrap_password: Option<&str>) -> anyhow::Result<Self> {
        let mut file = if path.is_file() {
            let content = std::fs::read_to_string(&path)
                .with_context(|| format!("读取用户配置 {} 失败", path.display()))?;
            serde_json::from_str::<UserFile>(&content)
                .with_context(|| format!("解析用户配置 {} 失败", path.display()))?
        } else {
            UserFile::default()
        };

        for u in &mut file.users {
            u.username = normalize_username(&u.username)
                .with_context(|| format!("配置中用户名 {} 非法", u.username))?;
            if u.password.trim().is_empty() {
                return Err(anyhow!("用户 {} 的 password 为空", u.username));
            }
            if u.role.is_admin() {
                u.allowed_tools = None;
            } else {
                u.allowed_tools = normalize_allowed_tools(u.allowed_tools.as_deref())
                    .with_context(|| format!("用户 {} 的工具权限配置非法", u.username))?;
            }
            u.password_hash = hash_password(&u.password)?;
        }

        let mut new_admin_password = None;
        if file.users.is_empty() {
            let password = bootstrap_password
                .map(str::to_string)
                .unwrap_or_else(generate_password);
            file.users.push(UserRecord {
                username: "admin".to_string(),
                password: password.clone(),
                role: UserRole::Admin,
                enabled: true,
                created_at: now_secs(),
                allowed_tools: None,
                password_hash: hash_password(&password)?,
            });
            new_admin_password = Some(password);
        }

        let store = Self {
            path,
            users: StdMutex::new(file.users),
        };
        store.persist()?;
        if let Some(password) = new_admin_password {
            info!("已创建默认管理员 admin，初始密码：{}", password);
            info!(
                "忘记密码可在服务器查看 {}（权限 0600）",
                store.path.display()
            );
        }
        Ok(store)
    }

    fn persist(&self) -> anyhow::Result<()> {
        let users = self.users.lock().map_err(|_| anyhow!("用户存储锁已损坏"))?;
        let json = serde_json::to_string_pretty(&UserFile {
            version: 2,
            users: users.clone(),
        })?;
        let tmp = self.path.with_extension("json.tmp");
        write_secret(&tmp, json.as_bytes())?;
        std::fs::rename(&tmp, &self.path)
            .with_context(|| format!("写入用户配置 {} 失败", self.path.display()))?;
        Ok(())
    }

    pub fn authenticate(&self, username: &str, password: &str) -> Option<UserRecord> {
        let users = self.users.lock().ok()?;
        let user = users.iter().find(|u| u.username == username && u.enabled)?;
        verify_password(password, &user.password_hash).then(|| user.clone())
    }

    /// 按用户名查用户记录（用于鉴权时核对角色 / 启用状态）。
    pub fn find(&self, username: &str) -> Option<UserRecord> {
        let users = self.users.lock().ok()?;
        users.iter().find(|u| u.username == username).cloned()
    }

    pub fn list(&self) -> Vec<UserDto> {
        let users = match self.users.lock() {
            Ok(u) => u,
            Err(_) => return Vec::new(),
        };
        users.iter().map(UserRecord::dto).collect()
    }

    pub fn create(
        &self,
        raw_username: &str,
        role: UserRole,
        password: Option<String>,
        allowed_tools: Option<&[String]>,
    ) -> anyhow::Result<(UserDto, String)> {
        let username = normalize_username(raw_username)?;
        let password = password.unwrap_or_else(generate_password);
        validate_password(&password)?;
        let allowed_tools = normalize_allowed_tools(allowed_tools)?;
        let hash = hash_password(&password)?;
        let mut users = self.users.lock().map_err(|_| anyhow!("用户存储锁已损坏"))?;
        if users.iter().any(|u| u.username == username) {
            return Err(anyhow!("user_exists"));
        }
        let record = UserRecord {
            username: username.clone(),
            password: password.clone(),
            role,
            enabled: true,
            created_at: now_secs(),
            allowed_tools,
            password_hash: hash,
        };
        let dto = record.dto();
        users.push(record);
        drop(users);
        self.persist()?;
        Ok((dto, password))
    }

    pub fn delete(&self, username: &str) -> anyhow::Result<()> {
        let mut users = self.users.lock().map_err(|_| anyhow!("用户存储锁已损坏"))?;
        let idx = users
            .iter()
            .position(|u| u.username == username)
            .ok_or_else(|| anyhow!("user_not_found"))?;
        if users[idx].role.is_admin()
            && users
                .iter()
                .filter(|u| u.role.is_admin() && u.enabled)
                .count()
                <= 1
        {
            return Err(anyhow!("last_admin"));
        }
        users.remove(idx);
        drop(users);
        self.persist()
    }

    pub fn set_password(&self, username: &str, password: Option<String>) -> anyhow::Result<String> {
        let password = password.unwrap_or_else(generate_password);
        validate_password(&password)?;
        let hash = hash_password(&password)?;
        let mut users = self.users.lock().map_err(|_| anyhow!("用户存储锁已损坏"))?;
        let user = users
            .iter_mut()
            .find(|u| u.username == username)
            .ok_or_else(|| anyhow!("user_not_found"))?;
        user.password = password.clone();
        user.password_hash = hash;
        drop(users);
        self.persist()?;
        Ok(password)
    }

    pub fn set_enabled(&self, username: &str, enabled: bool) -> anyhow::Result<()> {
        let mut users = self.users.lock().map_err(|_| anyhow!("用户存储锁已损坏"))?;
        let idx = users
            .iter()
            .position(|u| u.username == username)
            .ok_or_else(|| anyhow!("user_not_found"))?;
        if !enabled
            && users[idx].role.is_admin()
            && users
                .iter()
                .filter(|u| u.role.is_admin() && u.enabled)
                .count()
                <= 1
        {
            return Err(anyhow!("last_admin"));
        }
        users[idx].enabled = enabled;
        drop(users);
        self.persist()
    }

    /// 管理员修改普通用户的工具白名单。管理员角色恒为全量，忽略该项。
    pub fn set_allowed_tools(
        &self,
        username: &str,
        tools: Option<&[String]>,
    ) -> anyhow::Result<UserDto> {
        let tools = normalize_allowed_tools(tools)?;
        let mut users = self.users.lock().map_err(|_| anyhow!("用户存储锁已损坏"))?;
        let user = users
            .iter_mut()
            .find(|u| u.username == username)
            .ok_or_else(|| anyhow!("user_not_found"))?;
        user.allowed_tools = if user.role.is_admin() { None } else { tools };
        let dto = user.dto();
        drop(users);
        self.persist()?;
        Ok(dto)
    }

    /// 计算该身份需要禁用的工具：管理员为空，普通用户为全集减去白名单。
    pub fn disabled_tools_for(&self, role: UserRole, username: &str) -> Vec<String> {
        if role.is_admin() {
            return Vec::new();
        }
        let allowed = self
            .find(username)
            .map(|u| effective_allowed_tools(u.role, u.allowed_tools.as_ref()))
            .unwrap_or_else(|| effective_allowed_tools(UserRole::User, None));
        ALL_TOOLS
            .iter()
            .filter(|tool| !allowed.iter().any(|a| a == **tool))
            .map(|tool| (*tool).to_string())
            .collect()
    }
}

/// 原子写入敏感文件：Unix 下强制 0600，先写临时文件再替换。
fn write_secret(path: &Path, content: &[u8]) -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true).mode(0o600);
        let mut file = opts.open(path)?;
        file.write_all(content)?;
        file.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, content)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub username: String,
    pub role: UserRole,
    pub expires_at: i64,
}

struct FailedAttempt {
    count: u32,
    first_at: Instant,
}

/// 会话表 + 登录失败计数。登录成功即清除对应 IP/账号的失败记录。
pub struct SessionStore {
    sessions: StdMutex<HashMap<String, SessionInfo>>,
    failed: StdMutex<HashMap<String, FailedAttempt>>,
    ttl_secs: u64,
}

impl SessionStore {
    pub fn new(ttl_secs: u64) -> Self {
        Self {
            sessions: StdMutex::new(HashMap::new()),
            failed: StdMutex::new(HashMap::new()),
            ttl_secs,
        }
    }

    pub fn issue(&self, username: &str, role: UserRole) -> (String, SessionInfo) {
        let mut buf = [0u8; 32];
        OsRng.fill_bytes(&mut buf);
        let token = hex::encode(buf);
        let info = SessionInfo {
            username: username.to_string(),
            role,
            expires_at: now_secs() + self.ttl_secs as i64,
        };
        if let Ok(mut sessions) = self.sessions.lock() {
            let now = now_secs();
            sessions.retain(|_, s| s.expires_at > now);
            sessions.insert(token.clone(), info.clone());
        }
        (token, info)
    }

    pub fn resolve(&self, token: &str) -> Option<SessionInfo> {
        let mut sessions = self.sessions.lock().ok()?;
        let info = sessions.get(token)?.clone();
        if info.expires_at <= now_secs() {
            sessions.remove(token);
            return None;
        }
        Some(info)
    }

    pub fn revoke(&self, token: &str) {
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.remove(token);
        }
    }

    /// 密码重置 / 删除 / 禁用时撤销该用户的全部会话，旧令牌立即失效。
    pub fn revoke_user(&self, username: &str) {
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.retain(|_, session| session.username != username);
        }
    }

    /// 返回剩余锁定秒数；IP 与「IP+账号」任一维度触发都拒绝。
    pub fn lockout_remaining(&self, ip: &str, username: &str) -> u64 {
        let failed = match self.failed.lock() {
            Ok(f) => f,
            Err(_) => return 0,
        };
        let now = Instant::now();
        [
            (ip.to_string(), MAX_FAILED_ATTEMPTS_PER_IP),
            (format!("{ip}|{username}"), MAX_FAILED_ATTEMPTS_PER_ACCOUNT),
        ]
        .iter()
        .filter_map(|(key, max_attempts)| {
            let attempt = failed.get(key)?;
            let elapsed = now.saturating_duration_since(attempt.first_at).as_secs();
            (attempt.count >= *max_attempts && elapsed < LOCKOUT_SECS)
                .then_some(LOCKOUT_SECS - elapsed)
        })
        .max()
        .unwrap_or(0)
    }

    pub fn record_failure(&self, ip: &str, username: &str) {
        let mut failed = match self.failed.lock() {
            Ok(f) => f,
            Err(_) => return,
        };
        let now = Instant::now();
        for key in [ip.to_string(), format!("{ip}|{username}")] {
            let attempt = failed.entry(key).or_insert(FailedAttempt {
                count: 0,
                first_at: now,
            });
            if now.saturating_duration_since(attempt.first_at).as_secs() >= LOCKOUT_SECS {
                attempt.count = 0;
                attempt.first_at = now;
            }
            attempt.count = attempt.count.saturating_add(1);
        }
    }

    pub fn clear_failures(&self, ip: &str, username: &str) {
        if let Ok(mut failed) = self.failed.lock() {
            failed.remove(ip);
            failed.remove(&format!("{ip}|{username}"));
        }
    }
}

/// 插件 UI 票据有效期：与 Pusa 会话一致，避免切换标签后 iframe 重载时 Cookie 已过期。
/// 代理每次请求仍会校验原会话与用户状态，登出/改密也会撤销票据。
pub const PLUGIN_TICKET_TTL_SECS: i64 = DEFAULT_SESSION_TTL_SECS as i64;

/// 插件短票据里绑定的身份；每次代理请求都会再校验原 Pusa 会话与用户状态。
#[derive(Debug, Clone)]
pub struct PluginTicketInfo {
    pub username: String,
    pub plugin_id: String,
    pub session_token: String,
    pub expires_at: i64,
}

/// 插件 UI 短票据表。
#[derive(Debug, Default, Clone)]
pub struct PluginTicketStore {
    tickets: Arc<StdMutex<HashMap<String, PluginTicketInfo>>>,
}

impl PluginTicketStore {
    /// 签发一次性用途的短票据；票据只在指定插件的代理路径下有效。
    pub fn issue(
        &self,
        username: &str,
        plugin_id: &str,
        session_token: &str,
    ) -> String {
        let mut buf = [0u8; 32];
        OsRng.fill_bytes(&mut buf);
        let ticket = hex::encode(buf);
        let info = PluginTicketInfo {
            username: username.to_string(),
            plugin_id: plugin_id.to_string(),
            session_token: session_token.to_string(),
            expires_at: now_secs() + PLUGIN_TICKET_TTL_SECS,
        };
        if let Ok(mut tickets) = self.tickets.lock() {
            let now = now_secs();
            tickets.retain(|_, t| t.expires_at > now);
            tickets.insert(ticket.clone(), info);
        }
        ticket
    }

    /// 校验票据与插件 id 是否匹配；过期即清除。
    pub fn resolve(&self, ticket: &str, plugin_id: &str) -> Option<PluginTicketInfo> {
        let mut tickets = self.tickets.lock().ok()?;
        let info = tickets.get(ticket)?.clone();
        if info.expires_at <= now_secs() || info.plugin_id != plugin_id {
            tickets.remove(ticket);
            return None;
        }
        Some(info)
    }

    /// 用户被禁用/重置密码时撤销其全部插件票据。
    pub fn revoke_user(&self, username: &str) {
        if let Ok(mut tickets) = self.tickets.lock() {
            tickets.retain(|_, t| t.username != username);
        }
    }

    /// 会话登出时撤销绑定该会话的插件票据。
    pub fn revoke_session(&self, session_token: &str) {
        if let Ok(mut tickets) = self.tickets.lock() {
            tickets.retain(|_, t| t.session_token != session_token);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_round_trip() {
        let hash = hash_password("correct horse battery staple").unwrap();
        assert!(verify_password("correct horse battery staple", &hash));
        assert!(!verify_password("wrong password", &hash));
    }

    #[test]
    fn generated_password_is_strong() {
        let password = generate_password();
        assert_eq!(password.len(), 20);
        validate_password(&password).unwrap();
        assert!(validate_password("short").is_err());
    }

    #[test]
    fn usernames_are_normalized_and_restricted() {
        assert_eq!(normalize_username("  Alice  ").unwrap(), "alice");
        assert!(normalize_username("../etc/passwd").is_err());
        assert!(normalize_username("a b").is_err());
    }

    fn temp_users_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("pusa-auth-tools-{tag}-{}.json", std::process::id()))
    }

    #[test]
    fn admin_has_all_tools_and_user_defaults_are_restrictive() {
        let path = temp_users_path("default");
        let _ = std::fs::remove_file(&path);
        let store = UserStore::load(path.clone(), Some("AdminPass123!")).unwrap();

        assert!(store
            .disabled_tools_for(UserRole::Admin, "admin")
            .is_empty());

        let (dto, _) = store
            .create(
                "alice",
                UserRole::User,
                Some("UserPass123!".to_string()),
                None,
            )
            .unwrap();
        assert_eq!(dto.allowed_tools, DEFAULT_USER_TOOLS);

        let disabled = store.disabled_tools_for(UserRole::User, "alice");
        for tool in [
            "Read",
            "Write",
            "Edit",
            "Grep",
            "Glob",
            "semantic_search",
            "exec_bash",
        ] {
            assert!(
                disabled.iter().any(|t| t == tool),
                "default user should not have {tool}"
            );
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn admin_can_configure_user_tools() {
        let path = temp_users_path("update");
        let _ = std::fs::remove_file(&path);
        let store = UserStore::load(path.clone(), Some("AdminPass123!")).unwrap();
        store
            .create(
                "alice",
                UserRole::User,
                Some("UserPass123!".to_string()),
                None,
            )
            .unwrap();

        let tools = vec!["Read".to_string(), "Grep".to_string()];
        let dto = store.set_allowed_tools("alice", Some(&tools)).unwrap();
        assert_eq!(dto.allowed_tools, tools);

        let disabled = store.disabled_tools_for(UserRole::User, "alice");
        assert!(!disabled.iter().any(|t| t == "Read"));
        assert!(!disabled.iter().any(|t| t == "Grep"));
        assert!(disabled.iter().any(|t| t == "Glob"));
        assert!(disabled.iter().any(|t| t == "exec_bash"));

        assert!(store
            .set_allowed_tools("alice", Some(&["Bogus".to_string()]))
            .is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn plugin_ticket_is_scoped_and_revocable() {
        let store = PluginTicketStore::default();
        let ticket = store.issue("alice", "factory-erp-ai", "session-1");

        assert!(store.resolve(&ticket, "factory-erp-ai").is_some());
        // 票据绑定插件 id；拿去访问别的插件会直接作废。
        assert!(store.resolve(&ticket, "other-plugin").is_none());

        let ticket = store.issue("alice", "factory-erp-ai", "session-1");
        assert!(store.resolve(&ticket, "factory-erp-ai").is_some());
        store.revoke_session("session-1");
        assert!(store.resolve(&ticket, "factory-erp-ai").is_none());
    }

    #[test]
    fn plugin_ticket_revoke_user() {
        let store = PluginTicketStore::default();
        let ticket = store.issue("alice", "factory-erp-ai", "session-1");
        assert!(store.resolve(&ticket, "factory-erp-ai").is_some());

        store.revoke_user("alice");
        assert!(store.resolve(&ticket, "factory-erp-ai").is_none());
    }
}
