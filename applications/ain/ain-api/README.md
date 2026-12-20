# AI-N API（ain-api）

AI-N 中转站权限系统：Cloudflare Workers + D1 数据库，为 AI-N 移动端与网页端提供登录、供应商管理与 OpenAI 兼容的聊天代理。

## 技术栈

- Cloudflare Workers（Hono 路由）
- D1（SQLite）存储用户、供应商、授权与用量
- `viem` 校验 EVM 钱包签名
- 管理后台为 `admin/` 静态页，随 Worker 通过 Assets 一同部署

## 目录结构

```
ain-api/
├── admin/index.html     管理后台静态页
├── schema.sql           D1 建表脚本
├── src/
│   ├── index.ts         Worker 入口、CORS、/admin 鉴权
│   ├── auth.ts          邮箱/访客/钱包/Google/Apple 登录
│   ├── proxy.ts         /v1/* AI 中转代理（SSE 透传）
│   ├── admin.ts         供应商、用户、授权、用量管理
│   ├── common.ts        鉴权中间件与共用类型
│   └── jwt.ts           JWT 签发与校验
├── wrangler.toml        Worker / D1 / Assets 配置
└── package.json         脚本与依赖
```

## 接口概览

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/health` | 健康检查 |
| POST | `/auth/register` | 邮箱注册 |
| POST | `/auth/login` | 邮箱密码登录 |
| POST | `/auth/guest` | 访客免登录，返回 JWT |
| POST | `/auth/wallet/nonce` | 获取钱包签名 nonce |
| POST | `/auth/wallet/verify` | 校验钱包签名并登录 |
| GET | `/auth/google`、`/auth/google/callback` | Google OAuth |
| GET | `/auth/apple`、`POST /auth/apple/callback` | Apple OAuth |
| GET | `/v1/me` | 当前用户信息 |
| GET | `/v1/models` | 当前用户可用模型 |
| POST | `/v1/chat/completions` | OpenAI 兼容聊天，支持 `stream: true` SSE |
| GET/POST/PATCH/DELETE | `/admin/providers*` | 供应商与多 Key 管理（需管理员） |
| GET/PATCH/POST/DELETE | `/admin/users*` | 用户、配额与授权管理（需管理员） |
| GET | `/admin/usage` | 用量统计（需管理员） |

`/v1/*` 使用 `Authorization: Bearer <JWT>`。访客仅能使用设置为公开（`is_public = 1`）的供应商，因此后台至少要有一个公开供应商，访客才能直接对话。

## 环境变量

在 `ain-api/.env`（已被 `.gitignore` 忽略，请勿提交）：

```
CLOUDFLARE_API_TOKEN=...
CLOUDFLARE_ACCOUNT_ID=...
JWT_SECRET=...
ADMIN_EMAILS=admin@example.com
```

生产环境建议用 `npx wrangler secret put JWT_SECRET` 等方式管理密钥，不要把密钥写进 `wrangler.toml`。

## 本地开发

```powershell
npm install
npm run dev
npm run typecheck
```

## 初始化与部署

```powershell
# 首次：创建 D1 并复制 database_id 到 wrangler.toml
npx wrangler d1 create ain-db

# 远端建表
npm run db:init:remote

# 部署 Worker + 管理后台
npm run deploy
```

## 线上地址

- Worker API：<https://ain-api.17ai.workers.dev>
- 健康检查：<https://ain-api.17ai.workers.dev/health>
- 管理后台：<https://ain-api.17ai.workers.dev/admin>（`/admin/*` 需管理员登录鉴权，未登录返回 401）

## 说明

- 多 Key 轮换：请求返回 401/402/403/429 时冷却当前 Key 60 秒并切换下一个，其它错误直接返回。
- 代理响应头 `X-Ain-Key` 返回本次使用的 Key 掩码，便于排查。
- 每日 token 配额由 `users.daily_limit` 控制，访客默认更低。
- 模型兜底：客户端保存的旧模型 / 上游分组缺失时会自动改用默认模型 `claude-sonnet-5-5`，避免 503 `NO_AVAILABLE_API_KEY_GROUP` 直接暴露给用户。
- 行情上下文：用户问到比特币、价格、行情等内容时，代理会先拉取 `https://ain-web.pages.dev/api/market` 的真实延迟行情，作为 system 消息注入，使模型能回答真实价格并注明数据来源与延迟。
