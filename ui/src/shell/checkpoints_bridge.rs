//! 回撤（checkpoint）在 UI 侧的桥接层。
//!
//! 快照 / 还原引擎只在桌面端有本机工作区可用（见 [`crate::desktop::checkpoints`]），
//! Web 端整体降级为「不可用」。这里统一封装两端签名，`console.rs` 只调本模块，
//! 不必到处铺 `#[cfg]`。

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
use protocol::StoredChatMessageDto;

use crate::chat::UiChatMessage;

/// 一次还原的统计。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RevertReport {
    /// 被写回（恢复内容 / 找回被删）的文件数。
    pub written: usize,
    /// 被删掉的「快照之后新增」文件数。
    pub deleted: usize,
    /// 因体积、占用或对象缺失而没能处理的文件数。
    pub skipped: usize,
}

/// 回撤点之前的消息条数里，第 `idx` 条消息属于第几轮用户提问（0 起）。
pub(crate) fn user_turn_ordinal(msgs: &[UiChatMessage], idx: usize) -> usize {
    user_turn_count(msgs, idx + 1).saturating_sub(1)
}

/// `msgs[..upto]` 里用户消息的条数 = 下一条用户消息的轮次序号。
pub(crate) fn user_turn_count(msgs: &[UiChatMessage], upto: usize) -> usize {
    msgs.iter()
        .take(upto)
        .filter(|m| matches!(m, UiChatMessage::User { .. }))
        .count()
}

/// 分叉会话的本地占位 id：形状与 core 生成的 `conv-<ms>-<n>` 一致，
/// 首轮发送时由 core `ensure_conversation` 落库。
pub(crate) fn new_fork_conversation_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default();
    format!("conv-fork-{ms}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
}

/// 把 UI 消息前缀转成可持久化结构，供分叉窗口重放。
///
/// 与 `submit_chat` 组装请求体的口径一致：未落库且没有 agent run 的空气泡
/// （如欢迎语）不进历史。缺 id 的消息给一个稳定的负数占位 id，避免被当成未落库丢弃。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub(crate) fn fork_prefix_messages(
    msgs: &[UiChatMessage],
    upto: usize,
) -> Vec<StoredChatMessageDto> {
    let mut out = Vec::with_capacity(upto);
    for (i, msg) in msgs.iter().enumerate().take(upto) {
        let placeholder_id = -(i as i64) - 1;
        match msg {
            UiChatMessage::User { id, content, .. } => out.push(StoredChatMessageDto {
                id: id.unwrap_or(placeholder_id),
                conversation_id: String::new(),
                role: "user".to_string(),
                content: content.clone(),
                created_at: 0,
                agent_run_id: None,
            }),
            UiChatMessage::Assistant {
                id,
                content,
                agent_run_id,
                ..
            } => {
                if content.trim().is_empty() || (id.is_none() && agent_run_id.is_none()) {
                    continue;
                }
                out.push(StoredChatMessageDto {
                    id: id.unwrap_or(placeholder_id),
                    conversation_id: String::new(),
                    role: "assistant".to_string(),
                    content: content.clone(),
                    created_at: 0,
                    agent_run_id: *agent_run_id,
                });
            }
        }
    }
    out
}

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
use desktop as imp;
#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
use disabled as imp;

pub(crate) use imp::{
    available, capture_for_turn, has_snapshot, materialize_fork, open_fork_window, revert_to,
    save_fork_prefix, seeded_conversation_id, turn_busy_guard, with_fork_prefix,
};

