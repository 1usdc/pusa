//! Desktop：惰性初始化 [`shared::RuntimeContext`]（SQLite 在用户数据目录）。

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
use once_cell::sync::Lazy;
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
use protocol::{ChatTurnRequest, SseEvent, SseFrame};
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
use shared::RuntimeContext;
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
use std::sync::{Arc, RwLock};

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
struct RuntimeState {
    ctx: Option<RuntimeContext>,
    error: Option<String>,
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn runtime_root_dir() -> std::path::PathBuf {
    crate::app_data_dir()
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn open_runtime_for_wallet(wallet_ns: &str) -> anyhow::Result<RuntimeContext> {
    let root = runtime_root_dir();
    let ns_dir = root.join("wallets").join(sanitize_wallet_ns(wallet_ns));
    std::fs::create_dir_all(&ns_dir).ok();
    let db = ns_dir.join("app.db");
    let key = std::env::var("OPENAI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let ctx = RuntimeContext::open(db, key)?;
    // 桌面进程内同样启动策略调度器，让 desktop 用户与 server 模式行为一致。
    // 同一切换钱包重新 open，旧 RuntimeContext 上的 scheduler task 会因为对应 broadcast/conn
    // 仍被持有而继续跑；这里只保证「新 ctx 至少有一个 scheduler」。
    shared::strategy_scheduler::spawn_strategy_scheduler(ctx.clone());
    Ok(ctx)
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
static RUNTIME: Lazy<RwLock<RuntimeState>> = Lazy::new(|| {
    let wallet_ns = std::env::var("PUSA_WALLET_ADDRESS")
        .ok()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".to_string());
    match open_runtime_for_wallet(&wallet_ns) {
        Ok(ctx) => RwLock::new(RuntimeState {
            ctx: Some(ctx),
            error: None,
        }),
        Err(e) => {
            let msg = format!("{e:#}");
            eprintln!("pusa runtime: {msg}");
            let log = crate::app_data_dir().join("runtime-error.log");
            if let Err(we) = std::fs::write(&log, &msg) {
                eprintln!("pusa runtime: 写入 {log:?} 失败: {we}");
            }
            RwLock::new(RuntimeState {
                ctx: None,
                error: Some(msg),
            })
        }
    }
});

/// 文件系统安全的钱包目录名：只保留十六进制 / 字母 / 短横，避免越权写入。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn sanitize_wallet_ns(raw: &str) -> String {
    let s: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if s.is_empty() {
        "default".to_string()
    } else {
        s
    }
}

/// 全局桌面运行时快照。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub fn runtime_ctx() -> anyhow::Result<RuntimeContext> {
    let guard = RUNTIME
        .read()
        .map_err(|e| anyhow::anyhow!("runtime lock: {e}"))?;
    if let Some(ctx) = guard.ctx.as_ref() {
        return Ok(ctx.clone());
    }
    let detail = guard
        .error
        .clone()
        .unwrap_or_else(|| "未知错误".to_string());
    let log = crate::app_data_dir().join("runtime-error.log");
    Err(anyhow::anyhow!(
        "未能加载 pusa-core：{detail}。详见 {}",
        log.display()
    ))
}

/// 进程启动后回收上一进程遗留的 run（只做一次）。
///
/// dx 热重载 / 直接退出都会杀掉进程，DB 里最后一条 run 可能永远停在 running 并占着
/// 会话租约；这里在首次拉取会话历史前回收，避免首条消息收到 `conversation_busy`。
///
/// 返回 `None` 表示本进程已回收过（多窗口共享进程时后续窗口直接跳过）。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub async fn recover_orphan_runs_once() -> anyhow::Result<Option<usize>> {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    let ctx = runtime_ctx()?;
    Ok(Some(ctx.recover_orphan_runs().await?))
}

/// 桌面端中止当前流式对话（对应 Web 的 `AbortController`）。
///
/// 底层 FFI 仍可能跑完本轮 Agent；这里只停止向 UI 推事件，并立刻结束本轮等待。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
#[derive(Clone)]
pub struct ChatAbort {
    flag: Arc<AtomicBool>,
    notify: Arc<tokio::sync::Notify>,
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
impl ChatAbort {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            flag: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(tokio::sync::Notify::new()),
        })
    }

    pub fn abort(&self) {
        self.flag.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_aborted(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    async fn wait(&self) {
        self.notify.notified().await;
    }
}

/// 进程内流式对话（不经 HTTP）。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub async fn desktop_chat_stream(
    req: ChatTurnRequest,
    abort: Arc<ChatAbort>,
    on_event: &mut impl FnMut(SseEvent),
) -> anyhow::Result<()> {
    let ctx = runtime_ctx()?;
    // 停止按钮走「优雅取消」而不是直接 abort 任务：前者能让 Agent 在检查点
    // 把本轮收尾成 `cancelled` 并落库，后者会留下 status=running 的残留。
    let cancel_ctx = ctx.clone();
    let conversation_id = req
        .conversation_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "default".to_string());
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SseFrame>();
    let worker = tokio::spawn(async move { ctx.run_chat_turn(req, tx).await });

    loop {
        if abort.is_aborted() {
            let _ = cancel_ctx.cancel_conversation_run(&conversation_id).await;
            // 给 Agent 最多 2 秒把剩余事件吐完并落库；超时才硬 abort。
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), async {
                while rx.recv().await.is_some() {}
            })
            .await;
            worker.abort();
            return Ok(());
        }
        tokio::select! {
            biased;
            _ = abort.wait() => {}
            frame = rx.recv() => {
                match frame {
                    Some(frame) => on_event(frame.event),
                    None => break,
                }
            }
        }
    }

    if abort.is_aborted() {
        let _ = cancel_ctx.cancel_conversation_run(&conversation_id).await;
        worker.abort();
        return Ok(());
    }

    worker
        .await
        .map_err(|e| anyhow::anyhow!("chat worker join: {e}"))??;
    Ok(())
}
