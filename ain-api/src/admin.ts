// 管理端：AI 中转站供应商管理 + 用户权限管理
// 均需 Bearer JWT 且 role=admin。

import { Hono } from "hono";
import { newId } from "./jwt";
import { jsonBody, jsonError, utcDay, type Bindings, type EnvWithUser } from "./common";

type App = Hono<{ Bindings: Bindings } & EnvWithUser>;

interface ProviderRow {
  id: string;
  name: string;
  base_url: string;
  api_key: string;
  api_format: "openai" | "anthropic";
  is_public: number;
  models: string;
  priority: number;
  enabled: number;
  key_cursor?: number;
  key_cooldown_until?: number;
  created_at: number;
}

const nowSec = () => Math.floor(Date.now() / 1000);

/** 供应商 JSON 视图（不回传 api_key 明文，只给掩码） */
function providerView(p: ProviderRow, keyCount = 0) {
  return {
    id: p.id,
    name: p.name,
    base_url: p.base_url,
    api_format: p.api_format,
    is_public: !!p.is_public,
    models: JSON.parse(p.models) as string[],
    priority: p.priority,
    enabled: !!p.enabled,
    key_mask: p.api_key.slice(0, 6) + "…",
    key_count: keyCount + (p.api_key ? 1 : 0),
    created_at: p.created_at,
  };
}

/** 校验供应商提交体 */
type ProviderInput = {
  name?: string;
  base_url?: string;
  api_key?: string;
  api_format?: string;
  is_public?: boolean;
  models?: string[];
  priority?: number;
  enabled?: boolean;
};
type ParsedProvider =
  | { ok: false; error: string }
  | { ok: true; name: string; base_url: string; api_key: string; api_format: "openai" | "anthropic"; is_public: number; models: string; priority: number; enabled: number };

