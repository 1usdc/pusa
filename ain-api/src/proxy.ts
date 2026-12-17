// AI 中转代理：校验用户权限与配额后，将 OpenAI 兼容请求转发到已授权的供应商中转站。
// 支持 SSE 流式透传，并统计 token 用量写入 usage 表。

import { Hono } from "hono";
import { requireAuth, jsonBody, jsonError, utcDay, type Bindings, type EnvWithUser, type UserRow } from "./common";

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
  key_cooldown_until?: number;
}

interface KeyCandidate {
  id: string | null; // null = 主 Key（providers.api_key）
  api_key: string;
  cooldown_until: number;
}

/** 触发换 Key 重试的上游状态码：密钥无效 / 无权限 / 欠费 / 限流 */
const RETRYABLE_STATUS = new Set([401, 402, 403, 429]);
/** 失败 Key 的冷却时长（秒），冷却期内优先跳过 */
const KEY_COOLDOWN_SEC = 60;
/** 默认兜底模型：上游分组缺失（NO_AVAILABLE_API_KEY_GROUP）时改用它 */
const FALLBACK_MODEL = "claude-sonnet-5-5";
/** 与网页端共用的真实行情接口 */
const MARKET_URL = "https://ain-web.pages.dev/api/market";
/** 命中价格/行情类提问时，注入实时行情快照作为系统上下文 */
const MARKET_INTENT =
  /(比特币|btc|以太坊|eth|行情|价格|报价|股价|涨跌|美元指数|英伟达|nvidia|nvda|qqq|纳斯达克|加密)/i;

interface GrantRow {
  provider_id: string;
  daily_limit: number | null;
}

const nowSec = () => Math.floor(Date.now() / 1000);

/** 用户可用（已授权或公开，且启用）的供应商列表，按优先级排序 */
async function allowedProviders(db: D1Database, userId: string): Promise<(ProviderRow & { grantLimit: number | null })[]> {
  const grants = await db
    .prepare(
      "SELECT gp.provider_id, gp.daily_limit FROM user_providers gp JOIN providers p ON p.id = gp.provider_id WHERE gp.user_id = ? AND p.enabled = 1 ORDER BY p.priority, p.created_at",
    )
    .bind(userId)
    .all<GrantRow>();
  const out: (ProviderRow & { grantLimit: number | null })[] = [];
  const seen = new Set<string>();
  for (const g of grants.results) {
    const p = await db.prepare("SELECT * FROM providers WHERE id = ? AND enabled = 1").bind(g.provider_id).first<ProviderRow>();
    if (p) {
      seen.add(p.id);
      out.push({ ...p, grantLimit: g.daily_limit });
    }
  }
  // 公开供应商：所有用户（含访客）默认可用，用用户级配额（grantLimit=null）
  const pubs = await db
    .prepare("SELECT * FROM providers WHERE enabled = 1 AND is_public = 1 ORDER BY priority, created_at")
    .all<ProviderRow>();
  for (const p of pubs.results) {
    if (!seen.has(p.id)) out.push({ ...p, grantLimit: null });
  }
  return out;
}

/** 当日已用 token 数（一次查询覆盖多个供应商） */
async function usedToday(db: D1Database, userId: string, providerIds: string[]): Promise<number> {
  if (!providerIds.length) return 0;
  const placeholders = providerIds.map(() => "?").join(",");
  const row = await db
    .prepare(`SELECT COALESCE(SUM(tokens),0) AS t FROM usage WHERE user_id=? AND day=? AND provider_id IN (${placeholders})`)
    .bind(userId, utcDay(), ...providerIds)
    .first<{ t: number }>();
  return row?.t ?? 0;
}

/** 记录用量 */
async function recordUsage(db: D1Database, userId: string, providerId: string, tokens: number) {
  await db
    .prepare(
      "INSERT INTO usage (user_id, provider_id, day, tokens, requests) VALUES (?,?,?,?,1) ON CONFLICT(user_id, provider_id, day) DO UPDATE SET tokens = tokens + ?, requests = requests + 1",
    )
    .bind(userId, providerId, utcDay(), tokens, tokens)
    .run();
}

