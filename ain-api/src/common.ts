// 共享类型 / 鉴权中间件 / 通用工具

import type { Context, Next } from "hono";
import { verifyJwt } from "./jwt";

export interface Bindings {
  DB: D1Database;
  JWT_SECRET: string;
  ADMIN_EMAILS?: string;
  ADMIN_PASSWORD?: string; // 管理后台主密码（.env，配合 ADMIN_EMAILS 使用）
  GOOGLE_CLIENT_ID?: string;
  GOOGLE_CLIENT_SECRET?: string;
  APPLE_CLIENT_ID?: string;
  APPLE_CLIENT_SECRET?: string; // Apple 的 client_secret（ES256 JWT，可用外部工具预生成）
}

export interface UserRow {
  id: string;
  email: string | null;
  display_name: string | null;
  role: string;
  daily_limit: number;
  disabled: number;
}

export interface EnvWithUser {
  Variables: { user: UserRow; jwt: JwtPayloadLike };
}
export interface JwtPayloadLike {
  sub: string;
  role: string;
}

export const utcDay = (): string => new Date().toISOString().slice(0, 10);

/** 解析 JSON body，非法/为空时返回空对象（保证类型为 T，不抛异常） */
export async function jsonBody<T extends object>(c: Context): Promise<T> {
  return (await c.req.json<T>().catch(() => ({}) as T)) ?? ({} as T);
}

export const jsonError = (c: Context, status: number, message: string) =>
  c.json({ error: { message, type: "ain_error" } }, status as 400 | 401 | 403 | 404 | 429);

/** Bearer JWT → 载入用户；失效 / 被禁用返回 401/403 */
export async function requireAuth(c: Context<{ Bindings: Bindings } & EnvWithUser>, next: Next) {
  const auth = c.req.header("Authorization") ?? "";
  const token = auth.startsWith("Bearer ") ? auth.slice(7) : "";
  if (!token) return jsonError(c, 401, "缺少 Authorization Bearer token");
  const payload = await verifyJwt(token, c.env.JWT_SECRET);
  if (!payload) return jsonError(c, 401, "token 无效或已过期");
  const user = await c.env.DB.prepare(
    "SELECT id, email, display_name, role, daily_limit, disabled FROM users WHERE id = ?",
  )
    .bind(payload.sub)
    .first<UserRow>();
  if (!user) return jsonError(c, 401, "用户不存在");
  if (user.disabled) return jsonError(c, 403, "账号已被禁用");
  c.set("user", user);
  c.set("jwt", payload);
  await next();
}

/** 管理员专用 */
export async function requireAdmin(
  c: Context<{ Bindings: Bindings } & EnvWithUser>,
  next: Next,
) {
  const user = c.get("user");
  if (user.role !== "admin") return jsonError(c, 403, "需要管理员权限");
  await next();
}