/// 桌面端：真快照 + 真还原。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub(crate) mod desktop {
    use super::{fork_prefix_messages, RevertReport};
    use crate::desktop::{checkpoints, files, multi_window};
    use dioxus::prelude::spawn;
    use protocol::StoredChatMessageDto;

    pub(crate) fn available() -> bool {
        true
    }

    /// 是否有「该轮用户消息之前」的工作区快照。
    pub(crate) fn has_snapshot(conversation_id: &str, ordinal: usize) -> bool {
        checkpoints::checkpoint_for_message(conversation_id, ordinal).is_some()
    }

    /// 发送前给工作区打快照。
    ///
    /// 丢到 `spawn_blocking` 里跑、不挡发送：增量快照对未变动文件只 stat 不哈希，
    /// 而首个工具调用还要等一次模型往返，来得及。
    pub(crate) fn capture_for_turn(conversation_id: String, ordinal: usize, label: String) {
        spawn(async move {
            let workspace = files::workspace_root();
            let task =
                tokio::task::spawn_blocking(move || checkpoints::capture(&workspace, &label));
            let Ok(result) = task.await else { return };
            if let Ok(manifest) = result {
                checkpoints::bind(&conversation_id, ordinal, &manifest.id);
            }
        });
    }

    /// 一轮 Agent 任务的占用标记；多窗口共享同一份工作区，还原要等所有窗口都空下来。
    pub(crate) struct RevertGuard;

    pub(crate) fn turn_busy_guard() -> RevertGuard {
        checkpoints::note_turn_started();
        RevertGuard
    }

    impl Drop for RevertGuard {
        fn drop(&mut self) {
            checkpoints::note_turn_finished();
        }
    }

    /// 记下分叉会话的历史与前缀快照绑定。
    pub(crate) fn save_fork_prefix(
        parent_conversation_id: &str,
        ordinal: usize,
        fork_conversation_id: &str,
        title: &str,
        msgs: &[crate::chat::UiChatMessage],
        upto: usize,
    ) {
        let messages = fork_prefix_messages(msgs, upto);
        checkpoints::save_fork(
            fork_conversation_id,
            checkpoints::ForkSeed {
                parent_conversation_id: parent_conversation_id.to_string(),
                ordinal,
                title: title.to_string(),
                messages,
            },
        );
        // 前缀那几轮继续可回撤。
        checkpoints::copy_bindings_before_ordinal(
            parent_conversation_id,
            fork_conversation_id,
            ordinal,
        );
    }

    pub(crate) fn open_fork_window(fork_conversation_id: String) {
        multi_window::open_session_window(multi_window::WindowSeed {
            conversation_id: fork_conversation_id,
        });
    }

    pub(crate) fn seeded_conversation_id() -> Option<String> {
        multi_window::current_window_seed()
            .map(|seed| seed.conversation_id)
            .filter(|id| !id.trim().is_empty())
    }

    /// 把分叉占位会话落成真实会话（建 DB 行、写标题、迁移快照绑定），返回真实 id。
    pub(crate) async fn materialize_fork(placeholder_id: &str) -> Option<String> {
        let seed = checkpoints::load_fork(placeholder_id)?;
        let created = crate::chat::create_conversation().await.ok()?;
        checkpoints::adopt_fork(placeholder_id, &created.id);
        let _ = crate::chat::update_conversation_title(created.id.clone(), seed.title).await;
        Some(created.id)
    }

    /// 分叉会话在 DB 里只有回撤之后的消息，前缀要从覆盖层补回来。
    pub(crate) fn with_fork_prefix(
        conversation_id: &str,
        stored: Vec<StoredChatMessageDto>,
    ) -> Vec<StoredChatMessageDto> {
        let Some(seed) = checkpoints::load_fork(conversation_id) else {
            return stored;
        };
        if seed.messages.is_empty() {
            return stored;
        }
        let mut out = seed.messages;
        out.extend(stored);
        out
    }

    /// 还原到 `(conversation_id, ordinal)` 的快照：先把当前状态补一份备份再覆盖。
    ///
    /// 备份绑定成分叉会话第 `ordinal` 轮的快照——也就是它下一条消息之前的状态，
    /// 于是「回撤的反悔」和普通回撤走同一条路径。
    pub(crate) async fn revert_to(
        conversation_id: String,
        ordinal: usize,
        fork_conversation_id: String,
    ) -> Result<RevertReport, String> {
        if checkpoints::any_turn_running() {
            return Err("仍有任务在运行，请先停止再回撤。".to_string());
        }
        let Some(manifest) = checkpoints::checkpoint_for_message(&conversation_id, ordinal) else {
            return Err("这条消息之前的快照已不存在。".to_string());
        };
        let workspace = files::workspace_root();
        if workspace.to_string_lossy() != manifest.workspace {
            return Err(format!("工作区已切换，快照属于 {}。", manifest.workspace));
        }
        let task = tokio::task::spawn_blocking(move || {
            if let Ok(backup) = checkpoints::capture(&workspace, "回撤前自动备份") {
                checkpoints::bind(&fork_conversation_id, ordinal, &backup.id);
            }
            checkpoints::restore(&manifest).map(|report| RevertReport {
                written: report.written,
                deleted: report.deleted,
                skipped: report.skipped,
            })
        });
        task.await.map_err(|e| format!("回撤任务被打断：{e}"))?
    }
}