/** 从 SSE 流中提取最终的 total_tokens（OpenAI 兼容：最后 chunk 带 usage） */
async function tallyStreamTokens(stream: ReadableStream<Uint8Array>): Promise<number> {
  const reader = stream.getReader();
  const dec = new TextDecoder();
  let tail = "";
  let last = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    tail = (tail + dec.decode(value, { stream: true })).slice(-4096); // 只留尾部窗口
    for (const m of tail.matchAll(/"total_tokens"\s*:\s*(\d+)/g)) last = Number(m[1]);
  }
  return last;
}

// ─────────────────────────── 多 API Key 轮换 ───────────────────────────

/** 该供应商参与轮换的所有 Key：主 Key + provider_keys 里启用的 Key */
async function providerKeys(db: D1Database, p: ProviderRow): Promise<KeyCandidate[]> {
  const extra = await db
    .prepare("SELECT id, api_key, cooldown_until FROM provider_keys WHERE provider_id = ? AND enabled = 1 ORDER BY created_at")
    .bind(p.id)
    .all<{ id: string; api_key: string; cooldown_until: number }>();
  const list: KeyCandidate[] = [];
  if (p.api_key) list.push({ id: null, api_key: p.api_key, cooldown_until: p.key_cooldown_until ?? 0 });
  for (const k of extra.results) list.push({ id: k.id, api_key: k.api_key, cooldown_until: k.cooldown_until });
  return list;
}

/**
 * 按轮换游标排序后的候选 Key：
 * 优先使用未冷却的 Key（游标轮转起点，避免总是打同一个）；全部冷却时才回退到冷却中的。
 */
async function orderedKeys(db: D1Database, p: ProviderRow): Promise<KeyCandidate[]> {
  const keys = await providerKeys(db, p);
  if (!keys.length) return [];
  const now = nowSec();
  const usable = keys.filter((k) => k.cooldown_until <= now);
  const pool = usable.length ? usable : keys;
  await db.prepare("UPDATE providers SET key_cursor = key_cursor + 1 WHERE id = ?").bind(p.id).run();
  const cur = await db.prepare("SELECT key_cursor FROM providers WHERE id = ?").bind(p.id).first<{ key_cursor: number }>();
  const start = (cur?.key_cursor ?? 0) % pool.length;
  return [...pool.slice(start), ...pool.slice(0, start)];
}

/** 标记 Key 失败：进入冷却，后续请求优先跳过 */
async function markKeyFailed(db: D1Database, providerId: string, key: KeyCandidate) {
  const until = nowSec() + KEY_COOLDOWN_SEC;
  if (key.id === null) {
    await db.prepare("UPDATE providers SET key_cooldown_until = ? WHERE id = ?").bind(until, providerId).run();
  } else {
    await db.prepare("UPDATE provider_keys SET cooldown_until = ?, fail_count = fail_count + 1 WHERE id = ?")
      .bind(until, key.id)
      .run();
  }
}

/** Key 请求成功：清除冷却与失败计数 */
async function markKeyOk(db: D1Database, providerId: string, key: KeyCandidate) {
  if (key.cooldown_until <= 0) return;
  if (key.id === null) {
    await db.prepare("UPDATE providers SET key_cooldown_until = 0 WHERE id = ?").bind(providerId).run();
  } else {
    await db.prepare("UPDATE provider_keys SET cooldown_until = 0, fail_count = 0 WHERE id = ?").bind(key.id).run();
  }
}

// ─────────────────────────── Anthropic ↔ OpenAI 格式转换 ───────────────────────────

interface ChatMessage { role: string; content: unknown }

/** 取最后一条用户消息的纯文本（content 可能是字符串或多模态数组） */
function lastUserText(messages: unknown): string {
  if (!Array.isArray(messages)) return "";
  for (let i = messages.length - 1; i >= 0; i -= 1) {
    const m = messages[i] as ChatMessage;
    if (!m || m.role !== "user") continue;
    if (typeof m.content === "string") return m.content;
    if (Array.isArray(m.content)) {
      return m.content
        .filter((p) => p && (p as { type?: string }).type === "text")
        .map((p) => String((p as { text?: string }).text ?? ""))
        .join(" ");
    }
  }
  return "";
}

