// 登录 / 注册：邮箱密码、访客、Google OAuth、Apple OAuth、EVM 钱包签名
// 对应 ain 移动端登录页的几种方式。

import { Hono } from "hono";
import type { Context } from "hono";
import { signJwt, hashPassword, verifyPassword, newId } from "./jwt";
import { jsonBody, jsonError, type Bindings, type EnvWithUser, type UserRow } from "./common";

type App = Hono<{ Bindings: Bindings } & EnvWithUser>;

const GUEST_DAILY_LIMIT = 20_000; // 访客每日配额（正式用户的 1/10）
const nowSec = () => Math.floor(Date.now() / 1000);

/** 首个管理员判定：注册邮箱在 ADMIN_EMAILS 名单内 → role=admin */
function roleForEmail(env: { ADMIN_EMAILS?: string }, email: string): string {
  const list = (env.ADMIN_EMAILS ?? "").split(",").map((s) => s.trim().toLowerCase()).filter(Boolean);
  return list.includes(email.toLowerCase()) ? "admin" : "user";
}

/** 查用户 */
const findUserBy = (db: D1Database, col: string, val: string) =>
  db.prepare(`SELECT id, email, display_name, role, daily_limit, disabled FROM users WHERE ${col} = ?`)
    .bind(val)
    .first<UserRow>();

/** 签发 token 响应 */
async function issueToken(c: Context<{ Bindings: Bindings } & EnvWithUser>, user: UserRow) {
  const token = await signJwt({ sub: user.id, role: user.role }, c.env.JWT_SECRET);
  return c.json({
    token,
    user: {
      id: user.id,
      email: user.email,
      display_name: user.display_name,
      role: user.role,
      daily_limit: user.daily_limit,
    },
  });
}

