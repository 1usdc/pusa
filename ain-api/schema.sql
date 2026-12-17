-- AI-N 中转站权限系统 —— D1 建表脚本
-- 执行：npx wrangler d1 execute ain-db --file=schema.sql

-- 用户表：支持 email / Google / Apple / 钱包 / 访客多种登录方式
CREATE TABLE IF NOT EXISTS users (
  id             TEXT PRIMARY KEY,                 -- uuid
  email          TEXT UNIQUE,                      -- 邮箱登录用户
  password_hash  TEXT,                             -- PBKDF2-SHA256 格式: iter$salt$hash（hex）
  display_name   TEXT,
  role           TEXT NOT NULL DEFAULT 'user',     -- admin / user / guest
  google_sub     TEXT UNIQUE,                      -- Google openid sub
  apple_sub      TEXT UNIQUE,                      -- Apple openid sub
  wallet_address TEXT UNIQUE,                      -- EVM 地址（小写）
  daily_limit    INTEGER NOT NULL DEFAULT 200000,  -- 每日 token 配额（guest 更低）
  disabled       INTEGER NOT NULL DEFAULT 0,
  created_at     INTEGER NOT NULL                  -- unix 秒
);

-- 钱包登录 nonce（防重放，5 分钟过期；message 原样存储供验签）
CREATE TABLE IF NOT EXISTS wallet_nonces (
  nonce      TEXT PRIMARY KEY,
  address    TEXT NOT NULL,
  message    TEXT NOT NULL,
  expires_at INTEGER NOT NULL
);

-- OAuth state（CSRF 防护）
CREATE TABLE IF NOT EXISTS oauth_states (
  state      TEXT PRIMARY KEY,
  redirect   TEXT,                                 -- 回跳目标（ain:// deep link 或页面）
  expires_at INTEGER NOT NULL
);

-- AI 中转站供应商
CREATE TABLE IF NOT EXISTS providers (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  base_url   TEXT NOT NULL,                        -- 形如 https://relay.example.com/v1
  api_key    TEXT NOT NULL,                        -- 中转站密钥（仅管理端写读）
  api_format TEXT NOT NULL DEFAULT 'openai',       -- openai（/chat/completions）/ anthropic（/messages）
  is_public  INTEGER NOT NULL DEFAULT 0,           -- 公开供应商：所有用户（含访客）默认可用，无需逐个授权
  models     TEXT NOT NULL DEFAULT '[]',           -- JSON 数组，如 ["gpt-4o","claude-sonnet-4"]
  priority   INTEGER NOT NULL DEFAULT 0,           -- 数值越小越优先
  enabled    INTEGER NOT NULL DEFAULT 1,
  key_cursor INTEGER NOT NULL DEFAULT 0,           -- 多 Key 轮换游标
  key_cooldown_until INTEGER NOT NULL DEFAULT 0,   -- 主 Key 失败冷却截止（unix 秒）
  created_at INTEGER NOT NULL
);

-- 供应商的额外 API Key（多 Key 轮换；providers.api_key 视为主 Key）
CREATE TABLE IF NOT EXISTS provider_keys (
  id             TEXT PRIMARY KEY,
  provider_id    TEXT NOT NULL,
  api_key        TEXT NOT NULL,
  enabled        INTEGER NOT NULL DEFAULT 1,
  cooldown_until INTEGER NOT NULL DEFAULT 0,       -- 失败后冷却截止（unix 秒），期间跳过
  fail_count     INTEGER NOT NULL DEFAULT 0,
  created_at     INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_provider_keys ON provider_keys (provider_id);

-- 用户-供应商授权（白名单：存在记录才可经由该供应商转发）
CREATE TABLE IF NOT EXISTS user_providers (
  user_id     TEXT NOT NULL,
  provider_id TEXT NOT NULL,
  daily_limit INTEGER,                             -- NULL = 用用户默认配额
  granted_at  INTEGER NOT NULL,
  PRIMARY KEY (user_id, provider_id)
);

-- 用量按天聚合
CREATE TABLE IF NOT EXISTS usage (
  user_id     TEXT NOT NULL,
  provider_id TEXT NOT NULL,
  day         TEXT NOT NULL,                       -- UTC YYYY-MM-DD
  tokens      INTEGER NOT NULL DEFAULT 0,
  requests    INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (user_id, provider_id, day)
);

CREATE INDEX IF NOT EXISTS idx_usage_day ON usage (day);

-- ─────────────────────────── 邀请返利 ───────────────────────────

-- 邀请码（每个用户唯一，惰性生成）
CREATE TABLE IF NOT EXISTS referral_codes (
  user_id    TEXT PRIMARY KEY,
  code       TEXT NOT NULL UNIQUE,
  created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_referral_codes_code ON referral_codes (code);

-- 邀请关系（被邀请人只能绑定一次，rate 为绑定时的比例快照）
CREATE TABLE IF NOT EXISTS referrals (
  id         TEXT PRIMARY KEY,
  inviter_id TEXT NOT NULL,
  invitee_id TEXT NOT NULL UNIQUE,
  code       TEXT NOT NULL,
  rate       REAL NOT NULL DEFAULT 0.2,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_referrals_inviter ON referrals (inviter_id);

-- 充值订单（无支付渠道，由后台手动录入）
CREATE TABLE IF NOT EXISTS recharges (
  id           TEXT PRIMARY KEY,
  user_id      TEXT NOT NULL,
  amount_cents INTEGER NOT NULL,
  currency     TEXT NOT NULL DEFAULT 'CNY',
  note         TEXT,
  created_at   INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_recharges_user ON recharges (user_id);

-- 返利明细（充值录入时立即生成，status: pending / settled）
CREATE TABLE IF NOT EXISTS referral_rebates (
  id          TEXT PRIMARY KEY,
  referral_id TEXT NOT NULL,
  recharge_id TEXT NOT NULL,
  inviter_id  TEXT NOT NULL,
  invitee_id  TEXT NOT NULL,
  base_cents  INTEGER NOT NULL,
  rate        REAL NOT NULL,
  amount_cents INTEGER NOT NULL,
  status      TEXT NOT NULL DEFAULT 'pending',
  created_at  INTEGER NOT NULL,
  settled_at  INTEGER
);
CREATE INDEX IF NOT EXISTS idx_rebates_inviter ON referral_rebates (inviter_id);

-- 全局配置（键值对，如 referral_rate）
CREATE TABLE IF NOT EXISTS settings (
  key        TEXT PRIMARY KEY,
  value      TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
