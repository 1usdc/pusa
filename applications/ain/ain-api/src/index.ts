// AI-N 中转站权限系统 —— Cloudflare Workers 入口
//
// 职责：
//   1. 多种登录方式校验（/auth/*）：邮箱密码 / 访客 / Google / Apple / EVM 钱包签名
//   2. 供应商管理（/admin/providers）：接入多个 AI 中转站
//   3. 用户权限管理（/admin/users）：角色 / 配额 / 供应商授权白名单
//   4. AI 中转代理（/v1/*）：权限 + 配额校验后转发到供应商，SSE 流式透传
//   5. admin/ 目录的静态管理后台随 Worker 一同部署（Cloudflare Pages/Assets）

import { Hono } from "hono";
import { cors } from "hono/cors";
import { authRoutes } from "./auth";
import { adminRoutes } from "./admin";
import { proxyRoutes } from "./proxy";
import { referralRoutes } from "./referral";
import { requireAuth, type Bindings, type EnvWithUser } from "./common";

const app = new Hono<{ Bindings: Bindings } & EnvWithUser>();

// Bearer token API：跨域放行（移动端原生请求不受 CORS 限制，此设置主要方便网页调试）
app.use("*", cors({
  origin: "*",
  allowHeaders: ["Authorization", "Content-Type"],
  allowMethods: ["GET", "POST", "PATCH", "DELETE", "OPTIONS"],
  maxAge: 86400,
}));

app.get("/health", (c) => c.json({ ok: true, service: "ain-api", time: new Date().toISOString() }));

authRoutes(app);
proxyRoutes(app);

// /admin 路由需要登录 + 管理员身份
app.use("/admin/*", requireAuth);
adminRoutes(app);

// 邀请返利：/invite/* 需登录；/admin/referrals*、/admin/recharges 在 referral.ts 内用 requireAdmin 守卫
app.use("/invite/*", requireAuth);
referralRoutes(app);

app.notFound((c) => c.json({ error: { message: "Not Found", type: "ain_error" } }, 404));
app.onError((err, c) => {
  console.error("unhandled:", err);
  return c.json({ error: { message: "服务器内部错误", type: "ain_error" } }, 500);
});

export default app;
