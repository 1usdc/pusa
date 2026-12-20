// AI-N 网页端 —— Cloudflare Pages 高级模式 Worker
//
// 职责：
//   1. /api/chat：前端聊天接口（页面内 fetch('/api/chat')），服务端以访客身份
//      调用 ain-api 的 /v1/chat/completions，返回 { answer }。
//   2. /api/market：全球市场真实行情聚合（Binance / 腾讯财经 / 新浪财经），60 秒缓存。
//   3. 其余路径交给静态资源（env.ASSETS）：index.html 及页面自带资源。
//
// 访客 JWT 在 isolate 内存缓存 30 分钟，避免每次请求都新建访客账号。

const API = 'https://ain-api.17ai.workers.dev';
const TOKEN_TTL_MS = 30 * 60 * 1000;
const MARKET_TTL_MS = 60 * 1000;

let cached = { token: '', expires: 0 };
// 行情缓存：同一个 isolate 内 60 秒内复用，降低上游压力。
let marketCache = { at: 0, data: null };

const json = (obj, status = 200) =>
  new Response(JSON.stringify(obj), {
    status,
    headers: { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' },
  });

// —— 市场行情 ——

// 加密货币优先 Binance；部分区域 Cloudflare 出口会被 403，
// 依次回退 Kraken / Coinbase / Bitstamp，保证至少一个来源可用。
const CRYPTO = [
  { symbol: 'BTC', name: 'Bitcoin · USDT', category: '币圈', quote: 'BTCUSDT', pair: 'BTC-USD' },
  { symbol: 'ETH', name: 'Ethereum · USDT', category: '币圈', quote: 'ETHUSDT', pair: 'ETH-USD' },
];

/** Binance 24 小时行情 */
async function loadCryptoBinance() {
  const out = [];
  const symbols = encodeURIComponent(JSON.stringify(CRYPTO.map((c) => c.quote)));
  const r = await fetch(`https://api.binance.com/api/v3/ticker/24hr?symbols=${symbols}`);
  if (!r.ok) throw new Error(`binance ${r.status}`);
  const list = await r.json();
  for (const c of CRYPTO) {
    const row = Array.isArray(list) ? list.find((x) => x.symbol === c.quote) : null;
    if (!row) continue;
    out.push({
      symbol: c.symbol,
      name: c.name,
      category: c.category,
      price: Number(row.lastPrice),
      change: Number(row.priceChange),
      changePct: Number(row.priceChangePercent),
      currency: 'USD',
    });
  }
  if (!out.length) throw new Error('binance 无数据');
  return out;
}

/** Kraken：最新价与今开，涨跌幅按今开计算 */
async function loadCryptoKraken() {
  const out = [];
  for (const c of CRYPTO) {
    const pair = c.symbol === 'BTC' ? 'XBTUSD' : 'ETHUSD';
    const r = await fetch(`https://api.kraken.com/0/public/Ticker?pair=${pair}`);
    if (!r.ok) throw new Error(`kraken ${r.status}`);
    const j = await r.json();
    const row = j && j.result && Object.values(j.result)[0];
    if (!row || !Array.isArray(row.c)) continue;
    const price = Number(row.c[0]);
    const open = Number(row.o);
    if (!Number.isFinite(price) || !Number.isFinite(open) || open <= 0) continue;
    const change = price - open;
    out.push({
      symbol: c.symbol,
      name: c.name,
      category: c.category,
      price,
      change,
      changePct: (change / open) * 100,
      currency: 'USD',
    });
  }
  if (!out.length) throw new Error('kraken 无数据');
  return out;
}

/** Coinbase Exchange：最近成交价与今开 */
async function loadCryptoCoinbase() {
  const out = [];
  for (const c of CRYPTO) {
    const r = await fetch(`https://api.exchange.coinbase.com/products/${c.pair}/stats`);
    if (!r.ok) throw new Error(`coinbase ${r.status}`);
    const j = await r.json();
    const price = Number(j.last);
    const open = Number(j.open);
    if (!Number.isFinite(price) || !Number.isFinite(open) || open <= 0) continue;
    const change = price - open;
    out.push({
      symbol: c.symbol,
      name: c.name,
      category: c.category,
      price,
      change,
      changePct: (change / open) * 100,
      currency: 'USD',
    });
  }
  if (!out.length) throw new Error('coinbase 无数据');
  return out;
}

/** Bitstamp：最新价与今开 */
async function loadCryptoBitstamp() {
  const out = [];
  for (const c of CRYPTO) {
    const pair = c.symbol === 'BTC' ? 'btcusd' : 'ethusd';
    const r = await fetch(`https://www.bitstamp.net/api/v2/ticker/${pair}/`);
    if (!r.ok) throw new Error(`bitstamp ${r.status}`);
    const j = await r.json();
    const price = Number(j.last);
    const open = Number(j.open);
    if (!Number.isFinite(price) || !Number.isFinite(open) || open <= 0) continue;
    const change = price - open;
    out.push({
      symbol: c.symbol,
      name: c.name,
      category: c.category,
      price,
      change,
      changePct: (change / open) * 100,
      currency: 'USD',
    });
  }
  if (!out.length) throw new Error('bitstamp 无数据');
  return out;
}

const CRYPTO_SOURCES = [
  ['Binance', loadCryptoBinance],
  ['Kraken', loadCryptoKraken],
  ['Coinbase', loadCryptoCoinbase],
  ['Bitstamp', loadCryptoBitstamp],
];

// 美股 / ETF 走腾讯财经（字段以 ~ 分隔）
const EQUITIES = [
  { symbol: 'NVDA', name: 'NVIDIA', category: '美股', quote: 'usNVDA' },
  { symbol: 'QQQ', name: 'Invesco QQQ ETF', category: 'ETF', quote: 'usQQQ' },
];

/** 解析腾讯财经行情：价格、昨收、涨跌额与涨跌幅 */
function parseTencent(text, quote) {
  const m = text.match(new RegExp(`v_${quote}="([^"]+)"`));
  if (!m) return null;
  const f = m[1].split('~');
  const price = Number(f[3]);
  if (!Number.isFinite(price) || price <= 0) return null;
  const prev = Number(f[4]);
  // 时间字段之后依次是涨跌额、涨跌幅，找不到就用昨收自行计算。
  const timeIndex = f.findIndex((v) => /^\d{4}-\d{2}-\d{2}/.test(v));
  let change = timeIndex > 0 ? Number(f[timeIndex + 1]) : NaN;
  let changePct = timeIndex > 0 ? Number(f[timeIndex + 2]) : NaN;
  if (!Number.isFinite(change) && Number.isFinite(prev)) change = price - prev;
  if (!Number.isFinite(changePct) && Number.isFinite(prev) && prev > 0) {
    changePct = ((price - prev) / prev) * 100;
  }
  return {
    price,
    change: Number.isFinite(change) ? change : 0,
    changePct: Number.isFinite(changePct) ? changePct : 0,
    quoteTime: timeIndex > 0 ? f[timeIndex] : '',
  };
}

/** 美元指数走新浪财经 DINIW：时间,最新价,涨跌额,昨收,成交量,开盘,最高,最低,最新价,名称,日期 */
async function loadDollarIndex() {
  const r = await fetch('https://hq.sinajs.cn/list=DINIW', {
    headers: {
      Referer: 'https://finance.sina.com.cn',
      'User-Agent': 'Mozilla/5.0 (compatible; AI-N/1.0)',
    },
  });
  if (!r.ok) throw new Error(`sina ${r.status}`);
  const text = await r.text();
  const m = text.match(/DINIW="([^"]+)"/);
  if (!m) throw new Error('sina 返回为空');
  const f = m[1].split(',');
  const price = Number(f[1]);
  const prev = Number(f[3]);
  if (!Number.isFinite(price) || !Number.isFinite(prev) || prev <= 0) {
    throw new Error('sina 字段异常');
  }
  const change = price - prev;
  return {
    symbol: 'DXY',
    name: '美元指数',
    category: '宏观',
    price,
    change,
    changePct: (change / prev) * 100,
    currency: 'USD',
  };
}