/** 拉取真实行情并拼成系统提示；失败时返回 null（不阻塞对话） */
async function marketContext(): Promise<string | null> {
  try {
    const resp = await fetch(MARKET_URL, {
      headers: { accept: "application/json" },
      signal: AbortSignal.timeout(5000),
    });
    if (!resp.ok) return null;
    const data = (await resp.json()) as {
      updatedAt?: string;
      source?: string;
      delayed?: boolean;
      assets?: { symbol: string; name: string; price: number; changePct: number }[];
    };
    const assets = data.assets ?? [];
    if (!assets.length) return null;
    const rows = assets
      .map((a) => `${a.symbol}（${a.name}）：${a.price} USD，24 小时涨跌幅 ${Number(a.changePct).toFixed(2)}%`)
      .join("\n");
    return (
      `以下是刚刚获取的真实行情快照（${data.delayed ? "延迟行情" : "实时行情"}，更新时间 ${data.updatedAt ?? "未知"}，来源 ${data.source ?? "公开行情源"}）：\n` +
      `${rows}\n` +
      "回答价格、行情类问题时请直接引用以上数据，并说明是延迟行情；不要编造未提供的历史数据或指标。"
    );
  } catch {
    return null;
  }
}

/** OpenAI 请求体 → Anthropic /messages 请求体（system 独立、max_tokens 必填） */
function toAnthropicRequest(body: { model?: string; stream?: boolean; messages?: unknown; max_tokens?: number }) {
  const messages: ChatMessage[] = [];
  let system = "";
  for (const m of body.messages as ChatMessage[]) {
    if (m.role === "system") system += (system ? "\n" : "") + String(m.content ?? "");
    else messages.push({ role: m.role, content: m.content });
  }
  return {
    model: body.model,
    messages,
    ...(system ? { system } : {}),
    max_tokens: body.max_tokens ?? 4096,
    stream: !!body.stream,
  };
}

/** Anthropic 非流式响应 → OpenAI chat.completion */
function anthropicToOpenAI(ar: Record<string, unknown>, model: string) {
  const blocks = (ar.content as { type?: string; text?: string }[] | undefined) ?? [];
  const text = blocks.filter((b) => b.type === "text").map((b) => b.text ?? "").join("");
  const u = (ar.usage as { input_tokens?: number; output_tokens?: number } | undefined) ?? {};
  const prompt = u.input_tokens ?? 0;
  const completion = u.output_tokens ?? 0;
  return {
    id: ar.id,
    object: "chat.completion",
    created: nowSec(),
    model,
    choices: [
      {
        index: 0,
        message: { role: "assistant", content: text },
        finish_reason: ar.stop_reason === "max_tokens" ? "length" : "stop",
      },
    ],
    usage: { prompt_tokens: prompt, completion_tokens: completion, total_tokens: prompt + completion },
  };
}

/** Anthropic SSE 流 → OpenAI SSE 流（text_delta 转 delta.content；message_stop 补 usage + [DONE]） */
function anthropicSseToOpenAI(stream: ReadableStream<Uint8Array>, model: string): ReadableStream<Uint8Array> {
  const reader = stream.getReader();
  const dec = new TextDecoder();
  const enc = new TextEncoder();
  const id = "chatcmpl-" + crypto.randomUUID().replace(/-/g, "").slice(0, 24);
  const created = nowSec();
  let buffer = "";
  let outputTokens = 0;
  const chunk = (delta: Record<string, unknown>, finish: string | null = null, usage?: Record<string, unknown>) =>
    `data: ${JSON.stringify({ id, object: "chat.completion.chunk", created, model, choices: [{ index: 0, delta, finish_reason: finish }], ...(usage ? { usage } : {}) })}\n\n`;

  return new ReadableStream<Uint8Array>({
    async pull(controller) {
      for (;;) {
        const { done, value } = await reader.read();
        if (done) {
          controller.close();
          return;
        }
        buffer += dec.decode(value, { stream: true });
        const events = buffer.split("\n\n");
        buffer = events.pop() ?? "";
        for (const evt of events) {
          for (const line of evt.split("\n")) {
            if (!line.startsWith("data:")) continue;
            let msg: { type?: string; delta?: { type?: string; text?: string }; usage?: { output_tokens?: number } };
            try {
              msg = JSON.parse(line.slice(5).trim());
            } catch {
              continue;
            }
            if (msg.type === "content_block_delta" && msg.delta?.type === "text_delta") {
              controller.enqueue(enc.encode(chunk({ content: msg.delta.text })));
            } else if (msg.type === "message_delta") {
              outputTokens = msg.usage?.output_tokens ?? outputTokens;
            } else if (msg.type === "message_stop") {
              controller.enqueue(
                enc.encode(chunk({}, "stop", { prompt_tokens: 0, completion_tokens: outputTokens, total_tokens: outputTokens })),
              );
              controller.enqueue(enc.encode("data: [DONE]\n\n"));
            }
          }
        }
      }
    },
  });
}

