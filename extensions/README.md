# extensions/

存放 **VS Code 兼容扩展**（含从 Open VSX 安装的 `.vsix`）与内部插件脚手架。

> **不进安装包**：本目录（以及 `skills/`）只在开发环境使用，`dx bundle` 不会打包它们，
> `scripts/check-bundle-clean.sh` 会在 macOS / Windows 打包后兜底校验产物里不含这两个目录。
>
> 目录分工：本仓库的 `extensions/` 在 dev 构建里作为**内置官方插件目录**（只读）；
> 插件市场下载 / 安装的插件写入**用户插件目录**（macOS `~/Library/Application Support/AnotherClaw/extensions`，
> Windows `%LOCALAPPDATA%\AnotherClaw\extensions`），不随 App 升级丢失。「我的扩展」同时扫描两处。

与 `skills/`（Agent 技能 Markdown 包）不同：本目录用于编辑器/产品侧扩展能力。市场默认数据源为 [Open VSX](https://open-vsx.org/) 开放 API，优先推荐语法高亮 / Programming Languages 类扩展。

## 约定

- 每个扩展一个子目录，目录名一般为 `publisher.name`
- Open VSX 安装会写入 `.pusa-plugin.json`，并在可解析时生成 `.pusa-grammars.json`（`contributes.grammars` / `languages` 摘要）
- 打开文件时编辑器读取 `.pusa-grammars.json`（或 `package.json`）里的 `contributes.grammars` / `languages`，按扩展名或语言 id 加载 TextMate（JSON / plist）并套到现有 `ac-syn-*` 高亮；无匹配、文件过大或语法无法解析时回退 `ui/src/shell/syntax.rs` 内置分词
- 不加入 Cargo workspace（与 `skills/` 同为内容目录）

## 内部插件（manifest.json）

侧栏「插件市场 → 我的扩展」扫描**两处目录**，按目录名去重（同名插件用户目录优先）：

| 目录 | 说明 |
|------|------|
| 用户插件目录 | 插件市场安装 / 更新 / 卸载的目标；打包后唯一可写。macOS `~/Library/Application Support/AnotherClaw/extensions`，Windows `%LOCALAPPDATA%\AnotherClaw\extensions` |
| 内置插件目录（只读） | dev 构建 = 项目根 `extensions/`；正式包 = App 资源目录（macOS `Contents/Resources/extensions`，Windows exe 同级或 `resources/extensions`）；可用 `PUSA_BUNDLED_EXTENSIONS` 覆盖 |

判定规则：目录里有 `package.json`（VS Code 扩展）、`.pusa-plugin.json`（Open VSX 安装元数据）、
或 `manifest.json`（内部插件）之一，即视为已安装插件。

`manifest.json` 最小字段与可选字段：

```json
{
  "id": "temu-product-selector",
  "name": "跨境选品助手",
  "version": "0.1.0",
  "description": "按条件筛选 Temu 商品并输出链接",
  "entry": "selector.py",
  "type": "cli",
  "commands": { "select": "python3 selector.py" }
}
```

- `id` / `name` / `entry` 至少有一个非空，否则该目录不会被当成插件
- `name` 缺省时用目录名；`description` 缺省时取 `README.md` 首行标题
- `type` 缺省时按 `entry` 后缀推断标签（`.py` → python，`.js/.ts` → node，`.sh` → shell）
- 列表随打开面板 / 切到「我的扩展」自动重新扫描，无需重新安装

### 常驻服务（可选）

想让插件在详情页出现「启动 / 关闭」按钮，在 `manifest.json` 里声明：

```json
{
  "entry": "selector.py",
  "runtime": "python3",
  "can_daemon": true,
  "daemon_args": ["--daemon", "--exit-on-stdin-eof"],
  "daemon_port": 18260,
  "health_check": "http://127.0.0.1:18260/health"
}
```

- `can_daemon`：`true` 时详情页渲染启停面板；老清单没有该字段时行为完全不变（默认关闭）
- `runtime`：显式指定解释器（`python3` / `node` / `bash`）；缺省按 `entry` 后缀推断
- `daemon_args`：常驻模式追加参数
- `daemon_port`：端口；启动时同时注入环境变量 `PUSA_PLUGIN_PORT`，`0` 或缺省表示插件自行决定
- `health_check`：健康检查 URL；它（或 `daemon_port`）里的端口决定中间栏标签页地址——点「启动」成功后会在中间栏新标签页打开插件页面，所以插件最好在 `/` 提供自己的界面（纯 JSON 也行）
- 页面地址不是 `http://127.0.0.1:<端口>/`，而是 `pusaplugin://p<端口>.localhost/`：`dioxus-desktop` 会把所有 `http(s)` 导航丢给系统浏览器并取消 WebView 内的加载，`http` 的 iframe 永远停在 `about:blank`。`pusaplugin://` 由 Pusa 反向代理到插件自己的 HTTP 服务（路径、查询串原样转发），页面里 `fetch("/select")` 这类相对请求照常可用，并且全程不会弹外部浏览器
- 启动时注入的环境变量：`PUSA_PLUGIN_ID`、`PUSA_PLUGIN_DIR`、`PUSA_PLUGIN_PORT`
- 子进程 stdout/stderr 追加写入 `<用户数据目录>/plugin-logs/<插件 id>.log`，详情页「日志」按钮可直接打开
- 宿主会保持子进程 stdin 为管道：App 退出时管道关闭，插件读到 EOF 自行退出（建议实现 `--exit-on-stdin-eof`）
- 主题：代理会把宿主当前亮/暗主题带给插件页面 —— ① 在 HTML 响应里注入 `<style>` + `<script>`，写入一套 `--pusa-*` 语义色变量（`--pusa-bg`、`--pusa-bg-elev`、`--pusa-bg-soft`、`--pusa-text`、`--pusa-text-dim`、`--pusa-border`、`--pusa-border-soft`、`--pusa-accent`、`--pusa-accent-text`、`--pusa-shadow`）、`html[data-pusa-theme]`（`light`/`dark`），并挂出 `window.pusaTheme`，每 2s 自动轮询；② `GET /__pusa/theme` 返回 `{"theme":"dark","dark":true,"source":"pusa"}`。插件用 `var(--pusa-bg, 兜底色)` 写样式即可跟随宿主切换，无需自己判断系统主题
- 详情页除「启动 / 关闭 / 日志」外还有「页面」按钮，可随时把服务页面切到前台；标签 id 是 `plugin-service:<插件 id>`，重复打开会聚焦同一个标签
- 只读的内置插件也能启动；日志始终写到用户数据目录

相关目录：

| 目录 | 用途 |
|------|------|
| `skills/` | Agent 技能（`SKILL.md`） |
| `extensions/` | VS Code / Open VSX 扩展与内部插件 |
| `extensions/temu-product-selector/` | 内部插件：Temu 大卖新品选品 CLI（销量/评论/评分/上架时间筛选，输出商品链接） |
| `applications/` | 本地脚手架应用（智能 UI 等） |
