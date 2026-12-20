# AI-N Web（ain-web）

AI-N 网页端：单文件应用 + Cloudflare Pages Functions Worker。桌面端保留完整工作区（聊天、仓位诊断、算力钱包），窄屏（≤700px）使用与 AI-N 产品 UI 方案一致的移动端界面。

## 文件说明

```
ain-web/
├── index.html   单文件应用（内联样式与脚本，无外部依赖）
└── _worker.js   Pages 高级模式 Worker：/api/chat、/api/market + 静态资源
```

## 移动端界面

- 首页：纯白背景，「今天，有什么可以帮你？」+「智能，无界。」+ 四个建议（写作创意 / 学习知识 / 金融研究 / 仓位诊断），底部输入框与 `AI / 市场` 两个图标 Tab（图标下带文字）。
- 对话：深色视觉，用户气泡、助手标注「AI-N · 金融智能」，支持多轮历史与错误提示。
- 我的 AI-N：`≡` 打开抽屉，含新建对话、本机历史对话与会员入口。
- 市场：分类 Tab、AI-N 今日洞察、真实行情列表、资产详情与深度研究入口。
- 「仓位诊断」卡片进入仓位诊断流程（不再占用底部 Tab）。

视觉遵循「黑白为主，涨跌与警示才使用色彩」：涨 `#287D60`，跌 `#B95C61`。

## 聊天接口

`_worker.js` 处理 `POST /api/chat`：

1. 读取请求中的 `messages`；
2. 以访客身份向 `ain-api` 获取 JWT（isolate 内缓存 30 分钟）；
3. 调用 `https://ain-api.17ai.workers.dev/v1/chat/completions`；
4. 返回 `{ answer }`，其余路径交给静态资源。

页面通过 `/api/status` 判断是否接入真实模型；接入失败会显示连接错误，不会用演示回答伪装成模型结果。

## 行情接口

`_worker.js` 处理 `GET /api/market`，服务端聚合真实行情后返回（60 秒缓存）：

- 加密货币：`BTC`、`ETH`，按 Binance → Kraken → Coinbase → Bitstamp 顺序回退，规避单一交易所区域封锁。
- 美股 / ETF：`NVDA`、`QQQ`，来源腾讯财经。
- 宏观：`DXY` 美元指数，来源新浪财经。

响应包含 `updatedAt`、`delayed`、`source`、`assets[]`、`warnings[]`。页面展示更新时间、延迟行情与来源，失败时显示错误与刷新按钮，不会回退到假数据。

## 本地预览

```powershell
cd ain-web
npx wrangler pages dev . --port 8788
```

打开 <http://127.0.0.1:8788>，用浏览器设备模拟切换到 390×844 可查看移动端。

## 部署

在 `ain-api` 提供 `CLOUDFLARE_API_TOKEN` / `CLOUDFLARE_ACCOUNT_ID` 环境变量后：

```powershell
cd ain-web
npx wrangler pages deploy . --project-name ain-web
```

## 线上地址

- 生产环境（主域名）：<https://ain-web.pages.dev>
- 最近一次部署：<https://e7230b21.ain-web.pages.dev>
- 聊天接口：`POST https://ain-web.pages.dev/api/chat`
- 行情接口：`GET https://ain-web.pages.dev/api/market`

## 说明

- 行情来自公开数据源，属延迟行情；历史走势尚未接入，页面为诚实占位。
- 行情与 AI 输出不构成投资建议。
- 网页端不接入交易账户、不执行自动交易。
- 会员、每日洞察、市场雷达、自选资产、语音、量化回测与研究分享属于后续规划。