export const proxyRoutes = (app: App) => {
  const v1 = new Hono<{ Bindings: Bindings } & EnvWithUser>();
  v1.use("*", requireAuth); // 所有 /v1 路由需要登录

  // 当前用户信息 + 授权 + 今日用量
  v1.get("/me", async (c) => {
    const user = c.get("user") as UserRow;
    const providers = await allowedProviders(c.env.DB, user.id);
    const used = await usedToday(c.env.DB, user.id, providers.map((p) => p.id));
    return c.json({
      user: { id: user.id, email: user.email, display_name: user.display_name, role: user.role, daily_limit: user.daily_limit },
      providers: providers.map((p) => ({ id: p.id, name: p.name, daily_limit: p.grantLimit })),
      used_today: used,
      day: utcDay(),
    });
  });

  // 可用模型 = 所有已授权供应商模型合集
  v1.get("/models", async (c) => {
    const user = c.get("user") as UserRow;
    const providers = await allowedProviders(c.env.DB, user.id);
    const seen = new Set<string>();
    const data: { id: string; owned_by: string }[] = [];
    for (const p of providers) {
      for (const m of JSON.parse(p.models) as string[]) {
        if (!seen.has(m)) (seen.add(m), data.push({ id: m, owned_by: p.name }));
      }
    }
    return c.json({ object: "list", data });
  });

  // OpenAI 兼容转发主入口
  v1.post("/chat/completions", async (c) => {
    const user = c.get("user") as UserRow;
    const body = await jsonBody<{ model?: string; stream?: boolean; messages?: unknown }>(c);
    if (!body?.model || !Array.isArray(body.messages)) return jsonError(c, 400, "缺少 model 或 messages");

    const providers = await allowedProviders(c.env.DB, user.id);
    if (!providers.length) return jsonError(c, 403, "尚未开通任何 AI 供应商权限，请联系管理员");

    // 选支持该模型的供应商；旧客户端保存的模型已下线时回落到默认模型
    let target = providers.find((p) => (JSON.parse(p.models) as string[]).includes(body.model!));
    let model = body.model!;
    if (!target) {
      target = providers.find((p) => (JSON.parse(p.models) as string[]).includes(FALLBACK_MODEL));
      if (!target) return jsonError(c, 403, `模型 ${body.model} 不在已授权范围内`);
      model = FALLBACK_MODEL;
    }

    const modelSet = new Set(JSON.parse(target.models) as string[]);
    if (!modelSet.has(model)) {
      if (!modelSet.has(FALLBACK_MODEL)) return jsonError(c, 403, `模型 ${model} 不在已授权范围内`);
      model = FALLBACK_MODEL;
    }

    // 价格/行情类提问：把真实行情作为系统上下文注入，保证回答引用真实价格
    let outbound: { model?: string; stream?: boolean; messages?: unknown; max_tokens?: number } = body;
    if (MARKET_INTENT.test(lastUserText(body.messages))) {
      const ctx = await marketContext();
      if (ctx) {
        outbound = {
          ...body,
          messages: [{ role: "system", content: ctx }, ...(body.messages as ChatMessage[])],
        };
      }
    }

    // 配额检查（供应商级限额优先，否则用户级）
    const limit = target.grantLimit ?? user.daily_limit;
    const used = await usedToday(c.env.DB, user.id, [target.id]);
    if (limit > 0 && used >= limit) return jsonError(c, 429, `今日配额已用完（${used}/${limit} tokens），请明天再试或联系管理员`);

    // 转发到中转站（按供应商 API 格式）；多 Key 时按轮换游标依次尝试
    const isAnthropic = target.api_format === "anthropic";
    const baseUrl = target.base_url.replace(/\/+$/, "");
    const url = isAnthropic ? `${baseUrl}/messages` : `${baseUrl}/chat/completions`;
    const headersFor = (key: string): Record<string, string> =>
      isAnthropic
        ? { "Content-Type": "application/json", "x-api-key": key, "anthropic-version": "2023-06-01" }
        : { "Content-Type": "application/json", Authorization: `Bearer ${key}` };
    /** 用指定模型发起一次上游请求（模型兜底时需要重建请求体） */
    const sendWith = (key: KeyCandidate, useModel: string) => {
      const payload = { ...outbound, model: useModel };
      return fetch(url, {
        method: "POST",
        headers: headersFor(key.api_key),
        body: JSON.stringify(isAnthropic ? toAnthropicRequest(payload) : payload),
      });
    };

    const keys = await orderedKeys(c.env.DB, target);
    if (!keys.length) return jsonError(c, 503, `供应商「${target.name}」未配置 API Key`);

    let upstream: Response | null = null;
    let usedKey = "";
    let lastStatus = 502;
    let lastBody = "";
    for (const key of keys) {
      try {
        let resp = await sendWith(key, model);
        if (!resp.ok && resp.status === 503 && model !== FALLBACK_MODEL) {
          const text = await resp.text();
          // 上游分组缺失（模型不可用）时，改用默认模型重试一次
          if (text.includes("NO_AVAILABLE_API_KEY_GROUP")) {
            resp = await sendWith(key, FALLBACK_MODEL);
            if (resp.ok) model = FALLBACK_MODEL;
            else lastStatus = resp.status;
            lastBody = resp.ok ? "" : await resp.text();
          } else {
            lastStatus = resp.status;
            lastBody = text;
          }
        }
        if (resp.ok) {
          upstream = resp;
          usedKey = key.api_key.slice(0, 6) + "…";
          c.executionCtx.waitUntil(markKeyOk(c.env.DB, target.id, key));
          break;
        }
        if (!lastBody) lastBody = await resp.text();
        lastStatus = resp.status;
        if (RETRYABLE_STATUS.has(resp.status)) {
          // Key 失效 / 限流 / 欠费：冷却该 Key 并换下一个
          await markKeyFailed(c.env.DB, target.id, key);
          continue;
        }
        // 与 Key 无关的上游错误：原样返回，不再换 Key
        return c.newResponse(lastBody, resp.status as 400, {
          "Content-Type": resp.headers.get("content-type") ?? "application/json",
        });
      } catch {
        lastStatus = 502;
        lastBody = JSON.stringify({ error: { message: `供应商「${target.name}」不可达（上游连接失败）`, type: "ain_error" } });
        await markKeyFailed(c.env.DB, target.id, key);
        continue;
      }
    }

    if (!upstream) {
      // 所有 Key 都失败：返回最后一次上游错误（无则 502）
      return c.newResponse(lastBody, lastStatus as 400, { "Content-Type": "application/json" });
    }

    const contentType = upstream.headers.get("content-type") ?? "";
    if (body.stream && contentType.includes("text/event-stream")) {
      // 流式：Anthropic 先转 OpenAI SSE 格式；一份给客户端，一份统计 tokens
      const sse = isAnthropic ? anthropicSseToOpenAI(upstream.body!, model) : upstream.body!;
      const [client, counter] = sse.tee();
      c.executionCtx.waitUntil(
        tallyStreamTokens(counter).then((t) =>
          recordUsage(c.env.DB, user.id, target.id, t || Math.ceil(Number(c.req.header("content-length") ?? 0) / 4)),
        ),
      );
      return new Response(client, {
        headers: {
          "Content-Type": "text/event-stream",
          "Cache-Control": "no-cache",
          "X-Ain-Provider": target.name,
          "X-Ain-Key": usedKey,
          "X-Ain-Used-Today": String(used),
          "X-Ain-Daily-Limit": String(limit),
        },
      });
    }

    // 非流式：Anthropic 响应先转 OpenAI 格式；统计 usage.total_tokens
    const json = isAnthropic
      ? anthropicToOpenAI(await upstream.json<Record<string, unknown>>(), model)
      : await upstream.json<Record<string, unknown>>();
    const usage = (json.usage as { total_tokens?: number } | undefined)?.total_tokens ?? 0;
    c.executionCtx.waitUntil(recordUsage(c.env.DB, user.id, target.id, usage));
    c.header("X-Ain-Provider", target.name);
    c.header("X-Ain-Key", usedKey);
    c.header("X-Ain-Used-Today", String(used));
    c.header("X-Ain-Daily-Limit", String(limit));
    return c.json(json);
  });

  app.route("/v1", v1);
};
