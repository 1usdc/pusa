// 邀请返利：邀请码 / 绑定关系 / 充值录入 / 返利明细
//
// 口径：被邀请人充值金额 × 返利比例（默认 20%）返给邀请人。
// 系统暂无支付渠道，所以「充值」由后台手动录入订单产生，录入时立即生成返利明细；
// 返利只对绑定之后产生的充值生效（不回填历史充值）。
// 金额单位统一为分（cents），比例为小数（0.2 = 20%），时间统一 unix 秒。

import { Hono } from "hono";
import { newId } from "./jwt";
import { jsonBody, jsonError, requireAdmin, type Bindings, type EnvWithUser, type UserRow } from "./common";

type App = Hono<{ Bindings: Bindings } & EnvWithUser>;

/** 用户展示所需字段 */
interface UserLiteRow {
  id: string;
  email: string | null;
  display_name: string | null;
}

interface ReferralRow {
  id: string;
  inviter_id: string;
  invitee_id: string;
  code: string;
  rate: number;
  created_at: number;
}

interface ReferralListItemRow extends ReferralRow {
  inviter: string | null;
  invitee: string | null;
  recharge_cents: number;
  rebate_cents: number;
}

interface RechargeListItemRow {
  id: string;
  user: string | null;
  amount_cents: number;
  note: string | null;
  created_at: number;
  rebate_cents: number;
}

const nowSec = () => Math.floor(Date.now() / 1000);
const DEFAULT_RATE = 0.2;
/** 邀请码字母表：大写 Base32，排除易混字符 0 / O / 1 / I */
const CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const RATE_KEY = "referral_rate";
const INVITE_LINK_BASE = "https://ain-web.pages.dev/invite";

/** 8 位邀请码 */
function newCode(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(8));
  return [...bytes].map((b) => CODE_ALPHABET[b % CODE_ALPHABET.length]).join("");
}

/** 脱敏展示（绑定成功回传邀请人，避免暴露完整邮箱） */
function maskUser(u: UserLiteRow): string {
  const name = u.display_name?.trim();
  if (name) return name.length <= 1 ? `${name}*` : `${name[0]}***`;
  const email = u.email?.trim();
  if (email?.includes("@")) {
    const [local, domain] = email.split("@");
    return `${local.slice(0, 1)}***@${domain}`;
  }
  return `${u.id.slice(0, 6)}…`;
}

/** 当前返利比例（settings.referral_rate，缺失 / 非法回落 20%） */
async function currentRate(db: D1Database): Promise<number> {
  const row = await db.prepare("SELECT value FROM settings WHERE key = ?").bind(RATE_KEY).first<{ value: string }>();
  const rate = Number(row?.value);
  return Number.isFinite(rate) && rate > 0 && rate <= 1 ? rate : DEFAULT_RATE;
}

/** 惰性生成邀请码（每用户唯一） */
async function ensureCode(db: D1Database, userId: string): Promise<string> {
  const existing = await db.prepare("SELECT code FROM referral_codes WHERE user_id = ?").bind(userId).first<{ code: string }>();
  if (existing) return existing.code;
  for (let i = 0; i < 5; i += 1) {
    try {
      await db.prepare("INSERT INTO referral_codes (user_id, code, created_at) VALUES (?,?,?)").bind(userId, newCode(), nowSec()).run();
      const row = await db.prepare("SELECT code FROM referral_codes WHERE user_id = ?").bind(userId).first<{ code: string }>();
      if (row) return row.code;
    } catch {
      // 极小概率撞码（code UNIQUE）：重新生成；若并发下用户已建码则直接复用
      const again = await db.prepare("SELECT code FROM referral_codes WHERE user_id = ?").bind(userId).first<{ code: string }>();
      if (again) return again.code;
    }
  }
  throw new Error("邀请码生成失败");
}