/** 聚合真实行情；单个来源失败不影响其它资产，失败原因随响应返回。 */
async function loadMarket() {
  const assets = [];
  const errors = [];
  const sources = [];

  // 加密货币：按顺序尝试多个交易所，第一个可用的生效
  for (const [name, loader] of CRYPTO_SOURCES) {
    try {
      const list = await loader();
      if (list.length) {
        assets.push(...list);
        sources.push(name);
        break;
      }
    } catch (e) {
      errors.push(`加密行情（${name}）：${(e && e.message) || e}`);
    }
  }

  try {
    const r = await fetch(`https://qt.gtimg.cn/q=${EQUITIES.map((e) => e.quote).join(',')}`);
    if (!r.ok) throw new Error(`tencent ${r.status}`);
    const text = await r.text();
    let added = 0;
    for (const e of EQUITIES) {
      const q = parseTencent(text, e.quote);
      if (!q) continue;
      assets.push({
        symbol: e.symbol,
        name: e.name,
        category: e.category,
        price: q.price,
        change: q.change,
        changePct: q.changePct,
        currency: 'USD',
      });
      added += 1;
    }
    if (added) sources.push('腾讯财经');
  } catch (e) {
    errors.push(`美股行情：${(e && e.message) || e}`);
  }

  try {
    assets.push(await loadDollarIndex());
    sources.push('新浪财经');
  } catch (e) {
    errors.push(`美元指数：${(e && e.message) || e}`);
  }

  if (!assets.length) throw new Error(errors.join('；') || '行情源不可用');
  return {
    updatedAt: new Date().toISOString(),
    delayed: true,
    source: sources.join(' · '),
    assets,
    warnings: errors,
  };
}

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

    if (url.pathname === '/api/market') {
      if (request.method !== 'GET') return json({ error: '只支持 GET' }, 405);
      try {
        const now = Date.now();
        if (marketCache.data && now - marketCache.at < MARKET_TTL_MS) {
          return new Response(JSON.stringify(marketCache.data), {
            headers: {
              'Content-Type': 'application/json; charset=utf-8',
              'Cache-Control': 'public, max-age=60',
            },
          });
        }
        const data = await loadMarket();
        marketCache = { at: now, data };
        return new Response(JSON.stringify(data), {
          headers: {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'public, max-age=60',
          },
        });
      } catch (e) {
        return json({ error: String((e && e.message) || e) }, 502);
      }
    }

    // 邀请落地页：/invite/<code> 交给 index.html，由前端读取路径中的邀请码
    if (request.method === 'GET' && /^\/invite\/[A-Za-z0-9]{4,16}\/?$/.test(url.pathname)) {
      const page = new URL('/index.html', url.origin);
      return env.ASSETS.fetch(new Request(page.toString(), request));
    }

    // 其余请求交给静态资源
    return env.ASSETS.fetch(request);
  },
};