export const authRoutes = (app: App) => {
  const auth = new Hono<{ Bindings: Bindings } & EnvWithUser>();

  // ─────────────────────────── 邮箱 + 密码 ───────────────────────────

  auth.post("/register", async (c) => {
    const body = await jsonBody<{ email?: string; password?: string; name?: string }>(c);
    const email = body.email?.trim().toLowerCase() ?? "";
    const password = body.password ?? "";
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) return jsonError(c, 400, "邮箱格式不正确");
    if (password.length < 8) return jsonError(c, 400, "密码至少 8 位");
    if (await findUserBy(c.env.DB, "email", email)) return jsonError(c, 409, "该邮箱已注册");

    const user: UserRow = {
      id: newId(),
      email,
      display_name: body.name?.trim() || email.split("@")[0],
      role: roleForEmail(c.env, email),
      daily_limit: 200_000,
      disabled: 0,
    };
    await c.env.DB.prepare(
      "INSERT INTO users (id, email, password_hash, display_name, role, daily_limit, disabled, created_at) VALUES (?,?,?,?,?,?,0,?)",
    )
      .bind(user.id, email, await hashPassword(password), user.display_name, user.role, user.daily_limit, nowSec())
      .run();
    return issueToken(c, user);
  });

  auth.post("/login", async (c) => {
    const body = await jsonBody<{ email?: string; password?: string }>(c);
    const email = body.email?.trim().toLowerCase() ?? "";
    const password = body.password ?? "";

    // 管理后台主密码：ADMIN_EMAILS 名单内邮箱 + .env 的 ADMIN_PASSWORD 匹配 → 直通。
    // 管理员无需预注册密码；账号不存在则自动创建，角色不是 admin 则自动提升。
    if (c.env.ADMIN_PASSWORD && password === c.env.ADMIN_PASSWORD && roleForEmail(c.env, email) === "admin") {
      let admin = await findUserBy(c.env.DB, "email", email);
      if (!admin) {
        admin = {
          id: newId(),
          email,
          display_name: email.split("@")[0],
          role: "admin",
          daily_limit: 200_000,
          disabled: 0,
        };
        await c.env.DB.prepare(
          "INSERT INTO users (id, email, display_name, role, daily_limit, disabled, created_at) VALUES (?,?,?,?,?,0,?)",
        )
          .bind(admin.id, email, admin.display_name, "admin", admin.daily_limit, nowSec())
          .run();
      } else {
        if (admin.disabled) return jsonError(c, 403, "账号已被禁用");
        if (admin.role !== "admin") {
          await c.env.DB.prepare("UPDATE users SET role = 'admin' WHERE id = ?").bind(admin.id).run();
          admin.role = "admin";
        }
      }
      return issueToken(c, admin);
    }

    // 常规：users 表密码校验
    const row = await c.env.DB.prepare("SELECT id, email, display_name, role, daily_limit, disabled, password_hash FROM users WHERE email = ?")
      .bind(email)
      .first<UserRow & { password_hash: string | null }>();
    // 统一错误信息，不泄露账号是否存在
    if (!row?.password_hash || !(await verifyPassword(password, row.password_hash)))
      return jsonError(c, 401, "邮箱或密码错误");
    if (row.disabled) return jsonError(c, 403, "账号已被禁用");
    return issueToken(c, row);
  });

  // ─────────────────────────── 访客（免登录体验） ───────────────────────────

  auth.post("/guest", async (c) => {
    const user: UserRow = {
      id: newId(),
      email: null,
      display_name: "访客",
      role: "guest",
      daily_limit: GUEST_DAILY_LIMIT,
      disabled: 0,
    };
    await c.env.DB.prepare(
      "INSERT INTO users (id, display_name, role, daily_limit, disabled, created_at) VALUES (?,?,?,?,0,?)",
    )
      .bind(user.id, user.display_name, user.role, user.daily_limit, nowSec())
      .run();
    return issueToken(c, user);
  });

  // ─────────────────────────── EVM 钱包签名登录 ───────────────────────────

  // 第一步：取 nonce + 待签名消息（SIWE 风格；message 原样存库，验签时用同一条）
  auth.post("/wallet/nonce", async (c) => {
    const { address } = await jsonBody<{ address?: string }>(c);
    if (!address || !/^0x[0-9a-fA-F]{40}$/.test(address)) return jsonError(c, 400, "无效的钱包地址");
    const nonce = crypto.randomUUID().replace(/-/g, "");
    const message = `AI-N 登录验证\n地址: ${address}\n时间: ${new Date().toISOString()}\nNonce: ${nonce}\n\n签名即表示您同意 AI-N 服务条款。`;
    await c.env.DB.prepare("INSERT INTO wallet_nonces (nonce, address, message, expires_at) VALUES (?,?,?,?)")
      .bind(nonce, address.toLowerCase(), message, nowSec() + 300)
      .run();
    return c.json({ nonce, message });
  });

  // 第二步：校验签名（本地恢复公钥，不发 RPC）→ 发 token
  auth.post("/wallet/verify", async (c) => {
    const { address, signature, nonce } = await jsonBody<{ address?: string; signature?: string; nonce?: string }>(c);
    if (!address || !signature || !nonce) return jsonError(c, 400, "缺少 address / signature / nonce");
    const addr = address.toLowerCase();
    const row = await c.env.DB.prepare("SELECT address, message FROM wallet_nonces WHERE nonce = ? AND expires_at > ?")
      .bind(nonce, nowSec())
      .first<{ address: string; message: string }>();
    if (!row || row.address !== addr) return jsonError(c, 401, "nonce 无效或已过期，请重新获取");
    await c.env.DB.prepare("DELETE FROM wallet_nonces WHERE nonce = ?").bind(nonce).run(); // 一次性

    const { createPublicClient, http } = await import("viem");
    const { verifyMessage } = await import("viem/actions");
    const client = createPublicClient({ transport: http() });
    const ok = await verifyMessage(client, {
      address: address as `0x${string}`,
      message: row.message, // 必须用签发 nonce 时返回的原样消息
      signature: signature as `0x${string}`,
    }).catch(() => false);
    if (!ok) return jsonError(c, 401, "签名校验失败");

    let user = await findUserBy(c.env.DB, "wallet_address", addr);
    if (!user) {
      user = {
        id: newId(),
        email: null,
        display_name: `${addr.slice(0, 6)}…${addr.slice(-4)}`,
        role: "user",
        daily_limit: 200_000,
        disabled: 0,
      };
      await c.env.DB.prepare(
        "INSERT INTO users (id, display_name, wallet_address, role, daily_limit, disabled, created_at) VALUES (?,?,?,?,?,0,?)",
      )
        .bind(user.id, user.display_name, addr, user.role, user.daily_limit, nowSec())
        .run();
    }
    return issueToken(c, user);
  });

  // ─────────────────────────── Google OAuth（授权码流程） ───────────────────────────

  auth.get("/google", async (c) => {
    const clientId = c.env.GOOGLE_CLIENT_ID;
    if (!clientId) return jsonError(c, 501, "Google 登录未配置（需设置 GOOGLE_CLIENT_ID）");
    const state = crypto.randomUUID();
    const redirect = c.req.query("redirect") ?? "ain://oauth";
    await c.env.DB.prepare("INSERT INTO oauth_states (state, redirect, expires_at) VALUES (?,?,?)")
      .bind(state, redirect, nowSec() + 600)
      .run();
    const url = new URL("https://accounts.google.com/o/oauth2/v2/auth");
    url.searchParams.set("client_id", clientId);
    url.searchParams.set("redirect_uri", `${new URL(c.req.url).origin}/auth/google/callback`);
    url.searchParams.set("response_type", "code");
    url.searchParams.set("scope", "openid email profile");
    url.searchParams.set("state", state);
    return c.redirect(url.toString());
  });

  auth.get("/google/callback", async (c) => {
    const { code, state } = c.req.query();
    const st = await c.env.DB.prepare("SELECT redirect FROM oauth_states WHERE state = ? AND expires_at > ?")
      .bind(state ?? "", nowSec())
      .first<{ redirect: string }>();
    if (!code || !st) return jsonError(c, 400, "state 无效或已过期");
    await c.env.DB.prepare("DELETE FROM oauth_states WHERE state = ?").bind(state).run();

    const origin = new URL(c.req.url).origin;
    const tokenRes = await fetch("https://oauth2.googleapis.com/token", {
      method: "POST",
      headers: { "Content-Type": "application/x-www-form-urlencoded" },
      body: new URLSearchParams({
        code,
        client_id: c.env.GOOGLE_CLIENT_ID ?? "",
        client_secret: c.env.GOOGLE_CLIENT_SECRET ?? "",
        redirect_uri: `${origin}/auth/google/callback`,
        grant_type: "authorization_code",
      }),
    });
    const idToken = ((await tokenRes.json<{ id_token?: string }>()).id_token) ?? "";
    const claims = JSON.parse(atob(idToken.split(".")[1] ?? "e30=")) as { sub?: string; email?: string; name?: string };
    if (!claims.sub) return jsonError(c, 401, "Google 授权失败");

    let user = await findUserBy(c.env.DB, "google_sub", claims.sub);
    if (!user && claims.email) user = await findUserBy(c.env.DB, "email", claims.email); // 已有邮箱账号则绑定
    if (!user) {
      user = {
        id: newId(),
        email: claims.email ?? null,
        display_name: claims.name ?? claims.email?.split("@")[0] ?? "用户",
        role: claims.email ? roleForEmail(c.env, claims.email) : "user",
        daily_limit: 200_000,
        disabled: 0,
      };
      await c.env.DB.prepare(
        "INSERT INTO users (id, email, display_name, google_sub, role, daily_limit, disabled, created_at) VALUES (?,?,?,?,?,?,0,?)",
      )
        .bind(user.id, claims.email ?? null, user.display_name, claims.sub, user.role, user.daily_limit, nowSec())
        .run();
    } else {
      await c.env.DB.prepare("UPDATE users SET google_sub = ? WHERE id = ?").bind(claims.sub, user.id).run();
    }
    const token = await signJwt({ sub: user.id, role: user.role }, c.env.JWT_SECRET);
    // 回跳到移动端 deep link（ain://oauth?token=...）或展示 token 页
    const sep = st.redirect.includes("?") ? "&" : "?";
    return c.redirect(`${st.redirect}${sep}token=${token}`);
  });

  // ─────────────────────────── Apple OAuth（授权码流程） ───────────────────────────

  auth.get("/apple", async (c) => {
    const clientId = c.env.APPLE_CLIENT_ID;
    if (!clientId) return jsonError(c, 501, "Apple 登录未配置（需设置 APPLE_CLIENT_ID）");
    const state = crypto.randomUUID();
    const redirect = c.req.query("redirect") ?? "ain://oauth";
    await c.env.DB.prepare("INSERT INTO oauth_states (state, redirect, expires_at) VALUES (?,?,?)")
      .bind(state, redirect, nowSec() + 600)
      .run();
    const url = new URL("https://appleid.apple.com/auth/authorize");
    url.searchParams.set("client_id", clientId);
    url.searchParams.set("redirect_uri", `${new URL(c.req.url).origin}/auth/apple/callback`);
    url.searchParams.set("response_type", "code");
    url.searchParams.set("scope", "name email");
    url.searchParams.set("response_mode", "form_post");
    url.searchParams.set("state", state);
    return c.redirect(url.toString());
  });

  auth.post("/apple/callback", async (c) => {
    const form = await c.req.parseBody<{ code?: string; state?: string }>();
    const st = await c.env.DB.prepare("SELECT redirect FROM oauth_states WHERE state = ? AND expires_at > ?")
      .bind(form.state ?? "", nowSec())
      .first<{ redirect: string }>();
    if (!form.code || !st) return jsonError(c, 400, "state 无效或已过期");
    await c.env.DB.prepare("DELETE FROM oauth_states WHERE state = ?").bind(form.state).run();

    const origin = new URL(c.req.url).origin;
    const tokenRes = await fetch("https://appleid.apple.com/auth/token", {
      method: "POST",
      headers: { "Content-Type": "application/x-www-form-urlencoded" },
      body: new URLSearchParams({
        code: form.code,
        client_id: c.env.APPLE_CLIENT_ID ?? "",
        client_secret: c.env.APPLE_CLIENT_SECRET ?? "",
        redirect_uri: `${origin}/auth/apple/callback`,
        grant_type: "authorization_code",
      }),
    });
    const idToken = ((await tokenRes.json<{ id_token?: string }>()).id_token) ?? "";
    const claims = JSON.parse(atob(idToken.split(".")[1] ?? "e30=")) as { sub?: string; email?: string };
    if (!claims.sub) return jsonError(c, 401, "Apple 授权失败");

    let user = await findUserBy(c.env.DB, "apple_sub", claims.sub);
    if (!user && claims.email) user = await findUserBy(c.env.DB, "email", claims.email);
    if (!user) {
      user = {
        id: newId(),
        email: claims.email ?? null,
        display_name: claims.email?.split("@")[0] ?? "用户",
        role: claims.email ? roleForEmail(c.env, claims.email) : "user",
        daily_limit: 200_000,
        disabled: 0,
      };
      await c.env.DB.prepare(
        "INSERT INTO users (id, email, display_name, apple_sub, role, daily_limit, disabled, created_at) VALUES (?,?,?,?,?,?,0,?)",
      )
        .bind(user.id, claims.email ?? null, user.display_name, claims.sub, user.role, user.daily_limit, nowSec())
        .run();
    } else {
      await c.env.DB.prepare("UPDATE users SET apple_sub = ? WHERE id = ?").bind(claims.sub, user.id).run();
    }
    const token = await signJwt({ sub: user.id, role: user.role }, c.env.JWT_SECRET);
    const sep = st.redirect.includes("?") ? "&" : "?";
    return c.redirect(`${st.redirect}${sep}token=${token}`);
  });

  app.route("/auth", auth);
};
