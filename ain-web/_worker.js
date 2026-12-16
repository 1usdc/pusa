// AI-N 网页端 —— Cloudflare Pages 高级模式 Worker
//
// 职责：
//   1. /api/chat：前端聊天接口（页面内 fetch('/api/chat')），服务端以访客身份
//      调用 ain-api 的 /v1/chat/completions，返回 { answer }。
//   2. 其余路径交给静态资源（env.ASSETS）：index.html 及页面自带资源。
//
// 访客 JWT 在 isolate 内存缓存 30 分钟，避免每次请求都新建访客账号。

const API = 'https://ain-api.17ai.workers.dev';
const TOKEN_TTL_MS = 30 * 60 * 1000;

let cached = { token: '', expires: 0 };

const json = (obj, status = 200) =>
  new Response(JSON.stringify(obj), {
    status,
    headers: { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' },
  });

/** 访客免登录拿 JWT（服务端缓存复用） */
async function guestToken() {
  if (cached.token && Date.now() < cached.expires) return cached.token;
  const r = await fetch(`${API}/auth/guest`, { method: 'POST' });
  if (!r.ok) throw new Error(`访客登录失败（${r.status}）`);
  const j = await r.json();
  cached = { token: j.token, expires: Date.now() + TOKEN_TTL_MS };
  return j.token;
}

/** 取当前访客可用的第一个模型（来自已授权 + 公开供应商） */
async function pickModel(token) {
  const r = await fetch(`${API}/v1/models`, { headers: { Authorization: `Bearer ${token}` } });
  if (!r.ok) return null;
  const j = await r.json();
  return j?.data?.[0]?.id ?? null;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);

    if (url.pathname === '/api/chat') {
      if (request.method !== 'POST') return json({ error: '只支持 POST' }, 405);
      try {
        const body = await request.json();
        const messages = Array.isArray(body.messages) ? body.messages : [];
        if (!messages.length) return json({ error: 'messages 不能为空' }, 400);

        const token = await guestToken();
        const model = env.AIN_MODEL || (await pickModel(token));
        if (!model) return json({ error: '当前没有可用的 AI 模型，请在管理后台添加并公开供应商' }, 503);

        const upstream = await fetch(`${API}/v1/chat/completions`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token}` },
          body: JSON.stringify({ model, messages, stream: false }),
        });

        if (!upstream.ok) {
          if (upstream.status === 401) cached = { token: '', expires: 0 }; // token 失效，下次重取
          const detail = (await upstream.text()).slice(0, 300);
          return json({ error: `模型服务返回 ${upstream.status}`, detail }, 502);
        }

        const data = await upstream.json();
        const answer = data?.choices?.[0]?.message?.content ?? '';
        if (!answer.trim()) return json({ error: '模型返回了空内容' }, 502);
        return json({ answer });
      } catch (e) {
        return json({ error: String((e && e.message) || e) }, 500);
      }
    }

    // 其余请求交给静态资源
    return env.ASSETS.fetch(request);
  },
};