/// Web 端：没有本机工作区，整套回撤不可用（按钮也不渲染）。
#[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
pub(crate) mod disabled {
    use super::RevertReport;
    use protocol::StoredChatMessageDto;

    pub(crate) fn available() -> bool {
        false
    }

    pub(crate) fn has_snapshot(_conversation_id: &str, _ordinal: usize) -> bool {
        false
    }

    pub(crate) fn capture_for_turn(_conversation_id: String, _ordinal: usize, _label: String) {}

    pub(crate) struct RevertGuard;

    pub(crate) fn turn_busy_guard() -> RevertGuard {
        RevertGuard
    }

    pub(crate) fn save_fork_prefix(
        _parent_conversation_id: &str,
        _ordinal: usize,
        _fork_conversation_id: &str,
        _title: &str,
        _msgs: &[crate::chat::UiChatMessage],
        _upto: usize,
    ) {
    }

    pub(crate) fn open_fork_window(_fork_conversation_id: String) {}

    pub(crate) fn seeded_conversation_id() -> Option<String> {
        None
    }

    pub(crate) async fn materialize_fork(_placeholder_id: &str) -> Option<String> {
        None
    }

    pub(crate) fn with_fork_prefix(
        _conversation_id: &str,
        stored: Vec<StoredChatMessageDto>,
    ) -> Vec<StoredChatMessageDto> {
        stored
    }

    #[allow(dead_code)]
    pub(crate) async fn revert_to(
        _conversation_id: String,
        _ordinal: usize,
        _fork_conversation_id: String,
    ) -> Result<RevertReport, String> {
        Err("回撤只在桌面端可用。".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::UiAgentThinking;

    fn user(msg: &str) -> UiChatMessage {
        UiChatMessage::User {
            id: None,
            content: msg.to_string(),
            attachments: Vec::new(),
            segs: Vec::new(),
        }
    }

    fn assistant(msg: &str) -> UiChatMessage {
        UiChatMessage::Assistant {
            id: None,
            content: msg.to_string(),
            agent_run_id: None,
            thinking: UiAgentThinking::idle(),
        }
    }

    /// 一轮 = 一条用户提问；助手气泡（含欢迎语）不计，聊天栏的长会话提醒按这个口径。
    #[test]
    fn counts_only_user_turns() {
        let msgs = vec![
            assistant("欢迎"),
            user("一"),
            assistant("答"),
            user("二"),
            assistant("答"),
        ];
        assert_eq!(user_turn_count(&msgs, msgs.len()), 2);
        assert_eq!(user_turn_count(&msgs, 3), 1);
        assert_eq!(user_turn_count(&[], 0), 0);
        assert_eq!(user_turn_ordinal(&msgs, 1), 0);
        assert_eq!(user_turn_ordinal(&msgs, 3), 1);
    }
}