function parseProviderBody(body: ProviderInput): ParsedProvider {
  const name = body.name?.trim();
  const base_url = body.base_url?.trim().replace(/\/+$/, "");
  const api_format = body.api_format ?? "openai";
  if (!name) return { ok: false, error: "name 不能为空" };
  if (!base_url || !/^https?:\/\//.test(base_url)) return { ok: false, error: "base_url 需为 http(s) 地址（含 /v1）" };
  if (api_format !== "openai" && api_format !== "anthropic") return { ok: false, error: "api_format 只能是 openai / anthropic" };
  return {
    ok: true,
    name,
    base_url,
    api_key: body.api_key?.trim() ?? "",
    api_format,
    is_public: body.is_public ? 1 : 0,
    models: JSON.stringify(body.models ?? []),
    priority: body.priority ?? 0,
    enabled: body.enabled === false ? 0 : 1,
  };
}

/** 从供应商拉取模型列表（OpenAI/Anthropic 均有 GET /models），失败返回空数组 */
async function fetchProviderModels(baseUrl: string, apiKey: string, format: "openai" | "anthropic"): Promise<string[]> {
  try {
    const headers: Record<string, string> =
      format === "anthropic"
        ? { "x-api-key": apiKey, "anthropic-version": "2023-06-01" }
        : { Authorization: `Bearer ${apiKey}` };
    const res = await fetch(`${baseUrl}/models`, { headers, signal: AbortSignal.timeout(8000) });
    if (!res.ok) return [];
    const data = (await res.json()) as { data?: { id?: string }[] };
    return (data.data ?? []).map((m) => m.id ?? "").filter(Boolean).sort();
  } catch {
    return [];
  }
}

export const adminRoutes = (app: App) => {
  const admin = new Hono<{ Bindings: Bindings } & EnvWithUser>();

  // ─────────────────────────── 供应商（AI 中转站）管理 ───────────────────────────

  admin.get("/providers", async (c) => {
    const rows = await c.env.DB.prepare("SELECT * FROM providers ORDER BY priority, created_at").all<ProviderRow>();
    const counts = await c.env.DB.prepare("SELECT provider_id, COUNT(*) AS n FROM provider_keys GROUP BY provider_id").all<{
      provider_id: string;
      n: number;
    }>();
    const byId = new Map(counts.results.map((r) => [r.provider_id, r.n]));
    return c.json({ providers: rows.results.map((p) => providerView(p, byId.get(p.id) ?? 0)) });
  });

  admin.post("/providers", async (c) => {
    const parsed = parseProviderBody(await jsonBody<ProviderInput>(c));
    if (!parsed.ok) return jsonError(c, 400, parsed.error);
    const p = { id: newId(), created_at: nowSec(), ...parsed };
    if (!p.api_key) return jsonError(c, 400, "api_key 不能为空");
    // models 留空时自动从供应商拉取（失败不阻塞创建，可事后手动 PATCH 补充）
    let models = p.models;
    if (models === "[]") {
      models = JSON.stringify(await fetchProviderModels(p.base_url, p.api_key, p.api_format));
    }
    await c.env.DB.prepare(
      "INSERT INTO providers (id, name, base_url, api_key, api_format, is_public, models, priority, enabled, created_at) VALUES (?,?,?,?,?,?,?,?,?,?)",
    )
      .bind(p.id, p.name, p.base_url, p.api_key, p.api_format, p.is_public, models, p.priority, p.enabled, p.created_at)
      .run();
    const row = await c.env.DB.prepare("SELECT * FROM providers WHERE id = ?").bind(p.id).first<ProviderRow>();
    return c.json({ provider: row && providerView(row) }, 201);
  });

  admin.patch("/providers/:id", async (c) => {
    const id = c.req.param("id");
    const old = await c.env.DB.prepare("SELECT * FROM providers WHERE id = ?").bind(id).first<ProviderRow>();
    if (!old) return jsonError(c, 404, "供应商不存在");
    const parsed = parseProviderBody({
      ...old,
      enabled: old.enabled !== 0, // DB 里是 0/1，转回 boolean
      is_public: old.is_public !== 0,
      models: JSON.parse(old.models),
      ...(await jsonBody<Partial<ProviderInput>>(c)),
    });
    if (!parsed.ok) return jsonError(c, 400, parsed.error);
    // patch 未提供 api_key 时保留旧值
    const api_key = parsed.api_key || old.api_key;
    // 模型列表为空时（如换了密钥）从上游重新拉取，拉取失败则保留原列表
    let models = parsed.models;
    if (models === "[]") {
      const fetched = await fetchProviderModels(parsed.base_url, api_key, parsed.api_format);
      if (fetched.length) models = JSON.stringify(fetched);
      else models = old.models;
    }
    await c.env.DB.prepare("UPDATE providers SET name=?, base_url=?, api_key=?, api_format=?, is_public=?, models=?, priority=?, enabled=? WHERE id=?")
      .bind(parsed.name, parsed.base_url, api_key, parsed.api_format, parsed.is_public, models, parsed.priority, parsed.enabled, id)
      .run();
    const row = await c.env.DB.prepare("SELECT * FROM providers WHERE id = ?").bind(id).first<ProviderRow>();
    return c.json({ provider: row && providerView(row) });
  });

  admin.delete("/providers/:id", async (c) => {
    const id = c.req.param("id");
    await c.env.DB.batch([
      c.env.DB.prepare("DELETE FROM providers WHERE id = ?").bind(id),
      c.env.DB.prepare("DELETE FROM user_providers WHERE provider_id = ?").bind(id),
      c.env.DB.prepare("DELETE FROM provider_keys WHERE provider_id = ?").bind(id),
    ]);
    return c.json({ deleted: true });
  });

  // ─────────────────────────── 供应商 API Key 轮换管理 ───────────────────────────

  const maskKey = (k: string) => k.slice(0, 6) + "…" + k.slice(-4);

  admin.get("/providers/:id/keys", async (c) => {
    const id = c.req.param("id");
    const p = await c.env.DB.prepare("SELECT * FROM providers WHERE id = ?").bind(id).first<ProviderRow>();
    if (!p) return jsonError(c, 404, "供应商不存在");
    const rows = await c.env.DB.prepare(
      "SELECT id, api_key, enabled, cooldown_until, fail_count, created_at FROM provider_keys WHERE provider_id = ? ORDER BY created_at",
    )
      .bind(id)
      .all<{ id: string; api_key: string; enabled: number; cooldown_until: number; fail_count: number; created_at: number }>();
    const now = nowSec();
    const keys = [
      ...(p.api_key
        ? [{ id: "primary", mask: maskKey(p.api_key), enabled: true, cooling: (p.key_cooldown_until ?? 0) > now, fail_count: 0, created_at: p.created_at }]
        : []),
      ...rows.results.map((k) => ({
        id: k.id,
        mask: maskKey(k.api_key),
        enabled: !!k.enabled,
        cooling: k.cooldown_until > now,
        fail_count: k.fail_count,
        created_at: k.created_at,
      })),
    ];
    return c.json({ keys });
  });

  admin.post("/providers/:id/keys", async (c) => {
    const id = c.req.param("id");
    const p = await c.env.DB.prepare("SELECT id FROM providers WHERE id = ?").bind(id).first();
    if (!p) return jsonError(c, 404, "供应商不存在");
    const body = await jsonBody<{ api_key?: string }>(c);
    const api_key = body.api_key?.trim() ?? "";
    if (!api_key) return jsonError(c, 400, "api_key 不能为空");
    const kid = newId();
    await c.env.DB.prepare(
      "INSERT INTO provider_keys (id, provider_id, api_key, enabled, cooldown_until, fail_count, created_at) VALUES (?,?,?,1,0,0,?)",
    )
      .bind(kid, id, api_key, nowSec())
      .run();
    return c.json({ id: kid, mask: maskKey(api_key) }, 201);
  });

  admin.patch("/providers/:id/keys/:keyId", async (c) => {
    const keyId = c.req.param("keyId");
    if (keyId === "primary") return jsonError(c, 400, "主 Key 不能停用，请直接删除或更换供应商 Key");
    const body = await jsonBody<{ enabled?: boolean }>(c);
    if (body.enabled === undefined) return jsonError(c, 400, "缺少 enabled");
    await c.env.DB.prepare("UPDATE provider_keys SET enabled = ?, cooldown_until = 0 WHERE id = ? AND provider_id = ?")
      .bind(body.enabled ? 1 : 0, keyId, c.req.param("id"))
      .run();
    return c.json({ updated: true });
  });

  admin.delete("/providers/:id/keys/:keyId", async (c) => {
    const keyId = c.req.param("keyId");
    if (keyId === "primary") {
      // 删除主 Key：用下一个启用的 Key 顶上；没有则拒绝
      const next = await c.env.DB.prepare(
        "SELECT id, api_key FROM provider_keys WHERE provider_id = ? AND enabled = 1 ORDER BY created_at LIMIT 1",
      )
        .bind(c.req.param("id"))
        .first<{ id: string; api_key: string }>();
      if (!next) return jsonError(c, 400, "至少保留一个 Key");
      await c.env.DB.batch([
        c.env.DB.prepare("UPDATE providers SET api_key = ?, key_cooldown_until = 0 WHERE id = ?").bind(next.api_key, c.req.param("id")),
        c.env.DB.prepare("DELETE FROM provider_keys WHERE id = ?").bind(next.id),
      ]);
      return c.json({ deleted: true, promoted: true });
    }
    await c.env.DB.prepare("DELETE FROM provider_keys WHERE id = ? AND provider_id = ?")
      .bind(keyId, c.req.param("id"))
      .run();
    return c.json({ deleted: true });
  });

  // ─────────────────────────── 用户管理 ───────────────────────────

  admin.get("/users", async (c) => {
    const q = c.req.query("q")?.trim().toLowerCase();
    const sql = q
      ? "SELECT u.id, u.email, u.display_name, u.role, u.daily_limit, u.disabled, u.created_at, u.wallet_address, COUNT(gp.provider_id) AS grants FROM users u LEFT JOIN user_providers gp ON gp.user_id = u.id WHERE (LOWER(u.email) LIKE ? OR LOWER(u.display_name) LIKE ?) GROUP BY u.id ORDER BY u.created_at DESC LIMIT 200"
      : "SELECT u.id, u.email, u.display_name, u.role, u.daily_limit, u.disabled, u.created_at, u.wallet_address, COUNT(gp.provider_id) AS grants FROM users u LEFT JOIN user_providers gp ON gp.user_id = u.id GROUP BY u.id ORDER BY u.created_at DESC LIMIT 200";
    const rows = await c.env.DB.prepare(sql)
      .bind(...(q ? [`%${q}%`, `%${q}%`] : []))
      .all();
    return c.json({ users: rows.results });
  });

  // 用户信息：登录方式、注册时间、累计用量等（只读，用于信息总览）
  admin.get("/users-info", async (c) => {
    const q = c.req.query("q")?.trim().toLowerCase();
    const where = q ? "WHERE (LOWER(u.email) LIKE ? OR LOWER(u.display_name) LIKE ? OR LOWER(u.wallet_address) LIKE ?)" : "";
    const sql = `
      SELECT u.id, u.email, u.display_name, u.role, u.wallet_address,
             (u.password_hash IS NOT NULL AND u.password_hash <> '') AS has_password,
             (u.google_sub IS NOT NULL AND u.google_sub <> '')       AS has_google,
             (u.apple_sub IS NOT NULL AND u.apple_sub <> '')         AS has_apple,
             u.created_at, u.disabled, u.daily_limit,
             (SELECT COALESCE(SUM(tokens),0)   FROM usage WHERE user_id = u.id) AS total_tokens,
             (SELECT COALESCE(SUM(requests),0) FROM usage WHERE user_id = u.id) AS total_requests,
             (SELECT MAX(day)                  FROM usage WHERE user_id = u.id) AS last_day,
             (SELECT COUNT(*)                  FROM user_providers WHERE user_id = u.id) AS grants
      FROM users u ${where}
      ORDER BY u.created_at DESC LIMIT 200`;
    const rows = await c.env.DB.prepare(sql)
      .bind(...(q ? [`%${q}%`, `%${q}%`, `%${q}%`] : []))
      .all();
    const total = await c.env.DB.prepare("SELECT COUNT(*) AS n FROM users").first<{ n: number }>();
    return c.json({ users: rows.results, total: total?.n ?? 0 });
  });

  admin.patch("/users/:id", async (c) => {
    const id = c.req.param("id");
    const body = await jsonBody<{ role?: string; disabled?: boolean; daily_limit?: number }>(c);
    const user = await c.env.DB.prepare("SELECT id FROM users WHERE id = ?").bind(id).first();
    if (!user) return jsonError(c, 404, "用户不存在");
    if (body.role !== undefined && !["admin", "user", "guest"].includes(body.role))
      return jsonError(c, 400, "role 只能是 admin / user / guest");
    const sets: string[] = [];
    const args: (string | number)[] = [];
    if (body.role !== undefined) (sets.push("role=?"), args.push(body.role));
    if (body.disabled !== undefined) (sets.push("disabled=?"), args.push(body.disabled ? 1 : 0));
    if (body.daily_limit !== undefined) (sets.push("daily_limit=?"), args.push(body.daily_limit));
    if (!sets.length) return jsonError(c, 400, "没有需要更新的字段");
    args.push(id);
    await c.env.DB.prepare(`UPDATE users SET ${sets.join(", ")} WHERE id = ?`).bind(...args).run();
    return c.json({ updated: true });
  });

  // ─────────────────────────── 用户-供应商授权 ───────────────────────────

  admin.post("/users/:id/grants", async (c) => {
    const id = c.req.param("id");
    const body = await jsonBody<{ provider_id?: string; daily_limit?: number | null }>(c);
    if (!body.provider_id) return jsonError(c, 400, "provider_id 不能为空");
    const exists = await c.env.DB.prepare("SELECT 1 AS x FROM user_providers WHERE user_id=? AND provider_id=?")
      .bind(id, body.provider_id)
      .first<{ x: number }>();
    await c.env.DB.prepare(
      "INSERT INTO user_providers (user_id, provider_id, daily_limit, granted_at) VALUES (?,?,?,?) ON CONFLICT(user_id, provider_id) DO UPDATE SET daily_limit = excluded.daily_limit",
    )
      .bind(id, body.provider_id, body.daily_limit ?? null, nowSec())
      .run();
    return c.json({ granted: true, existed: !!exists });
  });

  admin.delete("/users/:id/grants/:providerId", async (c) => {
    await c.env.DB.prepare("DELETE FROM user_providers WHERE user_id=? AND provider_id=?")
      .bind(c.req.param("id"), c.req.param("providerId"))
      .run();
    return c.json({ revoked: true });
  });

  admin.get("/users/:id/grants", async (c) => {
    const rows = await c.env.DB.prepare(
      "SELECT gp.provider_id, gp.daily_limit, gp.granted_at, p.name AS provider_name FROM user_providers gp JOIN providers p ON p.id = gp.provider_id WHERE gp.user_id = ?",
    )
      .bind(c.req.param("id"))
      .all();
    return c.json({ grants: rows.results });
  });

  // ─────────────────────────── 用量查看 ───────────────────────────

  admin.get("/usage", async (c) => {
    const day = c.req.query("day") || utcDay();
    const rows = await c.env.DB.prepare(
      "SELECT usage.*, u.email, u.display_name, p.name AS provider_name FROM usage JOIN users u ON u.id = usage.user_id JOIN providers p ON p.id = usage.provider_id WHERE usage.day = ? ORDER BY usage.tokens DESC LIMIT 500",
    )
      .bind(day)
      .all();
    return c.json({ day, usage: rows.results });
  });

  app.route("/admin", admin);
};