export const referralRoutes = (app: App) => {
  // ─────────────────────────── 用户侧：邀请码 / 绑定 ───────────────────────────

  const invite = new Hono<{ Bindings: Bindings } & EnvWithUser>();

  // 我的邀请信息：邀请码（惰性生成）+ 链接 + 当前比例 + 邀请人数 + 返利汇总
  invite.get("/me", async (c) => {
    const user = c.get("user") as UserRow;
    const code = await ensureCode(c.env.DB, user.id);
    const invited = await c.env.DB.prepare("SELECT COUNT(*) AS n FROM referrals WHERE inviter_id = ?")
      .bind(user.id)
      .first<{ n: number }>();
    const sums = await c.env.DB.prepare(
      "SELECT COALESCE(SUM(amount_cents),0) AS total, COALESCE(SUM(CASE WHEN status = 'settled' THEN amount_cents ELSE 0 END),0) AS settled FROM referral_rebates WHERE inviter_id = ?",
    )
      .bind(user.id)
      .first<{ total: number; settled: number }>();
    const total = sums?.total ?? 0;
    const settled = sums?.settled ?? 0;
    return c.json({
      code,
      link: `${INVITE_LINK_BASE}/${code}`,
      rate: await currentRate(c.env.DB),
      invited: invited?.n ?? 0,
      total_amount_cents: total,
      pending_amount_cents: total - settled,
      settled_amount_cents: settled,
    });
  });

  // 绑定邀请人（被邀请人只能绑定一次，不能绑定自己）
  invite.post("/bind", async (c) => {
    const user = c.get("user") as UserRow;
    const body = await jsonBody<{ code?: string }>(c);
    const code = body.code?.trim().toUpperCase() ?? "";
    if (!code) return jsonError(c, 400, "邀请码不能为空");

    const owner = await c.env.DB.prepare("SELECT user_id FROM referral_codes WHERE code = ?").bind(code).first<{ user_id: string }>();
    if (!owner) return jsonError(c, 404, "邀请码不存在");
    if (owner.user_id === user.id) return jsonError(c, 400, "不能绑定自己的邀请码");

    const bound = await c.env.DB.prepare("SELECT id FROM referrals WHERE invitee_id = ?").bind(user.id).first<{ id: string }>();
    if (bound) return jsonError(c, 409, "已绑定过邀请关系，不能重复绑定");

    const inviter = await c.env.DB.prepare("SELECT id, email, display_name FROM users WHERE id = ?")
      .bind(owner.user_id)
      .first<UserLiteRow>();
    if (!inviter) return jsonError(c, 404, "邀请人不存在");

    await c.env.DB.prepare("INSERT INTO referrals (id, inviter_id, invitee_id, code, rate, created_at) VALUES (?,?,?,?,?,?)")
      .bind(newId(), inviter.id, user.id, code, await currentRate(c.env.DB), nowSec())
      .run();
    return c.json({ ok: true, inviter: maskUser(inviter) });
  });

  app.route("/invite", invite);

  // ─────────────────────────── 管理端：返利配置 / 邀请关系 / 充值 ───────────────────────────

  const admin = new Hono<{ Bindings: Bindings } & EnvWithUser>();
  admin.use("*", requireAdmin); // 后台路由额外要求 role=admin

  // 返利总览：比例 + 汇总 + 邀请关系（最多 200 条，按绑定时间倒序）
  admin.get("/referrals", async (c) => {
    const rows = await c.env.DB.prepare(
      `SELECT r.id, r.inviter_id, r.invitee_id, r.code, r.rate, r.created_at,
              (SELECT COALESCE(NULLIF(u.display_name,''), u.email, substr(u.id,1,8)) FROM users u WHERE u.id = r.inviter_id) AS inviter,
              (SELECT COALESCE(NULLIF(u.display_name,''), u.email, substr(u.id,1,8)) FROM users u WHERE u.id = r.invitee_id) AS invitee,
              (SELECT COALESCE(SUM(rb.base_cents),0)   FROM referral_rebates rb WHERE rb.referral_id = r.id) AS recharge_cents,
              (SELECT COALESCE(SUM(rb.amount_cents),0) FROM referral_rebates rb WHERE rb.referral_id = r.id) AS rebate_cents
       FROM referrals r ORDER BY r.created_at DESC LIMIT 200`,
    ).all<ReferralListItemRow>();

    const invites = await c.env.DB.prepare("SELECT COUNT(*) AS n FROM referrals").first<{ n: number }>();
    const sums = await c.env.DB.prepare(
      "SELECT COALESCE(SUM(base_cents),0) AS recharge, COALESCE(SUM(amount_cents),0) AS total, COALESCE(SUM(CASE WHEN status = 'settled' THEN amount_cents ELSE 0 END),0) AS settled FROM referral_rebates",
    ).first<{ recharge: number; total: number; settled: number }>();
    const rebateTotal = sums?.total ?? 0;
    const settled = sums?.settled ?? 0;

    // 待结算明细 id（供后台「标记已结算」按钮使用）
    const pending = await c.env.DB.prepare("SELECT id, referral_id FROM referral_rebates WHERE status = 'pending'")
      .all<{ id: string; referral_id: string }>();
    const pendingByReferral = new Map<string, string[]>();
    for (const p of pending.results) {
      const list = pendingByReferral.get(p.referral_id) ?? [];
      list.push(p.id);
      pendingByReferral.set(p.referral_id, list);
    }

    return c.json({
      rate: await currentRate(c.env.DB),
      summary: {
        invites: invites?.n ?? 0,
        recharge_total_cents: sums?.recharge ?? 0,
        rebate_total_cents: rebateTotal,
        pending_cents: rebateTotal - settled,
        settled_cents: settled,
      },
      items: rows.results.map((r) => ({
        id: r.id,
        invitee: r.invitee ?? r.invitee_id.slice(0, 8),
        inviter: r.inviter ?? r.inviter_id.slice(0, 8),
        code: r.code,
        rate: r.rate,
        bound_at: r.created_at,
        recharge_cents: r.recharge_cents,
        rebate_cents: r.rebate_cents,
        pending_rebate_ids: pendingByReferral.get(r.id) ?? [],
      })),
    });
  });

  // 修改返利比例（只影响之后新生成的返利明细，已有明细保留快照）
  admin.patch("/referrals/settings", async (c) => {
    const body = await jsonBody<{ rate?: number }>(c);
    const rate = Number(body.rate);
    if (!Number.isFinite(rate) || rate < 0.01 || rate > 1)
      return jsonError(c, 400, "rate 需为 0.01~1 的数字（如 0.2 表示 20%）");
    await c.env.DB.prepare(
      "INSERT INTO settings (key, value, updated_at) VALUES (?,?,?) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
    )
      .bind(RATE_KEY, String(rate), nowSec())
      .run();
    return c.json({ ok: true, rate });
  });

  // 手动录入充值订单；被邀请人充值立即按绑定时的比例快照生成返利明细
  admin.post("/recharges", async (c) => {
    const body = await jsonBody<{ user_id?: string; email?: string; amount_cents?: number; note?: string }>(c);
    const amount = Math.round(Number(body.amount_cents));
    if (!Number.isFinite(amount) || amount <= 0) return jsonError(c, 400, "amount_cents 需为正整数（单位：分）");
    const userId = body.user_id?.trim();
    const email = body.email?.trim().toLowerCase();
    if (!userId && !email) return jsonError(c, 400, "请提供 user_id 或 email");

    const target = userId
      ? await c.env.DB.prepare("SELECT id, email, display_name FROM users WHERE id = ?").bind(userId).first<UserLiteRow>()
      : await c.env.DB.prepare("SELECT id, email, display_name FROM users WHERE LOWER(email) = ?").bind(email).first<UserLiteRow>();
    if (!target) return jsonError(c, 404, "用户不存在");

    const rechargeId = newId();
    const ts = nowSec();
    await c.env.DB.prepare("INSERT INTO recharges (id, user_id, amount_cents, currency, note, created_at) VALUES (?,?,?,?,?,?)")
      .bind(rechargeId, target.id, amount, "CNY", body.note?.trim() || null, ts)
      .run();

    const referral = await c.env.DB.prepare("SELECT id, inviter_id, invitee_id, rate FROM referrals WHERE invitee_id = ?")
      .bind(target.id)
      .first<ReferralRow>();
    let rebateCents = 0;
    if (referral) {
      rebateCents = Math.round(amount * referral.rate);
      await c.env.DB.prepare(
        "INSERT INTO referral_rebates (id, referral_id, recharge_id, inviter_id, invitee_id, base_cents, rate, amount_cents, status, created_at) VALUES (?,?,?,?,?,?,?,?,'pending',?)",
      )
        .bind(newId(), referral.id, rechargeId, referral.inviter_id, referral.invitee_id, amount, referral.rate, rebateCents, ts)
        .run();
    }
    return c.json({ ok: true, recharge_id: rechargeId, rebate_cents: rebateCents });
  });

  // 最近充值记录（50 条）
  admin.get("/recharges", async (c) => {
    const rows = await c.env.DB.prepare(
      `SELECT rc.id, rc.amount_cents, rc.note, rc.created_at,
              COALESCE(NULLIF(u.display_name,''), u.email, substr(u.id,1,8)) AS user,
              (SELECT COALESCE(SUM(rb.amount_cents),0) FROM referral_rebates rb WHERE rb.recharge_id = rc.id) AS rebate_cents
       FROM recharges rc LEFT JOIN users u ON u.id = rc.user_id
       ORDER BY rc.created_at DESC LIMIT 50`,
    ).all<RechargeListItemRow>();
    return c.json({ items: rows.results });
  });

  // 标记返利明细已结算
  admin.post("/referrals/rebates/:id/settle", async (c) => {
    const id = c.req.param("id");
    const row = await c.env.DB.prepare("SELECT id, status FROM referral_rebates WHERE id = ?").bind(id).first<{ id: string; status: string }>();
    if (!row) return jsonError(c, 404, "返利明细不存在");
    if (row.status === "settled") return c.json({ ok: true });
    await c.env.DB.prepare("UPDATE referral_rebates SET status = 'settled', settled_at = ? WHERE id = ?")
      .bind(nowSec(), id)
      .run();
    return c.json({ ok: true });
  });

  app.route("/admin", admin);
};
