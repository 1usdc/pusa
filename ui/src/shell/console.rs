//! 主界面骨架，视觉与结构对齐 `UI-html/pusa/index.html` 中的 AI 控制台布局。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::icons::{
    PiMagicWandBold, PiMagicWandFill, RiApps2Fill, RiApps2Line, RiBearSmileFill, RiBearSmileLine,
    TbFile, TbFileFilled,
};
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use crate::icons::{
    VscLayoutPanel, VscLayoutPanelOff, VscLayoutSidebarLeftDock, VscLayoutSidebarRightDock,
};
use dioxus::events::FormEvent;
use dioxus::html::input_data::MouseButton;
use dioxus::html::point_interaction::ModifiersInteraction;
use dioxus::prelude::*;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use dioxus_free_icons::icons::bs_icons::{
    BsGear, BsLayoutSidebar, BsLayoutSidebarInsetReverse, BsLayoutSidebarReverse,
};
use dioxus_free_icons::icons::bs_icons::{BsIntersect, BsLayoutSidebarInset, BsStopFill};
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use dioxus_free_icons::icons::ld_icons::LdShare2;
use dioxus_free_icons::icons::ld_icons::{
    LdArrowUp, LdBug, LdCheck, LdChevronDown, LdChevronRight, LdChevronUp, LdChevronsDown, LdCopy,
    LdDownload, LdEllipsis, LdEye, LdFileSearch, LdFolder, LdGlobe, LdInfinity, LdListTodo,
    LdMessageCircle, LdMessageSquare, LdPaperclip, LdPencil, LdPlus, LdRefreshCw, LdSave,
    LdScrollText, LdSearch, LdShieldCheck, LdSparkles, LdTrash2, LdUndo2, LdWandSparkles, LdWifi,
    LdX,
};
use dioxus_free_icons::Icon;
use keyboard_types::{Key, Modifiers};

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
use crate::chat::attachment_from_terminal_selection;
use crate::chat::{
    activate_role, attachment_from_file_data, attachment_from_path, ce_clear, ce_clear_now,
    ce_focus_end, ce_insert_chip, ce_insert_text, ce_restore_take, ce_set_html, ce_set_html_wait,
    ce_take, chip_html, compose_user_payload, composer_seed_html, composer_seed_html_from_segs,
    create_conversation, create_role, delete_conversation, delete_role, install_skill,
    list_chat_models_from_credentials, list_conversations, load_agent_run_detail,
    load_conversation_messages, load_equipped_skills, load_installed_skills, load_roles,
    load_skill_market, parse_user_message_segments, pending_has_path, pending_remove_ids,
    probe_v1_models_endpoint, run_chat_turn, toggle_skill_equip, uninstall_installed_skill,
    update_conversation_title, update_role, usage_breakdown, ChatMarkdownBody,
    ChatPendingAttachment, ChatThinkingHydrator, ChatThinkingPanel, ChatUserSeg,
    ComposerBridgeEvent, PluginComposerInsertEvent, StepPhase, ThinkingStatus, ToolStatus,
    TraceFileOpen, UiAgentThinking, UiChatMessage, UiThinkingStep, UiThinkingTool, UiUsageRow,
    COMPOSER_ROOT_EDIT, COMPOSER_ROOT_MAIN, INSTALL_BRIDGE_JS, INSTALL_PLUGIN_COMPOSER_BRIDGE_JS,
};
use crate::custom_chat_models::CustomChatModelPref;
use crate::persona;
use crate::shell::checkpoints_bridge;
use crate::shell::style::{
    AGENT_CARD, AGENT_CARD_ACTIVE, AGENT_CARD_IDLE, AGENT_DETAIL_BACKDROP,
    AGENT_DETAIL_BLOCK_TITLE, AGENT_DETAIL_BODY, AGENT_DETAIL_CLOSE, AGENT_DETAIL_COPY,
    AGENT_DETAIL_ERROR, AGENT_DETAIL_HEAD, AGENT_DETAIL_META, AGENT_DETAIL_MODAL, AGENT_DETAIL_PRE,
    AGENT_DETAIL_SKEL_BODY, AGENT_DETAIL_SKEL_CHIP, AGENT_DETAIL_SKEL_LINE,
    AGENT_DETAIL_SKEL_LINE_SHORT, AGENT_DETAIL_SKEL_META, AGENT_DETAIL_SKEL_WRAP,
    AGENT_DETAIL_STEP, AGENT_DETAIL_STEP_HEAD, AGENT_DETAIL_SUBTITLE, AGENT_DETAIL_TIMING,
    AGENT_DETAIL_TITLE, AGENT_DETAIL_TOOL, API_MODAL, API_MODAL_ACTIONS, API_MODAL_BACKDROP,
    API_MODAL_DESC, API_MODAL_FIELD, API_MODAL_HELP, API_MODAL_INPUT, API_MODAL_TITLE, CENTER,
    CENTER_HIDDEN, CENTER_SHUTTING, CHAT, CHAT_AGENT_MODE_BTN, CHAT_AGENT_MODE_BTN_ICON,
    CHAT_AGENT_MODE_BTN_LABEL, CHAT_AGENT_MODE_OPT, CHAT_AGENT_MODE_OPT_CHECK,
    CHAT_AGENT_MODE_OPT_ICON, CHAT_AGENT_MODE_OPT_LABEL, CHAT_AGENT_MODE_SHEET, CHAT_AI_ACTIONS,
    CHAT_AI_ACTION_BTN, CHAT_AI_ACTION_ICON, CHAT_AI_ACTION_TEXT, CHAT_AI_META, CHAT_AI_META_GROUP,
    CHAT_AI_META_PANEL, CHAT_AI_META_ROW, CHAT_AI_STACK, CHAT_ANSWER_SCROLL, CHAT_BODY,
    CHAT_BUBBLE, CHAT_BUBBLE_AI, CHAT_BUBBLE_EDIT, CHAT_BUBBLE_EDIT_ACTIONS, CHAT_BUBBLE_EDIT_SEND,
    CHAT_BUBBLE_EDIT_UPLOAD, CHAT_BUBBLE_USER, CHAT_BUBBLE_USER_EDITING, CHAT_BUBBLE_USER_TEXT,
    CHAT_COMPOSER_CE, CHAT_COMPOSER_STACK, CHAT_COMPOSER_TOOLBAR, CHAT_FILE_INPUT, CHAT_HEADER,
    CHAT_HEADER_ICON, CHAT_HIDDEN, CHAT_HISTORY_CREATE, CHAT_HISTORY_CREATE_ICON,
    CHAT_HISTORY_EDIT_ACTION, CHAT_HISTORY_EDIT_ACTIONS, CHAT_HISTORY_EDIT_WRAP,
    CHAT_HISTORY_ERROR, CHAT_HISTORY_ITEM, CHAT_HISTORY_ITEM_BODY, CHAT_HISTORY_ITEM_PREVIEW,
    CHAT_HISTORY_ITEM_PREVIEW_ROW, CHAT_HISTORY_ITEM_RUNNING, CHAT_HISTORY_PANEL,
    CHAT_HISTORY_RAIL_ICON, CHAT_HISTORY_RESIZER, CHAT_HISTORY_ROW, CHAT_HISTORY_TITLE_INPUT,
    CHAT_INPUT_SHELL, CHAT_INPUT_WRAP, CHAT_JUMP_BOTTOM, CHAT_JUMP_HOST, CHAT_MAIN, CHAT_MESSAGE,
    CHAT_MESSAGE_AI, CHAT_MESSAGE_USER, CHAT_MODE_SHEET, CHAT_MODE_SHEET_BACKDROP,
    CHAT_MODE_TRIGGER, CHAT_MODE_TRIGGER_CHEVRON, CHAT_MODE_TRIGGER_LABEL, CHAT_MODE_WRAP,
    CHAT_NAV, CHAT_NAV_DOT, CHAT_NEW_TASK_HINT, CHAT_NEW_TASK_HINT_HOST, CHAT_NEW_TASK_HINT_LATER,
    CHAT_NEW_TASK_HINT_NEW, CHAT_NEW_TASK_HINT_TEXT, CHAT_RESIZER, CHAT_SEND_BTN, CHAT_SEND_ICON,
    CHAT_SEND_PAUSE, CHAT_SEND_READY, CHAT_SHEET_CHECK, CHAT_SHEET_CUSTOM,
    CHAT_SHEET_CUSTOM_ACTIONS, CHAT_SHEET_CUSTOM_INPUT, CHAT_SHEET_CUSTOM_KEY, CHAT_SHEET_EDIT,
    CHAT_SHEET_EDIT_ACTIONS, CHAT_SHEET_EDIT_CANCEL, CHAT_SHEET_EDIT_PANEL, CHAT_SHEET_EDIT_SAVE,
    CHAT_SHEET_GROUP, CHAT_SHEET_GROUP_BODY, CHAT_SHEET_GROUP_CHEVRON, CHAT_SHEET_GROUP_COUNT,
    CHAT_SHEET_GROUP_HEAD, CHAT_SHEET_GROUP_PROBE, CHAT_SHEET_GROUP_TITLE, CHAT_SHEET_NET_DOT,
    CHAT_SHEET_OPT, CHAT_SHEET_OPT_MAIN, CHAT_SHEET_OPT_ROW, CHAT_SHEET_PILL_BTN, CHAT_SHEET_SPIN,
    CHAT_SHEET_SUB, CHAT_SHEET_TITLE, CHAT_SHEET_TITLE_ROW, CHAT_SUBTASK_CHECK, CHAT_SUBTASK_IDX,
    CHAT_SUBTASK_ITEM_TEXT, CHAT_SUBTASK_PANEL, CHAT_SUBTASK_PANEL_COUNT, CHAT_SUBTASK_PANEL_HEAD,
    CHAT_SUBTASK_PANEL_HOST, CHAT_SUBTASK_PANEL_TITLE, CHAT_SUBTASK_ROW, CHAT_SUBTASK_ROW_DONE,
    CHAT_SUBTASK_ROW_FAILED, CHAT_SUBTASK_ROW_PENDING, CHAT_SUBTASK_ROW_RUNNING, CHAT_THREAD,
    CHAT_THREAD_PANE, CHAT_TOOLBAR_PILL, CHAT_USER_ACTIONS, CHAT_USER_STACK, CHAT_WORKSPACE,
    CONSOLE_ROOT, CTX_BACKDROP, CTX_ITEM, CTX_ITEM_DANGER, CTX_MENU, DELETE_ROLE_MODAL_BACKDROP,
    FS_CTX_SEP, INSTALLED_BTN, INSTALLED_BTN_LEARN, INSTALLED_BTN_ON, INSTALLED_BTN_REMOVE,
    INSTALLED_EMPTY_ICON, MAIN_BODY, PERSONA_PROMPT_CARD, PERSONA_PROMPT_HEADER,
    PERSONA_PROMPT_ICON, PERSONA_PROMPT_TITLE, PERSONA_TEXTAREA, ROLE_ACTIONS, ROLE_AVATAR,
    ROLE_AVATAR_IMG, ROLE_BTN, ROLE_BTN_ICON, ROLE_BTN_SECONDARY, ROLE_DIVIDER, ROLE_HEADER,
    ROLE_HEADING, ROLE_HEADING_TEXT, ROLE_NAME_INPUT, ROLE_PANEL, ROLE_SUBTITLE, SETTINGS_SAVED,
    SIDEBAR, SIDEBAR_HIDDEN, SIDEBAR_SCROLL, SIDEBAR_SHUTTING, SKILLS, SKILLS_ACTION,
    SKILLS_ACTIONS, SKILLS_BADGE, SKILLS_BANNER, SKILLS_BODY, SKILLS_DESC, SKILLS_DETAIL,
    SKILLS_DETAIL_ACTIONS, SKILLS_DETAIL_DESC, SKILLS_DETAIL_EMPTY, SKILLS_DETAIL_EMPTY_H3,
    SKILLS_DETAIL_EMPTY_P, SKILLS_DETAIL_H2, SKILLS_DETAIL_HEAD, SKILLS_DETAIL_ICON,
    SKILLS_DETAIL_PANE, SKILLS_DETAIL_SLUG, SKILLS_DETAIL_TITLES, SKILLS_EMPTY, SKILLS_HEADER,
    SKILLS_HOT, SKILLS_ICON, SKILLS_LIST, SKILLS_META, SKILLS_ROW, SKILLS_SEARCH,
    SKILLS_SEARCH_ICON, SKILLS_SEARCH_INPUT, SKILLS_SKEL_DESC, SKILLS_SKEL_TITLE, SKILLS_STATE,
    SKILLS_STATIONS, SKILLS_STATION_BTN, SKILLS_TITLE, SKILLS_TOGGLE, SKILLS_TOGGLE_BTN,
    SKILL_CARD_ICON, SKILL_INSTALLED_BTN, SKILL_INSTALL_BTN, SKILL_MARKET_META, SKILL_SOURCE,
    TERMINAL_PANEL_HOST, WEB_CONSOLE_TOP_PADDED, WEB_CONSOLE_TOP_REVEAL,
};

// Web 专属标题栏/终端常量（native 版在 desktop/chrome.rs 与 desktop/terminal.rs）。
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use crate::shell::style::{
    API_MODAL_CANCEL, API_MODAL_SUBMIT, AUTH_LABEL, WEB_TITLEBAR, WEB_TITLEBAR_ACTIONS,
    WEB_TITLEBAR_ACTIONS_END,
    WEB_TITLEBAR_BTN, WEB_TITLEBAR_ICON, WEB_TITLEBAR_PATH_ICON_LEFT, WEB_TITLEBAR_PATH_ICON_RIGHT,
    WEB_TITLEBAR_PATH_INPUT, WEB_TITLEBAR_PATH_WRAP, WEB_TITLEBAR_REVEAL,
    WEB_TITLEBAR_SWITCH_ICON_OUTSIDE, WEB_TITLEBAR_SWITCH_WRAP, WEB_TITLEBAR_TOP,
};
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use crate::web::llm_config;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use crate::web::password_field::{AcPasswordInput, PasswordFieldStyle};
use protocol::{
    AgentRunDetailDto, ChatMessageDto, ChatTurnRequest, ConversationSummaryDto, InstalledSkillDto,
    LlmApiProvider, LlmCredentialDto, RoleCreateRequest, RoleDto, RoleUpdateRequest,
    SkillMarketItemDto, SkillRegistryDto, SseEvent, StoredChatMessageDto, SubtaskStatus,
    DEFAULT_CHAT_MAX_AGENT_STEPS,
};

/// 聊天栏工具条里的 Agent 工作模式（图：Agent / Ask / Plan / Multitask / Endless）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChatAgentMode {
    Agent,
    Ask,
    Plan,
    /// 已从模式菜单隐藏，保留以兼容协议枚举。
    #[allow(dead_code)]
    Debug,
    Multitask,
    /// 持续运行，直到用户点停止；不把阶段性回答当最终结果。
    Endless,
}

impl ChatAgentMode {
    const VISIBLE: [Self; 5] = [
        Self::Agent,
        Self::Ask,
        Self::Plan,
        Self::Multitask,
        Self::Endless,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Plan => "Plan",
            Self::Debug => "Debug",
            Self::Multitask => "Multitask",
            Self::Ask => "Ask",
            Self::Endless => "Endless",
        }
    }

    /// Endless 是单个连续长跑，不是并行扇出；busy 时仍通过停止按钮结束。
    fn allows_parallel(self) -> bool {
        matches!(self, Self::Multitask)
    }

    fn to_turn_mode(self) -> protocol::ChatTurnMode {
        match self {
            Self::Agent => protocol::ChatTurnMode::Agent,
            Self::Plan => protocol::ChatTurnMode::Plan,
            Self::Debug => protocol::ChatTurnMode::Debug,
            Self::Multitask => protocol::ChatTurnMode::Multitask,
            Self::Ask => protocol::ChatTurnMode::Ask,
            Self::Endless => protocol::ChatTurnMode::Endless,
        }
    }

    fn from_turn_mode(mode: protocol::ChatTurnMode) -> Self {
        match mode {
            protocol::ChatTurnMode::Agent => Self::Agent,
            protocol::ChatTurnMode::Plan => Self::Plan,
            protocol::ChatTurnMode::Debug => Self::Debug,
            protocol::ChatTurnMode::Multitask => Self::Multitask,
            protocol::ChatTurnMode::Ask => Self::Ask,
            protocol::ChatTurnMode::Endless => Self::Endless,
        }
    }
}

/// 聊天栏顶部"模型选择"下拉的一项。
///
/// 数据来源：用户自定义（本地持久化）+ 已开启密钥端点的 `GET {base}/models`（成功时合并）。
/// 拉不到远端模型时**不**再塞本地默认列表，仅展示自定义项。
/// - `id`：模型 ID，例如 `gpt-5.4`；既是按钮主标题（大写化后展示），也是
///   `chat_model` signal 存的值（与上游 `/v1/chat/completions` 的 `model`
///   参数一致）。
/// - `display_name`：可选副标题；多数 OpenAI 兼容列表为空，UI 不渲染副标题元素。
/// - `custom`：用户手动添加的模型，可删除。
#[derive(Debug, Clone, PartialEq)]
struct ChatModelEntry {
    id: String,
    display_name: Option<String>,
    custom: bool,
    source_credential_id: Option<String>,
}

fn load_custom_chat_models() -> Vec<CustomChatModelPref> {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        return crate::web::prefs::custom_chat_models_get();
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        return crate::desktop::files::custom_chat_models_get();
    }
    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web"),
        all(feature = "native", not(target_arch = "wasm32"))
    )))]
    {
        Vec::new()
    }
}

fn persist_custom_chat_models(items: &[CustomChatModelPref]) {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        crate::web::prefs::custom_chat_models_set(items);
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        crate::desktop::files::custom_chat_models_set(items);
    }
}

fn custom_chat_model_entries() -> Vec<ChatModelEntry> {
    load_custom_chat_models()
        .into_iter()
        .filter(|r| r.enabled)
        .map(|r| {
            let cred = r.credential_id.trim();
            let name = r.name.trim();
            ChatModelEntry {
                id: r.id,
                display_name: if name.is_empty() {
                    None
                } else {
                    Some(name.to_string())
                },
                custom: true,
                source_credential_id: if cred.is_empty() {
                    None
                } else {
                    Some(cred.to_string())
                },
            }
        })
        .collect()
}

/// 合并远端列表与自定义：远端在前；自定义仅追加远端没有的 id。
fn merge_chat_models(
    remote: Vec<ChatModelEntry>,
    custom: Vec<ChatModelEntry>,
) -> Vec<ChatModelEntry> {
    let mut out = remote;
    for c in custom {
        if !out.iter().any(|m| m.id == c.id) {
            out.push(c);
        }
    }
    out
}

#[derive(Clone, PartialEq)]
struct SavedLlmKey {
    id: String,
    label: String,
    base: String,
}

const MODEL_GROUP_CUSTOM: &str = "__custom__";
const MODEL_GROUP_OTHER: &str = "__other__";

/// 模型选择弹层中的一个分组（按 API 密钥名；自定义单独一组）。
#[derive(Clone, PartialEq)]
struct ChatModelGroup {
    key: String,
    title: String,
    models: Vec<ChatModelEntry>,
}

fn chat_model_group_key(m: &ChatModelEntry, keys: &[SavedLlmKey]) -> String {
    if m.custom {
        return MODEL_GROUP_CUSTOM.to_string();
    }
    if let Some(cid) = m.source_credential_id.as_deref() {
        if keys.iter().any(|k| k.id == cid) {
            return format!("cred:{cid}");
        }
    }
    MODEL_GROUP_OTHER.to_string()
}

fn build_chat_model_groups(models: &[ChatModelEntry], keys: &[SavedLlmKey]) -> Vec<ChatModelGroup> {
    let mut used_ids = HashSet::new();
    let mut groups = Vec::new();

    for k in keys {
        let items: Vec<ChatModelEntry> = models
            .iter()
            .filter(|m| !m.custom && m.source_credential_id.as_deref() == Some(k.id.as_str()))
            .cloned()
            .collect();
        if items.is_empty() {
            continue;
        }
        for m in &items {
            used_ids.insert(m.id.clone());
        }
        groups.push(ChatModelGroup {
            key: format!("cred:{}", k.id),
            title: k.label.clone(),
            models: items,
        });
    }

    let other: Vec<ChatModelEntry> = models
        .iter()
        .filter(|m| !m.custom && !used_ids.contains(&m.id))
        .cloned()
        .collect();
    if !other.is_empty() {
        groups.push(ChatModelGroup {
            key: MODEL_GROUP_OTHER.to_string(),
            title: "其他".into(),
            models: other,
        });
    }

    let custom: Vec<ChatModelEntry> = models.iter().filter(|m| m.custom).cloned().collect();
    if !custom.is_empty() {
        groups.push(ChatModelGroup {
            key: MODEL_GROUP_CUSTOM.to_string(),
            title: "自定义".into(),
            models: custom,
        });
    }

    groups
}

struct LlmPickerSources {
    endpoints: Vec<(String, String, String)>,
    saved: Vec<SavedLlmKey>,
}

fn credential_display_label(cred: &LlmCredentialDto) -> String {
    let label = cred.label.trim();
    if !label.is_empty() {
        return label.to_string();
    }
    match cred.provider {
        LlmApiProvider::Openai => "OpenAI".into(),
        LlmApiProvider::Anthropic => "Anthropic".into(),
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max {
        t.to_string()
    } else {
        let head: String = t.chars().take(max.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

fn saved_key_option_label(k: &SavedLlmKey) -> String {
    format!("{} · {} · {}", k.label, k.id, truncate_chars(&k.base, 28))
}

fn saved_keys_from_credentials(creds: &[LlmCredentialDto]) -> Vec<SavedLlmKey> {
    creds
        .iter()
        .map(|c| SavedLlmKey {
            id: c.id.clone(),
            label: credential_display_label(c),
            base: c.openai_v1_base.clone(),
        })
        .collect()
}

fn enabled_endpoints_from_config(
    creds: Vec<LlmCredentialDto>,
    active_id: &str,
) -> Vec<(String, String, String)> {
    let known: Vec<String> = creds.iter().map(|c| c.id.clone()).collect();
    let enabled = crate::shell::overlay_enabled_credential_ids(&known, active_id);
    creds
        .into_iter()
        .filter(|c| enabled.iter().any(|id| id == &c.id))
        .map(|c| (c.id, c.openai_v1_base, c.api_key))
        .collect()
}

async fn load_llm_picker_sources() -> LlmPickerSources {
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        let Ok(cfg) = async { crate::desktop::agent::runtime_ctx()?.llm_config_get().await }.await
        else {
            return LlmPickerSources {
                endpoints: Vec::new(),
                saved: Vec::new(),
            };
        };
        let saved = saved_keys_from_credentials(&cfg.credentials);
        let endpoints = enabled_endpoints_from_config(cfg.credentials, &cfg.active_credential_id);
        return LlmPickerSources { endpoints, saved };
    }
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        let Some(cfg) = crate::web::llm_config::fetch_llm_config().await else {
            return LlmPickerSources {
                endpoints: Vec::new(),
                saved: Vec::new(),
            };
        };
        let saved = saved_keys_from_credentials(&cfg.credentials);
        let endpoints = enabled_endpoints_from_config(cfg.credentials, &cfg.active_credential_id);
        return LlmPickerSources { endpoints, saved };
    }
    #[cfg(not(any(
        all(feature = "native", not(target_arch = "wasm32")),
        all(target_arch = "wasm32", feature = "web")
    )))]
    {
        LlmPickerSources {
            endpoints: Vec::new(),
            saved: Vec::new(),
        }
    }
}

/// 探测用：返回配置里全部凭证 `(id, base, api_key)`（含未开启的），便于测自定义绑定。
async fn load_llm_probe_credentials() -> Vec<(String, String, String)> {
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        let Ok(cfg) = async { crate::desktop::agent::runtime_ctx()?.llm_config_get().await }.await
        else {
            return Vec::new();
        };
        return cfg
            .credentials
            .into_iter()
            .map(|c| (c.id, c.openai_v1_base, c.api_key))
            .collect();
    }
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        let Some(cfg) = crate::web::llm_config::fetch_llm_config().await else {
            return Vec::new();
        };
        return cfg
            .credentials
            .into_iter()
            .map(|c| (c.id, c.openai_v1_base, c.api_key))
            .collect();
    }
    #[cfg(not(any(
        all(feature = "native", not(target_arch = "wasm32")),
        all(target_arch = "wasm32", feature = "web")
    )))]
    {
        Vec::new()
    }
}

/// 检测列表中每个模型对应端点是否可达：`model_id → ok`。
/// 同一凭证只探测一次；未绑定凭证的模型记为不正常。
async fn probe_chat_models_network(models: &[ChatModelEntry]) -> HashMap<String, bool> {
    let creds = load_llm_probe_credentials().await;
    let mut needed: HashSet<String> = HashSet::new();
    for m in models {
        if let Some(cid) = m.source_credential_id.as_deref() {
            if !cid.trim().is_empty() {
                needed.insert(cid.to_string());
            }
        }
    }
    let mut cred_ok: HashMap<String, bool> = HashMap::new();
    for (id, base, key) in &creds {
        if !needed.contains(id) {
            continue;
        }
        if base.trim().is_empty() {
            cred_ok.insert(id.clone(), false);
            continue;
        }
        let ok = probe_v1_models_endpoint(base, key).await;
        cred_ok.insert(id.clone(), ok);
    }
    let mut out = HashMap::new();
    for m in models {
        let ok = m
            .source_credential_id
            .as_deref()
            .filter(|c| !c.trim().is_empty())
            .and_then(|c| cred_ok.get(c).copied())
            .unwrap_or(false);
        out.insert(m.id.clone(), ok);
    }
    out
}

/// 只探测某个供应商（凭证）的网络，返回该供应商下模型的 `model_id → ok`。
async fn probe_chat_group_network(
    cred_id: &str,
    models: &[ChatModelEntry],
) -> HashMap<String, bool> {
    let creds = load_llm_probe_credentials().await;
    let mut ok = false;
    for (cid, base, key) in &creds {
        if cid == cred_id {
            ok = !base.trim().is_empty() && probe_v1_models_endpoint(base, key).await;
            break;
        }
    }
    models.iter().map(|m| (m.id.clone(), ok)).collect()
}

fn persist_custom_from_models(models: &[ChatModelEntry]) {
    // 保留设置页里关闭的模型（它们不在聊天栏模型列表中），
    // 其余以聊天栏当前列表为准，避免删除 / 改名后旧记录残留。
    let mut next: Vec<CustomChatModelPref> = load_custom_chat_models()
        .into_iter()
        .filter(|r| !r.enabled)
        .collect();
    for m in models.iter().filter(|m| m.custom) {
        let name = m.display_name.clone().unwrap_or_default();
        let credential_id = m.source_credential_id.clone().unwrap_or_default();
        if let Some(existing) = next.iter_mut().find(|r| r.id == m.id) {
            existing.name = name;
            existing.credential_id = credential_id;
            existing.enabled = true;
        } else {
            next.push(CustomChatModelPref {
                id: m.id.clone(),
                name,
                credential_id,
                enabled: true,
            });
        }
    }
    persist_custom_chat_models(&next);
}

fn try_add_custom_chat_model(
    draft: &str,
    cred_id: &str,
    known_keys: &[SavedLlmKey],
    mut chat_models: Signal<Vec<ChatModelEntry>>,
    mut chat_model: Signal<String>,
    mut custom_model_draft: Signal<String>,
    mut add_custom_cred: Signal<String>,
    mut adding_custom: Signal<bool>,
    mut sheet_open: Signal<bool>,
) {
    let id = draft.trim().to_string();
    if id.is_empty() {
        return;
    }
    let cred = cred_id.trim().to_string();
    let cred = if cred.is_empty() || !known_keys.iter().any(|k| k.id == cred) {
        None
    } else {
        Some(cred)
    };
    let exists_custom = chat_models().iter().any(|m| m.id == id && m.custom);
    let exists_any = chat_models().iter().any(|m| m.id == id);
    if exists_custom {
        chat_models.with_mut(|list| {
            if let Some(m) = list.iter_mut().find(|m| m.id == id && m.custom) {
                m.source_credential_id = cred;
            }
        });
        persist_custom_from_models(&chat_models());
    } else if !exists_any {
        chat_models.with_mut(|list| {
            list.push(ChatModelEntry {
                id: id.clone(),
                display_name: None,
                custom: true,
                source_credential_id: cred,
            });
        });
        persist_custom_from_models(&chat_models());
    }
    persist_chat_model(&id);
    chat_model.set(id);
    custom_model_draft.set(String::new());
    add_custom_cred.set(String::new());
    adding_custom.set(false);
    sheet_open.set(false);
}

fn apply_custom_chat_model_edit(
    id: &str,
    model_id: &str,
    cred_id: &str,
    known_keys: &[SavedLlmKey],
    mut chat_models: Signal<Vec<ChatModelEntry>>,
    mut chat_model: Signal<String>,
    mut editing_id: Signal<Option<String>>,
) {
    let next_id = model_id.trim().to_string();
    let cred = cred_id.trim().to_string();
    let cred = if cred.is_empty() || !known_keys.iter().any(|k| k.id == cred) {
        None
    } else {
        Some(cred)
    };
    let rename =
        !next_id.is_empty() && next_id != id && !chat_models().iter().any(|m| m.id == next_id);
    let applied_id = if rename { next_id } else { id.to_string() };
    chat_models.with_mut(|list| {
        if let Some(m) = list.iter_mut().find(|m| m.id == id && m.custom) {
            if rename {
                m.id = applied_id.clone();
                m.display_name = None;
            }
            m.source_credential_id = cred;
        }
    });
    persist_custom_from_models(&chat_models());
    if chat_model() == id && applied_id != id {
        persist_chat_model(&applied_id);
        chat_model.set(applied_id);
    }
    editing_id.set(None);
}

/// `search_market` 返回的按源前缀警告（见 `shared` 的 `skills` 模块）；非开发者模式隐藏底层错误串。
fn skill_market_warning_for_ui(warning: &str, developer_mode: bool) -> String {
    if developer_mode {
        return warning.to_string();
    }
    if warning.starts_with("ClawHub: ") {
        return "ClawHub：连接失败".to_string();
    }
    if warning.starts_with("腾讯 SkillHub: ") {
        return "腾讯 SkillHub：连接失败".to_string();
    }
    "技能市场：连接失败".to_string()
}

/// 整次市场请求失败时的顶层错误；非开发者模式不展示 anyhow / URL。
fn skill_market_fatal_error_for_ui(message: &str, developer_mode: bool) -> String {
    if developer_mode {
        return message.to_string();
    }
    "无法加载技能市场（连接失败）".to_string()
}

/// 侧栏「创建新角色」：在已有 `新角色01`…`新角色99` 中取最大序号 +1；忽略「新角色 2322」等非两位序号旧名。
fn next_new_role_display_name(roles: &[RoleDto]) -> String {
    const PREFIX: &str = "新角色";
    let mut max_n: u32 = 0;
    for r in roles {
        let name = r.name.trim();
        let Some(rest) = name.strip_prefix(PREFIX) else {
            continue;
        };
        let num_part = rest.trim_start();
        if num_part.len() == 2 && num_part.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(n) = num_part.parse::<u32>() {
                max_n = max_n.max(n);
            }
        }
    }
    let next = max_n.saturating_add(1);
    if next <= 99 {
        format!("新角色{:02}", next)
    } else {
        format!("新角色{}", next)
    }
}

#[derive(Clone, PartialEq)]
struct SkillMarketCardVm {
    item: SkillMarketItemDto,
    source_label: &'static str,
    downloads: String,
    stars: String,
    install_key: String,
}

/// 中间栏内容标签（角色设定 / 技能详情 / 应用详情 / 文件等可并存、可关闭）。
#[derive(Clone, PartialEq)]
enum CenterTabKind {
    Role,
    SkillInstalled {
        slug: String,
    },
    SkillMarket {
        key: String,
    },
    Plugin {
        key: String,
    },
    File {
        path: String,
    },
    /// Markdown 预览（不写入操作缓存；关闭不影响编辑草稿）。
    FileMdPreview {
        path: String,
    },
    /// HTML 内置浏览器预览（不写入操作缓存）。
    FileHtmlPreview {
        path: String,
    },
    /// PDF 内置预览（不写入操作缓存）。
    FilePdfPreview {
        path: String,
    },
    /// 图片内置预览（不写入操作缓存）。
    FileImagePreview {
        path: String,
    },
    /// 音频内置预览（播放 + 进度条；不写入操作缓存）。
    FileAudioPreview {
        path: String,
    },
    /// STL 3D 模型内置预览（不写入操作缓存）。
    FileStlPreview {
        path: String,
    },
    /// Office（含旧版 doc/xls/ppt）内置预览（不写入操作缓存）。
    FileOfficePreview {
        path: String,
    },
    /// 工具轨迹中某次编辑的前后对比（不写入操作缓存）。
    FileDiff {
        path: String,
        old_text: String,
        new_text: String,
    },
    /// Pusa 浏览器：地址栏 + iframe 浏览任意网址（url 为空时显示地址栏空态）。
    /// 插件预览时 plugin_id 有值，用于输入框桥校验与 MCP 优先调度。
    WebBrowser {
        url: String,
        plugin_id: Option<String>,
    },
}

#[derive(Clone, PartialEq)]
struct CenterTab {
    id: String,
    title: String,
    kind: CenterTabKind,
    /// 预览态（斜体）：单击打开；未修改时可被下一次单击替换。编辑后会自动钉住。
    preview: bool,
}

/// 中间栏标签右键菜单状态。
#[derive(Clone, PartialEq)]
struct CenterTabsCtxMenu {
    x: f64,
    y: f64,
    /// 右键落在具体标签上时有值；点在标签栏空白处则为 `None`。
    tab_id: Option<String>,
    /// 三点按钮唤出的快捷菜单：只显示四项常用操作。
    quick_only: bool,
}

/// 操作缓存：上次打开的中间栏标签 + 选中项（Web `localStorage` / 桌面 `center_tabs.json`）。
#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
struct CenterTabsCache {
    #[serde(default)]
    tabs: Vec<CenterTabCacheEntry>,
    #[serde(default)]
    active_id: Option<String>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct CenterTabCacheEntry {
    id: String,
    title: String,
    #[serde(flatten)]
    kind: CenterTabKindCache,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum CenterTabKindCache {
    Role,
    SkillInstalled {
        slug: String,
    },
    SkillMarket {
        key: String,
    },
    Plugin {
        key: String,
    },
    File {
        path: String,
    },
    WebBrowser {
        url: String,
        #[serde(default)]
        plugin_id: Option<String>,
    },
}

impl CenterTabKindCache {
    fn try_from_kind(kind: &CenterTabKind) -> Option<Self> {
        match kind {
            CenterTabKind::Role => Some(Self::Role),
            CenterTabKind::SkillInstalled { slug } => {
                Some(Self::SkillInstalled { slug: slug.clone() })
            }
            CenterTabKind::SkillMarket { key } => Some(Self::SkillMarket { key: key.clone() }),
            CenterTabKind::Plugin { key } => Some(Self::Plugin { key: key.clone() }),
            CenterTabKind::File { path } => Some(Self::File { path: path.clone() }),
            CenterTabKind::WebBrowser { url, plugin_id } => Some(Self::WebBrowser {
                url: url.clone(),
                plugin_id: plugin_id.clone(),
            }),
            CenterTabKind::FileDiff { .. }
            | CenterTabKind::FileMdPreview { .. }
            | CenterTabKind::FileHtmlPreview { .. }
            | CenterTabKind::FilePdfPreview { .. }
            | CenterTabKind::FileImagePreview { .. }
            | CenterTabKind::FileAudioPreview { .. }
            | CenterTabKind::FileStlPreview { .. }
            | CenterTabKind::FileOfficePreview { .. } => None,
        }
    }
}

impl From<CenterTabKindCache> for CenterTabKind {
    fn from(kind: CenterTabKindCache) -> Self {
        match kind {
            CenterTabKindCache::Role => Self::Role,
            CenterTabKindCache::SkillInstalled { slug } => Self::SkillInstalled { slug },
            CenterTabKindCache::SkillMarket { key } => Self::SkillMarket { key },
            CenterTabKindCache::Plugin { key } => Self::Plugin { key },
            CenterTabKindCache::File { path } => Self::File { path },
            CenterTabKindCache::WebBrowser { url, plugin_id } => {
                Self::WebBrowser { url, plugin_id }
            }
        }
    }
}

impl CenterTabCacheEntry {
    fn try_from_tab(tab: &CenterTab) -> Option<Self> {
        Some(Self {
            id: tab.id.clone(),
            title: tab.title.clone(),
            kind: CenterTabKindCache::try_from_kind(&tab.kind)?,
        })
    }
}

impl From<CenterTabCacheEntry> for CenterTab {
    fn from(entry: CenterTabCacheEntry) -> Self {
        Self {
            id: entry.id,
            title: entry.title,
            kind: CenterTabKind::from(entry.kind),
            preview: false,
        }
    }
}

/// 启动时从操作缓存恢复的中间栏会话（空 = 无缓存，保持首页空态）。
#[derive(Clone)]
struct CenterSessionRestore {
    tabs: Vec<CenterTab>,
    active_id: Option<String>,
    selected_skill_key: Option<String>,
    selected_plugin_key: Option<String>,
    selected_file_path: Option<String>,
}

fn read_center_tabs_cache_raw() -> Option<String> {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        return crate::web::prefs::center_tabs_get();
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        return crate::desktop::files::center_tabs_cache_get();
    }
    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web"),
        all(feature = "native", not(target_arch = "wasm32"))
    )))]
    {
        None
    }
}

fn write_center_tabs_cache_raw(raw: &str) {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        crate::web::prefs::center_tabs_set(raw);
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        crate::desktop::files::center_tabs_cache_set(raw);
    }
    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web"),
        all(feature = "native", not(target_arch = "wasm32"))
    )))]
    {
        let _ = raw;
    }
}

fn load_center_session_restore() -> CenterSessionRestore {
    let empty = CenterSessionRestore {
        tabs: Vec::new(),
        active_id: None,
        selected_skill_key: None,
        selected_plugin_key: None,
        selected_file_path: None,
    };
    let Some(raw) = read_center_tabs_cache_raw() else {
        return empty;
    };
    let Ok(cache) = serde_json::from_str::<CenterTabsCache>(&raw) else {
        return empty;
    };
    if cache.tabs.is_empty() {
        return empty;
    }
    let tabs: Vec<CenterTab> = cache.tabs.into_iter().map(CenterTab::from).collect();
    let active_id = cache
        .active_id
        .filter(|id| tabs.iter().any(|t| t.id == *id))
        .or_else(|| tabs.first().map(|t| t.id.clone()));
    let active_kind = center_active_kind(&tabs, &active_id);
    let selected_skill_key = active_kind.as_ref().and_then(center_tab_skill_key);
    let selected_plugin_key = active_kind
        .as_ref()
        .and_then(center_tab_plugin_key)
        .map(str::to_string);
    let selected_file_path = active_kind
        .as_ref()
        .and_then(center_tab_file_path)
        .map(str::to_string);
    CenterSessionRestore {
        tabs,
        active_id,
        selected_skill_key,
        selected_plugin_key,
        selected_file_path,
    }
}

fn persist_center_session(tabs: &[CenterTab], active_id: &Option<String>) {
    let cache_tabs: Vec<CenterTabCacheEntry> = tabs
        .iter()
        .filter_map(CenterTabCacheEntry::try_from_tab)
        .collect();
    if cache_tabs.is_empty() {
        write_center_tabs_cache_raw("");
        return;
    }
    let active_id = active_id
        .clone()
        .filter(|id| cache_tabs.iter().any(|t| t.id == *id));
    let cache = CenterTabsCache {
        tabs: cache_tabs,
        active_id,
    };
    if let Ok(raw) = serde_json::to_string(&cache) {
        write_center_tabs_cache_raw(&raw);
    }
}

/// 侧栏文件树展开/选中状态（桌面 `file_tree.json` / Web `localStorage`）。
#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
struct FileTreeCache {
    #[serde(default)]
    root: String,
    #[serde(default)]
    expanded: Vec<String>,
    #[serde(default)]
    selected_path: Option<String>,
}

#[derive(Clone)]
struct FileTreeRestore {
    expanded: HashSet<String>,
    selected_path: Option<String>,
    children_cache: HashMap<String, Result<Vec<super::files::FsEntryDto>, String>>,
}

fn read_file_tree_cache_raw() -> Option<String> {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        return crate::web::prefs::file_tree_get();
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        return crate::desktop::files::file_tree_state_get();
    }
    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web"),
        all(feature = "native", not(target_arch = "wasm32"))
    )))]
    {
        None
    }
}

fn write_file_tree_cache_raw(raw: &str) {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        crate::web::prefs::file_tree_set(raw);
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        crate::desktop::files::file_tree_state_set(raw);
    }
    #[cfg(not(any(
        all(target_arch = "wasm32", feature = "web"),
        all(feature = "native", not(target_arch = "wasm32"))
    )))]
    {
        let _ = raw;
    }
}

fn file_tree_roots_match(saved: &str, current: &str) -> bool {
    use std::path::Path;
    let a = saved.trim();
    let b = current.trim();
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let pa = Path::new(a);
    let pb = Path::new(b);
    let ca = pa.canonicalize().unwrap_or_else(|_| pa.to_path_buf());
    let cb = pb.canonicalize().unwrap_or_else(|_| pb.to_path_buf());
    ca == cb
}

fn file_tree_path_under_root(path: &str, root: &str) -> bool {
    use std::path::Path;
    let p = Path::new(path.trim());
    let r = Path::new(root.trim());
    if path.trim().is_empty() || root.trim().is_empty() {
        return false;
    }
    p.starts_with(r)
}

fn file_tree_existing_dir_under_root(path: &str, root: &str) -> bool {
    if !file_tree_path_under_root(path, root) {
        return false;
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        use std::path::Path;
        Path::new(path).is_dir()
    }
    #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
    {
        let _ = path;
        false
    }
}

fn file_tree_existing_path_under_root(path: &str, root: &str) -> bool {
    if !file_tree_path_under_root(path, root) {
        return false;
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        use std::path::Path;
        Path::new(path).exists()
    }
    #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
    {
        let _ = path;
        false
    }
}

fn load_file_tree_restore(root: &str) -> FileTreeRestore {
    let empty = FileTreeRestore {
        expanded: HashSet::new(),
        selected_path: None,
        children_cache: HashMap::new(),
    };
    if root.trim().is_empty() || !super::files::fs_available() {
        return empty;
    }
    let Some(raw) = read_file_tree_cache_raw() else {
        return empty;
    };
    let Ok(cache) = serde_json::from_str::<FileTreeCache>(&raw) else {
        return empty;
    };
    if !file_tree_roots_match(&cache.root, root) {
        return empty;
    }

    let mut expanded = HashSet::new();
    for dir in cache.expanded {
        let trimmed = dir.trim();
        if trimmed.is_empty() {
            continue;
        }
        if file_tree_existing_dir_under_root(trimmed, root) {
            expanded.insert(trimmed.to_string());
        }
    }

    let selected_path = cache
        .selected_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .filter(|p| file_tree_existing_path_under_root(p, root));

    let mut children_cache = HashMap::new();
    if let Some(ref sel) = selected_path {
        super::files::fs_reveal_in_tree(root, sel, &mut expanded, &mut children_cache);
    }
    let _ = super::files::fs_cache_reload_open(&mut children_cache, root, &expanded);

    FileTreeRestore {
        expanded,
        selected_path,
        children_cache,
    }
}

fn persist_file_tree_state(root: &str, expanded: &HashSet<String>, selected_path: &Option<String>) {
    let root = root.trim();
    if root.is_empty() || !super::files::fs_available() {
        write_file_tree_cache_raw("");
        return;
    }
    let mut dirs: Vec<String> = expanded
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && file_tree_path_under_root(s, root))
        .collect();
    dirs.sort();
    dirs.dedup();
    let selected_path = selected_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .filter(|p| file_tree_path_under_root(p, root));
    if dirs.is_empty() && selected_path.is_none() {
        // 仍记下当前根，避免下次把其它项目的展开误恢复；空展开即折叠态。
        let cache = FileTreeCache {
            root: root.to_string(),
            expanded: Vec::new(),
            selected_path: None,
        };
        if let Ok(raw) = serde_json::to_string(&cache) {
            write_file_tree_cache_raw(&raw);
        }
        return;
    }
    let cache = FileTreeCache {
        root: root.to_string(),
        expanded: dirs,
        selected_path,
    };
    if let Ok(raw) = serde_json::to_string(&cache) {
        write_file_tree_cache_raw(&raw);
    }
}

const CENTER_TAB_ROLE_ID: &str = "role";
/// Pusa 浏览器标签 id 前缀；可同时开多个（`web-browser:1`、`web-browser:2`…）。
const CENTER_TAB_WEB_BROWSER_PREFIX: &str = "web-browser:";

impl CenterTab {
    fn new(id: String, title: String, kind: CenterTabKind) -> Self {
        Self {
            id,
            title,
            kind,
            preview: false,
        }
    }

    fn into_preview(mut self) -> Self {
        self.preview = true;
        self
    }

    fn role() -> Self {
        Self::new(
            CENTER_TAB_ROLE_ID.to_string(),
            "角色设定".into(),
            CenterTabKind::Role,
        )
    }

    fn skill_installed(slug: String, title: String) -> Self {
        let id = format!("skill:installed:{slug}");
        Self::new(id, title, CenterTabKind::SkillInstalled { slug })
    }

    fn skill_market(key: String, title: String) -> Self {
        let id = format!("skill:market:{key}");
        Self::new(id, title, CenterTabKind::SkillMarket { key })
    }

    fn plugin(key: String, title: String) -> Self {
        let id = format!("plugin:{key}");
        Self::new(id, title, CenterTabKind::Plugin { key })
    }

    fn file(path: String) -> Self {
        let title = super::files::fs_file_title(&path);
        let id = format!("file:{path}");
        Self::new(id, title, CenterTabKind::File { path })
    }

    /// 按扩展名打开：图片/音频/PDF/STL/Office 走内置预览，其余走文本编辑器。
    fn file_or_preview(path: String) -> Self {
        if super::files::fs_is_pdf_path(&path) {
            Self::file_pdf_preview(path)
        } else if super::files::fs_is_image_path(&path) {
            Self::file_image_preview(path)
        } else if super::files::fs_is_audio_path(&path) {
            Self::file_audio_preview(path)
        } else if super::files::fs_is_stl_path(&path) {
            Self::file_stl_preview(path)
        } else if super::files::fs_is_office_path(&path) {
            Self::file_office_preview(path)
        } else {
            Self::file(path)
        }
    }

    fn file_diff(tool_id: String, path: String, old_text: String, new_text: String) -> Self {
        let name = super::files::fs_file_title(&path);
        let id = format!("file-diff:{tool_id}");
        Self::new(
            id,
            format!("编辑 · {name}"),
            CenterTabKind::FileDiff {
                path,
                old_text,
                new_text,
            },
        )
    }

    fn file_md_preview(path: String) -> Self {
        let name = super::files::fs_file_title(&path);
        let id = format!("file-md-preview:{path}");
        Self::new(
            id,
            format!("预览 · {name}"),
            CenterTabKind::FileMdPreview { path },
        )
    }

    fn file_html_preview(path: String) -> Self {
        let name = super::files::fs_file_title(&path);
        let id = format!("file-html-preview:{path}");
        Self::new(id, name, CenterTabKind::FileHtmlPreview { path })
    }

    fn file_pdf_preview(path: String) -> Self {
        let name = super::files::fs_file_title(&path);
        let id = format!("file-pdf-preview:{path}");
        Self::new(
            id,
            format!("预览 · {name}"),
            CenterTabKind::FilePdfPreview { path },
        )
    }

    fn file_image_preview(path: String) -> Self {
        let name = super::files::fs_file_title(&path);
        let id = format!("file-image-preview:{path}");
        Self::new(id, name, CenterTabKind::FileImagePreview { path })
    }

    fn file_audio_preview(path: String) -> Self {
        let name = super::files::fs_file_title(&path);
        let id = format!("file-audio-preview:{path}");
        Self::new(id, name, CenterTabKind::FileAudioPreview { path })
    }

    fn file_stl_preview(path: String) -> Self {
        let name = super::files::fs_file_title(&path);
        let id = format!("file-stl-preview:{path}");
        Self::new(
            id,
            format!("预览 · {name}"),
            CenterTabKind::FileStlPreview { path },
        )
    }

    fn file_office_preview(path: String) -> Self {
        let name = super::files::fs_file_title(&path);
        let id = format!("file-office-preview:{path}");
        Self::new(
            id,
            format!("预览 · {name}"),
            CenterTabKind::FileOfficePreview { path },
        )
    }

    /// 新建一个 Pusa 浏览器标签（每次调用都是新标签，不复用已有的）。
    ///
    /// id 取「现有浏览器标签最大序号 + 1」，保证与已打开 / 从缓存恢复的标签不撞；
    /// 老缓存里的固定 id `web-browser` 视为序号 0。
    fn web_browser(existing: &[CenterTab]) -> Self {
        let next = existing
            .iter()
            .filter(|t| matches!(t.kind, CenterTabKind::WebBrowser { .. }))
            .map(|t| {
                t.id.strip_prefix(CENTER_TAB_WEB_BROWSER_PREFIX)
                    .and_then(|n| n.parse::<u32>().ok())
                    .unwrap_or(0)
            })
            .max()
            .map_or(1, |n| n + 1);
        Self::new(
            format!("{CENTER_TAB_WEB_BROWSER_PREFIX}{next}"),
            super::browser::browser_tab_title(""),
            CenterTabKind::WebBrowser {
                url: String::new(),
                plugin_id: None,
            },
        )
    }
}

fn center_open_or_focus(tabs: &mut Vec<CenterTab>, active_id: &mut Option<String>, tab: CenterTab) {
    if let Some(existing) = tabs.iter_mut().find(|t| t.id == tab.id) {
        existing.title = tab.title;
        existing.kind = tab.kind;
        if !tab.preview {
            existing.preview = false;
        }
        *active_id = Some(existing.id.clone());
        return;
    }
    *active_id = Some(tab.id.clone());
    tabs.push(tab);
}

fn center_tab_is_dirty(tab: &CenterTab, dirty: &HashSet<String>) -> bool {
    center_tab_file_path(&tab.kind).is_some_and(|p| dirty.contains(p))
}

fn center_tab_is_file_content(kind: &CenterTabKind) -> bool {
    matches!(
        kind,
        CenterTabKind::File { .. }
            | CenterTabKind::FileMdPreview { .. }
            | CenterTabKind::FileHtmlPreview { .. }
            | CenterTabKind::FilePdfPreview { .. }
            | CenterTabKind::FileImagePreview { .. }
            | CenterTabKind::FileAudioPreview { .. }
            | CenterTabKind::FileStlPreview { .. }
            | CenterTabKind::FileOfficePreview { .. }
    )
}

/// 中间栏已打开的文件路径（去重，保持标签顺序）。
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
fn center_open_file_paths(tabs: &[CenterTab]) -> Vec<String> {
    let mut paths = Vec::new();
    for tab in tabs {
        if !center_tab_is_file_content(&tab.kind) {
            continue;
        }
        let Some(path) = center_tab_display_path(&tab.kind) else {
            continue;
        };
        let path = path.to_string();
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

/// 单击打开文件：已打开则聚焦；否则复用「未修改的预览标签」；再否则新建预览标签。
/// 返回被替换掉、需要清理草稿的旧文件路径。
fn center_open_file_click(
    tabs: &mut Vec<CenterTab>,
    active_id: &mut Option<String>,
    tab: CenterTab,
    dirty: &HashSet<String>,
) -> Option<String> {
    let tab = tab.into_preview();
    if let Some(existing) = tabs.iter_mut().find(|t| t.id == tab.id) {
        existing.title = tab.title;
        existing.kind = tab.kind;
        *active_id = Some(existing.id.clone());
        return None;
    }
    if let Some(idx) = tabs.iter().position(|t| {
        t.preview && center_tab_is_file_content(&t.kind) && !center_tab_is_dirty(t, dirty)
    }) {
        let old_path = center_tab_file_path(&tabs[idx].kind).map(str::to_string);
        let new_path = center_tab_file_path(&tab.kind).map(str::to_string);
        let forget = match (old_path, new_path) {
            (Some(old), Some(new)) if old != new => Some(old),
            (Some(old), None) => Some(old),
            _ => None,
        };
        tabs[idx] = tab;
        *active_id = Some(tabs[idx].id.clone());
        return forget;
    }
    *active_id = Some(tab.id.clone());
    tabs.push(tab);
    None
}

fn center_pin_dirty_tabs(tabs: &mut [CenterTab], dirty: &HashSet<String>) {
    for tab in tabs.iter_mut() {
        if tab.preview && center_tab_is_dirty(tab, dirty) {
            tab.preview = false;
        }
    }
}

fn center_close_others(
    tabs: &mut Vec<CenterTab>,
    active_id: &mut Option<String>,
    keep_id: &str,
) -> Vec<CenterTab> {
    let removed: Vec<CenterTab> = tabs.drain(..).filter(|t| t.id != keep_id).collect();
    if tabs.is_empty() {
        *active_id = None;
    } else {
        *active_id = Some(keep_id.to_string());
    }
    removed
}

fn center_close_to_the_right(
    tabs: &mut Vec<CenterTab>,
    active_id: &mut Option<String>,
    from_id: &str,
) -> Vec<CenterTab> {
    let Some(idx) = tabs.iter().position(|t| t.id == from_id) else {
        return Vec::new();
    };
    let removed: Vec<CenterTab> = tabs.drain((idx + 1)..).collect();
    if active_id
        .as_ref()
        .is_some_and(|id| removed.iter().any(|t| t.id == *id))
    {
        *active_id = Some(from_id.to_string());
    }
    removed
}

fn center_close_saved(
    tabs: &mut Vec<CenterTab>,
    active_id: &mut Option<String>,
    dirty: &HashSet<String>,
) -> Vec<CenterTab> {
    let mut removed = Vec::new();
    let mut i = 0;
    while i < tabs.len() {
        if center_tab_is_dirty(&tabs[i], dirty) {
            i += 1;
            continue;
        }
        removed.push(tabs.remove(i));
    }
    if tabs.is_empty() {
        *active_id = None;
    } else if active_id
        .as_ref()
        .is_some_and(|id| removed.iter().any(|t| t.id == *id))
    {
        *active_id = tabs.first().map(|t| t.id.clone());
    }
    removed
}

fn center_close_all(tabs: &mut Vec<CenterTab>, active_id: &mut Option<String>) -> Vec<CenterTab> {
    let removed = std::mem::take(tabs);
    *active_id = None;
    removed
}

fn center_apply_closed_tabs_side_effects(
    removed: &[CenterTab],
    mut selected_skill_key: Signal<Option<String>>,
    mut selected_plugin_key: Signal<Option<String>>,
    mut fs_drafts: Signal<HashMap<String, String>>,
    mut fs_baselines: Signal<HashMap<String, String>>,
    mut fs_dirty: Signal<HashSet<String>>,
    mut fs_load_errors: Signal<HashMap<String, String>>,
    mut fs_save_notice: Signal<Option<String>>,
) {
    for tab in removed {
        if let Some(key) = center_tab_skill_key(&tab.kind) {
            if selected_skill_key().as_deref() == Some(key.as_str()) {
                selected_skill_key.set(None);
            }
        }
        if let Some(key) = center_tab_plugin_key(&tab.kind) {
            if selected_plugin_key().as_deref() == Some(key) {
                selected_plugin_key.set(None);
            }
        }
        if let Some(path) = center_tab_file_path(&tab.kind) {
            let path = path.to_string();
            fs_drafts.with_mut(|m| {
                fs_baselines.with_mut(|b| {
                    fs_dirty.with_mut(|d| {
                        fs_load_errors.with_mut(|e| {
                            fs_forget_open_file(&path, m, b, d, e);
                        });
                    });
                });
            });
            fs_save_notice.set(None);
        }
    }
}

fn center_close_tab(
    tabs: &mut Vec<CenterTab>,
    active_id: &mut Option<String>,
    id: &str,
) -> Option<CenterTab> {
    let idx = tabs.iter().position(|t| t.id == id)?;
    let removed = tabs.remove(idx);
    if active_id.as_deref() == Some(id) {
        *active_id = if tabs.is_empty() {
            None
        } else {
            Some(tabs[idx.min(tabs.len().saturating_sub(1))].id.clone())
        };
    }
    Some(removed)
}

fn center_active_kind(tabs: &[CenterTab], active_id: &Option<String>) -> Option<CenterTabKind> {
    let id = active_id.as_deref()?;
    tabs.iter().find(|t| t.id == id).map(|t| t.kind.clone())
}

fn center_tab_skill_key(kind: &CenterTabKind) -> Option<String> {
    match kind {
        CenterTabKind::SkillInstalled { slug } => Some(slug.clone()),
        CenterTabKind::SkillMarket { key } => Some(key.clone()),
        CenterTabKind::Role
        | CenterTabKind::Plugin { .. }
        | CenterTabKind::File { .. }
        | CenterTabKind::FileMdPreview { .. }
        | CenterTabKind::FileHtmlPreview { .. }
        | CenterTabKind::FilePdfPreview { .. }
        | CenterTabKind::FileImagePreview { .. }
        | CenterTabKind::FileAudioPreview { .. }
        | CenterTabKind::FileStlPreview { .. }
        | CenterTabKind::FileOfficePreview { .. }
        | CenterTabKind::FileDiff { .. }
        | CenterTabKind::WebBrowser { .. } => None,
    }
}

fn center_tab_plugin_key(kind: &CenterTabKind) -> Option<&str> {
    match kind {
        CenterTabKind::Plugin { key } => Some(key.as_str()),
        _ => None,
    }
}

fn center_tab_file_path(kind: &CenterTabKind) -> Option<&str> {
    match kind {
        CenterTabKind::File { path } => Some(path.as_str()),
        _ => None,
    }
}

/// 状态栏路径：普通文件、Markdown 预览或编辑对比标签。
fn center_tab_display_path(kind: &CenterTabKind) -> Option<&str> {
    match kind {
        CenterTabKind::File { path }
        | CenterTabKind::FileMdPreview { path }
        | CenterTabKind::FileHtmlPreview { path }
        | CenterTabKind::FilePdfPreview { path }
        | CenterTabKind::FileImagePreview { path }
        | CenterTabKind::FileAudioPreview { path }
        | CenterTabKind::FileStlPreview { path }
        | CenterTabKind::FileOfficePreview { path }
        | CenterTabKind::FileDiff { path, .. } => Some(path.as_str()),
        _ => None,
    }
}

fn is_markdown_path(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            e.eq_ignore_ascii_case("md")
                || e.eq_ignore_ascii_case("markdown")
                || e.eq_ignore_ascii_case("mdx")
        })
}

/// 切换工作区根后刷新文件树信号，并切到「文件」侧栏。
fn apply_opened_project_root(
    root: String,
    mut fs_root_path: Signal<String>,
    mut fs_expanded: Signal<HashSet<String>>,
    mut fs_children_cache: Signal<HashMap<String, Result<Vec<super::files::FsEntryDto>, String>>>,
    mut fs_selected_path: Signal<Option<String>>,
    mut fs_create_mode: Signal<Option<super::files::FsCreateKind>>,
    mut fs_create_name: Signal<String>,
    mut fs_create_parent: Signal<Option<String>>,
    mut recent_project_dirs: Signal<Vec<String>>,
    mut active_tab: Signal<&'static str>,
    mut center_tabs: Signal<Vec<CenterTab>>,
    mut active_center_id: Signal<Option<String>>,
    mut plugin_refresh_tick: Signal<u64>,
) {
    use std::path::Path;
    fs_root_path.set(root.clone());
    fs_expanded.set(HashSet::new());
    fs_children_cache.set(HashMap::new());
    fs_selected_path.set(None);
    fs_create_mode.set(None);
    fs_create_name.set(String::new());
    fs_create_parent.set(None);
    recent_project_dirs.set(super::files::fs_recent_project_dirs());
    active_tab.set("files");
    center_tabs.with_mut(|tabs| {
        tabs.retain(|tab| match &tab.kind {
            CenterTabKind::File { path }
            | CenterTabKind::FileMdPreview { path }
            | CenterTabKind::FileHtmlPreview { path }
            | CenterTabKind::FilePdfPreview { path }
            | CenterTabKind::FileImagePreview { path }
            | CenterTabKind::FileAudioPreview { path }
            | CenterTabKind::FileStlPreview { path }
            | CenterTabKind::FileOfficePreview { path }
            | CenterTabKind::FileDiff { path, .. } => Path::new(path).starts_with(Path::new(&root)),
            _ => true,
        });
    });
    let tabs = center_tabs();
    let active_ok = active_center_id()
        .as_ref()
        .is_some_and(|id| tabs.iter().any(|t| t.id == *id));
    if !active_ok {
        active_center_id.set(tabs.first().map(|t| t.id.clone()));
    }
    // 切根后重扫「我的应用」（例如从 monorepo 进入 applications/{app}）。
    plugin_refresh_tick.with_mut(|n| *n = n.wrapping_add(1));
}

fn is_primary_modifier(mods: Modifiers) -> bool {
    mods.contains(Modifiers::SUPER)
        || mods.contains(Modifiers::CONTROL)
        || mods.contains(Modifiers::META)
}

fn is_mod_char_shortcut(e: &KeyboardEvent, ch: &str) -> bool {
    let Key::Character(c) = e.key() else {
        return false;
    };
    c.eq_ignore_ascii_case(ch) && is_primary_modifier(e.modifiers())
}

/// 读取中间栏文本编辑器当前选区（无选中则 `None`）。
async fn read_file_editor_selection() -> Option<String> {
    let script = r#"return (() => {
  const ta = document.querySelector('textarea[data-editor-textarea]');
  if (!ta || typeof ta.selectionStart !== 'number') return '';
  if (ta.selectionStart === ta.selectionEnd) return '';
  return ta.value.slice(ta.selectionStart, ta.selectionEnd);
})();"#;
    match document::eval(script).join::<String>().await {
        Ok(s) if !s.trim().is_empty() => Some(s),
        _ => None,
    }
}

/// 将编辑器选区格式化为可带入 Chat 的 Markdown 代码块（含语言与相对路径）。
fn format_editor_selection_for_chat(path: &str, workspace_root: &str, selected: &str) -> String {
    let code = selected.trim_end();
    let rel = std::path::Path::new(path)
        .strip_prefix(std::path::Path::new(workspace_root))
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.replace('\\', "/"));
    let lang = super::syntax::language_from_path(path);
    if lang == "plain" {
        format!("```{rel}\n{code}\n```\n")
    } else {
        format!("```{lang} {rel}\n{code}\n```\n")
    }
}

/// Cmd/Ctrl+L：打开侧边 Chat；若编辑器有选区则一并写入输入框。
fn open_chat_with_optional_editor_selection(
    mut show_chat: Signal<bool>,
    mut chat_can_send: Signal<bool>,
    file_path: Option<String>,
    workspace_root: String,
) {
    spawn(async move {
        // 先读选区，再 show_chat，避免布局重绘抢焦点导致选区丢失。
        let selected = if file_path.is_some() {
            read_file_editor_selection().await
        } else {
            None
        };
        show_chat.set(true);
        if let (Some(path), Some(sel)) = (file_path.as_ref(), selected.as_ref()) {
            let payload = format_editor_selection_for_chat(path, &workspace_root, sel);
            ce_insert_text(COMPOSER_ROOT_MAIN, &payload);
            chat_can_send.set(true);
        }
        ce_focus_end(COMPOSER_ROOT_MAIN);
    });
}

/// 新建 `extensions/` 插件后：切到文件侧栏，展开并选中该目录；成功提示走全局 toast。
fn apply_created_extension_plugin(
    plugin_path: String,
    fs_root_path: Signal<String>,
    mut fs_expanded: Signal<HashSet<String>>,
    mut fs_children_cache: Signal<HashMap<String, Result<Vec<super::files::FsEntryDto>, String>>>,
    mut fs_selected_path: Signal<Option<String>>,
    toast: super::toast::ToastCtx,
    mut active_tab: Signal<&'static str>,
    mut fs_section_open: Signal<bool>,
) {
    use std::path::Path;
    let root = fs_root_path();
    let extension_dir = Path::new(&plugin_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| Path::new(&root).join("extensions"));
    let extension_dir_s = extension_dir.to_string_lossy().into_owned();
    fs_expanded.with_mut(|open| {
        open.insert(root.clone());
        open.insert(extension_dir_s.clone());
    });
    fs_children_cache.with_mut(|cache| {
        #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
        {
            use crate::desktop::files::list_dir;
            for dir in [&root, &extension_dir_s, &plugin_path] {
                if let Ok(entries) = list_dir(Path::new(dir)) {
                    cache.insert(
                        dir.to_string(),
                        Ok(entries
                            .into_iter()
                            .map(|e| super::files::FsEntryDto {
                                name: e.name,
                                path: e.path,
                                is_dir: e.is_dir,
                            })
                            .collect()),
                    );
                }
            }
        }
        #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
        {
            // WASM: cache 预热由组件的 use_effect 异步完成，这里先标记 None 占位
            for dir in [&root, &extension_dir_s, &plugin_path] {
                cache.insert(dir.to_string(), Ok(Vec::new()));
            }
        }
    });
    fs_selected_path.set(Some(plugin_path.clone()));
    fs_section_open.set(true);
    active_tab.set("files");
    // 相对工作区路径，避免绝对路径在 toast 里折成「已创建插件：/」+ 下一行。
    let display = Path::new(&plugin_path)
        .strip_prefix(Path::new(&root))
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| plugin_path.replace('\\', "/"));
    toast.success(format!("已创建插件：{display}"));
}

/// 新建 `applications/` 应用后：将该目录设为当前项目并打开；刷新应用列表。
fn apply_created_local_application(
    app_path: String,
    fs_root_path: Signal<String>,
    fs_expanded: Signal<HashSet<String>>,
    fs_children_cache: Signal<HashMap<String, Result<Vec<super::files::FsEntryDto>, String>>>,
    fs_selected_path: Signal<Option<String>>,
    fs_create_mode: Signal<Option<super::files::FsCreateKind>>,
    fs_create_name: Signal<String>,
    fs_create_parent: Signal<Option<String>>,
    recent_project_dirs: Signal<Vec<String>>,
    active_tab: Signal<&'static str>,
    center_tabs: Signal<Vec<CenterTab>>,
    active_center_id: Signal<Option<String>>,
    mut fs_section_open: Signal<bool>,
    toast: super::toast::ToastCtx,
    mut plugin_refresh_tick: Signal<u64>,
) {
    use std::path::Path;
    let display = Path::new(&app_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(app_path.as_str())
        .to_string();
    spawn(async move {
        match super::files::fs_set_workspace_root(&app_path).await {
            Ok(root) => {
                apply_opened_project_root(
                    root,
                    fs_root_path,
                    fs_expanded,
                    fs_children_cache,
                    fs_selected_path,
                    fs_create_mode,
                    fs_create_name,
                    fs_create_parent,
                    recent_project_dirs,
                    active_tab,
                    center_tabs,
                    active_center_id,
                    plugin_refresh_tick,
                );
                fs_section_open.set(true);
                toast.success(format!("已创建并打开项目：{display}"));
            }
            Err(e) => {
                fs_section_open.set(true);
                plugin_refresh_tick.with_mut(|n| *n = n.wrapping_add(1));
                toast.error(format!("已创建应用，但打开项目失败：{e}"));
            }
        }
    });
}

fn fs_forget_open_file(
    path: &str,
    drafts: &mut HashMap<String, String>,
    baselines: &mut HashMap<String, String>,
    dirty: &mut HashSet<String>,
    load_errors: &mut HashMap<String, String>,
) {
    drafts.remove(path);
    baselines.remove(path);
    dirty.remove(path);
    load_errors.remove(path);
}

/// 聊天点文件：显示侧栏 FILES、展开祖先目录、选中路径、打开中间栏。
/// 返回解析后的绝对/工作区路径；空串表示无效。
fn reveal_and_select_workspace_file(
    path: &str,
    mut show_sidebar: Signal<bool>,
    mut sidebar_shutting_down: Signal<bool>,
    mut show_center: Signal<bool>,
    mut center_shutting_down: Signal<bool>,
    mut active_tab: Signal<&'static str>,
    mut fs_section_open: Signal<bool>,
    fs_root_path: Signal<String>,
    mut fs_expanded: Signal<HashSet<String>>,
    mut fs_children_cache: Signal<HashMap<String, Result<Vec<super::files::FsEntryDto>, String>>>,
    mut fs_selected_path: Signal<Option<String>>,
    mut fs_save_notice: Signal<Option<String>>,
) -> String {
    let resolved = super::files::fs_resolve_tool_path(path);
    let resolved = if resolved.is_empty() {
        path.trim().to_string()
    } else {
        resolved
    };
    if resolved.is_empty() {
        return String::new();
    }
    let root = fs_root_path();
    fs_children_cache.with_mut(|cache| {
        fs_expanded.with_mut(|open| {
            super::files::fs_reveal_in_tree(&root, &resolved, open, cache);
        });
    });
    fs_selected_path.set(Some(resolved.clone()));
    fs_save_notice.set(None);
    fs_section_open.set(true);
    active_tab.set("files");
    if sidebar_shutting_down() {
        sidebar_shutting_down.set(false);
    }
    show_sidebar.set(true);
    if center_shutting_down() {
        center_shutting_down.set(false);
    }
    show_center.set(true);
    resolved
}

/// 聊天附件点目录：显示侧栏 FILES、展开祖先，并切换该目录本身的展开/折叠。
fn reveal_and_expand_workspace_dir(
    path: &str,
    mut show_sidebar: Signal<bool>,
    mut sidebar_shutting_down: Signal<bool>,
    mut active_tab: Signal<&'static str>,
    mut fs_section_open: Signal<bool>,
    fs_root_path: Signal<String>,
    mut fs_expanded: Signal<HashSet<String>>,
    mut fs_children_cache: Signal<HashMap<String, Result<Vec<super::files::FsEntryDto>, String>>>,
    mut fs_selected_path: Signal<Option<String>>,
    mut fs_save_notice: Signal<Option<String>>,
) -> String {
    let resolved = super::files::fs_resolve_tool_path(path);
    let resolved = if resolved.is_empty() {
        path.trim().to_string()
    } else {
        resolved
    };
    if resolved.is_empty() {
        return String::new();
    }
    let root = fs_root_path();
    let opening = !fs_expanded().contains(&resolved);
    fs_children_cache.with_mut(|cache| {
        fs_expanded.with_mut(|open| {
            super::files::fs_reveal_in_tree(&root, &resolved, open, cache);
            if opening {
                open.insert(resolved.clone());
            } else {
                open.remove(&resolved);
            }
        });
        if opening {
            #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
            {
                use crate::desktop::files::list_dir;
                use std::path::Path;
                if let Ok(entries) = list_dir(Path::new(&resolved)) {
                    cache.insert(
                        resolved.clone(),
                        Ok(entries
                            .into_iter()
                            .map(|e| super::files::FsEntryDto {
                                name: e.name,
                                path: e.path,
                                is_dir: e.is_dir,
                            })
                            .collect()),
                    );
                }
            }
            #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
            {
                // WASM: 标记为空，由组件 use_effect 异步拉取
                cache.insert(resolved.clone(), Ok(Vec::new()));
            }
        }
    });
    fs_selected_path.set(Some(resolved.clone()));
    fs_save_notice.set(None);
    fs_section_open.set(true);
    active_tab.set("files");
    if sidebar_shutting_down() {
        sidebar_shutting_down.set(false);
    }
    show_sidebar.set(true);
    resolved
}

/// 输入区附件 chip 点击：文件打开中间栏并侧栏选中；目录在侧栏切换展开/折叠。
fn activate_pending_attachment_path(
    path: &str,
    is_dir: bool,
    show_sidebar: Signal<bool>,
    sidebar_shutting_down: Signal<bool>,
    show_center: Signal<bool>,
    center_shutting_down: Signal<bool>,
    active_tab: Signal<&'static str>,
    fs_section_open: Signal<bool>,
    fs_root_path: Signal<String>,
    fs_expanded: Signal<HashSet<String>>,
    fs_children_cache: Signal<HashMap<String, Result<Vec<super::files::FsEntryDto>, String>>>,
    fs_selected_path: Signal<Option<String>>,
    fs_save_notice: Signal<Option<String>>,
    mut center_tabs: Signal<Vec<CenterTab>>,
    mut active_center_id: Signal<Option<String>>,
    toast: super::toast::ToastCtx,
) {
    if !super::files::fs_available() {
        toast.error("Web 端无法打开本机文件，请使用桌面版。");
        return;
    }
    if is_dir {
        let _ = reveal_and_expand_workspace_dir(
            path,
            show_sidebar,
            sidebar_shutting_down,
            active_tab,
            fs_section_open,
            fs_root_path,
            fs_expanded,
            fs_children_cache,
            fs_selected_path,
            fs_save_notice,
        );
        return;
    }
    let resolved = reveal_and_select_workspace_file(
        path,
        show_sidebar,
        sidebar_shutting_down,
        show_center,
        center_shutting_down,
        active_tab,
        fs_section_open,
        fs_root_path,
        fs_expanded,
        fs_children_cache,
        fs_selected_path,
        fs_save_notice,
    );
    if resolved.is_empty() {
        return;
    }
    center_tabs.with_mut(|tabs| {
        active_center_id.with_mut(|active| {
            center_open_or_focus(tabs, active, CenterTab::file_or_preview(resolved));
        });
    });
}

/// 聊天消息列表滚动容器（`scrollTop` / `scrollHeight`）。
const AC_CHAT_THREAD_DOM_ID: &str = "ac-chat-thread";
/// 距底部超过该像素才显示「回到底部」；隐藏要用更小的滞后阈值，避免边界抖。
const CHAT_JUMP_BOTTOM_SHOW_PX: f64 = 160.0;
/// 已显示时，距底部低于该像素才隐藏（须小于 `CHAT_JUMP_BOTTOM_SHOW_PX`）。
const CHAT_JUMP_BOTTOM_HIDE_PX: f64 = 80.0;
/// 用户离开底部的判定（切断流式吸底）。须远小于 `CHAT_JUMP_BOTTOM_SHOW_PX`：
/// 若用显示阈值，`onscroll` 里再 stick 会把小幅上滑立刻拽回，导致「上翻不动」。
const CHAT_FOLLOW_BREAK_PX: f64 = 8.0;

/// 轮数到这个量级就该提醒开新任务：上下文越长，模型越容易翻旧账、答得越散。
const CHAT_NEW_TASK_HINT_TURNS: usize = 50;

/// 侧栏默认宽度（像素），与 `main.css` 中 `.ac-sidebar` 一致。
const AC_SIDEBAR_DEFAULT_WIDTH_PX: f64 = 280.0;
/// 侧栏拖曳最小宽度（默认的约 2/3）；不再因拖窄而自动完全收起。
const AC_SIDEBAR_MIN_WIDTH_PX: f64 = AC_SIDEBAR_DEFAULT_WIDTH_PX * 2.0 / 3.0;
const AC_SIDEBAR_MAX_WIDTH_PX: f64 = AC_SIDEBAR_DEFAULT_WIDTH_PX;
/// 拖曳越过阈值后，侧栏宽度收至 0 的过渡时长（与 `.ac-sidebar-shutting` 的 CSS 一致）。
#[cfg(all(target_arch = "wasm32", feature = "web"))]
const AC_SIDEBAR_AUTO_COLLAPSE_ANIM_MS: u32 = 500;
/// 中间栏收起过渡时长（与 `.ac-center` / `.ac-chat` 的 CSS 一致）。
const AC_CENTER_AUTO_COLLAPSE_ANIM_MS: u32 = 220;

/// 对话区默认/最小/最大宽度（像素），与 `main.css` 中 `.ac-chat` 一致。
const AC_CHAT_DEFAULT_WIDTH_PX: f64 = 380.0;
const AC_CHAT_MIN_WIDTH_PX: f64 = 280.0;
const AC_CHAT_MAX_WIDTH_PX: f64 = 560.0;

/// 右侧会话历史栏：默认 / 可拖上限（与 `main.css` 一致）。
/// 最窄档见 [`chat_history_closed_width_px`]：必须跟 rem 基准走，写死 36px 在
/// 12–14px rem 下会多出数像素给标题，出现半个字残影。
const AC_CHAT_HISTORY_DEFAULT_WIDTH_PX: f64 = 256.0;
const AC_CHAT_HISTORY_MIN_WIDTH_PX: f64 = 140.0;
const AC_CHAT_HISTORY_MAX_WIDTH_PX: f64 = 360.0;
/// 接近最窄时吸附到纯图标宽，避免停在半个字中间态（滞回：展开须拖出该带）。
const AC_CHAT_HISTORY_SNAP_ZONE_PX: f64 = 20.0;

/// 与 `main.css` `html` rem 分档一致（12 / 14 / 16 / 17）。
fn root_font_size_px() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(rem) = document_root_font_size_px() {
            return rem;
        }
    }
    let w = console_layout_width_px();
    if w >= 2880.0 {
        17.0
    } else if w >= 2200.0 {
        16.0
    } else if w >= 1600.0 {
        14.0
    } else {
        12.0
    }
}

#[cfg(target_arch = "wasm32")]
fn document_root_font_size_px() -> Option<f64> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let el = document.document_element()?;
    let style = window.get_computed_style(&el).ok()??;
    let value = style.get_property_value("font-size").ok()?;
    let px = value
        .trim()
        .trim_end_matches("px")
        .trim()
        .parse::<f64>()
        .ok()?;
    (px.is_finite() && px > 0.0).then_some(px)
}

/// 最窄图标栏（px）：左右 inset 0.25rem + 图标 1.75rem + border-box 左边框 1px。
/// 与 item `padding` / `gap` 同值；`is-rail` 类彻底藏标题。
fn chat_history_closed_width_px() -> f64 {
    (2.25 * root_font_size_px() + 1.0).round()
}

/// 将拖拽宽度吸附到纯图标档（带滞回，避免卡在半露字）。
fn chat_history_snap_width(raw: f64, closed: f64, from_rail: bool) -> f64 {
    let raw = raw.clamp(closed, AC_CHAT_HISTORY_MAX_WIDTH_PX);
    let snap_at = closed + AC_CHAT_HISTORY_SNAP_ZONE_PX;
    if from_rail {
        // 从纯图标展开：必须拖出吸附带才离开，否则仍锁在 closed。
        if raw <= snap_at {
            closed
        } else {
            raw
        }
    } else if raw <= snap_at {
        closed
    } else {
        raw
    }
}

/// 中间栏底部终端默认/最小/最大高度（像素）。
const AC_TERMINAL_DEFAULT_HEIGHT_PX: f64 = 240.0;
const AC_TERMINAL_MIN_HEIGHT_PX: f64 = 120.0;
const AC_TERMINAL_MAX_HEIGHT_PX: f64 = 480.0;

#[cfg(target_arch = "wasm32")]
fn console_layout_width_px() -> f64 {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .filter(|w| w.is_finite() && *w > 0.0)
        .unwrap_or(1200.0)
}

#[cfg(not(target_arch = "wasm32"))]
fn console_layout_width_px() -> f64 {
    1200.0
}

/// 对话区拉到最大宽度时，中间栏剩余宽度（视为中间栏最小宽度）。
fn center_width_at_chat_max(show_sidebar: bool, sidebar_width: f64) -> f64 {
    let sidebar_w = if show_sidebar { sidebar_width } else { 0.0 };
    (console_layout_width_px() - sidebar_w - AC_CHAT_MAX_WIDTH_PX).max(0.0)
}

/// 中间栏最小宽度下再左拖该值的 1/3 即自动收起中间栏。
fn center_collapse_overshoot_px(show_sidebar: bool, sidebar_width: f64) -> f64 {
    center_width_at_chat_max(show_sidebar, sidebar_width) / 3.0
}

/// 当前 slug 是否在「已装备」列表中（与服务器 `EQUIPPED_SKILLS_KEY` 语义一致）。
/// 兼容全路径 key（如 `binance/spot`）与 basename（`spot`）的双向匹配。
fn skill_slug_equipped(equipped_slugs: &[String], slug: &str) -> bool {
    let slug_lc = slug.to_ascii_lowercase();
    let slug_base = slug_lc
        .rsplit('/')
        .next()
        .unwrap_or(slug_lc.as_str())
        .to_string();
    equipped_slugs.iter().any(|s| {
        let s_lc = s.to_ascii_lowercase();
        if s_lc == slug_lc {
            return true;
        }
        let s_base = s_lc.rsplit('/').next().unwrap_or(s_lc.as_str());
        s_base == slug_base.as_str()
    })
}

fn skill_equip_button_label(slugs: &[String], slug: &str) -> &'static str {
    if skill_slug_equipped(slugs, slug) {
        "忘却"
    } else {
        "学习"
    }
}

fn skill_source_label(source: &str) -> &'static str {
    match source {
        "clawhub" => "ClawHub",
        "tencent-skillhub" => "腾讯 SkillHub",
        _ => "技能市场",
    }
}

/// 技能市场下载站（与 `shared::skills::registries` 对齐）；API 未返回前作兜底。
fn default_skill_market_stations() -> Vec<SkillRegistryDto> {
    vec![
        SkillRegistryDto {
            id: "clawhub".into(),
            name: "ClawHub".into(),
            homepage: "https://clawhub.ai".into(),
        },
        SkillRegistryDto {
            id: "tencent-skillhub".into(),
            name: "腾讯 SkillHub".into(),
            homepage: "https://skillhub.tencent.com".into(),
        },
    ]
}

fn skill_station_warning_matches(warning: &str, station_id: &str) -> bool {
    match station_id {
        "clawhub" => warning.starts_with("ClawHub"),
        "tencent-skillhub" => warning.starts_with("腾讯 SkillHub"),
        _ => true,
    }
}

fn skill_metric(value: i64) -> String {
    if value >= 10_000 {
        format!("{:.1}w", value as f64 / 10_000.0)
    } else {
        value.to_string()
    }
}

/// 用户未做过任何选择时的兜底 chat 模型 ID（也用于服务端模型列表清空的极端情况）。
const DEFAULT_CHAT_MODEL_ID: &str = "gpt-5.4";

/// 聊天栏 chat_model 信号的初始值。
///
/// Web：优先复用 `localStorage` 里上次保存的选择；桌面读 prefs 同理。
/// 无缓存时用 [`DEFAULT_CHAT_MODEL_ID`]。远端列表失败时不再注入内置模型清单，
/// 但已选中的 ID 仍可继续用于发请求（可配合自定义模型）。
fn initial_chat_model() -> String {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        if let Some(saved) = crate::web::prefs::chat_model_get() {
            return saved;
        }
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        if let Some(saved) = crate::desktop::files::chat_model_get() {
            return saved;
        }
    }
    DEFAULT_CHAT_MODEL_ID.to_string()
}

/// 将当前 chat 模型 ID 持久化到本地偏好（Web 用 `localStorage`，桌面写应用数据目录）。
fn persist_chat_model(model_id: &str) {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        crate::web::prefs::chat_model_set(model_id);
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        crate::desktop::files::chat_model_set(model_id);
    }
}

fn initial_chat_agent_mode() -> ChatAgentMode {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        if let Some(saved) = crate::web::prefs::chat_agent_mode_get() {
            if let Some(mode) = protocol::ChatTurnMode::parse_persist(&saved) {
                return ChatAgentMode::from_turn_mode(mode);
            }
        }
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        if let Some(saved) = crate::desktop::files::chat_agent_mode_get() {
            if let Some(mode) = protocol::ChatTurnMode::parse_persist(&saved) {
                return ChatAgentMode::from_turn_mode(mode);
            }
        }
    }
    ChatAgentMode::Agent
}

fn persist_chat_agent_mode(mode: ChatAgentMode) {
    let raw = mode.to_turn_mode().as_str();
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        crate::web::prefs::chat_agent_mode_set(raw);
    }
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        crate::desktop::files::chat_agent_mode_set(raw);
    }
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
const AC_SIDEBAR_AUTO_COLLAPSE_YIELD_MS: u32 = 20;

/// 实盘资产「资产明细」每页条数（OKX 估值分项 + 持仓较多时分页展示）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum ConsoleResizeKind {
    Sidebar,
    Chat,
    ChatHistory,
    Terminal,
}

/// 一次性置底（打开会话 / 加载历史）。不用于流式跟随，也不在靠近底部时持续吸底。
#[cfg(target_arch = "wasm32")]
fn schedule_chat_thread_scroll_bottom() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(
            &wasm_bindgen::JsValue::UNDEFINED,
        ))
        .await;
        let Some(w) = web_sys::window() else {
            return;
        };
        let Some(doc) = w.document() else {
            return;
        };
        let Some(el) = doc.get_element_by_id(AC_CHAT_THREAD_DOM_ID) else {
            return;
        };
        let Ok(he) = el.dyn_into::<web_sys::HtmlElement>() else {
            return;
        };
        he.set_scroll_top(he.scroll_height());
        if let Ok(inners) = doc.query_selector_all("[data-ac-inner-scroll=\"true\"]") {
            for i in 0..inners.length() {
                if let Some(node) = inners.item(i) {
                    if let Ok(inner) = node.dyn_into::<web_sys::HtmlElement>() {
                        inner.set_scroll_top(inner.scroll_height());
                    }
                }
            }
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn schedule_chat_thread_scroll_bottom() {
    // 桌面 WebView：commit 后再走两帧 rAF，等新气泡和输入框收起完成布局。
    let _ = dioxus::document::eval(
        r#"(function(){
  // 一次性置底同时恢复流式跟随（常驻监听读这个全局标志）。
  window.__acChatFollow = true;
  const go = () => {
    const el = document.getElementById('ac-chat-thread');
    if (!el) return;
    el.scrollTop = el.scrollHeight;
    el.querySelectorAll('[data-ac-inner-scroll="true"]').forEach((n) => {
      n.scrollTop = n.scrollHeight;
    });
  };
  go();
  if (typeof requestAnimationFrame === 'function') {
    requestAnimationFrame(() => {
      go();
      requestAnimationFrame(go);
    });
  }
})()"#,
    );
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn chat_scroll_metrics_show_jump(
    scroll_top: f64,
    scroll_height: f64,
    client_height: f64,
    currently_shown: bool,
) -> Option<bool> {
    if !scroll_top.is_finite() || !scroll_height.is_finite() || !client_height.is_finite() {
        return None;
    }
    if scroll_height <= 0.0 || client_height <= 0.0 {
        return None;
    }
    let dist = (scroll_height - scroll_top - client_height).max(0.0);
    Some(if currently_shown {
        dist >= CHAT_JUMP_BOTTOM_HIDE_PX
    } else {
        dist > CHAT_JUMP_BOTTOM_SHOW_PX
    })
}

fn set_show_jump_bottom(mut show_jump_bottom: Signal<bool>, show: bool) {
    if show_jump_bottom() != show {
        show_jump_bottom.set(show);
    }
}

/// 桌面常驻 JS 监听回传的视图状态：是否显示「回到底部」+ 当前所处提问下标。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, serde::Deserialize)]
struct ChatThreadViewState {
    #[serde(default)]
    show: bool,
    #[serde(default)]
    active: Option<usize>,
}

/// 左侧短条导航：最近 10 条用户提问的消息下标。
fn chat_nav_msg_idxs(msgs: &[UiChatMessage]) -> Vec<usize> {
    let all: Vec<usize> = msgs
        .iter()
        .enumerate()
        .filter(|(_, m)| matches!(m, UiChatMessage::User { .. }))
        .map(|(i, _)| i)
        .collect();
    let skip = all.len().saturating_sub(10);
    all.into_iter().skip(skip).collect()
}

/// 该在聊天栏上方提醒开新任务吗？返回 `Some(当前轮数)` 表示要提醒。
///
/// 「稍后」按会话 id 记，所以换一个长会话会重新提醒，同一个会话不会反复骚扰。
fn new_task_hint_turns(
    chat_messages: Signal<Vec<UiChatMessage>>,
    active_conversation_id: Signal<String>,
    dismissed: Signal<Option<String>>,
) -> Option<usize> {
    let turns = {
        let msgs = chat_messages.read();
        checkpoints_bridge::user_turn_count(&msgs, msgs.len())
    };
    if turns < CHAT_NEW_TASK_HINT_TURNS {
        return None;
    }
    let dismissed_here =
        dismissed.read().as_deref() == Some(active_conversation_id.read().as_str());
    (!dismissed_here).then_some(turns)
}

/// 定位到某条历史提问：滚动聊天列表，使其贴到视口顶部附近。
fn scroll_chat_thread_to_msg(msg_idx: usize) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // 一次性定位＝离开最新位置，切断流式吸底。
        let _ = dioxus::document::eval(&format!(
            r#"(function(){{
  window.__acChatFollow = false;
  const el = document.getElementById('{id}');
  if (!el) return;
  const a = el.querySelector('[data-ac-msg-idx="{idx}"]');
  if (!a) return;
  const top =
    a.getBoundingClientRect().top - el.getBoundingClientRect().top + el.scrollTop;
  el.scrollTop = Math.max(0, top - 12);
}})()"#,
            id = AC_CHAT_THREAD_DOM_ID,
            idx = msg_idx,
        ));
    }
    #[cfg(target_arch = "wasm32")]
    {
        let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(AC_CHAT_THREAD_DOM_ID))
        else {
            return;
        };
        let Ok(Some(a)) = el.query_selector(&format!("[data-ac-msg-idx=\"{msg_idx}\"]")) else {
            return;
        };
        let top = a.get_bounding_client_rect().top() - el.get_bounding_client_rect().top()
            + f64::from(el.scroll_top());
        el.set_scroll_top((top - 12.0).max(0.0) as i32);
    }
}

/// Web：只读 `#ac-chat-thread`。量不到则保持现状（不把按钮打灭）。
#[cfg(target_arch = "wasm32")]
fn chat_thread_show_jump_from_dom(currently_shown: bool) -> Option<bool> {
    use wasm_bindgen::JsCast;
    let w = web_sys::window()?;
    let doc = w.document()?;
    let el = doc.get_element_by_id(AC_CHAT_THREAD_DOM_ID)?;
    let he = el.dyn_into::<web_sys::HtmlElement>().ok()?;
    chat_scroll_metrics_show_jump(
        f64::from(he.scroll_top()),
        f64::from(he.scroll_height()),
        f64::from(he.client_height()),
        currently_shown,
    )
}

/// Web：只读 `#ac-chat-thread` 距底像素；量不到返回 `None`。
#[cfg(target_arch = "wasm32")]
fn chat_thread_dist_from_dom() -> Option<f64> {
    use wasm_bindgen::JsCast;
    let w = web_sys::window()?;
    let doc = w.document()?;
    let el = doc.get_element_by_id(AC_CHAT_THREAD_DOM_ID)?;
    let he = el.dyn_into::<web_sys::HtmlElement>().ok()?;
    let dist =
        f64::from(he.scroll_height()) - f64::from(he.scroll_top()) - f64::from(he.client_height());
    dist.is_finite().then(|| dist.max(0.0))
}

/// Web：只读 DOM，算出当前视口所处的提问消息下标（视口顶部之前最后一条）。
#[cfg(target_arch = "wasm32")]
fn chat_thread_active_msg_from_dom() -> Option<usize> {
    use wasm_bindgen::JsCast;
    let w = web_sys::window()?;
    let doc = w.document()?;
    let el = doc.get_element_by_id(AC_CHAT_THREAD_DOM_ID)?;
    let nodes = el.query_selector_all("[data-ac-msg-idx]").ok()?;
    if nodes.length() == 0 {
        return None;
    }
    let top = el.get_bounding_client_rect().top();
    let mut active = None;
    for i in 0..nodes.length() {
        let Some(node) = nodes.item(i) else { continue };
        let Ok(item) = node.dyn_into::<web_sys::Element>() else {
            continue;
        };
        let idx = item
            .get_attribute("data-ac-msg-idx")
            .and_then(|v| v.parse::<usize>().ok());
        let Some(idx) = idx else { continue };
        if item.get_bounding_client_rect().top() - top <= 24.0 {
            active = Some(idx);
        } else {
            break;
        }
    }
    active
}

/// 桌面端：只认长期 JS 监听（`#ac-chat-thread` 的 scroll / 内容变化），带显示滞后。
#[cfg(not(target_arch = "wasm32"))]
fn chat_jump_bottom_listen_js() -> String {
    format!(
        r#"(async () => {{
  const SHOW_PX = {show_px};
  const HIDE_PX = {hide_px};
  const BREAK_PX = {break_px};
  const ID = '{id}';
  let last = false;
  let lastActive = null;
  let bound = null;
  let ro = null;
  let contentMo = null;
  // 流式跟随：默认吸底；用户上翻（距底超过 BREAK_PX）立即切断。
  // 「回到底部」按钮仍用 SHOW/HIDE 滞后；切勿在 onscroll 路径里 stick，
  // 否则小幅上滑会被立刻拽回，永远到不了显示阈值。
  // 只有一次性置底动作（回到底部按钮 / 发送 / 切换会话）会重新打开跟随。
  if (typeof window.__acChatFollow !== 'boolean') window.__acChatFollow = true;
  const distOf = (el) => Math.max(0, el.scrollHeight - el.scrollTop - el.clientHeight);
  const stick = (el) => {{
    if (window.__acChatFollow === false) return;
    if (distOf(el) > 1) el.scrollTop = el.scrollHeight;
    // 单条回答 / Endless 时间线的内层滚动也要跟到最新内容。
    el.querySelectorAll('[data-ac-inner-scroll="true"]').forEach((n) => {{
      n.scrollTop = n.scrollHeight;
    }});
  }};
  /** 当前所处的提问：视口顶部（留 24px 余量）之前最后一条 user 消息。 */
  const activeOf = (el) => {{
    const list = el.querySelectorAll('[data-ac-msg-idx]');
    if (!list.length) return null;
    const top = el.getBoundingClientRect().top;
    let active = Number(list[0].getAttribute('data-ac-msg-idx'));
    for (let i = 0; i < list.length; i++) {{
      if (list[i].getBoundingClientRect().top - top <= 24) {{
        active = Number(list[i].getAttribute('data-ac-msg-idx'));
      }} else {{
        break;
      }}
    }}
    return active;
  }};
  const report = (doStick) => {{
    const el = bound;
    if (!el) return;
    const sh = el.scrollHeight;
    const ch = el.clientHeight;
    if (!(sh > 0) || !(ch > 0)) return;
    // 仅内容/尺寸变化时跟随到底；scroll 事件路径禁止 stick。
    if (doStick) stick(el);
    const dist = distOf(el);
    const show = last ? dist >= HIDE_PX : dist > SHOW_PX;
    const active = activeOf(el);
    if (last === show && lastActive === active) return;
    last = show;
    lastActive = active;
    try {{ dioxus.send({{ show: show, active: active }}); }} catch (_) {{}}
  }};
  const onContent = () => report(true);
  const onScroll = () => {{
    const el = bound;
    if (!el) return;
    // 程序化置底的 scroll 事件 dist≈0，不会误判成用户上翻。
    if (distOf(el) > BREAK_PX) window.__acChatFollow = false;
    report(false);
  }};
  const bind = () => {{
    const el = document.getElementById(ID);
    if (!el) return;
    if (el === bound) return;
    if (bound) bound.removeEventListener('scroll', onScroll);
    if (ro) {{ try {{ ro.disconnect(); }} catch (_) {{}} ro = null; }}
    if (contentMo) {{ try {{ contentMo.disconnect(); }} catch (_) {{}} contentMo = null; }}
    bound = el;
    el.addEventListener('scroll', onScroll, {{ passive: true }});
    if (typeof ResizeObserver === 'function') {{
      ro = new ResizeObserver(onContent);
      ro.observe(el);
    }}
    contentMo = new MutationObserver(onContent);
    contentMo.observe(el, {{ childList: true, subtree: true, characterData: true }});
    report(true);
  }};
  bind();
  const mo = new MutationObserver(bind);
  mo.observe(document.documentElement, {{ childList: true, subtree: true }});
}})()"#,
        show_px = CHAT_JUMP_BOTTOM_SHOW_PX,
        hide_px = CHAT_JUMP_BOTTOM_HIDE_PX,
        break_px = CHAT_FOLLOW_BREAK_PX,
        id = AC_CHAT_THREAD_DOM_ID,
    )
}

/// 为本轮请求准备终端快照。
///
/// 只要终端面板开着且有输出就附带，**不再用关键词猜用户意图**：
/// 快照只在模型真的调用 `read_terminal_error` 时才进入上下文，
/// 提前过滤不会省任何上下文，只会让「查看控制台报错」「看看终端输出」
/// 这类没命中词表的说法拿不到数据（工具被调用时只能回一句不可用）。
///
/// Ask 模式不跑工具循环，没有消费方，直接不附带。
fn terminal_snapshot_for_turn(mode: ChatAgentMode) -> Option<String> {
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        if matches!(mode, ChatAgentMode::Ask) {
            return None;
        }
        crate::desktop::terminal::read_active_terminal_tail()
    }
    #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
    {
        let _ = mode;
        None
    }
}

#[cfg(test)]
mod jump_bottom_visibility_tests {
    use super::*;

    fn show_at(dist: f64, currently_shown: bool) -> Option<bool> {
        // scroll_top = scroll_height - client_height - dist
        let client_height = 300.0;
        let scroll_height = 800.0;
        let scroll_top = scroll_height - client_height - dist;
        chat_scroll_metrics_show_jump(scroll_top, scroll_height, client_height, currently_shown)
    }

    #[test]
    fn hidden_until_past_show_threshold() {
        assert_eq!(show_at(160.0, false), Some(false));
        assert_eq!(show_at(160.1, false), Some(true));
    }

    #[test]
    fn shown_until_below_hide_threshold() {
        assert_eq!(show_at(80.0, true), Some(true));
        assert_eq!(show_at(79.9, true), Some(false));
    }

    #[test]
    fn hysteresis_band_keeps_current() {
        assert_eq!(show_at(100.0, false), Some(false));
        assert_eq!(show_at(100.0, true), Some(true));
    }

    #[test]
    fn invalid_metrics_do_not_toggle() {
        assert_eq!(chat_scroll_metrics_show_jump(0.0, 0.0, 300.0, true), None);
        assert_eq!(
            chat_scroll_metrics_show_jump(f64::NAN, 800.0, 300.0, false),
            None
        );
    }
}

#[cfg(target_arch = "wasm32")]
async fn ui_sleep_ms(ms: u32) {
    gloo_timers::future::TimeoutFuture::new(ms).await;
}

#[cfg(all(not(target_arch = "wasm32"), feature = "native"))]
async fn ui_sleep_ms(ms: u32) {
    tokio::time::sleep(std::time::Duration::from_millis(ms as u64)).await;
}

#[cfg(all(not(target_arch = "wasm32"), not(feature = "native")))]
async fn ui_sleep_ms(ms: u32) {
    std::thread::sleep(std::time::Duration::from_millis(ms as u64));
}

const PET_PNG: Asset = asset!("/assets/images/pet.png");
const LOGO_PNG: Asset = asset!("/assets/images/Pusa.png");

/// Web：未配置服务端密钥且本地无 Key 时，在发送前弹出填写 OpenAI 凭证（非 Web 目标为空实现）。
#[cfg(all(target_arch = "wasm32", feature = "web"))]
#[component]
fn OpenAiSetupModal(
    mut modal_visible: Signal<bool>,
    mut api_key: Signal<String>,
    mut base: Signal<String>,
    mut llm_server_openai: Signal<Option<bool>>,
) -> Element {
    rsx! {
        if modal_visible() {
            div { class: API_MODAL_BACKDROP,
                div { class: API_MODAL,
                    h2 { class: API_MODAL_TITLE, "配置 API Key" }
                    p { class: API_MODAL_DESC,
                    "data-desc": true,
                        "服务端未设置模型配置。请填写 OpenAI（sk-…）或 Anthropic（sk-ant-…）格式的 API Key，以及兼容端点的 Base URL（以 /v1 结尾）；配置将保存到服务端数据库。"
                    }
                    div { class: API_MODAL_FIELD,
                        label { class: AUTH_LABEL, "API Key"
                            AcPasswordInput {
                                placeholder: "sk-… 或 sk-ant-…",
                                value: api_key,
                                variant: PasswordFieldStyle::Modal,
                            }
                        }
                    }
                    div { class: API_MODAL_FIELD,
                        label { class: AUTH_LABEL, "Base URL"
                            input {
                                r#type: "text",
                                class: API_MODAL_INPUT,
                                placeholder: "https://api.openai.com/v1",
                                value: "{base()}",
                                oninput: move |e| base.set(e.value()),
                            }
                        }
                        p { class: API_MODAL_HELP, "留空 Base 则使用官方 https://api.openai.com/v1" }
                    }
                    div { class: API_MODAL_ACTIONS,
                        button {
                            r#type: "button",
                            class: API_MODAL_CANCEL,
                            onclick: move |_| modal_visible.set(false),
                            "取消"
                        }
                        button {
                            r#type: "button",
                            class: API_MODAL_SUBMIT,
                            onclick: move |_| {
                                let k = api_key().trim().to_string();
                                if k.is_empty() {
                                    return;
                                }
                                let b = base().trim().to_string();
                                let base_final = if b.is_empty() {
                                    llm_config::DEFAULT_OPENAI_V1_BASE.to_string()
                                } else {
                                    b
                                };
                                spawn(async move {
                                    if llm_config::save_llm_config(&k, &base_final).await.is_some() {
                                        modal_visible.set(false);
                                        llm_server_openai.set(Some(true));
                                    } else if let Some(v) = llm_config::fetch_server_openai_configured().await {
                                        llm_server_openai.set(Some(v));
                                    }
                                });
                            },
                            "保存并继续"
                        }
                    }
                }
            }
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", feature = "web")))]
#[component]
#[allow(unused_variables)]
fn OpenAiSetupModal(
    mut modal_visible: Signal<bool>,
    mut api_key: Signal<String>,
    mut base: Signal<String>,
    mut llm_server_openai: Signal<Option<bool>>,
) -> Element {
    rsx! {}
}

fn welcome_chat_messages() -> Vec<UiChatMessage> {
    vec![UiChatMessage::Assistant {
        id: None,
        content: "您好！我是 Pusa，有什么问题都可以问我。".into(),
        agent_run_id: None,
        thinking: UiAgentThinking::idle(),
    }]
}

fn clear_chat_message_edit(
    mut chat_editing_msg_idx: Signal<Option<usize>>,
    mut chat_edit_pending: Signal<Vec<ChatPendingAttachment>>,
    mut chat_edit_can_send: Signal<bool>,
    mut chat_edit_seed_html: Signal<String>,
    mut chat_edit_epoch: Signal<u64>,
) {
    if chat_editing_msg_idx().is_none() {
        return;
    }
    chat_editing_msg_idx.set(None);
    chat_edit_pending.set(Vec::new());
    chat_edit_can_send.set(false);
    chat_edit_seed_html.set(String::new());
    chat_edit_epoch += 1;
    ce_clear_now(COMPOSER_ROOT_EDIT);
}

fn push_composer_attachment(
    root: &str,
    mut pending: Signal<Vec<ChatPendingAttachment>>,
    mut can_send: Signal<bool>,
    att: ChatPendingAttachment,
) {
    pending.write().push(att.clone());
    can_send.set(true);
    // insertChip：有 caret / 上次 caret 则插到该处，否则追加末尾；插入后 caret 在 chip 后。
    ce_insert_chip(root, &chip_html(&att));
}

fn stored_message_to_ui(message: StoredChatMessageDto) -> Option<UiChatMessage> {
    match message.role.as_str() {
        "user" => {
            let segs = parse_user_message_segments(&message.content, &[]);
            let attachments = segs
                .iter()
                .filter_map(|seg| match seg {
                    ChatUserSeg::Attachment(att) => Some(att.clone()),
                    ChatUserSeg::Text(_) => None,
                })
                .collect();
            Some(UiChatMessage::User {
                id: Some(message.id),
                content: message.content,
                attachments,
                segs,
            })
        }
        "assistant" => Some(UiChatMessage::Assistant {
            id: Some(message.id),
            content: message.content,
            agent_run_id: message.agent_run_id,
            thinking: UiAgentThinking::idle(),
        }),
        _ => None,
    }
}

fn stored_messages_to_ui(messages: Vec<StoredChatMessageDto>) -> Vec<UiChatMessage> {
    let out = messages
        .into_iter()
        .filter_map(stored_message_to_ui)
        .collect::<Vec<_>>();
    if out.is_empty() {
        welcome_chat_messages()
    } else {
        out
    }
}

fn visible_conversation_title(title: &str) -> Option<String> {
    let title = title.trim();
    if title.is_empty() || title == "新会话" || title == "默认会话" {
        None
    } else {
        Some(title.to_string())
    }
}

/// 分叉窗口标题：优先沿用父会话名，无名时退回「回撤 + 那条消息的首行」。
fn fork_conversation_title(parent_title: Option<&str>, message: &str) -> String {
    if let Some(title) = parent_title.and_then(visible_conversation_title) {
        return format!("{title} · 回撤");
    }
    let line = message
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let short: String = line.chars().take(20).collect();
    if short.is_empty() {
        "回撤分支".to_string()
    } else {
        format!("回撤 · {short}")
    }
}

/// 回撤到这条用户消息之前：新建分叉窗口承接后续对话，本窗口的历史和文件都不动。
///
/// 开窗口必须留在同步的事件回调里（新窗口挂当前窗口的上下文），真正改文件的
/// 还原再丢给异步任务；同时先落一份「回撤前」快照，让回撤本身也能被回撤。
fn revert_to_before_message(
    msgs: &[UiChatMessage],
    msg_idx: usize,
    conversation_id: String,
    parent_title: Option<&str>,
    title_hint: &str,
    toast: super::toast::ToastCtx,
) {
    let ordinal = checkpoints_bridge::user_turn_ordinal(msgs, msg_idx);
    if !checkpoints_bridge::has_snapshot(&conversation_id, ordinal) {
        toast.warning("这条消息之前还没有工作区快照，无法回撤。");
        return;
    }
    let fork_id = checkpoints_bridge::new_fork_conversation_id();
    checkpoints_bridge::save_fork_prefix(
        &conversation_id,
        ordinal,
        &fork_id,
        &fork_conversation_title(parent_title, title_hint),
        msgs,
        msg_idx,
    );
    checkpoints_bridge::open_fork_window(fork_id.clone());
    spawn(async move {
        match checkpoints_bridge::revert_to(conversation_id, ordinal, fork_id).await {
            Ok(report) => {
                let mut msg = format!(
                    "已回撤到这条消息之前：恢复 {} 个文件，清理 {} 个新增文件。",
                    report.written, report.deleted
                );
                if report.skipped > 0 {
                    msg.push_str(&format!("另有 {} 个文件不在快照范围内。", report.skipped));
                }
                toast.success(msg);
            }
            Err(e) => toast.error(e),
        }
    });
}

/// 会话历史右键菜单：目标会话 + 视口坐标（`position: fixed`，绕过面板 overflow）。
#[derive(Clone, PartialEq)]
struct ChatHistoryCtxMenu {
    conversation_id: String,
    x: f64,
    y: f64,
}

/// 删除会话后刷新列表：若删的是当前会话则切到下一项或新建；否则只更新列表。
fn spawn_delete_conversation_and_refresh(
    id: String,
    mut conversations: Signal<Vec<ConversationSummaryDto>>,
    mut active_conversation_id: Signal<String>,
    mut chat_messages: Signal<Vec<UiChatMessage>>,
    mut chat_scroll_bottom_request: Signal<u64>,
    mut chat_title_editing: Signal<bool>,
    mut chat_title_editing_id: Signal<Option<String>>,
    mut chat_title_draft: Signal<String>,
    mut chat_history_error: Signal<Option<String>>,
    mut chat_messages_cache: Signal<HashMap<String, Vec<UiChatMessage>>>,
    mut chat_live_turns: Signal<HashMap<u64, ChatLiveTurn>>,
    mut chat_busy: Signal<bool>,
    abort_controllers: Rc<dyn Fn(String)>,
) {
    spawn(async move {
        abort_controllers(id.clone());
        chat_live_turns
            .write()
            .retain(|_, t| t.conversation_id != id);
        if active_conversation_id() == id {
            chat_busy.set(false);
        }
        chat_messages_cache.write().remove(&id);
        let was_active = active_conversation_id() == id;
        match delete_conversation(id).await {
            Ok(()) => match list_conversations().await {
                Ok(list) => {
                    if was_active {
                        if let Some(first) = list.first().cloned() {
                            conversations.set(list);
                            let live = chat_live_turns();
                            if conversation_has_live_turn(&live, &first.id) {
                                if let Some(msgs) =
                                    chat_messages_cache.read().get(&first.id).cloned()
                                {
                                    active_conversation_id.set(first.id.clone());
                                    chat_messages.set(msgs);
                                    chat_busy.set(true);
                                    chat_scroll_bottom_request += 1;
                                } else {
                                    active_conversation_id.set(first.id.clone());
                                    chat_busy.set(true);
                                    match load_conversation_messages(first.id.clone(), 200).await {
                                        Ok(messages) => {
                                            chat_messages.set(stored_messages_to_ui(
                                                checkpoints_bridge::with_fork_prefix(
                                                    &first.id, messages,
                                                ),
                                            ));
                                            chat_scroll_bottom_request += 1;
                                        }
                                        Err(_) => chat_messages.set(welcome_chat_messages()),
                                    }
                                }
                            } else {
                                active_conversation_id.set(first.id.clone());
                                chat_busy.set(false);
                                match load_conversation_messages(first.id.clone(), 200).await {
                                    Ok(messages) => {
                                        chat_messages.set(stored_messages_to_ui(
                                            checkpoints_bridge::with_fork_prefix(
                                                &first.id, messages,
                                            ),
                                        ));
                                        chat_scroll_bottom_request += 1;
                                    }
                                    Err(_) => chat_messages.set(welcome_chat_messages()),
                                }
                            }
                        } else {
                            match create_conversation().await {
                                Ok(created) => {
                                    active_conversation_id.set(created.id.clone());
                                    conversations.set(vec![created]);
                                    chat_messages.set(welcome_chat_messages());
                                    chat_busy.set(false);
                                }
                                Err(e) => chat_history_error.set(Some(e.to_string())),
                            }
                        }
                    } else {
                        conversations.set(list);
                    }
                    chat_title_editing.set(false);
                    chat_title_editing_id.set(None);
                    chat_title_draft.set(String::new());
                    chat_history_error.set(None);
                }
                Err(e) => chat_history_error.set(Some(e.to_string())),
            },
            Err(e) => chat_history_error.set(Some(e.to_string())),
        }
    });
}

fn format_duration_ms(duration_ms: Option<i64>) -> String {
    let Some(ms) = duration_ms else {
        return "计时中".into();
    };
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.1} s", ms as f64 / 1000.0)
    }
}

/// 已落库的耗时；缺失字段显示为破折号（兼容旧 run）。
fn format_stored_duration_ms(duration_ms: Option<i64>) -> String {
    match duration_ms {
        Some(ms) => format_duration_ms(Some(ms)),
        None => "—".into(),
    }
}

/// token 数量：一万以内写千分位全量，以上折成 `12.3k`。
fn format_token_count(tokens: i64) -> String {
    if tokens < 0 {
        return "—".to_string();
    }
    if tokens < 10_000 {
        let digits = tokens.to_string();
        let mut out = String::with_capacity(digits.len() + 4);
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        out
    } else {
        format!("{:.1}k", tokens as f64 / 1000.0)
    }
}

fn format_step_timing_breakdown(
    duration_ms: Option<i64>,
    cpu_ms: Option<i64>,
    io_ms: Option<i64>,
    block_ms: Option<i64>,
) -> String {
    let total = format_stored_duration_ms(duration_ms);
    if cpu_ms.is_none() && io_ms.is_none() && block_ms.is_none() {
        return total;
    }
    format!(
        "{total}（CPU {} · IO {} · 阻塞 {}）",
        format_stored_duration_ms(cpu_ms),
        format_stored_duration_ms(io_ms),
        format_stored_duration_ms(block_ms)
    )
}

fn upsert_thinking_step_index(thinking: &mut UiAgentThinking, index: usize) -> usize {
    if let Some(pos) = thinking.steps.iter().position(|s| s.index == index) {
        return pos;
    }
    thinking.steps.push(UiThinkingStep {
        index,
        phase: StepPhase::Thinking,
        model_text: String::new(),
        tools: Vec::new(),
        duration_ms: None,
        usage: None,
    });
    thinking.steps.len() - 1
}

fn with_assistant_at<F>(msgs: &mut [UiChatMessage], idx: usize, f: F)
where
    F: FnOnce(&mut String, &mut UiAgentThinking),
{
    if let Some(UiChatMessage::Assistant {
        content, thinking, ..
    }) = msgs.get_mut(idx)
    {
        f(content, thinking);
    }
}

#[derive(Clone, PartialEq)]
struct ChatLiveTurn {
    conversation_id: String,
    assistant_idx: usize,
}

fn conversation_has_live_turn(live: &HashMap<u64, ChatLiveTurn>, cid: &str) -> bool {
    live.values().any(|t| t.conversation_id == cid)
}

fn stash_conversation_messages(
    cid: &str,
    messages: Vec<UiChatMessage>,
    mut cache: Signal<HashMap<String, Vec<UiChatMessage>>>,
) {
    if cid.is_empty() {
        return;
    }
    cache.write().insert(cid.to_string(), messages);
}

fn read_conversation_messages(
    cid: &str,
    active_id: &str,
    chat_messages: Signal<Vec<UiChatMessage>>,
    cache: Signal<HashMap<String, Vec<UiChatMessage>>>,
) -> Vec<UiChatMessage> {
    if cid == active_id {
        chat_messages()
    } else {
        cache.peek().get(cid).cloned().unwrap_or_default()
    }
}

fn write_conversation_messages(
    cid: &str,
    active_id: &str,
    msgs: Vec<UiChatMessage>,
    mut chat_messages: Signal<Vec<UiChatMessage>>,
    mut cache: Signal<HashMap<String, Vec<UiChatMessage>>>,
) {
    cache.write().insert(cid.to_string(), msgs.clone());
    if cid == active_id {
        chat_messages.set(msgs);
    }
}

/// 开一个新任务：先把当前会话的消息存回缓存，再建会话并把聊天状态复位。
///
/// 顶栏 `+` 与聊天栏的长会话提示条都走这里，两条入口的行为不会漂移。
#[allow(clippy::too_many_arguments)]
fn open_new_task(
    mut active_conversation_id: Signal<String>,
    mut conversations: Signal<Vec<ConversationSummaryDto>>,
    mut chat_messages: Signal<Vec<UiChatMessage>>,
    chat_messages_cache: Signal<HashMap<String, Vec<UiChatMessage>>>,
    mut chat_busy: Signal<bool>,
    mut chat_title_editing: Signal<bool>,
    mut chat_title_editing_id: Signal<Option<String>>,
    mut chat_title_draft: Signal<String>,
    mut chat_history_error: Signal<Option<String>>,
) {
    stash_conversation_messages(
        &active_conversation_id(),
        chat_messages(),
        chat_messages_cache,
    );
    spawn(async move {
        match create_conversation().await {
            Ok(conversation) => {
                let id = conversation.id.clone();
                let mut list = conversations();
                list.retain(|item| item.id != id);
                list.insert(0, conversation);
                conversations.set(list);
                active_conversation_id.set(id);
                chat_messages.set(welcome_chat_messages());
                chat_busy.set(false);
                chat_title_editing.set(false);
                chat_title_editing_id.set(None);
                chat_title_draft.set(String::new());
                chat_history_error.set(None);
            }
            Err(e) => chat_history_error.set(Some(e.to_string())),
        }
    });
}

/// 子任务行状态 → 样式：执行中高亮，已完成划掉并变灰。
fn subtask_row_class(status: SubtaskStatus) -> &'static str {
    match status {
        SubtaskStatus::Pending => CHAT_SUBTASK_ROW_PENDING,
        SubtaskStatus::Running => CHAT_SUBTASK_ROW_RUNNING,
        SubtaskStatus::Done => CHAT_SUBTASK_ROW_DONE,
        SubtaskStatus::Failed => CHAT_SUBTASK_ROW_FAILED,
    }
}

/// 将单条 SSE 事件应用到指定助手气泡（并行 Multitask 时不能总打最后一条）。
fn apply_chat_sse_event(
    ev: SseEvent,
    msgs: &mut Vec<UiChatMessage>,
    assistant_idx: usize,
    err_text: &mut Option<String>,
) {
    match ev {
        SseEvent::AgentStepStart { index, .. } => {
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                thinking.status = ThinkingStatus::Running;
                thinking.expanded = true;
                let _ = upsert_thinking_step_index(thinking, index);
            });
        }
        SseEvent::AgentThinking { index } => {
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                let pos = upsert_thinking_step_index(thinking, index);
                thinking.steps[pos].phase = StepPhase::Thinking;
            });
        }
        SseEvent::ThinkingDelta { step_index, text } => {
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                let pos = upsert_thinking_step_index(thinking, step_index);
                thinking.steps[pos].model_text.push_str(&text);
            });
        }
        SseEvent::AnswerDelta { text } => {
            with_assistant_at(msgs, assistant_idx, |content, _thinking| {
                content.push_str(&text);
            });
        }
        SseEvent::Delta { text } => {
            // Legacy Delta: phase-aware routing (never dual-write).
            // Running (thinking / observing) → thinking panel only;
            // after AgentFinalizing (status Done) → answer bubble only.
            with_assistant_at(msgs, assistant_idx, |content, thinking| {
                if matches!(thinking.status, ThinkingStatus::Running) {
                    let index = thinking.steps.last().map(|s| s.index).unwrap_or(1);
                    let pos = upsert_thinking_step_index(thinking, index);
                    thinking.steps[pos].model_text.push_str(&text);
                } else {
                    content.push_str(&text);
                }
            });
        }
        SseEvent::AgentObserving { index } => {
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                let pos = upsert_thinking_step_index(thinking, index);
                thinking.steps[pos].phase = StepPhase::Observing;
            });
        }
        SseEvent::ToolStart {
            id,
            name,
            args,
            step_index,
            ..
        } => {
            let id = id.clone();
            let name = name.clone();
            let args = args.clone();
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                let index = step_index.unwrap_or_else(|| thinking.steps.len().max(1));
                let pos = upsert_thinking_step_index(thinking, index);
                let step = &mut thinking.steps[pos];
                step.phase = StepPhase::Observing;
                if let Some(tool) = step.tools.iter_mut().find(|t| t.id == id.as_str()) {
                    if !name.is_empty() {
                        tool.name = name;
                    }
                    if !args.is_empty() {
                        tool.args = args;
                    }
                    tool.status = ToolStatus::Running;
                } else {
                    step.tools.push(UiThinkingTool {
                        id,
                        name,
                        args,
                        summary: None,
                        status: ToolStatus::Running,
                    });
                }
            });
        }
        SseEvent::ToolResult { id, summary, .. } => {
            let id = id.clone();
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                for step in thinking.steps.iter_mut() {
                    if let Some(tool) = step.tools.iter_mut().find(|t| t.id == id) {
                        tool.summary = Some(summary.clone());
                        tool.status = ToolStatus::Done;
                    }
                }
            });
        }
        SseEvent::AgentStepDone {
            index,
            model_output,
            duration_ms,
            usage,
            ..
        } => {
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                let pos = upsert_thinking_step_index(thinking, index);
                let step = &mut thinking.steps[pos];
                if !model_output.is_empty() {
                    step.model_text = model_output.clone();
                }
                step.phase = StepPhase::Done;
                step.duration_ms = duration_ms;
                // 覆盖而非累加：一步就是一次上游调用，重复广播同一 step 不能把用量翻倍。
                step.usage = usage;
            });
        }
        SseEvent::AgentFinalizing => {
            with_assistant_at(msgs, assistant_idx, |content, thinking| {
                thinking.status = ThinkingStatus::Done;
                thinking.expanded = true;
                if thinking.total_duration_ms.is_none() {
                    let sum: i64 = thinking.steps.iter().filter_map(|s| s.duration_ms).sum();
                    if sum > 0 {
                        thinking.total_duration_ms = Some(sum);
                    }
                }
                // 无工具时正文曾进思考面板，收尾 AnswerDelta 后再清掉与气泡重复的「思考」。
                thinking.clear_thoughts_duplicating_answer(content);
            });
        }
        SseEvent::TurnPersisted {
            user_message_id,
            assistant_message_id,
            agent_run_id,
            ..
        } => {
            if let Some(UiChatMessage::Assistant {
                id,
                agent_run_id: run_id,
                thinking,
                ..
            }) = msgs.get_mut(assistant_idx)
            {
                if id.is_none() {
                    *id = Some(assistant_message_id);
                    *run_id = Some(agent_run_id);
                    thinking.status = ThinkingStatus::Done;
                    thinking.expanded = true;
                }
            }
            if assistant_idx > 0 {
                if let Some(UiChatMessage::User { id, .. }) = msgs.get_mut(assistant_idx - 1) {
                    if id.is_none() {
                        *id = Some(user_message_id);
                    }
                }
            }
        }
        SseEvent::Error { message } => {
            *err_text = Some(crate::chat::friendly_chat_error_message(&message));
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                thinking.status = ThinkingStatus::Error;
                thinking.expanded = true;
                // 超时/上游失败时收起「思考中」转圈，避免步骤停在 Thinking。
                for step in &mut thinking.steps {
                    if matches!(step.phase, StepPhase::Thinking | StepPhase::Observing) {
                        step.phase = StepPhase::Done;
                    }
                }
            });
        }
        // 心跳只用于判活，界面无需任何反馈。
        SseEvent::Heartbeat => {}
        // 子任务进度不进消息气泡，统一由输入框上方的面板消费。
        SseEvent::SubtaskPlan { .. } | SseEvent::SubtaskUpdate { .. } => {}
        // 终端委托在流回调里直接处理，不进消息列表。
        SseEvent::TerminalExec { .. } => {}
        // 运行生命周期事件：取消/拒绝直接落成用户可见的提示，其余不进气泡。
        SseEvent::RunStarted { .. } => {}
        SseEvent::RunCancelled { reason, .. } => {
            let msg = if reason.trim().is_empty() {
                "本轮已取消".to_string()
            } else {
                format!("本轮已取消：{reason}")
            };
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                thinking.status = ThinkingStatus::Done;
                thinking.expanded = true;
            });
            if err_text.is_none() {
                *err_text = Some(msg);
            }
        }
        SseEvent::TurnRejected { reason, detail, .. } => {
            let msg = if detail.trim().is_empty() {
                format!("本轮未被受理：{reason}")
            } else {
                format!("{reason}：{detail}")
            };
            with_assistant_at(msgs, assistant_idx, |_, thinking| {
                thinking.status = ThinkingStatus::Error;
            });
            if err_text.is_none() {
                *err_text = Some(msg);
            }
        }
        SseEvent::Done => {}
    }
}

pub(super) fn copy_text_to_clipboard(text: String) {
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    {
        if let Some(window) = web_sys::window() {
            let clipboard = window.navigator().clipboard();
            let _ = clipboard.write_text(&text);
        }
    }

    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        let _ = crate::desktop::files::clipboard_set_text(&text);
    }

    #[cfg(all(
        not(all(target_arch = "wasm32", feature = "web")),
        not(all(feature = "native", not(target_arch = "wasm32")))
    ))]
    {
        let _ = text;
    }
}

fn build_agent_run_full_text(detail: &AgentRunDetailDto) -> String {
    let mut out = String::new();
    out.push_str("Agent 运行详情\n");
    out.push_str(&format!("模型: {}\n", detail.model));
    out.push_str(&format!("状态: {}\n", detail.status));
    out.push_str(&format!(
        "总耗时: {}\n\n",
        format_duration_ms(detail.total_duration_ms)
    ));

    for step in &detail.steps {
        out.push_str(&format!(
            "步骤 #{} | {} | {}\n",
            step.index,
            step.phase,
            format_step_timing_breakdown(step.duration_ms, step.cpu_ms, step.io_ms, step.block_ms)
        ));
        if !step.model_output.trim().is_empty() {
            out.push_str("模型输出:\n");
            out.push_str(step.model_output.trim());
            out.push('\n');
        }
        for tool in &step.tools {
            out.push_str(&format!(
                "\n工具: {} | {}\n",
                tool.name,
                format_duration_ms(tool.duration_ms)
            ));
            out.push_str("参数:\n");
            out.push_str(tool.args.trim());
            out.push('\n');
            out.push_str("完整返回:\n");
            out.push_str(tool.result.trim());
            out.push('\n');
        }
        out.push('\n');
    }

    out
}

/// 把步骤时间线拼成可复制的纯文本（无最终正文时用于「复制」）。
fn trace_plain_text(thinking: &UiAgentThinking) -> String {
    let mut out = String::new();
    for step in &thinking.steps {
        let text = step.model_text.trim();
        if !text.is_empty() {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(text);
        }
        for tool in &step.tools {
            if !out.is_empty() {
                out.push('\n');
            }
            let detail = tool
                .summary
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(tool.args.trim());
            out.push_str(&format!("[{}] {}", tool.name, detail));
        }
    }
    out
}

/// 助手回复下方的用量行：常显总 token 与耗时，悬浮/聚焦展开输入、输出明细。
///
/// 数字全部来自上游 API 的 `usage`（由核心原样回传）；核心没回就没有这一行，
/// 不按字符数估算 token。
#[component]
fn ChatTurnMeta(usage: Option<protocol::TokenUsageDto>) -> Element {
    let total_tokens = usage
        .map(|u| u.input_tokens + u.output_tokens)
        .filter(|t| *t > 0);
    let Some(tokens) = total_tokens else {
        return rsx! {};
    };
    let (input_rows, output_rows) = match usage {
        Some(u) => usage_breakdown(&u),
        None => (Vec::new(), Vec::new()),
    };
    let input_total_text = usage.map(|u| format_token_count(u.input_tokens));
    let output_total_text = usage.map(|u| format_token_count(u.output_tokens));
    let aria_label = match (&input_total_text, &output_total_text) {
        (Some(input), Some(output)) => {
            format!("本轮用量：输入 {input} token，输出 {output} token")
        }
        _ => format!("本轮用量：{} tokens", format_token_count(tokens)),
    };
    rsx! {
        div {
            class: CHAT_AI_META,
            role: "note",
            tabindex: "0",
            aria_label,
            span { class: "whitespace-nowrap", "{format_token_count(tokens)} tokens" }
            if !input_rows.is_empty() || !output_rows.is_empty() {
                div { class: CHAT_AI_META_PANEL,
                    if !input_rows.is_empty() {
                        p { class: CHAT_AI_META_GROUP, "输入 {input_total_text.clone().unwrap_or_default()}" }
                        for row in input_rows {
                            ChatUsageRow { row }
                        }
                    }
                    if !output_rows.is_empty() {
                        p { class: CHAT_AI_META_GROUP, "输出 {output_total_text.clone().unwrap_or_default()}" }
                        for row in output_rows {
                            ChatUsageRow { row }
                        }
                    }
                }
            }
        }
    }
}

/// 用量明细的一行：组成名、token 数、占该方向总量的百分比。
#[component]
fn ChatUsageRow(row: UiUsageRow) -> Element {
    let percent = row
        .percent()
        .map(|p| format!("{p:.0}%"))
        .unwrap_or_else(|| "—".to_string());
    rsx! {
        div { class: CHAT_AI_META_ROW,
            span { "{row.label}" }
            span { class: "text-secondary-1", "{format_token_count(row.tokens)}" }
            span { class: "w-[3.2rem] text-right", "{percent}" }
        }
    }
}

/// 单 contenteditable：文字与 chip 在 DOM 内混排；按键不写正文 signal。
/// props 保持稳定（仅 epoch/disabled/seed 变化才重渲），避免虚拟 DOM 清空编辑器。
/// `is-empty` 只由 JS `syncEmptyClass` 维护，**禁止**写进 VDOM class，否则父级重渲会
/// 把 class 盖回 `is-empty`，占位符叠在尚未清掉的正文上（发送后残留字）。
/// `disabled` 才会把 `contenteditable` 关掉；`busy` 只挡住 Enter 发送，不锁输入。
/// **Enter** → `enter_tick += 1`；**Shift+Enter** 换行。
/// Agent / Endless 模式 busy 时 Enter 吞掉、草稿保留；Multitask 可继续发并行任务。
#[component]
fn ChatComposerCe(
    root_id: String,
    epoch: u64,
    seed_html: String,
    disabled: bool,
    busy: Signal<bool>,
    allow_send_while_busy: Option<Signal<bool>>,
    mut enter_tick: Signal<u64>,
    mut paste_tick: Signal<u64>,
) -> Element {
    let root_for_mount = root_id.clone();
    let seed_for_mount = seed_html.clone();
    rsx! {
        div {
            // epoch 放进 key，发送后强制换新节点，避免 CE 复用旧 DOM 残留。
            key: "ce-{root_id}-{epoch}",
            class: CHAT_COMPOSER_CE,
            "data-ac-composer": "{root_id}",
            "data-placeholder": "向它下达指令…",
            contenteditable: if disabled { "false" } else { "true" },
            role: "textbox",
            aria_multiline: "true",
            onmounted: move |_| {
                let root = root_for_mount.clone();
                let seed = seed_for_mount.clone();
                spawn(async move {
                    if seed.is_empty() {
                        ce_clear(&root).await;
                    } else {
                        ce_set_html(&root, &seed);
                    }
                    ce_focus_end(&root);
                });
            },
            onpaste: move |_e: ClipboardEvent| {
                // Desktop 图片由 JS capture 钩子处理；wasm 侧用 tick 通知父级读剪贴板较难，
                // 这里仍依赖桌面钩子 / 浏览器默认粘贴文本。bump 供将来扩展。
                paste_tick += 1;
            },
            onkeydown: move |e: KeyboardEvent| {
                if e.key() != Key::Enter {
                    return;
                }
                if e.is_composing() {
                    return;
                }
                if disabled {
                    return;
                }
                // Shift+Enter：换行由 JS 桥同步插入（composer_ce 的 insertLineBreak）；
                // 这里直接放行默认行为，绝不 preventDefault，避免被当发送吞掉。
                if e.modifiers().contains(Modifiers::SHIFT) {
                    return;
                }
                e.prevent_default();
                e.stop_propagation();
                // 只在事件里读 busy，避免 props 随 chat_busy 变化把编辑器重渲清空。
                if busy() && !allow_send_while_busy.map(|s| s()).unwrap_or(false) {
                    return;
                }
                enter_tick += 1;
            },
        }
    }
}

/// 用户消息内联编辑区：底部提供附件与重新发送按钮。
#[component]
fn ChatUserMessageEdit(
    root_id: String,
    epoch: u64,
    seed_html: String,
    disabled: bool,
    busy: Signal<bool>,
    mut pending: Signal<Vec<ChatPendingAttachment>>,
    mut can_send: Signal<bool>,
    mut chat_attachment_seq: Signal<u64>,
    mut enter_tick: Signal<u64>,
    mut paste_tick: Signal<u64>,
    on_resend: EventHandler<()>,
) -> Element {
    let can_resend = can_send();
    rsx! {
        div { class: CHAT_BUBBLE_EDIT,
            ChatComposerCe {
                root_id,
                epoch,
                seed_html,
                disabled,
                busy,
                allow_send_while_busy: None,
                enter_tick,
                paste_tick,
            }
            div { class: CHAT_BUBBLE_EDIT_ACTIONS,
                label { class: CHAT_BUBBLE_EDIT_UPLOAD,
                    input {
                        r#type: "file",
                        class: CHAT_FILE_INPUT,
                        accept: "image/*,*/*",
                        multiple: true,
                        disabled: if disabled { true },
                        onchange: move |e: FormEvent| {
                            let files: Vec<_> = e.data().files().into_iter().collect();
                            if files.is_empty() {
                                return;
                            }
                            spawn(async move {
                                for file in files {
                                    let id = chat_attachment_seq();
                                    chat_attachment_seq.set(id + 1);
                                    if let Some(att) = attachment_from_file_data(id, file).await {
                                        push_composer_attachment(
                                            COMPOSER_ROOT_EDIT,
                                            pending,
                                            can_send,
                                            att,
                                        );
                                    }
                                }
                            });
                        },
                    }
                    Icon {
                        icon: LdPaperclip,
                        width: 13,
                        height: 13,
                        fill: "currentColor",

                    }
                }
                button {
                    r#type: "button",
                    class: if can_resend && !disabled {
                        "{CHAT_SEND_BTN} {CHAT_BUBBLE_EDIT_SEND} {CHAT_SEND_READY}"
                    } else {
                        "{CHAT_SEND_BTN} {CHAT_BUBBLE_EDIT_SEND}"
                    },
                    disabled: disabled || !can_resend,
                    title: "重新发送",
                    aria_label: "重新发送",
                    onclick: move |_| on_resend.call(()),
                    Icon {
                        icon: LdArrowUp,
                        width: 14,
                        height: 14,
                        fill: "currentColor",
                        class: CHAT_SEND_ICON,
                    }
                }
            }
        }
    }
}

/// Web：嵌入右侧聊天栏顶部的窗口控制条（侧栏开关、设置）；依赖父级 [`crate::web::ShellChromeCtx`]。
#[cfg(all(target_arch = "wasm32", feature = "web"))]
#[component]
fn WebShellTitlebar(
    mut show_sidebar: Signal<bool>,
    mut sidebar_width: Signal<f64>,
    mut show_center: Signal<bool>,
    mut show_terminal: Signal<bool>,
    mut show_chat: Signal<bool>,
    mut chat_history_open: Signal<bool>,
    mut sidebar_shutting_down: Signal<bool>,
) -> Element {
    let ctx = use_context::<crate::web::ShellChromeCtx>();
    let toast = super::toast::use_toast();
    let mut show_settings_modal = ctx.show_settings_modal;
    let mut show_admin = ctx.show_admin;
    let me = ctx.me;
    let sidebar_switch_on = show_sidebar() && !sidebar_shutting_down();
    let chat_switch_on = show_chat();
    let center_switch_on = show_center();
    let sidebar_title = if sidebar_switch_on {
        "隐藏左边栏"
    } else {
        "显示左边栏"
    };
    let center_title = if center_switch_on {
        "聊天栏往左覆盖中间栏"
    } else {
        "聊天栏往右收缩拉出中间栏"
    };
    let terminal_title = if show_terminal() {
        "隐藏终端"
    } else {
        "显示终端"
    };
    let chat_title = if chat_switch_on {
        "隐藏右边聊天栏"
    } else {
        "显示右边聊天栏"
    };
    // 仅当左右两栏都隐藏时切换为隐藏模式；悬浮时展开，并通过 peer-hover 把主内容下顶。
    let both_sidebars_hidden = !sidebar_switch_on && !chat_switch_on;
    let titlebar_top_class = if both_sidebars_hidden {
        WEB_TITLEBAR_REVEAL
    } else {
        WEB_TITLEBAR_TOP
    };
    let open_browser = try_use_context::<super::browser::OpenBrowserTick>();
    // 中间路径输入框：草稿只影响输入框本身，回车才应用并写回地址栏。
    let deeplink_ctx = try_use_context::<crate::web::WebDeepLinkCtx>();
    let mut path_draft = use_signal(|| "/console".to_string());
    use_effect({
        let ctx = deeplink_ctx.clone();
        move || {
            if let Some(ctx) = &ctx {
                if (ctx.tick)() > 0 {
                    path_draft.set((ctx.path_text)());
                }
            }
        }
    });

    rsx! {
        div { class: "{titlebar_top_class}",
            "data-dock": true,
            div { class: WEB_TITLEBAR,
                div { class: WEB_TITLEBAR_ACTIONS,
                    div { class: WEB_TITLEBAR_SWITCH_WRAP,
                        button {
                            r#type: "button",
                            class: WEB_TITLEBAR_SWITCH_ICON_OUTSIDE,
                            title: "{sidebar_title}",
                            aria_label: "{sidebar_title}",
                            aria_expanded: sidebar_switch_on,
                            onclick: move |_| {
                                if show_sidebar() {
                                    if sidebar_shutting_down() {
                                        return;
                                    }
                                    sidebar_shutting_down.set(true);
                                    spawn(async move {
                                        ui_sleep_ms(AC_SIDEBAR_AUTO_COLLAPSE_YIELD_MS).await;
                                        sidebar_width.set(0.0);
                                        ui_sleep_ms(AC_SIDEBAR_AUTO_COLLAPSE_ANIM_MS).await;
                                        show_sidebar.set(false);
                                        sidebar_width.set(AC_SIDEBAR_DEFAULT_WIDTH_PX);
                                        sidebar_shutting_down.set(false);
                                    });
                                } else {
                                    show_sidebar.set(true);
                                }
                            },
                            if sidebar_switch_on {
                                Icon { icon: BsLayoutSidebar, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            } else {
                                Icon { icon: BsLayoutSidebarInset, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            }
                        }
                    }
                    div { class: WEB_TITLEBAR_SWITCH_WRAP,
                        button {
                            r#type: "button",
                            class: WEB_TITLEBAR_SWITCH_ICON_OUTSIDE,
                            title: "{center_title}",
                            aria_label: "{center_title}",
                            aria_expanded: center_switch_on,
                            disabled: !chat_switch_on,
                            onclick: move |_| {
                                if show_chat() {
                                    show_center.toggle();
                                }
                            },
                            if center_switch_on {
                                Icon { icon: VscLayoutSidebarLeftDock, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            } else {
                                Icon { icon: VscLayoutSidebarRightDock, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            }
                        }
                    }
                }
                if let Some(ctx) = deeplink_ctx {
                    div { class: WEB_TITLEBAR_PATH_WRAP,
                        if let Some(open_browser) = open_browser {
                            button {
                                r#type: "button",
                                class: WEB_TITLEBAR_PATH_ICON_LEFT,
                                title: "打开 Pusa 浏览器",
                                aria_label: "打开 Pusa 浏览器",
                                onclick: move |_| open_browser.request(),
                                Icon { icon: LdGlobe, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            }
                        }
                        input {
                            r#type: "text",
                            class: WEB_TITLEBAR_PATH_INPUT,
                            value: "{path_draft()}",
                            placeholder: "/console/files",
                            title: "页面路径，例如 /console/files、/settings/model；也支持 ?path=...",
                            aria_label: "页面路径",
                            spellcheck: false,
                            oninput: move |e| path_draft.set(e.value()),
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    e.prevent_default();
                                    if let Some(link) = crate::web::deeplink::parse_input(&path_draft()) {
                                        let text = crate::web::deeplink::to_path(&link);
                                        ctx.apply.call(link);
                                        path_draft.set(text);
                                    }
                                }
                            },
                        }
                        button {
                            r#type: "button",
                            class: WEB_TITLEBAR_PATH_ICON_RIGHT,
                            title: "复制分享链接",
                            aria_label: "复制分享链接",
                            onclick: move |_| {
                                let share_url = web_sys::window()
                                    .and_then(|w| w.location().href().ok())
                                    .unwrap_or_default();
                                if share_url.is_empty() {
                                    toast.error("复制分享链接失败");
                                } else {
                                    copy_text_to_clipboard(share_url);
                                    toast.success("已复制分享链接");
                                }
                            },
                            Icon { icon: LdShare2, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                        }
                    }
                } else {
                    div {}
                }
                // 右侧：终端 → 右边聊天栏显隐 → 设置（会话历史靠拖宽手柄）
                div { class: WEB_TITLEBAR_ACTIONS_END,
                    div { class: WEB_TITLEBAR_SWITCH_WRAP,
                        button {
                            r#type: "button",
                            class: WEB_TITLEBAR_SWITCH_ICON_OUTSIDE,
                            title: "{terminal_title}",
                            aria_label: "{terminal_title}",
                            aria_expanded: show_terminal(),
                            onclick: move |_| show_terminal.toggle(),
                            if show_terminal() {
                                Icon { icon: VscLayoutPanelOff, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            } else {
                                Icon { icon: VscLayoutPanel, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            }
                        }
                    }
                    div { class: WEB_TITLEBAR_SWITCH_WRAP,
                        button {
                            r#type: "button",
                            class: WEB_TITLEBAR_SWITCH_ICON_OUTSIDE,
                            title: "{chat_title}",
                            aria_label: "{chat_title}",
                            aria_expanded: chat_switch_on,
                            onclick: move |_| {
                                let next = !show_chat();
                                show_chat.set(next);
                                if !next {
                                    chat_history_open.set(false);
                                }
                            },
                            if chat_switch_on {
                                Icon { icon: BsLayoutSidebarReverse, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            } else {
                                Icon { icon: BsLayoutSidebarInsetReverse, width: 14, height: 14, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                            }
                        }
                    }
                    if me().as_ref().is_some_and(|m| m.is_admin) {
                        button {
                            r#type: "button",
                            class: WEB_TITLEBAR_BTN,
                            title: "用户管理",
                            aria_label: "用户管理",
                            onclick: move |_| show_admin.set(true),
                            Icon { icon: LdShieldCheck, width: 16, height: 16, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                        }
                    }
                    button {
                        r#type: "button",
                        class: WEB_TITLEBAR_BTN,
                        title: "设置",
                        aria_label: "设置",
                        onclick: move |_| show_settings_modal.set(true),
                        Icon { icon: BsGear, width: 16, height: 16, fill: "currentColor", class: WEB_TITLEBAR_ICON }
                    }
                }
            }
        }
    }
}

/// 非 Web 或 mobile 构建：不占位。
#[cfg(not(all(target_arch = "wasm32", feature = "web")))]
#[component]
#[allow(unused_variables)]
fn WebShellTitlebar(
    mut show_sidebar: Signal<bool>,
    mut sidebar_width: Signal<f64>,
    mut show_center: Signal<bool>,
    mut show_terminal: Signal<bool>,
    mut show_chat: Signal<bool>,
    mut chat_history_open: Signal<bool>,
    mut sidebar_shutting_down: Signal<bool>,
) -> Element {
    rsx! {}
}

/// 三栏：侧栏（角色） / 中间（配置 Tab） / 右侧（聊天占位）。
#[component]
pub fn Console(
    mut show_sidebar: Signal<bool>,
    mut show_center: Signal<bool>,
    mut show_terminal: Signal<bool>,
    mut show_chat: Signal<bool>,
    mut chat_history_open: Signal<bool>,
    mut active_file_path: Signal<Option<String>>,
    mut active_role_name: Signal<String>,
) -> Element {
    let toast = super::toast::use_toast();
    let mut chat_width = use_signal(|| AC_CHAT_DEFAULT_WIDTH_PX);
    // 对话区已顶到最大宽度后，累计左拖超出量（用于触发中间栏自动收起）。
    let mut chat_resize_overshoot = use_signal(|| 0.0f64);
    // 会话历史栏宽度（连续驱动布局；默认最窄图标栏，拖宽后标题渐进露出）。
    let mut chat_history_width = use_signal(chat_history_closed_width_px);
    // 拖曳会话历史时的实时宽度（避免每帧从信号重读产生抖动）。
    let mut chat_history_drag_width = use_signal(|| None::<f64>);
    let mut sidebar_width = use_signal(|| AC_SIDEBAR_DEFAULT_WIDTH_PX);
    // 拖曳触发阈值后先播宽度收起动画，再 `show_sidebar = false`。
    let sidebar_shutting_down = use_signal(|| false);
    // 中间栏关闭时先播回缩动画，再隐藏。
    let mut center_shutting_down = use_signal(|| false);
    let mut terminal_height = use_signal(|| AC_TERMINAL_DEFAULT_HEIGHT_PX);
    // 最大化前高度；再次点击「最大化」时恢复。
    let mut terminal_pre_maximize_height = use_signal(|| None::<f64>);
    let mut active_resize = use_signal(|| None::<ConsoleResizeKind>);
    let mut last_pointer_x = use_signal(|| None::<f64>);
    let mut last_pointer_y = use_signal(|| None::<f64>);
    let mut roles_loaded_gate = use_signal(|| false);
    let mut role_list = use_signal(Vec::<RoleDto>::new);
    let mut role_loading = use_signal(|| false);
    let mut role_error = use_signal(|| None::<String>);
    let mut editing_role_id = use_signal(|| None::<i64>);
    let mut editing_role_name = use_signal(|| "还没有名字呢".to_string());
    let mut active_tab = use_signal(|| "files");
    // 有操作缓存则恢复上次打开的中间栏标签；否则保持空列表 → 首页空态。
    let restored_center = use_hook(load_center_session_restore);
    let mut center_tabs = use_signal({
        let tabs = restored_center.tabs.clone();
        move || tabs
    });
    let mut active_center_id = use_signal({
        let id = restored_center.active_id.clone();
        move || id
    });
    // 技能侧栏默认「我的技能」（installed），与应用侧栏「我的应用」对齐。
    let mut skill_view = use_signal(|| "installed");
    let restored_file_tree = use_hook({
        let center_file = restored_center.selected_file_path.clone();
        move || {
            let root = super::files::fs_workspace_root();
            let mut restore = load_file_tree_restore(&root);
            // 中间栏恢复的文件标签也要在树里可见。
            if let Some(path) = center_file.as_deref() {
                if file_tree_existing_path_under_root(path, &root) {
                    super::files::fs_reveal_in_tree(
                        &root,
                        path,
                        &mut restore.expanded,
                        &mut restore.children_cache,
                    );
                }
            }
            restore
        }
    });
    let mut fs_root_path = use_signal(super::files::fs_workspace_root);
    // Web：文件浏览器可用后，root 才由探测结果写入（服务端 PUSA_FS_ROOT 可能不是 "/"）。
    use_effect(move || {
        let Some(enabled) = try_use_context::<super::FsEnabledCtx>() else {
            return;
        };
        if !enabled.0() {
            return;
        }
        let root = super::files::fs_workspace_root();
        if !root.is_empty() && fs_root_path() != root {
            fs_root_path.set(root);
        }
    });
    let fs_section_open = use_signal(|| true);
    let fs_expanded = use_signal({
        let expanded = restored_file_tree.expanded.clone();
        move || expanded
    });
    let fs_children_cache = use_signal({
        let cache = restored_file_tree.children_cache.clone();
        move || cache
    });
    let mut fs_selected_path = use_signal({
        // 中间栏活动文件优先；否则用上次文件树选中项。
        let path = restored_center
            .selected_file_path
            .clone()
            .or_else(|| restored_file_tree.selected_path.clone());
        move || path
    });
    let fs_create_mode = use_signal(|| None::<super::files::FsCreateKind>);
    let fs_create_name = use_signal(String::new);
    let fs_create_parent = use_signal(|| None::<String>);
    let recent_project_dirs = use_signal(super::files::fs_recent_project_dirs);
    // 中间栏标签栏右键菜单：视口坐标（position: fixed），None = 关闭。
    let mut center_tabs_ctx_menu = use_signal(|| None::<CenterTabsCtxMenu>);
    // 浏览器地址栏显隐：访问后自动收起，由标签栏菜单「显示搜索栏」唤出。
    let mut browser_bar_visible = use_signal(|| false);
    // 切回插件服务标签时递增，强制 iframe 用新票据重载。
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    let plugin_ticket_tick = use_signal(|| 0u64);
    let mut fs_drafts = use_signal(HashMap::<String, String>::new);
    let mut fs_baselines = use_signal(HashMap::<String, String>::new);
    let mut fs_dirty = use_signal(HashSet::<String>::new);
    let mut fs_load_errors = use_signal(HashMap::<String, String>::new);
    let mut fs_save_notice = use_signal(|| None::<String>);
    // 文件一旦有未保存修改，自动钉住预览标签（不再被单击切换替换）。
    use_effect(move || {
        let dirty = fs_dirty();
        center_tabs.with_mut(|tabs| center_pin_dirty_tabs(tabs, &dirty));
    });
    let fs_just_written = use_signal(HashSet::<String>::new);
    // 预览面板的重建计数：桌面端轮询到磁盘变化时自增；Web 端读不到本机文件，此表恒空。
    let fs_revisions = use_signal(HashMap::<String, u64>::new);

    // 桌面端：轮询已打开的文件，磁盘一变就自动刷新内容。有未保存修改的只更新指纹，不覆盖草稿。
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    {
        // 已打开文件的磁盘指纹，同步逻辑见 files::fs_sync_open_files。
        let mut fs_open_stamps = use_signal(|| HashMap::<String, super::files::FsFileStamp>::new());
        // Signal 是 Copy：这里另存一个可变句柄，Web 端就不会抱怨多余的 mut。
        let mut fs_revisions = fs_revisions;
        let mut fs_file_poll_tick = use_signal(|| 0_u64);
        use_hook(|| {
            spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(
                        super::files::FS_TREE_POLL_MS,
                    ))
                    .await;
                    fs_file_poll_tick.with_mut(|n| *n = n.wrapping_add(1));
                }
            });
        });
        use_effect(move || {
            let _tick = fs_file_poll_tick();
            let open = center_open_file_paths(&center_tabs.peek());
            if open.is_empty() {
                // 没有打开的文件时清掉指纹，重新打开才不会把旧指纹当成「磁盘变了」。
                if !fs_open_stamps.peek().is_empty() {
                    fs_open_stamps.with_mut(|stamps| stamps.clear());
                }
                return;
            }
            // 先只读比对：无变动就不写任何信号，避免每个 tick 无意义重渲。
            if !super::files::fs_open_files_changed(&open, &fs_open_stamps.peek()) {
                return;
            }
            let changed = {
                let mut drafts = fs_drafts.write();
                let mut baselines = fs_baselines.write();
                let dirty = fs_dirty.peek();
                let mut errors = fs_load_errors.write();
                let mut stamps = fs_open_stamps.write();
                super::files::fs_sync_open_files(
                    &open,
                    &mut stamps,
                    &mut drafts,
                    &mut baselines,
                    &dirty,
                    &mut errors,
                )
            };
            if changed.is_empty() {
                return;
            }
            // 预览面板直接读盘（不经过草稿），靠 key 变化重建才会重读。
            fs_revisions.with_mut(|revs| {
                for path in &changed {
                    let next = revs.get(path).copied().unwrap_or(0).wrapping_add(1);
                    revs.insert(path.clone(), next);
                }
            });
            if changed
                .iter()
                .any(|path| fs_dirty.peek().contains(path.as_str()))
            {
                toast.warning("磁盘上的文件已变动，已保留你未保存的修改。");
            }
        });
    }
    let mut terminal_pending_cd = use_signal(|| None::<String>);
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    let mut terminal_pending_run =
        use_signal(|| None::<crate::desktop::terminal::TerminalRunRequest>);
    let mut skill_search = use_signal(String::new);
    let mut skill_market_query = use_signal(String::new);
    let mut skill_market_search_epoch = use_signal(|| 0_u64);
    let mut skill_market_items = use_signal(Vec::<SkillMarketItemDto>::new);
    // None：尚未以当前搜索串成功拉取市场；Some(q)：已成功加载 trim 后的关键词 q。
    let mut skill_market_loaded_query = use_signal(|| None::<String>);
    let mut skill_market_loading = use_signal(|| false);
    let mut skill_market_error = use_signal(|| None::<String>);
    let mut skill_market_warnings = use_signal(Vec::<String>::new);
    let mut skill_market_stations = use_signal(default_skill_market_stations);
    let mut skill_market_station = use_signal(|| "clawhub".to_string());
    let mut skill_installing = use_signal(|| None::<String>);
    // 用户已装备（学习中）的技能 slug 列表，与服务器 `EQUIPPED_SKILLS_KEY` 一一对应；
    // 默认空 = 没有任何技能被装备到 Agent 高优先级（用户需点「学习」激活）。
    let mut skill_equipped_slugs = use_signal(Vec::<String>::new);
    let mut skill_equip_busy = use_signal(|| None::<String>);
    let mut skill_uninstall_busy = use_signal(|| None::<String>);
    let mut skill_installed_list = use_signal(Vec::<InstalledSkillDto>::new);
    let mut skill_installed_loading = use_signal(|| false);
    let mut skill_installed_error = use_signal(|| None::<String>);
    // 侧栏技能列表选中项：已安装用 slug，市场用 `source:id`。
    let mut selected_skill_key = use_signal({
        let key = restored_center.selected_skill_key.clone();
        move || key
    });
    // 应用市场：侧栏选中 key + 卡片目录（供中间栏详情查找）。
    let mut selected_plugin_key = use_signal({
        let key = restored_center.selected_plugin_key.clone();
        move || key
    });
    let plugin_catalog = use_signal(Vec::<super::plugins::PluginCard>::new);
    let plugin_refresh_tick = use_signal(|| 0_u64);
    // 状态栏「项目名」弹窗请求打开项目：复用与侧栏 / Ctrl+O 相同的切根刷新逻辑。
    let mut open_project_path = use_context::<super::OpenProjectPath>().0;
    use_effect(move || {
        let path = open_project_path();
        if path.is_empty() {
            return;
        }
        spawn(async move {
            match super::files::fs_set_workspace_root(&path).await {
                Ok(root) => {
                    apply_opened_project_root(
                        root,
                        fs_root_path,
                        fs_expanded,
                        fs_children_cache,
                        fs_selected_path,
                        fs_create_mode,
                        fs_create_name,
                        fs_create_parent,
                        recent_project_dirs,
                        active_tab,
                        center_tabs,
                        active_center_id,
                        plugin_refresh_tick,
                    );
                    toast.success(format!("已打开项目：{path}"));
                }
                Err(err) => toast.error(err),
            }
            open_project_path.set(String::new());
        });
    });
    // 删除角色确认：`(id, display_name)`，替代原生 `confirm`
    let mut delete_role_confirm = use_signal(|| None::<(i64, String)>);
    // 首页空态「创建插件」：输入插件名后脚手架到工作区 `extensions/`
    let mut create_plugin_open = use_signal(|| false);
    let mut create_plugin_name = use_signal(String::new);
    let mut create_plugin_error = use_signal(|| None::<String>);
    // 首页空态「创建应用」：输入应用名后脚手架到工作区 `applications/`
    let mut create_app_open = use_signal(|| false);
    let mut create_app_name = use_signal(String::new);
    let mut create_app_error = use_signal(|| None::<String>);
    // Web：服务端是否已配置 OpenAI；`None` 表示尚未拉取或失败。
    #[allow(unused_mut)]
    let mut llm_server_openai = use_signal(|| None::<bool>);
    #[allow(unused_mut)]
    let mut show_llm_modal = use_signal(|| false);
    #[allow(unused_mut)]
    let mut llm_modal_api_key = use_signal(String::new);
    #[allow(unused_mut)]
    let mut llm_modal_base = use_signal(String::new);

    let mut persona_prompt = use_signal(|| persona::DEFAULT_SYSTEM_PROMPT.to_string());
    // 角色切换 / 润色完成后递增，用于 textarea `key` 换挂载以同步受控 `value`。
    let mut persona_textarea_epoch = use_signal(|| 0_u64);
    let mut persona_load_gate = use_signal(|| false);
    let mut persona_polishing = use_signal(|| false);
    let mut persona_polish_hint = use_signal(|| None::<String>);
    let mut conversations = use_signal(Vec::<ConversationSummaryDto>::new);
    let mut active_conversation_id = use_signal(|| "default".to_string());
    let mut chat_history_loaded_gate = use_signal(|| false);
    let mut chat_history_error = use_signal(|| None::<String>);
    // 会话历史右键菜单（展开/收起栏共用）
    let mut chat_history_ctx_menu = use_signal(|| None::<ChatHistoryCtxMenu>);
    // 中间栏标签栏 / 空页右键菜单动作（DOM 自绘菜单共用）。
    let mut run_tab_strip_action = move |action: super::browser::TabStripMenuAction| match action {
        super::browser::TabStripMenuAction::OpenBrowser => {
            // 总是新开一个浏览器标签（已开着浏览器时再点 = 再开一个）。
            center_tabs.with_mut(|tabs| {
                active_center_id.with_mut(|active| {
                    let tab = CenterTab::web_browser(tabs);
                    center_open_or_focus(tabs, active, tab);
                });
            });
            show_center.set(true);
            browser_bar_visible.set(false);
        }
        super::browser::TabStripMenuAction::ShowSearchBar => {
            // 不在浏览器标签时先开一个，再唤出地址栏。
            let in_browser = center_active_kind(&center_tabs(), &active_center_id())
                .is_some_and(|k| matches!(k, CenterTabKind::WebBrowser { .. }));
            if !in_browser {
                center_tabs.with_mut(|tabs| {
                    active_center_id.with_mut(|active| {
                        let tab = CenterTab::web_browser(tabs);
                        center_open_or_focus(tabs, active, tab);
                    });
                });
                show_center.set(true);
            }
            browser_bar_visible.set(true);
        }
        super::browser::TabStripMenuAction::EditFile => {
            let path = center_active_kind(&center_tabs(), &active_center_id())
                .and_then(|k| center_tab_display_path(&k).map(str::to_string));
            if let Some(path) = path {
                center_tabs.with_mut(|tabs| {
                    active_center_id.with_mut(|active| {
                        center_open_or_focus(tabs, active, CenterTab::file(path));
                    });
                });
                show_center.set(true);
            }
        }
        super::browser::TabStripMenuAction::PreviewFile => {
            let path = center_active_kind(&center_tabs(), &active_center_id())
                .and_then(|k| center_tab_display_path(&k).map(str::to_string));
            if let Some(path) = path {
                let tab = if path.to_ascii_lowercase().ends_with(".md") {
                    CenterTab::file_md_preview(path)
                } else {
                    CenterTab::file_or_preview(path)
                };
                center_tabs.with_mut(|tabs| {
                    active_center_id.with_mut(|active| {
                        center_open_or_focus(tabs, active, tab);
                    });
                });
                show_center.set(true);
            }
        }
    };
    // 标题栏地球图标等：外壳递增 OpenBrowserTick → 这里开新标签。
    let open_browser_tick = try_use_context::<super::browser::OpenBrowserTick>();
    let mut last_open_browser_tick = use_signal(|| 0u64);
    use_effect(move || {
        let Some(super::browser::OpenBrowserTick(tick)) = open_browser_tick else {
            return;
        };
        let n = tick();
        if n == 0 || n == last_open_browser_tick() {
            return;
        }
        last_open_browser_tick.set(n);
        run_tab_strip_action(super::browser::TabStripMenuAction::OpenBrowser);
    });
    // Web 顶栏路径输入框 / ?path= 深链：切左栏 tab、打开文件 / 浏览器标签、切技能视图。
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    let deeplink_ctx = try_use_context::<crate::web::WebDeepLinkCtx>();
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    let mut last_deeplink_tick = use_signal(|| 0u64);
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    use_effect(move || {
        let Some(ctx) = deeplink_ctx.clone() else {
            return;
        };
        let tick = (ctx.tick)();
        if tick == 0 || tick == last_deeplink_tick() {
            return;
        }
        last_deeplink_tick.set(tick);
        let Some(link) = (ctx.request)() else {
            return;
        };
        if link.p != "console" {
            return;
        }
        if let Some(tab) = link.t.as_deref() {
            let tab: &'static str = match tab {
                "files" => "files",
                "search" => "search",
                "skills" => "skills",
                "plugins" => "plugins",
                "role" => "role",
                _ => "files",
            };
            active_tab.set(tab);
            if tab == "role" {
                center_tabs.with_mut(|tabs| {
                    active_center_id.with_mut(|active| {
                        center_open_or_focus(tabs, active, CenterTab::role());
                    });
                });
            }
        }
        if let Some(view) = link.s.as_deref() {
            if view == "installed" || view == "market" {
                let view: &'static str = if view == "market" {
                    "market"
                } else {
                    "installed"
                };
                skill_view.set(view);
            }
        }
        if let Some(path) = link.f.as_deref() {
            fs_selected_path.set(Some(path.to_string()));
            center_tabs.with_mut(|tabs| {
                active_center_id.with_mut(|active| {
                    center_open_or_focus(
                        tabs,
                        active,
                        CenterTab::file_or_preview(path.to_string()),
                    );
                });
            });
            show_center.set(true);
        }
        if let Some(url) = link.u.as_deref() {
            center_tabs.with_mut(|tabs| {
                active_center_id.with_mut(|active| {
                    let mut tab = CenterTab::web_browser(tabs);
                    tab.title = super::browser::browser_tab_title(url);
                    if let CenterTabKind::WebBrowser { url: slot, .. } = &mut tab.kind {
                        *slot = url.to_string();
                    }
                    center_open_or_focus(tabs, active, tab);
                });
            });
            show_center.set(true);
        }
    });
    let mut chat_title_editing = use_signal(|| false);
    let mut chat_title_editing_id = use_signal(|| None::<String>);
    let mut chat_title_draft = use_signal(String::new);
    let mut chat_title_saving = use_signal(|| false);
    let mut selected_agent_run_detail = use_signal(|| None::<AgentRunDetailDto>);
    let mut agent_detail_loading = use_signal(|| false);
    let mut agent_detail_error = use_signal(|| None::<String>);
    let mut agent_detail_copy_notice = use_signal(|| None::<String>);
    let mut chat_messages = use_signal(welcome_chat_messages);
    // 一次性「置底请求」计数器：每次会话切换 / 历史加载完成后递增，
    // 配套 use_effect 监听变化并在 dioxus 完成 commit 之后 schedule 一次滚到底。
    let mut chat_scroll_bottom_request = use_signal(|| 0_u64);
    // 距底部超过阈值时显示「回到底部」。
    let mut show_jump_bottom = use_signal(|| false);
    // 流式自动吸底：默认开启；用户上翻后切断，只有一次性置底动作重新打开。
    // 桌面端开关在常驻 JS 监听里（window.__acChatFollow），此信号供 Web 端使用。
    let mut chat_follow_bottom = use_signal(|| true);
    // 当前视口所处的提问消息下标（左侧短条导航的当前项）。
    let mut chat_active_msg_idx = use_signal(|| Option::<usize>::None);
    let mut chat_pending = use_signal(Vec::<ChatPendingAttachment>::new);
    // 仅布尔：JS input 事件在 sendable 变化时才写入，避免每键重渲 Console。
    let mut chat_can_send = use_signal(|| false);
    let mut chat_composer_epoch = use_signal(|| 0_u64);
    let mut chat_composer_seed = use_signal(String::new);
    let mut chat_busy = use_signal(|| false);
    // 进行中回合：按会话缓存，切走不中止；停止 / 删除该会话才 abort。
    let mut chat_turn_gen = use_signal(|| 0_u64);
    let mut chat_live_turns = use_signal(HashMap::<u64, ChatLiveTurn>::new);
    let chat_messages_cache = use_signal(HashMap::<String, Vec<UiChatMessage>>::new);
    // 长会话「稍后」记的是会话 id：只在这个会话里不再提醒，换会话重新开始提醒。
    let mut chat_new_task_hint_dismissed = use_signal(|| None::<String>);
    // 长任务自动拆分出的子任务与进度（贴在输入框上方的小面板）。
    let mut chat_subtasks = use_signal(Vec::<protocol::SubtaskDto>::new);
    let mut composer_allow_parallel = use_signal(|| false);
    let mut chat_model = use_signal(initial_chat_model);
    let mut chat_attachment_seq = use_signal(|| 1_u64);
    let mut chat_editing_msg_idx = use_signal(|| None::<usize>);
    let mut chat_edit_pending = use_signal(Vec::<ChatPendingAttachment>::new);
    let mut chat_edit_can_send = use_signal(|| false);
    let mut chat_edit_epoch = use_signal(|| 0_u64);
    let mut chat_edit_seed = use_signal(String::new);
    let mut chat_enter_tick = use_signal(|| 0_u64);
    let chat_paste_tick = use_signal(|| 0_u64);
    let mut chat_edit_enter_tick = use_signal(|| 0_u64);
    let chat_edit_paste_tick = use_signal(|| 0_u64);
    let mut chat_edit_truncate_at = use_signal(|| 0_usize);

    use_effect(move || {
        // 只依赖会话 ID：切会话时退出编辑。
        // 切勿在这里读取 chat_editing_*，否则进入编辑会再次触发 effect 并把编辑态清掉。
        let _ = active_conversation_id();
        chat_editing_msg_idx.set(None);
        chat_edit_pending.set(Vec::new());
        chat_edit_can_send.set(false);
        chat_edit_seed.set(String::new());
        chat_edit_epoch += 1;
        ce_clear_now(COMPOSER_ROOT_EDIT);
    });

    // contenteditable 桥：input / remove / activate 经 dioxus.send 回传。
    use_effect(move || {
        spawn(async move {
            let mut eval = dioxus::document::eval(INSTALL_BRIDGE_JS);
            loop {
                let Ok(ev) = eval.recv::<ComposerBridgeEvent>().await else {
                    break;
                };
                let root = ev.root.as_deref().unwrap_or("");
                match ev.kind.as_str() {
                    "input" => {
                        if let Some(sendable) = ev.sendable {
                            if root == COMPOSER_ROOT_MAIN {
                                if chat_can_send() != sendable {
                                    chat_can_send.set(sendable);
                                }
                            } else if root == COMPOSER_ROOT_EDIT {
                                if chat_edit_can_send() != sendable {
                                    chat_edit_can_send.set(sendable);
                                }
                            }
                        }
                    }
                    "remove" => {
                        if root == COMPOSER_ROOT_MAIN {
                            chat_pending.with_mut(|list| pending_remove_ids(list, &ev.ids));
                            if let Some(sendable) = ev.sendable {
                                if chat_can_send() != sendable {
                                    chat_can_send.set(sendable);
                                }
                            }
                        } else if root == COMPOSER_ROOT_EDIT {
                            chat_edit_pending.with_mut(|list| pending_remove_ids(list, &ev.ids));
                            if let Some(sendable) = ev.sendable {
                                if chat_edit_can_send() != sendable {
                                    chat_edit_can_send.set(sendable);
                                }
                            }
                        }
                    }
                    "activate" => {
                        let id = match ev.id {
                            Some(id) => id,
                            None => continue,
                        };
                        let att = if root == COMPOSER_ROOT_MAIN {
                            chat_pending().into_iter().find(|a| a.id == id)
                        } else if root == COMPOSER_ROOT_EDIT {
                            chat_edit_pending().into_iter().find(|a| a.id == id)
                        } else {
                            None
                        };
                        let Some(att) = att else {
                            continue;
                        };
                        let Some(path) = att.source_path.clone() else {
                            continue;
                        };
                        activate_pending_attachment_path(
                            &path,
                            att.is_dir,
                            show_sidebar,
                            sidebar_shutting_down,
                            show_center,
                            center_shutting_down,
                            active_tab,
                            fs_section_open,
                            fs_root_path,
                            fs_expanded,
                            fs_children_cache,
                            fs_selected_path,
                            fs_save_notice,
                            center_tabs,
                            active_center_id,
                            toast,
                        );
                    }
                    _ => {}
                }
            }
        });
    });

    // 插件预览页只能把纯文本填入主输入框，永不自动发送。
    use_effect(move || {
        spawn(async move {
            let mut eval = dioxus::document::eval(INSTALL_PLUGIN_COMPOSER_BRIDGE_JS);
            loop {
                let Ok(ev) = eval.recv::<PluginComposerInsertEvent>().await else {
                    break;
                };
                if ev.kind != "plugin_insert" || ev.plugin_id.is_empty() {
                    continue;
                }
                ce_insert_text(COMPOSER_ROOT_MAIN, &ev.text);
                chat_can_send.set(true);
                ce_focus_end(COMPOSER_ROOT_MAIN);
            }
        });
    });

    // Desktop WebView：dioxus 剪贴板事件不含文件，挂 JS capture 钩子读 clipboardData。
    #[cfg(not(target_arch = "wasm32"))]
    use_effect(move || {
        spawn(async move {
            let mut eval = dioxus::document::eval(crate::chat::desktop_paste::INSTALL_HOOK_JS);
            loop {
                let Ok(payload) = eval
                    .recv::<crate::chat::desktop_paste::PastePayload>()
                    .await
                else {
                    break;
                };
                if let Some(t) = payload.text {
                    ce_insert_text(COMPOSER_ROOT_MAIN, &t);
                    chat_can_send.set(true);
                }
                for img in payload.images {
                    let id = chat_attachment_seq();
                    chat_attachment_seq.set(id + 1);
                    if let Some(att) =
                        crate::chat::desktop_paste::attachment_from_paste_image(id, img)
                    {
                        push_composer_attachment(
                            COMPOSER_ROOT_MAIN,
                            chat_pending,
                            chat_can_send,
                            att,
                        );
                    }
                }
            }
        });
    });
    let mut chat_model_sheet_open = use_signal(|| false);
    let mut chat_model_group_open = use_signal(|| None::<String>);
    // 是否已有可恢复的分组状态（用户点过手风琴，或首次打开已写入默认）。
    // 关闭弹层后再打开时优先恢复，而不是每次都跳回「当前选中模型」所在组。
    let mut chat_model_group_remembered = use_signal(|| false);
    let mut chat_agent_mode = use_signal(initial_chat_agent_mode);
    let mut chat_agent_mode_sheet_open = use_signal(|| false);
    use_effect(move || {
        composer_allow_parallel.set(chat_agent_mode().allows_parallel());
    });
    // 先只加载本地自定义；远端成功后再合并。失败/空列表不回退内置默认。
    let mut chat_models = use_signal(custom_chat_model_entries);
    let mut chat_models_load_hint = use_signal(|| None::<String>);
    // 模型网络探测结果：model_id → 正常；未探测过为缺失（不显示圆点）。
    let mut chat_model_net = use_signal(HashMap::<String, bool>::new);
    let mut chat_model_net_checking = use_signal(|| false);
    // 正在单独检测的供应商分组 key（`cred:<id>`）。
    let mut chat_model_group_checking = use_signal(|| None::<String>);
    let mut custom_model_draft = use_signal(String::new);
    let mut adding_custom = use_signal(|| false);
    let mut add_custom_cred = use_signal(String::new);
    let mut editing_custom_id = use_signal(|| None::<String>);
    use_effect(move || {
        if !chat_model_sheet_open() {
            adding_custom.set(false);
            custom_model_draft.set(String::new());
            add_custom_cred.set(String::new());
        }
    });
    let mut edit_custom_name = use_signal(String::new);
    let mut edit_custom_cred = use_signal(String::new);
    let mut saved_llm_keys = use_signal(Vec::<SavedLlmKey>::new);
    // 打开模型弹层：有记忆则恢复关闭前分组；否则展开当前选中模型所在组。
    use_effect(move || {
        if !chat_model_sheet_open() {
            return;
        }
        let models = chat_models();
        let keys = saved_llm_keys();
        let groups = build_chat_model_groups(&models, &keys);
        if groups.is_empty() {
            chat_model_group_open.set(None);
            return;
        }
        let remembered = *chat_model_group_remembered.peek();
        let current = chat_model_group_open.peek().clone();
        if remembered {
            match current {
                Some(ref k) if groups.iter().any(|g| g.key == *k) => return,
                None => return, // 关闭前收起了全部分组，保持收起
                Some(_) => {}   // 记忆的分组已不存在，回落默认
            }
        }
        let cur = chat_model();
        let key = models
            .iter()
            .find(|m| m.id == cur)
            .map(|m| chat_model_group_key(m, &keys))
            .or_else(|| groups.first().map(|g| g.key.clone()));
        chat_model_group_open.set(key);
        chat_model_group_remembered.set(true);
    });
    let llm_models_refresh = use_context::<crate::shell::LlmModelsRefresh>();
    use_effect(move || {
        let _tick = llm_models_refresh.0();
        spawn(async move {
            let sources = load_llm_picker_sources().await;
            saved_llm_keys.set(sources.saved.clone());
            let sourced = list_chat_models_from_credentials(sources.endpoints).await;
            let remote: Vec<ChatModelEntry> = sourced
                .into_iter()
                .map(|(cred_id, m)| ChatModelEntry {
                    id: m.id,
                    display_name: m.display_name,
                    custom: false,
                    source_credential_id: Some(cred_id),
                })
                .collect();
            if remote.is_empty() {
                chat_models.set(custom_chat_model_entries());
                chat_models_load_hint.set(Some("未获取到模型，仅显示自定义".into()));
            } else {
                let merged = merge_chat_models(remote, custom_chat_model_entries());
                chat_models.set(merged);
                chat_models_load_hint.set(None);
            }
        });
    });
    #[cfg(target_arch = "wasm32")]
    let chat_stream_abort = use_signal(|| {
        std::rc::Rc::new(std::cell::RefCell::new(HashMap::<
            u64,
            web_sys::AbortController,
        >::new()))
    });
    #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
    let chat_stream_abort = use_signal(|| {
        Rc::new(RefCell::new(HashMap::<
            u64,
            std::sync::Arc<crate::desktop::agent::ChatAbort>,
        >::new()))
    });

    let developer_mode = use_context::<crate::shell::dev_mode::DeveloperMode>().0;

    // Reconcile：若当前选中的 chat_model 不在最新模型列表里（譬如服务端把
    // 旧模型下架），自动回落到列表第一项。`chat_models` 通过 .read() 触发
    // dioxus 依赖追踪，列表 update 后会自动重跑。空列表（首屏未拉到 + 默
    // 认兜底也被清空的极端情况）下保留当前值不动，避免误清。
    use_effect(move || {
        let models = chat_models.read();
        if models.is_empty() {
            return;
        }
        let cur = chat_model();
        if !models.iter().any(|m| m.id == cur) {
            let fallback = models[0].id.clone();
            // 同步写入 prefs：避免下次刷新时还原成已下架的旧值再被回落，
            // 让用户在 UI 看到"忽然换了一个"。
            persist_chat_model(&fallback);
            chat_model.set(fallback);
        }
    });

    // 中间栏标签操作缓存：有标签则写入；清空后清除缓存，下次启动仍进首页空态。
    use_effect(move || {
        let tabs = center_tabs();
        let active = active_center_id();
        persist_center_session(&tabs, &active);
    });

    // 侧栏文件树展开/选中：随变更写入，重启后恢复同一工作区下的展开目录。
    use_effect(move || {
        let root = fs_root_path();
        let expanded = fs_expanded();
        let selected = fs_selected_path();
        persist_file_tree_state(&root, &expanded, &selected);
    });

    // 底部状态栏：选中文件 / 编辑对比标签时展示路径。
    use_effect(move || {
        let path = center_active_kind(&center_tabs(), &active_center_id())
            .as_ref()
            .and_then(center_tab_display_path)
            .map(str::to_string);
        active_file_path.set(path);
    });

    let skill_market_cards = use_memo(move || {
        let q = skill_search().trim().to_ascii_lowercase();
        skill_market_items()
            .into_iter()
            .filter(|item| {
                if q.is_empty() {
                    return true;
                }
                item.name.to_ascii_lowercase().contains(&q)
                    || item.description.to_ascii_lowercase().contains(&q)
                    || item.author.to_ascii_lowercase().contains(&q)
            })
            .map(|item| {
                let source_label = skill_source_label(&item.source);
                let downloads = skill_metric(item.downloads);
                let stars = skill_metric(item.stars);
                let install_key = format!("{}:{}", item.source, item.id);
                SkillMarketCardVm {
                    item,
                    source_label,
                    downloads,
                    stars,
                    install_key,
                }
            })
            .collect::<Vec<_>>()
    });

    let skill_market_station_cards = use_memo(move || {
        let station = skill_market_station();
        skill_market_cards()
            .into_iter()
            .filter(|card| card.item.source == station)
            .collect::<Vec<_>>()
    });

    let skill_market_station_warnings = use_memo(move || {
        let station = skill_market_station();
        skill_market_warnings()
            .into_iter()
            .filter(|w| skill_station_warning_matches(w, &station))
            .collect::<Vec<_>>()
    });

    let skill_installed_filtered = use_memo(move || {
        let q = skill_search().trim().to_ascii_lowercase();
        skill_installed_list()
            .into_iter()
            .filter(|inst| {
                if q.is_empty() {
                    return true;
                }
                inst.title.to_ascii_lowercase().contains(&q)
                    || inst.description.to_ascii_lowercase().contains(&q)
                    || inst.slug.to_ascii_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    });

    use_effect(move || {
        if persona_load_gate() {
            return;
        }
        persona_load_gate.set(true);
        spawn(async move {
            if let Ok(p) = persona::load_persona().await {
                persona_prompt.set(p);
                persona_textarea_epoch.with_mut(|n| *n += 1);
            }
        });
    });

    use_effect(move || {
        if roles_loaded_gate() {
            return;
        }
        roles_loaded_gate.set(true);
        role_loading.set(true);
        spawn(async move {
            match load_roles().await {
                Ok(list) => {
                    let active = list.iter().find(|r| r.is_active).cloned();
                    if let Some(active_role) = active {
                        persona_prompt.set(active_role.system_prompt.clone());
                        editing_role_name.set(active_role.name.clone());
                        editing_role_id.set(Some(active_role.id));
                        persona_textarea_epoch.with_mut(|n| *n += 1);
                    }
                    role_list.set(list);
                    role_error.set(None);
                }
                Err(e) => {
                    role_error.set(Some(e.to_string()));
                }
            }
            role_loading.set(false);
        });
    });

    // 把当前启用角色昵称同步到状态栏（左侧）。
    use_effect(move || {
        let name = role_list()
            .iter()
            .find(|r| r.is_active)
            .map(|r| r.name.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_default();
        if active_role_name.peek().as_str() != name {
            active_role_name.set(name);
        }
    });

    use_effect(move || {
        if chat_history_loaded_gate() {
            return;
        }
        chat_history_loaded_gate.set(true);
        spawn(async move {
            // 上一进程（dx 热重载 / 异常退出）遗留的 run 不可能还活着：先回收，
            // 否则会话租约未过期时首条消息会被拒（conversation_busy）。
            #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
            {
                let _ = crate::desktop::agent::recover_orphan_runs_once().await;
            }
            // 分叉窗口：先给占位会话在 DB 里建出真实行，侧栏和后续消息才有归属。
            let seeded_id = match checkpoints_bridge::seeded_conversation_id().as_deref() {
                Some(placeholder) => checkpoints_bridge::materialize_fork(placeholder).await,
                None => None,
            };
            match list_conversations().await {
                Ok(list) => {
                    // 恢复历史对话：优先最近一条「有消息」的会话，跳过空会话（新建未用 / 发送失败留下）。
                    // 启动时不创建新会话；只有列表全空时才回退到首条，仍无则用占位 id。
                    let active_id = seeded_id
                        .or_else(|| {
                            list.iter()
                                .find(|c| c.message_count > 0)
                                .map(|c| c.id.clone())
                        })
                        .or_else(|| list.first().map(|c| c.id.clone()))
                        .unwrap_or_else(|| "default".to_string());
                    conversations.set(list);
                    active_conversation_id.set(active_id.clone());
                    match load_conversation_messages(active_id.clone(), 200).await {
                        Ok(messages) => {
                            chat_messages.set(stored_messages_to_ui(
                                checkpoints_bridge::with_fork_prefix(&active_id, messages),
                            ));
                            chat_history_error.set(None);
                            chat_scroll_bottom_request += 1;
                        }
                        Err(e) => {
                            chat_messages.set(welcome_chat_messages());
                            chat_history_error.set(Some(e.to_string()));
                        }
                    }
                }
                Err(e) => {
                    chat_messages.set(welcome_chat_messages());
                    chat_history_error.set(Some(e.to_string()));
                }
            }
        });
    });

    use_effect(move || {
        #[cfg(all(target_arch = "wasm32", feature = "web"))]
        {
            spawn(async move {
                if let Some(v) = llm_config::fetch_server_openai_configured().await {
                    llm_server_openai.set(Some(v));
                }
            });
        }
    });

    use_effect(move || {
        if active_tab() != "skills" || skill_view() != "market" {
            return;
        }
        let _search_epoch = skill_market_search_epoch();
        let query = skill_market_query().trim().to_string();
        if skill_market_loaded_query() == Some(query.clone()) {
            return;
        }
        skill_market_loading.set(true);
        skill_market_error.set(None);
        spawn(async move {
            let dev = developer_mode();
            match load_skill_market(query.clone()).await {
                Ok(market) => {
                    if !market.registries.is_empty() {
                        skill_market_stations.set(market.registries.clone());
                        let current = skill_market_station();
                        if !market.registries.iter().any(|r| r.id == current) {
                            if let Some(first) = market.registries.first() {
                                skill_market_station.set(first.id.clone());
                            }
                        }
                    }
                    skill_market_items.set(market.items);
                    skill_market_warnings.set(
                        market
                            .warnings
                            .iter()
                            .map(|w| skill_market_warning_for_ui(w, dev))
                            .collect(),
                    );
                    skill_market_error.set(None);
                    skill_market_loaded_query.set(Some(query));
                }
                Err(e) => {
                    skill_market_error
                        .set(Some(skill_market_fatal_error_for_ui(&e.to_string(), dev)));
                    skill_market_warnings.set(Vec::new());
                    skill_market_loaded_query.set(None);
                }
            }
            skill_market_loading.set(false);
        });
    });

    use_effect(move || {
        if active_tab() != "skills" || skill_view() != "installed" {
            return;
        }
        skill_installed_loading.set(true);
        skill_installed_error.set(None);
        spawn(async move {
            // 已装备列表：让按钮 label / is-on 状态正确反映服务端真实状态。
            // 失败回退为空数组（视为全部未装备），保持与之前注释一致。
            match load_equipped_skills().await {
                Ok(resp) => skill_equipped_slugs.set(resp.slugs),
                Err(_) => skill_equipped_slugs.set(Vec::new()),
            }
            match load_installed_skills().await {
                Ok(resp) => {
                    skill_installed_list.set(resp.skills);
                    skill_installed_error.set(None);
                }
                Err(e) => {
                    skill_installed_list.set(Vec::new());
                    skill_installed_error.set(Some(e.to_string()));
                }
            }
            skill_installed_loading.set(false);
        });
    });

    // 监听一次性「置底请求」：每次递增都在 dioxus 完成本帧 commit 之后调一次 schedule，
    // 内部走一个 microtask 取 DOM scroll_height，此时新一批消息已经渲染完成，能稳定置底。
    // 只读 `chat_scroll_bottom_request`。不可读 `show_jump_bottom`，否则用户上翻时
    // JS 把「回到底部」打开展示，本 effect 会再跑并把列表吸回底部。
    use_effect(move || {
        let _ = chat_scroll_bottom_request();
        // 一次性置底动作（切会话 / 发送 / 重试 / 点回到底部）恢复流式跟随。
        chat_follow_bottom.set(true);
        schedule_chat_thread_scroll_bottom();
        if *show_jump_bottom.peek() {
            show_jump_bottom.set(false);
        }
    });

    // Web：流式内容更新时自动吸底（桌面端由常驻 JS 监听直接跟随，避免每 token 走 IPC）。
    #[cfg(target_arch = "wasm32")]
    use_effect(move || {
        let _ = chat_messages.read();
        if chat_follow_bottom() {
            schedule_chat_thread_scroll_bottom();
        }
    });

    // 桌面 WebView：用 JS 读真实 scrollTop/Height，不依赖 Dioxus scroll 事件字段。
    #[cfg(not(target_arch = "wasm32"))]
    use_effect(move || {
        spawn(async move {
            let mut eval = dioxus::document::eval(&chat_jump_bottom_listen_js());
            loop {
                let Ok(st) = eval.recv::<ChatThreadViewState>().await else {
                    break;
                };
                set_show_jump_bottom(show_jump_bottom, st.show);
                if let Some(active) = st.active {
                    if chat_active_msg_idx() != Some(active) {
                        chat_active_msg_idx.set(Some(active));
                    }
                }
            }
        });
    });

    enum ChatSubmitFrom {
        Composer,
        Edit { truncate_at: usize },
    }

    let submit_chat = Rc::new(RefCell::new(move |from: ChatSubmitFrom| {
        if chat_busy() && !chat_agent_mode().allows_parallel() {
            return;
        }
        let (root, truncate_at, is_composer) = match from {
            ChatSubmitFrom::Composer => (COMPOSER_ROOT_MAIN, None, true),
            ChatSubmitFrom::Edit { truncate_at } => (COMPOSER_ROOT_EDIT, Some(truncate_at), false),
        };
        spawn(async move {
            let registry = if is_composer {
                chat_pending()
            } else {
                chat_edit_pending()
            };
            // 原子「读快照 + 清空」：发送一旦成立，输入框必然在同一次 JS 调用里清掉，
            // 不再依赖后续的异步 clear（桌面端偶发 eval 丢失会残留旧内容）。
            let Some(snap) = ce_take(root).await else {
                return;
            };
            let (mut send_text, pending, segs) = compose_user_payload(&snap, &registry);
            if send_text.trim().is_empty() && pending.is_empty() {
                ce_restore_take(root);
                return;
            }
            let model_for_turn = chat_model().trim().to_string();
            if model_for_turn.is_empty() {
                ce_restore_take(root);
                toast.warning("请先选择模型。");
                return;
            }
            let selected_model = chat_models()
                .iter()
                .find(|m| m.id == model_for_turn)
                .cloned();
            let cred_for_turn = selected_model
                .as_ref()
                .and_then(|m| m.source_credential_id.clone())
                .filter(|s| !s.trim().is_empty())
                .filter(|id| saved_llm_keys().iter().any(|k| k.id == *id));
            if selected_model.as_ref().map(|m| m.custom).unwrap_or(false) && cred_for_turn.is_none()
            {
                ce_restore_take(root);
                toast.warning("请先编辑该自定义模型并绑定密钥");
                return;
            }
            let turn_mode = chat_agent_mode().to_turn_mode();
            let turn_agent_mode = chat_agent_mode();
            chat_turn_gen += 1;
            let my_gen = chat_turn_gen();
            let conversation_id = active_conversation_id();
            // 新回合开始：清掉上一轮的子任务面板。
            if chat_subtasks.peek().is_empty() == false {
                chat_subtasks.set(Vec::new());
            }
            chat_busy.set(true);
            if is_composer {
                chat_pending.set(Vec::new());
                chat_can_send.set(false);
                chat_composer_seed.set(String::new());
                chat_composer_epoch += 1;
            } else {
                chat_editing_msg_idx.set(None);
                chat_edit_pending.set(Vec::new());
                chat_edit_can_send.set(false);
                chat_edit_seed.set(String::new());
                chat_edit_epoch += 1;
            }
            if let Some(idx) = truncate_at {
                let mut msgs = chat_messages();
                msgs.truncate(idx);
                chat_messages.set(msgs);
            }

            let image_urls: Vec<String> = pending
                .iter()
                .filter_map(|a| a.image_data_url.clone())
                .collect();
            // 纯图无文案时给模型一个简短提示，避免空 text part。
            if send_text.is_empty() && !image_urls.is_empty() {
                send_text = "请查看附图。".into();
            }

            let mut dto: Vec<ChatMessageDto> = chat_messages()
                .iter()
                .filter_map(|m| match m {
                    UiChatMessage::User { content, .. } => Some(ChatMessageDto {
                        role: "user".into(),
                        content: content.clone(),
                        images: Vec::new(),
                    }),
                    UiChatMessage::Assistant {
                        id,
                        content,
                        agent_run_id,
                        ..
                    } => {
                        if content.trim().is_empty() || (id.is_none() && agent_run_id.is_none()) {
                            None
                        } else {
                            Some(ChatMessageDto {
                                role: "assistant".into(),
                                content: content.clone(),
                                images: Vec::new(),
                            })
                        }
                    }
                })
                .collect();
            dto.push(ChatMessageDto {
                role: "user".into(),
                content: send_text.clone(),
                images: image_urls,
            });

            let mut ui_msgs = chat_messages();
            ui_msgs.push(UiChatMessage::User {
                id: None,
                content: send_text.clone(),
                attachments: pending,
                segs,
            });
            ui_msgs.push(UiChatMessage::Assistant {
                id: None,
                content: String::new(),
                agent_run_id: None,
                thinking: UiAgentThinking::running(),
            });
            chat_messages.set(ui_msgs.clone());
            stash_conversation_messages(&conversation_id, ui_msgs, chat_messages_cache);
            chat_scroll_bottom_request += 1;
            let assistant_idx = chat_messages().len().saturating_sub(1);
            chat_live_turns.write().insert(
                my_gen,
                ChatLiveTurn {
                    conversation_id: conversation_id.clone(),
                    assistant_idx,
                },
            );
            // 本轮动手之前先给工作区留一份快照，回撤按钮按 (会话, 轮次) 找它。
            let turn_ordinal = checkpoints_bridge::user_turn_ordinal(
                &chat_messages(),
                assistant_idx.saturating_sub(1),
            );
            checkpoints_bridge::capture_for_turn(
                conversation_id.clone(),
                turn_ordinal,
                send_text.clone(),
            );

            let model_for_turn = chat_model().trim().to_string();
            if model_for_turn.is_empty() {
                chat_live_turns.write().remove(&my_gen);
                chat_busy.set(conversation_has_live_turn(
                    &chat_live_turns(),
                    &active_conversation_id(),
                ));
                return;
            }
            if let Some(cred_id) = cred_for_turn.as_deref() {
                #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
                {
                    let _ = async {
                        crate::desktop::agent::runtime_ctx()?
                            .llm_credential_activate(&cred_id)
                            .await
                    }
                    .await;
                }
                #[cfg(all(target_arch = "wasm32", feature = "web"))]
                {
                    let _ = llm_config::activate_llm_credential(&cred_id).await;
                }
            }
            let system = persona_prompt();
            // 终端面板有输出就把快照带上；模型没调用 read_terminal_error 时它不会进上下文。
            let terminal_scrollback = terminal_snapshot_for_turn(turn_agent_mode);
            // 当前中间栏若是插件预览页，把插件 id 作为提示传给服务端做 MCP 优先调度。
            let preview_plugin_id = active_center_id().and_then(|id| {
                center_tabs()
                    .into_iter()
                    .find(|t| t.id == id)
                    .and_then(|t| match t.kind {
                        CenterTabKind::WebBrowser { plugin_id, .. } => plugin_id,
                        _ => None,
                    })
            });
            #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
            let mcp_context = if let Some(id) = preview_plugin_id.as_deref() {
                let tools = crate::desktop::plugins::local_mcp_tools_for_plugin(id).await;
                Some(protocol::ChatMcpContext {
                    user: "local".to_string(),
                    tools,
                    preferred_plugin_id: preview_plugin_id.clone(),
                })
            } else {
                None
            };
            #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
            let mcp_context = None;
            let req = ChatTurnRequest {
                conversation_id: Some(conversation_id.clone()),
                messages: dto,
                system: Some(system),
                model: model_for_turn,
                max_agent_steps: if turn_mode.is_endless() {
                    None
                } else {
                    Some(DEFAULT_CHAT_MAX_AGENT_STEPS)
                },
                mode: turn_mode,
                disable_tools: turn_mode.is_ask(),
                terminal_scrollback,
                // 幂等键：同一次用户提交重放时复用同一个 id，服务端据此复用已有 run
                // 而不是并行起第二轮。UI 目前不自动重试，留空即可。
                client_turn_id: None,
                // 工具禁用由服务端策略（PUSA_DISABLED_TOOLS）决定；客户端不主动加码。
                disabled_tools: None,
                // Web 由服务端按插件 manifest 发现；Desktop 由本地预览上下文填充。
                mcp: mcp_context,
                preview_plugin_id,
                // 桌面端有可见的集成终端：exec_bash 交给它执行，Web 端仍由 core 本地跑。
                terminal_host: cfg!(all(feature = "native", not(target_arch = "wasm32"))),
            };

            // 任务运行期间占住工作区：其他窗口此时点回撤会被挡住，免得边写边覆盖。
            let _turn_busy = checkpoints_bridge::turn_busy_guard();

            let mut err_text: Option<String> = None;
            let mut apply_turn_event = |ev: SseEvent, err_text: &mut Option<String>| {
                // 子任务进度只更新输入框上方面板，不进消息列表。
                match &ev {
                    SseEvent::SubtaskPlan { tasks } => {
                        if chat_live_turns.read().contains_key(&my_gen) {
                            chat_subtasks.set(tasks.clone());
                        }
                        return;
                    }
                    SseEvent::SubtaskUpdate { index, status } => {
                        if chat_live_turns.read().contains_key(&my_gen) {
                            let mut list = chat_subtasks();
                            let mut changed = false;
                            for item in list.iter_mut() {
                                if item.index == *index {
                                    item.status = *status;
                                    changed = true;
                                    break;
                                }
                            }
                            if changed {
                                chat_subtasks.set(list);
                            }
                        }
                        return;
                    }
                    // core 请求在集成终端执行命令：界面可见地跑，并把结果回传。
                    SseEvent::TerminalExec {
                        id,
                        command,
                        cwd,
                        timeout_sec,
                        ..
                    } => {
                        let (id, command, cwd, timeout_sec) =
                            (*id, command.clone(), cwd.clone(), *timeout_sec);
                        #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
                        {
                            show_terminal.set(true);
                            crate::desktop::terminal::exec_in_terminal(
                                id,
                                command,
                                cwd,
                                timeout_sec,
                            );
                        }
                        #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
                        {
                            let _ = (id, command, cwd, timeout_sec);
                        }
                        return;
                    }
                    _ => {}
                }
                if !chat_live_turns.read().contains_key(&my_gen) {
                    return;
                }
                let active = active_conversation_id();
                if conversation_id != active
                    && !chat_messages_cache.peek().contains_key(&conversation_id)
                {
                    return;
                }
                let mut msgs = read_conversation_messages(
                    &conversation_id,
                    &active,
                    chat_messages,
                    chat_messages_cache,
                );
                apply_chat_sse_event(ev, &mut msgs, assistant_idx, err_text);
                write_conversation_messages(
                    &conversation_id,
                    &active,
                    msgs,
                    chat_messages,
                    chat_messages_cache,
                );
            };

            #[cfg(target_arch = "wasm32")]
            let (run_result, user_aborted) = {
                let ac = match web_sys::AbortController::new() {
                    Ok(c) => c,
                    Err(_) => {
                        chat_live_turns.write().remove(&my_gen);
                        chat_busy.set(conversation_has_live_turn(
                            &chat_live_turns(),
                            &active_conversation_id(),
                        ));
                        return;
                    }
                };
                chat_stream_abort().borrow_mut().insert(my_gen, ac.clone());
                let sig = ac.signal();
                let r = run_chat_turn(req, Some(&sig), |ev| {
                    apply_turn_event(ev, &mut err_text);
                })
                .await;
                let aborted = sig.aborted();
                chat_stream_abort().borrow_mut().remove(&my_gen);
                (r, aborted)
            };

            #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
            let (run_result, user_aborted) = {
                let ac = crate::desktop::agent::ChatAbort::new();
                chat_stream_abort().borrow_mut().insert(my_gen, ac.clone());
                let r = run_chat_turn(req, ac.clone(), |ev| {
                    apply_turn_event(ev, &mut err_text);
                })
                .await;
                let aborted = ac.is_aborted();
                chat_stream_abort().borrow_mut().remove(&my_gen);
                (r, aborted)
            };

            #[cfg(all(not(target_arch = "wasm32"), not(feature = "native")))]
            let (run_result, user_aborted) = {
                let r = run_chat_turn(req, |ev| {
                    apply_turn_event(ev, &mut err_text);
                })
                .await;
                (r, false)
            };

            let still_this_turn = chat_live_turns.read().contains_key(&my_gen);

            if user_aborted && still_this_turn {
                let active = active_conversation_id();
                let mut msgs = read_conversation_messages(
                    &conversation_id,
                    &active,
                    chat_messages,
                    chat_messages_cache,
                );
                // 暂停：已经产出的正文 / Endless 步骤时间线必须留在会话里，否则一按暂停
                // 整段可见历史就会凭空消失；只有「一行都没产出」的空助手气泡才丢弃。
                let has_output = matches!(
                    msgs.get(assistant_idx),
                    Some(UiChatMessage::Assistant { content, thinking, .. })
                        if !content.trim().is_empty() || !thinking.steps.is_empty()
                );
                if has_output {
                    if let Some(UiChatMessage::Assistant { thinking, .. }) =
                        msgs.get_mut(assistant_idx)
                    {
                        // 停止转圈：这一轮不会再推事件了。
                        thinking.status = ThinkingStatus::Done;
                    }
                } else if assistant_idx < msgs.len()
                    && matches!(
                        msgs.get(assistant_idx),
                        Some(UiChatMessage::Assistant { id: None, .. })
                    )
                {
                    msgs.remove(assistant_idx);
                }
                write_conversation_messages(
                    &conversation_id,
                    &active,
                    msgs,
                    chat_messages,
                    chat_messages_cache,
                );
            }

            if let Err(e) = run_result {
                if !user_aborted && err_text.is_none() {
                    err_text = Some(crate::chat::friendly_chat_error_message(&e.to_string()));
                }
            }
            if still_this_turn {
                if let Some(msg) = err_text {
                    let active = active_conversation_id();
                    let mut msgs = read_conversation_messages(
                        &conversation_id,
                        &active,
                        chat_messages,
                        chat_messages_cache,
                    );
                    if let Some(UiChatMessage::Assistant {
                        content, thinking, ..
                    }) = msgs.get_mut(assistant_idx)
                    {
                        if content.is_empty() {
                            *content = format!("❌ {}", msg);
                        } else {
                            content.push_str(&format!("\n❌ {}", msg));
                        }
                        thinking.dismissed = true;
                    }
                    write_conversation_messages(
                        &conversation_id,
                        &active,
                        msgs,
                        chat_messages,
                        chat_messages_cache,
                    );
                }
            }

            if let Ok(list) = list_conversations().await {
                conversations.set(list);
            }
            chat_live_turns.write().remove(&my_gen);
            chat_busy.set(conversation_has_live_turn(
                &chat_live_turns(),
                &active_conversation_id(),
            ));
        });
    }));

    // Enter 发送：composer 只 bump tick，避免 EventHandler 破坏 props memo。
    // 注意 effect 会经 submit 的 busy 守卫间接读到 chat_busy 并订阅它：
    // 若把 tick 留在非零状态，回合结束 chat_busy 变化会让 effect 重跑并自动发送草稿，
    // 所以每次都必须先把 tick 消费掉（归零）。
    use_effect({
        let submit_chat = submit_chat.clone();
        move || {
            let tick = chat_enter_tick();
            if tick == 0 {
                return;
            }
            // 先消费掉本次 Enter 再提交。submit 在 busy 时会被拦下（草稿保留），
            // 若把 tick 留在非零状态，回合结束 chat_busy 变化让 effect 重跑时
            // 会拿旧 tick 把草稿自动发出去。
            chat_enter_tick.set(0);
            (*submit_chat.borrow_mut())(ChatSubmitFrom::Composer);
        }
    });

    use_effect({
        let submit_chat = submit_chat.clone();
        move || {
            let tick = chat_edit_enter_tick();
            if tick == 0 {
                return;
            }
            let truncate_at = chat_edit_truncate_at();
            chat_edit_enter_tick.set(0);
            (*submit_chat.borrow_mut())(ChatSubmitFrom::Edit { truncate_at });
        }
    });

    let _ = chat_paste_tick;
    let _ = chat_edit_paste_tick;

    let abort_stream_controllers_for: Rc<dyn Fn(String)> = Rc::new(move |cid: String| {
        let gens: Vec<u64> = chat_live_turns
            .peek()
            .iter()
            .filter(|(_, t)| t.conversation_id == cid)
            .map(|(g, _)| *g)
            .collect();
        #[cfg(target_arch = "wasm32")]
        {
            let controllers = chat_stream_abort();
            let map = controllers.borrow();
            for g in &gens {
                if let Some(c) = map.get(g) {
                    c.abort();
                }
            }
        }
        #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
        {
            let controllers = chat_stream_abort();
            let map = controllers.borrow();
            for g in &gens {
                if let Some(c) = map.get(g) {
                    c.abort();
                }
            }
        }
        let _ = gens;
    });

    let switch_to_conversation = {
        Rc::new(RefCell::new(move |id: String| {
            let current = active_conversation_id();
            if current == id {
                return;
            }
            stash_conversation_messages(&current, chat_messages(), chat_messages_cache);
            let live = chat_live_turns();
            if conversation_has_live_turn(&live, &id) {
                if let Some(msgs) = chat_messages_cache.read().get(&id).cloned() {
                    active_conversation_id.set(id);
                    chat_messages.set(msgs);
                    chat_busy.set(true);
                    chat_title_editing.set(false);
                    chat_title_editing_id.set(None);
                    chat_title_draft.set(String::new());
                    chat_history_error.set(None);
                    chat_scroll_bottom_request += 1;
                    return;
                }
            }
            active_conversation_id.set(id.clone());
            chat_busy.set(false);
            spawn(async move {
                match load_conversation_messages(id.clone(), 200).await {
                    Ok(messages) => {
                        if active_conversation_id() != id {
                            return;
                        }
                        if conversation_has_live_turn(&chat_live_turns(), &id) {
                            if let Some(msgs) = chat_messages_cache.read().get(&id).cloned() {
                                chat_messages.set(msgs);
                                chat_busy.set(true);
                                chat_title_editing.set(false);
                                chat_title_editing_id.set(None);
                                chat_title_draft.set(String::new());
                                chat_history_error.set(None);
                                chat_scroll_bottom_request += 1;
                                return;
                            }
                        }
                        chat_messages.set(stored_messages_to_ui(
                            checkpoints_bridge::with_fork_prefix(&id, messages),
                        ));
                        chat_title_editing.set(false);
                        chat_title_editing_id.set(None);
                        chat_title_draft.set(String::new());
                        chat_history_error.set(None);
                        chat_scroll_bottom_request += 1;
                    }
                    Err(e) => chat_history_error.set(Some(e.to_string())),
                }
            });
        }))
    };

    let send_or_pause_chat = {
        let submit_chat = submit_chat.clone();
        let abort_stream_controllers_for = abort_stream_controllers_for.clone();
        move |_| {
            if chat_busy() {
                abort_stream_controllers_for(active_conversation_id());
            } else {
                (*submit_chat.borrow_mut())(ChatSubmitFrom::Composer);
            }
        }
    };

    let sidebar_class = if !show_sidebar() {
        format!("{SIDEBAR} {SIDEBAR_HIDDEN}")
    } else if sidebar_shutting_down() {
        format!("{SIDEBAR} {SIDEBAR_SHUTTING}")
    } else {
        SIDEBAR.to_string()
    };
    let center_class = if show_center() && center_shutting_down() {
        format!("{CENTER} {CENTER_SHUTTING}")
    } else if show_center() {
        CENTER.to_string()
    } else {
        format!("{CENTER} {CENTER_HIDDEN}")
    };
    // 收起动画期间即让对话区撑满，避免中间栏缩小时右侧仍固定宽度留下空白。
    let center_panel_open = show_center() && !center_shutting_down();
    let chat_expanded = show_chat() && !center_panel_open;
    // 与 WebShellTitlebar 的 both_sidebars_hidden 保持一致：两栏都收起时顶栏进入隐藏模式。
    let web_titlebar_auto_hide = (!show_sidebar() || sidebar_shutting_down()) && !show_chat();
    #[cfg(all(target_arch = "wasm32", feature = "web"))]
    let chat_titlebar_spaced = false;
    #[cfg(not(all(target_arch = "wasm32", feature = "web")))]
    let chat_titlebar_spaced = !show_sidebar() && chat_expanded;
    let chat_class = if !show_chat() {
        format!("{CHAT} {CHAT_HIDDEN}")
    } else {
        CHAT.to_string()
    };
    let chat_width_style = if !show_chat() {
        String::new()
    } else if center_panel_open {
        format!("width: {:.0}px;", chat_width())
    } else {
        String::new()
    };
    let chat_history_width_style = {
        let closed = chat_history_closed_width_px();
        let w = chat_history_drag_width()
            .unwrap_or_else(|| chat_history_width())
            .clamp(closed, AC_CHAT_HISTORY_MAX_WIDTH_PX);
        // 最小档用 rem 锁定「仅图标」真实宽度；略宽后改回 px，标题靠 overflow 渐进露出。
        if w <= closed + 0.5 {
            "width: calc(2.25rem + 1px); max-width: calc(2.25rem + 1px); min-width: calc(2.25rem + 1px);"
                .to_string()
        } else {
            let w = w.round();
            format!("width: {w:.0}px; max-width: {w:.0}px; min-width: {w:.0}px;")
        }
    };
    let chat_history_is_rail = {
        let closed = chat_history_closed_width_px();
        let w = chat_history_drag_width().unwrap_or_else(|| chat_history_width());
        w <= closed + 0.5
    };
    let chat_history_panel_class = format!("{CHAT_HISTORY_PANEL} scrollbar-hide");
    let sidebar_width_style = if show_sidebar() {
        let w = sidebar_width();
        format!("width: {w:.0}px; flex: 0 0 {w:.0}px;")
    } else {
        String::new()
    };
    let terminal_height_style = if show_terminal() {
        format!("height: {:.0}px;", terminal_height())
    } else {
        String::new()
    };

    rsx! {
        WebShellTitlebar {
            show_sidebar,
            sidebar_width,
            show_center,
            show_terminal,
            show_chat,
            chat_history_open,
            sidebar_shutting_down,
        }
        div {
            // Web 顶栏 fixed 悬浮：常驻时预留 34px；两栏都隐藏时只留 10px 热区，
            // 悬浮顶栏再通过 peer-hover/tbr:pt-[34px] 把主内容往下顶。
            class: if cfg!(all(target_arch = "wasm32", feature = "web")) {
                if web_titlebar_auto_hide {
                    format!("{CONSOLE_ROOT} {WEB_CONSOLE_TOP_REVEAL}")
                } else {
                    format!("{CONSOLE_ROOT} {WEB_CONSOLE_TOP_PADDED}")
                }
            } else {
                CONSOLE_ROOT.to_string()
            },
            "data-resizing": active_resize().is_some(),
            onkeydown: move |e: KeyboardEvent| {
                if is_mod_char_shortcut(&e, "l") {
                    e.prevent_default();
                    let file_path = center_active_kind(&center_tabs(), &active_center_id())
                        .as_ref()
                        .and_then(center_tab_file_path)
                        .map(str::to_string);
                    open_chat_with_optional_editor_selection(
                        show_chat,
                        chat_can_send,
                        file_path,
                        fs_root_path(),
                    );
                    return;
                }
                if is_mod_char_shortcut(&e, "i") && show_chat() && !chat_busy() {
                    e.prevent_default();
                    chat_model_sheet_open.set(false);
                    chat_agent_mode_sheet_open.toggle();
                    return;
                }
                if !center_tabs().is_empty()
                    || !super::files::fs_available()
                    || create_plugin_open()
                    || create_app_open()
                {
                    return;
                }
                if is_mod_char_shortcut(&e, "o") {
                    e.prevent_default();
                    spawn(async move {
                        match super::files::fs_open_project_directory_dialog().await {
                            Ok(Some(root)) => {
                                apply_opened_project_root(
                                    root,
                                    fs_root_path,
                                    fs_expanded,
                                    fs_children_cache,
                                    fs_selected_path,
                                    fs_create_mode,
                                    fs_create_name,
                                    fs_create_parent,

                                    recent_project_dirs,
                                    active_tab,
                                    center_tabs,
                                    active_center_id,
                                    plugin_refresh_tick,
                                );
                            }
                            Ok(None) => {}
                            Err(err) => toast.error(err),
                        }
                    });
                } else if is_mod_char_shortcut(&e, "j") {
                    e.prevent_default();
                    create_app_name.set(String::new());
                    create_app_error.set(None);
                    create_app_open.set(true);
                } else if is_mod_char_shortcut(&e, "e") {
                    e.prevent_default();
                    create_plugin_name.set(String::new());
                    create_plugin_error.set(None);
                    create_plugin_open.set(true);
                }
            },
            onmousemove: move |event| {
                let Some(kind) = active_resize() else {
                    return;
                };
                let current_x = event.data.client_coordinates().x;
                #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
                let current_y = event.data.client_coordinates().y;
                match kind {
                    ConsoleResizeKind::Chat => {
                        let Some(previous_x) = last_pointer_x() else {
                            last_pointer_x.set(Some(current_x));
                            return;
                        };
                        if !show_chat() || !show_center() || center_shutting_down() {
                            active_resize.set(None);
                            last_pointer_x.set(None);
                            chat_resize_overshoot.set(0.0);
                            return;
                        }
                        let delta = previous_x - current_x;
                        let raw_next = chat_width() + delta;
                        let collapse_threshold =
                            center_collapse_overshoot_px(show_sidebar(), sidebar_width());
                        if raw_next > AC_CHAT_MAX_WIDTH_PX && collapse_threshold > 0.0 {
                            let extra = raw_next - AC_CHAT_MAX_WIDTH_PX;
                            let total_overshoot = chat_resize_overshoot() + extra;
                            if total_overshoot >= collapse_threshold {
                                active_resize.set(None);
                                last_pointer_x.set(None);
                                chat_resize_overshoot.set(0.0);
                                center_shutting_down.set(true);
                                spawn(async move {
                                    ui_sleep_ms(AC_CENTER_AUTO_COLLAPSE_ANIM_MS).await;
                                    show_center.set(false);
                                    center_shutting_down.set(false);
                                });
                                return;
                            }
                            chat_resize_overshoot.set(total_overshoot);
                            chat_width.set(AC_CHAT_MAX_WIDTH_PX);
                        } else {
                            chat_resize_overshoot.set(0.0);
                            chat_width.set(
                                raw_next.clamp(AC_CHAT_MIN_WIDTH_PX, AC_CHAT_MAX_WIDTH_PX),
                            );
                        }
                        last_pointer_x.set(Some(current_x));
                    }
                    ConsoleResizeKind::Sidebar => {
                        let Some(previous_x) = last_pointer_x() else {
                            last_pointer_x.set(Some(current_x));
                            return;
                        };
                        if !show_sidebar() || sidebar_shutting_down() {
                            active_resize.set(None);
                            last_pointer_x.set(None);
                            return;
                        }
                        let next_w = sidebar_width() + current_x - previous_x;
                        let clamped =
                            next_w.clamp(AC_SIDEBAR_MIN_WIDTH_PX, AC_SIDEBAR_MAX_WIDTH_PX);
                        sidebar_width.set(clamped);
                        last_pointer_x.set(Some(current_x));
                    }
                    ConsoleResizeKind::ChatHistory => {
                        let Some(previous_x) = last_pointer_x() else {
                            last_pointer_x.set(Some(current_x));
                            return;
                        };
                        // 左边缘：往左拖加宽，往右拖变窄；接近最窄时吸附到纯图标档。
                        let delta = previous_x - current_x;
                        let current_w = chat_history_drag_width()
                            .unwrap_or_else(|| chat_history_width());
                        let closed = chat_history_closed_width_px();
                        let from_rail = current_w <= closed + 0.5;
                        let next_w =
                            chat_history_snap_width(current_w + delta, closed, from_rail);
                        chat_history_drag_width.set(Some(next_w));
                        chat_history_width.set(next_w);
                        chat_history_open.set(next_w > closed + 0.5);
                        last_pointer_x.set(Some(current_x));
                    }
                    ConsoleResizeKind::Terminal => {
                        let Some(previous_y) = last_pointer_y() else {
                            last_pointer_y.set(Some(current_y));
                            return;
                        };
                        if !show_terminal() {
                            active_resize.set(None);
                            last_pointer_y.set(None);
                            return;
                        }
                        // 向上拖增高，向下拖降低。
                        let next_h = terminal_height() + (previous_y - current_y);
                        terminal_height.set(next_h.clamp(
                            AC_TERMINAL_MIN_HEIGHT_PX,
                            AC_TERMINAL_MAX_HEIGHT_PX,
                        ));
                        // 手动拖曳后取消「最大化前高度」记忆。
                        terminal_pre_maximize_height.set(None);
                        last_pointer_y.set(Some(current_y));
                    }
                }
            },
            onmouseup: move |_| {
                // 松手时若停在吸附带内，强制落到纯图标宽。
                if matches!(active_resize(), Some(ConsoleResizeKind::ChatHistory)) {
                    let closed = chat_history_closed_width_px();
                    let w = chat_history_drag_width()
                        .unwrap_or_else(|| chat_history_width());
                    let snapped = chat_history_snap_width(w, closed, false);
                    chat_history_width.set(snapped);
                    chat_history_open.set(snapped > closed + 0.5);
                }
                active_resize.set(None);
                last_pointer_x.set(None);
                last_pointer_y.set(None);
                chat_resize_overshoot.set(0.0);
                chat_history_drag_width.set(None);
            },
            onmouseleave: move |_| {
                if matches!(active_resize(), Some(ConsoleResizeKind::ChatHistory)) {
                    let closed = chat_history_closed_width_px();
                    let w = chat_history_drag_width()
                        .unwrap_or_else(|| chat_history_width());
                    let snapped = chat_history_snap_width(w, closed, false);
                    chat_history_width.set(snapped);
                    chat_history_open.set(snapped > closed + 0.5);
                }
                active_resize.set(None);
                last_pointer_x.set(None);
                last_pointer_y.set(None);
                chat_resize_overshoot.set(0.0);
                chat_history_drag_width.set(None);
            },
            aside { class: "{sidebar_class}", style: "{sidebar_width_style}",
                    div { class: "{SIDEBAR_SCROLL} scrollbar-hide",
                        nav { class: crate::shell::style::SIDEBAR_NAV,
                            button {
                                r#type: "button",
                                class: crate::shell::style::SIDEBAR_NAV_ITEM,
                                "data-active": active_tab() == "files",
                                title: "文件",
                                aria_label: "文件",
                                onclick: move |_| {
                                    active_tab.set("files");
                                },
                                if active_tab() == "files" {
                                    Icon { icon: TbFileFilled, width: 16, height: 16, fill: "currentColor", class: crate::shell::style::SIDEBAR_NAV_ICON }
                                } else {
                                    Icon { icon: TbFile, width: 16, height: 16, fill: "currentColor", class: crate::shell::style::SIDEBAR_NAV_ICON }
                                }
                            }
                            button {
                                r#type: "button",
                                class: crate::shell::style::SIDEBAR_NAV_ITEM,
                                "data-active": active_tab() == "search",
                                title: "搜索",
                                aria_label: "搜索",
                                onclick: move |_| {
                                    active_tab.set("search");
                                },
                                Icon {
                                    icon: LdSearch,
                                    width: 16,
                                    height: 16,
                                    fill: "currentColor",
                                    class: crate::shell::style::SIDEBAR_NAV_ICON,
                                }
                            }
                            button {
                                r#type: "button",
                                class: crate::shell::style::SIDEBAR_NAV_ITEM,
                                "data-active": active_tab() == "skills",
                                title: "技能库",
                                aria_label: "技能库",
                                onclick: move |_| {
                                    active_tab.set("skills");
                                },
                                if active_tab() == "skills" {
                                    Icon { icon: PiMagicWandFill, width: 16, height: 16, fill: "currentColor", class: crate::shell::style::SIDEBAR_NAV_ICON }
                                } else {
                                    Icon { icon: PiMagicWandBold, width: 16, height: 16, fill: "currentColor", class: crate::shell::style::SIDEBAR_NAV_ICON }
                                }
                            }
                            button {
                                r#type: "button",
                                class: crate::shell::style::SIDEBAR_NAV_ITEM,
                                "data-active": active_tab() == "plugins",
                                title: "插件市场",
                                aria_label: "插件市场",
                                onclick: move |_| {
                                    active_tab.set("plugins");
                                },
                                if active_tab() == "plugins" {
                                    Icon { icon: RiApps2Fill, width: 16, height: 16, fill: "currentColor", class: crate::shell::style::SIDEBAR_NAV_ICON }
                                } else {
                                    Icon { icon: RiApps2Line, width: 16, height: 16, fill: "currentColor", class: crate::shell::style::SIDEBAR_NAV_ICON }
                                }
                            }
                            button {
                                r#type: "button",
                                class: crate::shell::style::SIDEBAR_NAV_ITEM,
                                "data-active": active_tab() == "role",
                                title: "角色设定",
                                aria_label: "角色设定",
                                onclick: move |_| {
                                    active_tab.set("role");
                                    center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_or_focus(tabs, active, CenterTab::role());
                                        });
                                    });
                                },
                                if active_tab() == "role" {
                                    Icon { icon: RiBearSmileFill, width: 16, height: 16, fill: "currentColor", class: crate::shell::style::SIDEBAR_NAV_ICON }
                                } else {
                                    Icon { icon: RiBearSmileLine, width: 16, height: 16, fill: "currentColor", class: crate::shell::style::SIDEBAR_NAV_ICON }
                                }
                            }
                        }
                        if active_tab() == "skills" {
                            div { class: SKILLS,
                                div { class: SKILLS_SEARCH,
                                    Icon {
                                        icon: LdSearch,
                                        width: 14,
                                        height: 14,
                                        fill: "currentColor",
                                        class: SKILLS_SEARCH_ICON,
                                    }
                                    input {
                                        r#type: "search",
                                        class: SKILLS_SEARCH_INPUT,
                                        value: "{skill_search()}",
                                        placeholder: "搜索技能...",
                                        oninput: move |e| skill_search.set(e.value()),
                                        onkeydown: move |e: KeyboardEvent| {
                                            if e.key() != Key::Enter {
                                                return;
                                            }
                                            e.prevent_default();
                                            if skill_view() == "market" && !skill_market_loading() {
                                                skill_market_query.set(skill_search().trim().to_string());
                                                skill_market_loaded_query.set(None);
                                                skill_market_search_epoch.with_mut(|epoch| *epoch += 1);
                                            }
                                        },
                                    }
                                }
                                div { class: SKILLS_TOGGLE,
                                    button {
                                        r#type: "button",
                                        class: SKILLS_TOGGLE_BTN,
                                            "data-active": skill_view() == "installed",
                                        onclick: move |_| {
                                            skill_view.set("installed");
                                            selected_skill_key.set(None);
                                        },
                                        "我的技能"
                                    }
                                    button {
                                        r#type: "button",
                                        class: SKILLS_TOGGLE_BTN,
                                            "data-active": skill_view() == "market",
                                        onclick: move |_| {
                                            skill_view.set("market");
                                            selected_skill_key.set(None);
                                        },
                                        "技能市场"
                                        span { class: SKILLS_HOT, "HOT" }
                                    }
                                }
                                if skill_view() == "market" {
                                    div { class: SKILLS_STATIONS,
                                        for station in skill_market_stations() {
                                            {
                                                let station_id = station.id.clone();
                                                let station_id_click = station.id.clone();
                                                let station_name = station.name.clone();
                                                let is_active = skill_market_station() == station_id;
                                                rsx! {
                                                    button {
                                                        r#type: "button",
                                                        class: SKILLS_STATION_BTN,
                                                        "data-active": is_active,
                                                        title: "{station_name}",
                                                        onclick: move |_| {
                                                            skill_market_station.set(station_id_click.clone());
                                                            selected_skill_key.set(None);
                                                        },
                                                        "{station_name}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if skill_view() == "installed" {
                                    if skill_installed_loading() {
                                        div { class: SKILLS_LIST,
                                            for _ in 0..4 {
                                                div { class: "{SKILLS_ROW} pointer-events-none",
                                                    div { class: "{SKILLS_ICON} ac-skeleton-base" }
                                                    div { class: SKILLS_BODY,
                                                        div { class: "{SKILLS_SKEL_TITLE} ac-skeleton-base" }
                                                        div { class: "{SKILLS_SKEL_DESC} ac-skeleton-base" }
                                                    }
                                                }
                                            }
                                        }
                                    } else if let Some(err) = skill_installed_error() {
                                        div { class: SKILLS_BANNER, "data-error": true, "{err}" }
                                    } else if skill_installed_filtered().is_empty() {
                                        div { class: SKILLS_EMPTY,
                                            if skill_installed_list().is_empty() {
                                                "暂无已学习技能，去「技能市场」安装。"
                                            } else {
                                                "无匹配技能"
                                            }
                                        }
                                    } else {
                                        div { class: SKILLS_HEADER,
                                            span { "我的技能" }
                                        }
                                        div { class: SKILLS_LIST,
                                            for inst in skill_installed_filtered() {
                                                {
                                                    let slug = inst.slug.clone();
                                                    let title = inst.title.clone();
                                                    let desc = inst.description.clone();
                                                    let key = slug.clone();
                                                    let key_select = key.clone();
                                                    let slug_click = slug.clone();
                                                    let slug_remove = slug.clone();
                                                    let equipped = skill_slug_equipped(
                                                        &skill_equipped_slugs(),
                                                        slug.as_str(),
                                                    );
                                                    let is_selected = selected_skill_key() == Some(key.clone());
                                                    rsx! {
                                                        div {
                                                            class: SKILLS_ROW,
                                                            "data-selected": is_selected,
                                                            onclick: move |_| {
                                                                selected_skill_key.set(Some(key_select.clone()));
                                                                let tab = CenterTab::skill_installed(
                                                                    key_select.clone(),
                                                                    title.clone(),
                                                                );
                                                                center_tabs.with_mut(|tabs| {
                                                                    active_center_id.with_mut(|active| {
                                                                        center_open_or_focus(tabs, active, tab);
                                                                    });
                                                                });
                                                            },
                                                            div { class: "{SKILLS_ICON} ac-skill-icon-blue",
                                                                Icon { icon: LdGlobe, width: 16, height: 16, fill: "currentColor", class: SKILL_CARD_ICON }
                                                            }
                                                            div { class: SKILLS_BODY,
                                                                div { class: SKILLS_TITLE, "{title}" }
                                                                div { class: SKILLS_DESC, "{desc}" }
                                                                div { class: SKILLS_META, "{slug}" }
                                                            }
                                                            div { class: SKILLS_ACTIONS,
                                                                button {
                                                                    r#type: "button",
                                                                    class: SKILLS_ACTION,
                                                                    "data-on": skill_slug_equipped(&skill_equipped_slugs(), slug.as_str()),
                                                                    title: "{skill_equip_button_label(&skill_equipped_slugs(), slug.as_str())}",
                                                                    disabled: skill_equip_busy() == Some(slug.clone()),
                                                                    onclick: move |evt| {
                                                                        evt.stop_propagation();
                                                                        let s = slug_click.clone();
                                                                        let equip = !skill_slug_equipped(&skill_equipped_slugs(), &s);
                                                                        skill_equip_busy.set(Some(s.clone()));
                                                                        skill_installed_error.set(None);
                                                                        spawn(async move {
                                                                            match toggle_skill_equip(s.clone(), equip).await {
                                                                                Ok(resp) => skill_equipped_slugs.set(resp.slugs),
                                                                                Err(err) => {
                                                                                    skill_installed_error.set(Some(err.to_string()));
                                                                                }
                                                                            }
                                                                            skill_equip_busy.set(None);
                                                                        });
                                                                    },
                                                                    Icon { icon: LdShieldCheck, width: 13, height: 13, fill: "currentColor", class: SKILL_CARD_ICON }
                                                                }
                                                                button {
                                                                    r#type: "button",
                                                                    class: SKILLS_ACTION,
                                                                    "data-danger": true,
                                                                    disabled: equipped
                                                                        || skill_uninstall_busy() == Some(slug.clone()),
                                                                    title: if !equipped {
                                                                        "移除"
                                                                    } else {
                                                                        "请先忘却后再移除"
                                                                    },
                                                                    onclick: move |evt| {
                                                                        evt.stop_propagation();
                                                                        if equipped {
                                                                            return;
                                                                        }
                                                                        let s = slug_remove.clone();
                                                                        skill_uninstall_busy.set(Some(s.clone()));
                                                                        skill_installed_error.set(None);
                                                                        spawn(async move {
                                                                            match uninstall_installed_skill(&s).await {
                                                                                Ok(()) => {
                                                                                    skill_installed_list.with_mut(|list| {
                                                                                        list.retain(|item| {
                                                                                            !item.slug.eq_ignore_ascii_case(&s)
                                                                                        });
                                                                                    });
                                                                                    skill_equipped_slugs.with_mut(|slugs| {
                                                                                        slugs.retain(|item| {
                                                                                            !item.eq_ignore_ascii_case(&s)
                                                                                        });
                                                                                    });
                                                                                    if selected_skill_key() == Some(s.clone()) {
                                                                                        selected_skill_key.set(None);
                                                                                    }
                                                                                    let tab_id = format!("skill:installed:{s}");
                                                                                    center_tabs.with_mut(|tabs| {
                                                                                        active_center_id.with_mut(|active| {
                                                                                            let _ = center_close_tab(
                                                                                                tabs,
                                                                                                active,
                                                                                                &tab_id,
                                                                                            );
                                                                                        });
                                                                                    });
                                                                                }
                                                                                Err(e) => {
                                                                                    skill_installed_error.set(Some(e.to_string()));
                                                                                }
                                                                            }
                                                                            skill_uninstall_busy.set(None);
                                                                        });
                                                                    },
                                                                    Icon { icon: LdTrash2, width: 13, height: 13, fill: "currentColor", class: SKILL_CARD_ICON }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    if skill_market_loading() {
                                        div { class: SKILLS_LIST,
                                            for _ in 0..5 {
                                                div { class: "{SKILLS_ROW} pointer-events-none",
                                                    div { class: "{SKILLS_ICON} ac-skeleton-base" }
                                                    div { class: SKILLS_BODY,
                                                        div { class: "{SKILLS_SKEL_TITLE} ac-skeleton-base" }
                                                        div { class: "{SKILLS_SKEL_DESC} ac-skeleton-base" }
                                                    }
                                                }
                                            }
                                        }
                                    } else {
                                        if let Some(err) = skill_market_error() {
                                            div { class: SKILLS_BANNER, "data-error": true, "{err}" }
                                        }
                                        if !skill_market_station_warnings().is_empty() {
                                            div { class: SKILLS_BANNER, "data-warn": true,
                                                for warning in skill_market_station_warnings() {
                                                    span { "{warning}" }
                                                }
                                            }
                                        }
                                        if skill_market_station_cards().is_empty() && skill_market_error().is_none() {
                                            div { class: SKILLS_EMPTY,
                                                if skill_market_items().is_empty() {
                                                    "输入关键词搜索技能市场"
                                                } else {
                                                    "当前下载站无匹配技能"
                                                }
                                            }
                                        } else if !skill_market_station_cards().is_empty() {
                                            div { class: SKILLS_HEADER,
                                                span { "{skill_source_label(&skill_market_station())}" }
                                            }
                                            div { class: SKILLS_LIST,
                                                for card in skill_market_station_cards() {
                                                    {
                                                        let item = card.item.clone();
                                                        let item_name = item.name.clone();
                                                        let item_name_install = item.name.clone();
                                                        let source_label = card.source_label;
                                                        let downloads = card.downloads.clone();
                                                        let stars = card.stars.clone();
                                                        let install_key = card.install_key.clone();
                                                        let button_install_key = install_key.clone();
                                                        let key_select = install_key.clone();
                                                        let is_selected = selected_skill_key() == Some(install_key.clone());
                                                        rsx! {
                                                            div {
                                                                class: SKILLS_ROW,
                                                            "data-selected": is_selected,
                                                                onclick: move |_| {
                                                                    selected_skill_key.set(Some(key_select.clone()));
                                                                    let tab = CenterTab::skill_market(
                                                                        key_select.clone(),
                                                                        item_name.clone(),
                                                                    );
                                                                    center_tabs.with_mut(|tabs| {
                                                                        active_center_id.with_mut(|active| {
                                                                            center_open_or_focus(tabs, active, tab);
                                                                        });
                                                                    });
                                                                },
                                                                div { class: "{SKILLS_ICON} ac-skill-icon-blue",
                                                                    Icon { icon: LdGlobe, width: 16, height: 16, fill: "currentColor", class: SKILL_CARD_ICON }
                                                                }
                                                                div { class: SKILLS_BODY,
                                                                    div { class: SKILLS_TITLE, "{item.name}" }
                                                                    div { class: SKILLS_DESC, "{item.description}" }
                                                                    div { class: SKILLS_META, "{source_label} · {item.author} · ↓{downloads} · ★{stars}" }
                                                                }
                                                                div { class: SKILLS_ACTIONS,
                                                                    if item.installed {
                                                                        span { class: SKILLS_BADGE, "已装" }
                                                                    } else if !item.installable {
                                                                        span { class: SKILLS_BADGE, "data-muted": true, "不可用" }
                                                                    } else {
                                                                        button {
                                                                            r#type: "button",
                                                                            class: SKILLS_ACTION,
                                                                            title: if skill_installing() == Some(install_key.clone()) {
                                                                                "安装中"
                                                                            } else {
                                                                                "学习 / 安装"
                                                                            },
                                                                            disabled: skill_installing().is_some(),
                                                                            onclick: move |evt| {
                                                                                evt.stop_propagation();
                                                                                let source = item.source.clone();
                                                                                let id = item.id.clone();
                                                                                let name = Some(item_name_install.clone());
                                                                                let url = item.install_url.clone();
                                                                                let key = button_install_key.clone();
                                                                                skill_installing.set(Some(key));
                                                                                spawn(async move {
                                                                                    match install_skill(source, id, name, url).await {
                                                                                        Ok(done) => {
                                                                                            toast.success(done.message);
                                                                                            skill_market_loaded_query.set(None);
                                                                                            if let Ok(resp) = load_installed_skills().await {
                                                                                                skill_installed_list.set(resp.skills);
                                                                                            }
                                                                                        }
                                                                                        Err(e) => {
                                                                                            toast.error(format!("安装失败：{e}"));
                                                                                        }
                                                                                    }
                                                                                    skill_installing.set(None);
                                                                                });
                                                                            },
                                                                            Icon { icon: LdDownload, width: 13, height: 13, fill: "currentColor", class: SKILL_CARD_ICON }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        } else if active_tab() == "plugins" {
                            super::plugins::SidebarPluginMarket {
                                selected_key: selected_plugin_key,
                                catalog: plugin_catalog,
                                refresh_tick: plugin_refresh_tick,
                                on_open: move |(key, title): (String, String)| {
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    selected_plugin_key.set(Some(key.clone()));
                                    center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_or_focus(
                                                tabs,
                                                active,
                                                CenterTab::plugin(key, title),
                                            );
                                        });
                                    });
                                },
                            }
                        } else if active_tab() == "search" {
                            super::search::SidebarSearchPanel {
                                root_path: fs_root_path(),
                                dirty: fs_dirty,
                                drafts: fs_drafts,
                                baselines: fs_baselines,
                                on_open_file: move |path: String| {
                                    fs_selected_path.set(Some(path.clone()));
                                    fs_save_notice.set(None);
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    let tab = CenterTab::file_or_preview(path);
                                    let dirty_now = fs_dirty();
                                    let forget = center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_file_click(tabs, active, tab, &dirty_now)
                                        })
                                    });
                                    if let Some(old) = forget {
                                        fs_drafts.with_mut(|m| {
                                            fs_baselines.with_mut(|b| {
                                                fs_dirty.with_mut(|d| {
                                                    fs_load_errors.with_mut(|e| {
                                                        fs_forget_open_file(&old, m, b, d, e);
                                                    });
                                                });
                                            });
                                        });
                                    }
                                },
                            }
                        } else if active_tab() == "files" {
                            super::files::SidebarFileExplorer {
                                root_path: fs_root_path(),
                                section_open: fs_section_open,
                                expanded: fs_expanded,
                                children_cache: fs_children_cache,
                                selected_path: fs_selected_path,
                                create_mode: fs_create_mode,
                                create_name: fs_create_name,
                                create_parent: fs_create_parent,
                                highlighted_paths: fs_just_written,
                                on_open_file: move |path: String| {
                                    fs_selected_path.set(Some(path.clone()));
                                    fs_save_notice.set(None);
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    // PDF / 图片 / STL / Office 没有文本编辑器可看，单击直接进内置预览。
                                    // 未修改的预览标签会被替换；已修改则新开。
                                    let tab = CenterTab::file_or_preview(path);
                                    let dirty_now = fs_dirty();
                                    let forget = center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_file_click(tabs, active, tab, &dirty_now)
                                        })
                                    });
                                    if let Some(old) = forget {
                                        fs_drafts.with_mut(|m| {
                                            fs_baselines.with_mut(|b| {
                                                fs_dirty.with_mut(|d| {
                                                    fs_load_errors.with_mut(|e| {
                                                        fs_forget_open_file(&old, m, b, d, e);
                                                    });
                                                });
                                            });
                                        });
                                    }
                                },
                                on_open_pdf_preview: move |path: String| {
                                    fs_selected_path.set(Some(path.clone()));
                                    fs_save_notice.set(None);
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    let tab = CenterTab::file_pdf_preview(path);
                                    let dirty_now = fs_dirty();
                                    let _ = center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_file_click(tabs, active, tab, &dirty_now)
                                        })
                                    });
                                },
                                on_open_image_preview: move |path: String| {
                                    fs_selected_path.set(Some(path.clone()));
                                    fs_save_notice.set(None);
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    let tab = CenterTab::file_image_preview(path);
                                    let dirty_now = fs_dirty();
                                    let _ = center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_file_click(tabs, active, tab, &dirty_now)
                                        })
                                    });
                                },
                                on_open_audio_preview: move |path: String| {
                                    fs_selected_path.set(Some(path.clone()));
                                    fs_save_notice.set(None);
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    let tab = CenterTab::file_audio_preview(path);
                                    let dirty_now = fs_dirty();
                                    let _ = center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_file_click(tabs, active, tab, &dirty_now)
                                        })
                                    });
                                },
                                on_open_stl_preview: move |path: String| {
                                    fs_selected_path.set(Some(path.clone()));
                                    fs_save_notice.set(None);
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    let tab = CenterTab::file_stl_preview(path);
                                    let dirty_now = fs_dirty();
                                    let _ = center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_file_click(tabs, active, tab, &dirty_now)
                                        })
                                    });
                                },
                                on_open_office_preview: move |path: String| {
                                    fs_selected_path.set(Some(path.clone()));
                                    fs_save_notice.set(None);
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    let tab = CenterTab::file_office_preview(path);
                                    let dirty_now = fs_dirty();
                                    let _ = center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_file_click(tabs, active, tab, &dirty_now)
                                        })
                                    });
                                },
                                on_open_html_preview: move |path: String| {
                                    fs_selected_path.set(Some(path.clone()));
                                    fs_save_notice.set(None);
                                    if center_shutting_down() {
                                        center_shutting_down.set(false);
                                    }
                                    show_center.set(true);
                                    let tab = CenterTab::file_html_preview(path);
                                    let dirty_now = fs_dirty();
                                    let _ = center_tabs.with_mut(|tabs| {
                                        active_center_id.with_mut(|active| {
                                            center_open_file_click(tabs, active, tab, &dirty_now)
                                        })
                                    });
                                },
                                on_open_in_terminal: move |dir: String| {
                                    terminal_pending_cd.set(Some(dir));
                                    show_terminal.set(true);
                                },
                                on_add_to_chat: move |paths: Vec<String>| {
                                    for path in paths {
                                        if pending_has_path(&chat_pending(), &path) {
                                            continue;
                                        }
                                        let id = chat_attachment_seq();
                                        chat_attachment_seq.set(id + 1);
                                        let att = attachment_from_path(id, path);
                                        push_composer_attachment(
                                            COMPOSER_ROOT_MAIN,
                                            chat_pending,
                                            chat_can_send,
                                            att,
                                        );
                                    }
                                    show_chat.set(true);
                                },
                                on_add_to_new_chat: {
                                    move |paths: Vec<String>| {
                                        stash_conversation_messages(
                                            &active_conversation_id(),
                                            chat_messages(),
                                            chat_messages_cache,
                                        );
                                        show_chat.set(true);
                                        spawn(async move {
                                            match create_conversation().await {
                                                Ok(conversation) => {
                                                    let id = conversation.id.clone();
                                                    let mut list = conversations();
                                                    list.retain(|item| item.id != id);
                                                    list.insert(0, conversation);
                                                    conversations.set(list);
                                                    active_conversation_id.set(id);
                                                    chat_messages.set(welcome_chat_messages());
                                                    chat_busy.set(false);
                                                    chat_title_editing.set(false);
                                                    chat_title_editing_id.set(None);
                                                    chat_title_draft.set(String::new());
                                                    chat_history_error.set(None);
                                                    chat_pending.set(Vec::new());
                                                    chat_can_send.set(false);
                                                    chat_composer_seed.set(String::new());
                                                    ce_clear_now(COMPOSER_ROOT_MAIN);
                                                    let mut atts = Vec::new();
                                                    for path in paths {
                                                        let att_id = chat_attachment_seq();
                                                        chat_attachment_seq.set(att_id + 1);
                                                        atts.push(attachment_from_path(att_id, path));
                                                    }
                                                    let can = !atts.is_empty();
                                                    chat_composer_seed.set(composer_seed_html("", &atts));
                                                    chat_pending.set(atts);
                                                    chat_can_send.set(can);
                                                    chat_composer_epoch += 1;
                                                }
                                                Err(e) => {
                                                    chat_history_error.set(Some(e.to_string()));
                                                    toast.error(e.to_string());
                                                }
                                            }
                                        });
                                    }
                                },
                                on_open_project: {
                                    move |_: ()| {
                                        spawn(async move {
                                            #[cfg(all(target_arch = "wasm32", feature = "web"))]
                                            let result: Result<Option<String>, String> = match web_sys::window().and_then(|w| {
                                                w.prompt_with_message_and_default(
                                                    "输入服务端上的项目目录绝对路径，例如 /home/junda/my-project",
                                                    "",
                                                ).ok()
                                            }).flatten() {
                                                Some(path) if !path.is_empty() => Ok(Some(path)),
                                                _ => Ok(None),
                                            };
                                            #[cfg(not(all(target_arch = "wasm32", feature = "web")))]
                                            let result = super::files::fs_open_project_directory_dialog().await;

                                            match result {
                                                Ok(Some(root)) => {
                                                    match super::files::fs_set_workspace_root(&root).await {
                                                        Ok(root) => {
                                                            apply_opened_project_root(
                                                                root, fs_root_path, fs_expanded,
                                                                fs_children_cache, fs_selected_path,
                                                                fs_create_mode, fs_create_name,
                                                                fs_create_parent, recent_project_dirs,
                                                                active_tab, center_tabs,
                                                                active_center_id, plugin_refresh_tick,
                                                            );
                                                        }
                                                        Err(err) => toast.error(err),
                                                    }
                                                }
                                                Ok(None) => {}
                                                Err(err) => toast.error(err),
                                            }
                                        });
                                    }
                                },
                            }
                        } else {
                            if role_loading() {
                                div { class: SKILLS_STATE, "正在加载角色..." }
                            } else if let Some(err) = role_error() {
                                div { class: SKILLS_STATE, "data-error": true, "{err}" }
                            } else {
                                for role in role_list() {
                                    {
                                        let role_id = role.id;
                                        let role_name = role.name.clone();
                                        let role_name_delete = role.name.clone();
                                        let role_prompt = role.system_prompt.clone();
                                        let can_delete_this_role = role_list().len() > 1;
                                        rsx! {
                                            div {
                                                class: if role.is_active { "{AGENT_CARD} {AGENT_CARD_ACTIVE}" } else { "{AGENT_CARD} {AGENT_CARD_IDLE}" },
                                                div { class: crate::shell::style::AGENT_CARD_TOOLBAR,
                                                    button {
                                                        r#type: "button",
                                                        class: crate::shell::style::AGENT_SELECT_HIT,
                                                        onclick: move |_| {
                                                            if role.is_active {
                                                                editing_role_id.set(Some(role_id));
                                                                editing_role_name.set(role_name.clone());
                                                                persona_prompt.set(role_prompt.clone());
                                                                persona_textarea_epoch.with_mut(|n| *n += 1);
                                                                active_tab.set("role");
                                                                center_tabs.with_mut(|tabs| {
                                                                    active_center_id.with_mut(|active| {
                                                                        center_open_or_focus(tabs, active, CenterTab::role());
                                                                    });
                                                                });
                                                                return;
                                                            }
                                                            role_loading.set(true);
                                                            spawn(async move {
                                                                match activate_role(role_id).await {
                                                                    Ok(active_role) => {
                                                                        role_list.with_mut(|items| {
                                                                            for r in items.iter_mut() {
                                                                                r.is_active = r.id == active_role.id;
                                                                                if r.id == active_role.id {
                                                                                    r.name = active_role.name.clone();
                                                                                    r.system_prompt = active_role.system_prompt.clone();
                                                                                }
                                                                            }
                                                                        });
                                                                        editing_role_id.set(Some(active_role.id));
                                                                        editing_role_name.set(active_role.name.clone());
                                                                        persona_prompt.set(active_role.system_prompt);
                                                                        persona_textarea_epoch.with_mut(|n| *n += 1);
                                                                        if let Ok(equipped) = load_equipped_skills().await {
                                                                            skill_equipped_slugs.set(equipped.slugs);
                                                                        } else {
                                                                            skill_equipped_slugs.set(Vec::new());
                                                                        }
                                                                        role_error.set(None);
                                                                        active_tab.set("role");
                                                                        center_tabs.with_mut(|tabs| {
                                                                            active_center_id.with_mut(|active| {
                                                                                center_open_or_focus(tabs, active, CenterTab::role());
                                                                            });
                                                                        });
                                                                    }
                                                                    Err(e) => role_error.set(Some(e.to_string())),
                                                                }
                                                                role_loading.set(false);
                                                            });
                                                        },
                                                        div { class: crate::shell::style::AGENT_ROW,
                                                            div { class: crate::shell::style::AGENT_AVATAR,
                                                                img {
                                                                    src: PET_PNG,
                                                                    alt: "",
                                                                    class: crate::shell::style::AGENT_AVATAR_IMG,
                                                                }
                                                            }
                                                            div { class: crate::shell::style::AGENT_META,
                                                                h4 { class: crate::shell::style::AGENT_NAME, "{role.name}" }
                                                            }
                                                        }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: crate::shell::style::AGENT_DELETE,
                                                        title: if can_delete_this_role { "删除角色" } else { "至少保留一个角色" },
                                                        disabled: !can_delete_this_role,
                                                        onclick: move |evt| {
                                                            evt.stop_propagation();
                                                            if !can_delete_this_role {
                                                                return;
                                                            }
                                                            delete_role_confirm
                                                                .set(Some((role_id, role_name_delete.clone())));
                                                        },
                                                        Icon {
                                                            icon: LdTrash2,
                                                            width: 15,
                                                            height: 15,
                                                            fill: "currentColor",
                                                            class: crate::shell::style::AGENT_DELETE_ICON,
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            button {
                                r#type: "button",
                                class: crate::shell::style::BTN_NEW_AGENT,
                                onclick: move |_| {
                                    role_loading.set(true);
                                    let default_name = next_new_role_display_name(&role_list());
                                    let default_prompt = persona::DEFAULT_SYSTEM_PROMPT.to_string();
                                    spawn(async move {
                                        match create_role(RoleCreateRequest {
                                            name: default_name,
                                            system_prompt: default_prompt,
                                        })
                                        .await
                                        {
                                            Ok(created) => {
                                                match activate_role(created.id).await {
                                                    Ok(active_role) => {
                                                        role_list.with_mut(|items| {
                                                            if !items.iter().any(|r| r.id == created.id) {
                                                                items.insert(0, created.clone());
                                                            }
                                                            for r in items.iter_mut() {
                                                                r.is_active = r.id == active_role.id;
                                                                if r.id == active_role.id {
                                                                    r.name = active_role.name.clone();
                                                                    r.system_prompt = active_role.system_prompt.clone();
                                                                }
                                                            }
                                                        });
                                                        editing_role_id.set(Some(active_role.id));
                                                        editing_role_name.set(active_role.name.clone());
                                                        persona_prompt.set(active_role.system_prompt);
                                                        persona_textarea_epoch.with_mut(|n| *n += 1);
                                                        skill_equipped_slugs.set(Vec::new());
                                                        role_error.set(None);
                                                        active_tab.set("role");
                                                        center_tabs.with_mut(|tabs| {
                                                            active_center_id.with_mut(|active| {
                                                                center_open_or_focus(tabs, active, CenterTab::role());
                                                            });
                                                        });
                                                    }
                                                    Err(e) => role_error.set(Some(e.to_string())),
                                                }
                                            }
                                            Err(e) => role_error.set(Some(e.to_string())),
                                        }
                                        role_loading.set(false);
                                    });
                                },
                                Icon {
                                    icon: LdPlus,
                                    width: 14,
                                    height: 14,
                                    fill: "currentColor",
                                    class: "ac-btn-icon",
                                }
                                "创建新角色"
                            }
                        }
                    }
                    if show_sidebar() {
                        div {
                            class: crate::shell::style::SIDEBAR_RESIZER,
                            title: "拖动调整侧栏宽度；缩小过多将收起侧栏",
                            onmousedown: move |event| {
                                active_resize.set(Some(ConsoleResizeKind::Sidebar));
                                last_pointer_x.set(Some(event.data.client_coordinates().x));
                            },
                        }
                    }
                }

            div { class: "{center_class}",
                if !center_tabs().is_empty() {
                    {
                        let active_md_preview_path = center_active_kind(
                            &center_tabs(),
                            &active_center_id(),
                        )
                        .and_then(|kind| match kind {
                            CenterTabKind::File { path } if is_markdown_path(&path) => Some(path),
                            _ => None,
                        });
                        rsx! {
                            div {
                                class: crate::shell::style::CENTER_TABS,
                                role: "tablist",
                                oncontextmenu: move |evt| {
                                    evt.prevent_default();
                                    let coords = evt.data.client_coordinates();
                                    center_tabs_ctx_menu.set(Some(CenterTabsCtxMenu {
                                        x: coords.x,
                                        y: coords.y,
                                        tab_id: None,
                                        quick_only: false,
                                    }));
                                },
                                div { class: crate::shell::style::CENTER_TABS_SCROLL,
                                    for tab in center_tabs() {
                                        {
                                            let tab_id = tab.id.clone();
                                            let tab_id_close = tab.id.clone();
                                            let tab_id_middle = tab.id.clone();
                                            let tab_id_ctx = tab.id.clone();
                                            let is_active = active_center_id().as_deref() == Some(tab.id.as_str());
                                            let is_preview = tab.preview;
                                            let title = tab.title.clone();
                                            let kind_focus = tab.kind.clone();
                                            let file_dirty = center_tab_file_path(&tab.kind)
                                                .is_some_and(|p| fs_dirty().contains(p));
                                            rsx! {
                                                div {
                                                    key: "{tab_id}",
                                                    class: crate::shell::style::CENTER_TAB,
                                                    "data-active": is_active,
                                                    "data-preview": is_preview,
                                                    role: "tab",
                                                    aria_selected: is_active,
                                                    title: "{title}",
                                                    oncontextmenu: move |evt| {
                                                        evt.prevent_default();
                                                        evt.stop_propagation();
                                                        let coords = evt.data.client_coordinates();
                                                        center_tabs_ctx_menu.set(Some(CenterTabsCtxMenu {
                                                            x: coords.x,
                                                            y: coords.y,
                                                            tab_id: Some(tab_id_ctx.clone()),
                                                            quick_only: false,
                                                        }));
                                                    },
                                                    onmousedown: move |e| {
                                                        if e.trigger_button() != Some(MouseButton::Auxiliary) {
                                                            return;
                                                        }
                                                        e.prevent_default();
                                                        let removed = center_tabs.with_mut(|tabs| {
                                                            active_center_id.with_mut(|active| {
                                                                center_close_tab(tabs, active, &tab_id_middle)
                                                            })
                                                        });
                                                        if let Some(removed) = removed {
                                                            if let Some(key) = center_tab_skill_key(&removed.kind) {
                                                                if selected_skill_key().as_deref() == Some(key.as_str()) {
                                                                    selected_skill_key.set(None);
                                                                }
                                                            }
                                                            if let Some(key) = center_tab_plugin_key(&removed.kind) {
                                                                if selected_plugin_key().as_deref() == Some(key) {
                                                                    selected_plugin_key.set(None);
                                                                }
                                                            }
                                                            if let Some(path) = center_tab_file_path(&removed.kind) {
                                                                let path = path.to_string();
                                                                fs_drafts.with_mut(|m| {
                                                                    fs_baselines.with_mut(|b| {
                                                                        fs_dirty.with_mut(|d| {
                                                                            fs_load_errors.with_mut(|e| {
                                                                                fs_forget_open_file(&path, m, b, d, e);
                                                                            });
                                                                        });
                                                                    });
                                                                });
                                                                fs_save_notice.set(None);
                                                            }
                                                        }
                                                        if let Some(next) = center_active_kind(&center_tabs(), &active_center_id()) {
                                                            if let Some(key) = center_tab_skill_key(&next) {
                                                                selected_skill_key.set(Some(key));
                                                            }
                                                            if let Some(key) = center_tab_plugin_key(&next) {
                                                                selected_plugin_key.set(Some(key.to_string()));
                                                            }
                                                        }
                                                    },
                                                    onclick: move |_| {
                                                        active_center_id.set(Some(tab_id.clone()));
                                                        #[cfg(all(target_arch = "wasm32", feature = "web"))]
                                                        {
                                                            if let Some(plugin_id) = tab_id.strip_prefix("plugin-proxy:") {
                                                                let plugin_id = plugin_id.to_string();
                                                                let mut tick = plugin_ticket_tick;
                                                                spawn(async move {
                                                                    let _ = crate::web::auth::plugin_access(&plugin_id).await;
                                                                    tick.set(tick() + 1);
                                                                });
                                                            }
                                                        }
                                                        if let Some(key) = center_tab_skill_key(&kind_focus) {
                                                            selected_skill_key.set(Some(key));
                                                        }
                                                        if let Some(key) = center_tab_plugin_key(&kind_focus) {
                                                            selected_plugin_key.set(Some(key.to_string()));
                                                        }
                                                        if let Some(path) = center_tab_display_path(&kind_focus) {
                                                            fs_selected_path.set(Some(path.to_string()));
                                                            fs_save_notice.set(None);
                                                        }
                                                    },
                                                    if file_dirty {
                                                        span { class: crate::shell::style::CENTER_TAB_DIRTY, title: "未保存", "●" }
                                                    }
                                                    span { class: crate::shell::style::CENTER_TAB_TITLE, "{title}" }
                                                    button {
                                                        r#type: "button",
                                                        class: crate::shell::style::CENTER_TAB_CLOSE,
                                                        title: "关闭标签页",
                                                        aria_label: "关闭标签页",
                                                        onclick: move |e| {
                                                            e.stop_propagation();
                                                            let removed = center_tabs.with_mut(|tabs| {
                                                                active_center_id.with_mut(|active| {
                                                                    center_close_tab(tabs, active, &tab_id_close)
                                                                })
                                                            });
                                                            if let Some(removed) = removed {
                                                                if let Some(key) = center_tab_skill_key(&removed.kind) {
                                                                    if selected_skill_key().as_deref() == Some(key.as_str()) {
                                                                        selected_skill_key.set(None);
                                                                    }
                                                                }
                                                                if let Some(key) = center_tab_plugin_key(&removed.kind) {
                                                                    if selected_plugin_key().as_deref() == Some(key) {
                                                                        selected_plugin_key.set(None);
                                                                    }
                                                                }
                                                                if let Some(path) = center_tab_file_path(&removed.kind) {
                                                                    let path = path.to_string();
                                                                    fs_drafts.with_mut(|m| {
                                                                        fs_baselines.with_mut(|b| {
                                                                            fs_dirty.with_mut(|d| {
                                                                                fs_load_errors.with_mut(|e| {
                                                                                    fs_forget_open_file(&path, m, b, d, e);
                                                                                });
                                                                            });
                                                                        });
                                                                    });
                                                                    fs_save_notice.set(None);
                                                                }
                                                            }
                                                            if let Some(next) = center_active_kind(&center_tabs(), &active_center_id()) {
                                                                if let Some(key) = center_tab_skill_key(&next) {
                                                                    selected_skill_key.set(Some(key));
                                                                }
                                                                if let Some(key) = center_tab_plugin_key(&next) {
                                                                    selected_plugin_key.set(Some(key.to_string()));
                                                                }
                                                            }
                                                        },
                                                        Icon {
                                                            icon: LdX,
                                                            width: 12,
                                                            height: 12,
                                                            fill: "currentColor",
                                                            class: crate::shell::style::CENTER_TAB_CLOSE_ICON,
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                if let Some(preview_path) = active_md_preview_path {
                                    button {
                                        r#type: "button",
                                        class: crate::shell::style::CENTER_TABS_MD_PREVIEW,
                                        title: "预览 Markdown",
                                        aria_label: "预览 Markdown",
                                        onclick: move |_| {
                                            let path = preview_path.clone();
                                            center_tabs.with_mut(|tabs| {
                                                active_center_id.with_mut(|active| {
                                                    center_open_or_focus(
                                                        tabs,
                                                        active,
                                                        CenterTab::file_md_preview(path),
                                                    );
                                                });
                                            });
                                            show_center.set(true);
                                        },
                                        Icon {
                                            icon: LdFileSearch,
                                            width: 15,
                                            height: 15,
                                            fill: "currentColor",
                                            class: crate::shell::style::CENTER_TABS_MD_PREVIEW,
                                        }
                                    }
                                }
                                button {
                                    r#type: "button",
                                    class: crate::shell::style::CENTER_TABS_MD_PREVIEW,
                                    title: "更多操作",
                                    aria_label: "更多操作",
                                    onclick: move |evt| {
                                        evt.stop_propagation();
                                        let coords = evt.data.client_coordinates();
                                        center_tabs_ctx_menu.set(Some(CenterTabsCtxMenu {
                                            x: coords.x,
                                            y: coords.y,
                                            tab_id: active_center_id(),
                                            quick_only: true,
                                        }));
                                    },
                                    Icon {
                                        icon: LdEllipsis,
                                        width: 15,
                                        height: 15,
                                        fill: "currentColor",
                                        class: crate::shell::style::CENTER_TAB_CLOSE_ICON,
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "{MAIN_BODY} premium-card",
                    {
                        let active_kind = center_active_kind(&center_tabs(), &active_center_id());
                        match active_kind {
                            Some(CenterTabKind::SkillInstalled { slug: key }) => rsx! {
                        section { class: SKILLS_DETAIL_PANE,
                            {
                                        if let Some(inst) = skill_installed_list()
                                            .into_iter()
                                            .find(|s| s.slug == key)
                                        {
                                            let slug = inst.slug.clone();
                                            let title = inst.title.clone();
                                            let desc = inst.description.clone();
                                            let slug_click = slug.clone();
                                            let slug_remove = slug.clone();
                                            let equipped = skill_slug_equipped(
                                                &skill_equipped_slugs(),
                                                slug.as_str(),
                                            );
                                            rsx! {
                                                div { class: SKILLS_DETAIL,
                                                    div { class: SKILLS_DETAIL_HEAD,
                                                        div { class: "{SKILLS_DETAIL_ICON} ac-skill-icon-blue",
                                                            Icon { icon: LdGlobe, width: 28, height: 28, fill: "currentColor", class: SKILL_CARD_ICON }
                                                        }
                                                        div { class: SKILLS_DETAIL_TITLES,
                                                            h2 { class: SKILLS_DETAIL_H2, "{title}" }
                                                            p { class: SKILLS_DETAIL_SLUG, "{slug}" }
                                                        }
                                                    }
                                                    p { class: SKILLS_DETAIL_DESC, "{desc}" }
                                                    div { class: SKILLS_DETAIL_ACTIONS,
                                                        button {
                                                            r#type: "button",
                                                            class: if skill_slug_equipped(&skill_equipped_slugs(), slug.as_str()) {
                                                                "{INSTALLED_BTN} {INSTALLED_BTN_LEARN} {INSTALLED_BTN_ON}"
                                                            } else {
                                                                "{INSTALLED_BTN} {INSTALLED_BTN_LEARN}"
                                                            },
                                                            disabled: skill_equip_busy() == Some(slug.clone()),
                                                            onclick: move |_| {
                                                                let s = slug_click.clone();
                                                                let equip = !skill_slug_equipped(&skill_equipped_slugs(), &s);
                                                                skill_equip_busy.set(Some(s.clone()));
                                                                skill_installed_error.set(None);
                                                                spawn(async move {
                                                                    match toggle_skill_equip(s.clone(), equip).await {
                                                                        Ok(resp) => skill_equipped_slugs.set(resp.slugs),
                                                                        Err(err) => {
                                                                            skill_installed_error.set(Some(err.to_string()));
                                                                        }
                                                                    }
                                                                    skill_equip_busy.set(None);
                                                                });
                                                            },
                                                            Icon { icon: LdShieldCheck, width: 15, height: 15, fill: "currentColor", class: SKILL_CARD_ICON }
                                                            "{skill_equip_button_label(&skill_equipped_slugs(), slug.as_str())}"
                                                        }
                                                        button {
                                                            r#type: "button",
                                                            class: INSTALLED_BTN_REMOVE,
                                                            disabled: equipped
                                                                || skill_uninstall_busy() == Some(slug.clone()),
                                                            title: if !equipped {
                                                                "删除本地技能文件"
                                                            } else {
                                                                "请先点击「忘却」后再移除"
                                                            },
                                                            onclick: move |_| {
                                                                if equipped {
                                                                    return;
                                                                }
                                                                let s = slug_remove.clone();
                                                                skill_uninstall_busy.set(Some(s.clone()));
                                                                skill_installed_error.set(None);
                                                                spawn(async move {
                                                                    match uninstall_installed_skill(&s).await {
                                                                        Ok(()) => {
                                                                            skill_installed_list.with_mut(|list| {
                                                                                list.retain(|item| {
                                                                                    !item.slug.eq_ignore_ascii_case(&s)
                                                                                });
                                                                            });
                                                                            skill_equipped_slugs.with_mut(|slugs| {
                                                                                slugs.retain(|item| {
                                                                                    !item.eq_ignore_ascii_case(&s)
                                                                                });
                                                                            });
                                                                            selected_skill_key.set(None);
                                                                            let tab_id = format!("skill:installed:{s}");
                                                                            center_tabs.with_mut(|tabs| {
                                                                                active_center_id.with_mut(|active| {
                                                                                    let _ = center_close_tab(
                                                                                        tabs,
                                                                                        active,
                                                                                        &tab_id,
                                                                                    );
                                                                                });
                                                                            });
                                                                        }
                                                                        Err(e) => {
                                                                            skill_installed_error.set(Some(e.to_string()));
                                                                        }
                                                                    }
                                                                    skill_uninstall_busy.set(None);
                                                                });
                                                            },
                                                            Icon { icon: LdTrash2, width: 15, height: 15, fill: "currentColor", class: SKILL_CARD_ICON }
                                                            "移除"
                                                        }
                                                    }
                                                }
                                            }
                                        } else {
                                            rsx! {
                                                div { class: SKILLS_DETAIL_EMPTY,
                                                    Icon { icon: LdWandSparkles, width: 40, height: 40, fill: "currentColor", class: INSTALLED_EMPTY_ICON }
                                                    h3 { class: SKILLS_DETAIL_EMPTY_H3, "技能库" }
                                                    p { class: SKILLS_DETAIL_EMPTY_P, "该技能已不存在或已卸载。" }
                                                }
                                            }
                                        }
                            }
                        }
                            },
                            Some(CenterTabKind::SkillMarket { key }) => rsx! {
                        section { class: SKILLS_DETAIL_PANE,
                            {
                                    if let Some(card) = skill_market_cards()
                                        .into_iter()
                                        .find(|c| c.install_key == key)
                                    {
                                        let item = card.item.clone();
                                        let source_label = card.source_label;
                                        let downloads = card.downloads.clone();
                                        let stars = card.stars.clone();
                                        let install_key = card.install_key.clone();
                                        let button_install_key = install_key.clone();
                                        rsx! {
                                            div { class: SKILLS_DETAIL,
                                                div { class: SKILLS_DETAIL_HEAD,
                                                    div { class: "{SKILLS_DETAIL_ICON} ac-skill-icon-blue",
                                                        Icon { icon: LdGlobe, width: 28, height: 28, fill: "currentColor", class: SKILL_CARD_ICON }
                                                    }
                                                    div { class: SKILLS_DETAIL_TITLES,
                                                        span { class: SKILL_SOURCE, "{source_label}" }
                                                        h2 { class: SKILLS_DETAIL_H2, "{item.name}" }
                                                    }
                                                }
                                                p { class: SKILLS_DETAIL_DESC, "{item.description}" }
                                                div { class: SKILL_MARKET_META,
                                                    span { "作者 {item.author}" }
                                                    span { "下载 {downloads}" }
                                                    span { "星标 {stars}" }
                                                    span { "版本 {item.version}" }
                                                }
                                                div { class: SKILLS_DETAIL_ACTIONS,
                                                    if item.installed {
                                                        button { r#type: "button", class: SKILL_INSTALLED_BTN, disabled: true, "已安装" }
                                                    } else if !item.installable {
                                                        button { r#type: "button", class: SKILL_INSTALLED_BTN, disabled: true, "暂不支持下载" }
                                                    } else {
                                                        button {
                                                            r#type: "button",
                                                            class: SKILL_INSTALL_BTN,
                                                            disabled: skill_installing().is_some(),
                                                            onclick: move |_| {
                                                                let source = item.source.clone();
                                                                let id = item.id.clone();
                                                                let name = Some(item.name.clone());
                                                                let url = item.install_url.clone();
                                                                let key = button_install_key.clone();
                                                                skill_installing.set(Some(key));
                                                                spawn(async move {
                                                                    match install_skill(source, id, name, url).await {
                                                                        Ok(done) => {
                                                                            toast.success(done.message);
                                                                            skill_market_loaded_query.set(None);
                                                                            if let Ok(resp) = load_installed_skills().await {
                                                                                skill_installed_list.set(resp.skills);
                                                                            }
                                                                        }
                                                                        Err(e) => {
                                                                            toast.error(format!("安装失败：{e}"));
                                                                        }
                                                                    }
                                                                    skill_installing.set(None);
                                                                });
                                                            },
                                                            Icon { icon: LdDownload, width: 15, height: 15, fill: "currentColor", class: SKILL_CARD_ICON }
                                                            if skill_installing() == Some(install_key) {
                                                                "安装中"
                                                            } else {
                                                                "一键下载"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    } else {
                                        rsx! {
                                            div { class: SKILLS_DETAIL_EMPTY,
                                                Icon { icon: LdWandSparkles, width: 40, height: 40, fill: "currentColor", class: INSTALLED_EMPTY_ICON }
                                                h3 { class: SKILLS_DETAIL_EMPTY_H3, "技能市场" }
                                                p { class: SKILLS_DETAIL_EMPTY_P, "该技能已不在当前搜索结果中，可重新搜索后打开。" }
                                            }
                                        }
                                    }
                            }
                        }
                            },
                            Some(CenterTabKind::Plugin { key }) => rsx! {
                                super::plugins::PluginDetailPane {
                                    key: "{key}",
                                    plugin_key: key,
                                    catalog: plugin_catalog,
                                    refresh_tick: plugin_refresh_tick,
                                    on_uninstalled: move |key: String| {
                                        selected_plugin_key.set(None);
                                        let tab_id = format!("plugin:{key}");
                                        center_tabs.with_mut(|tabs| {
                                            active_center_id.with_mut(|active| {
                                                let _ = center_close_tab(tabs, active, &tab_id);
                                            });
                                        });
                                    },
                                    on_open_service: move |(tab_id, title, url, plugin_id): (String, String, String, Option<String>)| {
                                        center_tabs.with_mut(|tabs| {
                                            active_center_id.with_mut(|active| {
                                                let tab = CenterTab::new(
                                                    tab_id,
                                                    title,
                                                    CenterTabKind::WebBrowser { url, plugin_id },
                                                );
                                                center_open_or_focus(tabs, active, tab);
                                            });
                                        });
                                    },
                                }
                            },
                            Some(CenterTabKind::File { path }) => rsx! {
                                super::files::FileEditorPane {
                                    key: "{path}",
                                    path,
                                    drafts: fs_drafts,
                                    baselines: fs_baselines,
                                    dirty: fs_dirty,
                                    load_errors: fs_load_errors,
                                    save_notice: fs_save_notice,
                                }
                            },
                            Some(CenterTabKind::FileMdPreview { path }) => {
                                let rev = fs_revisions().get(&path).copied().unwrap_or(0);
                                rsx! {
                                    super::files::FileMdPreviewPane {
                                        key: "md-preview:{path}:{rev}",
                                        path,
                                        drafts: fs_drafts,
                                        load_errors: fs_load_errors,
                                    }
                                }
                            }
                            Some(CenterTabKind::FileHtmlPreview { path }) => {
                                let rev = fs_revisions().get(&path).copied().unwrap_or(0);
                                rsx! {
                                    super::files::FileHtmlPreviewPane {
                                        key: "html-preview:{path}:{rev}",
                                        path,
                                    }
                                }
                            }
                            Some(CenterTabKind::FilePdfPreview { path }) => {
                                let rev = fs_revisions().get(&path).copied().unwrap_or(0);
                                rsx! {
                                    super::files::FilePdfPreviewPane {
                                        key: "pdf-preview:{path}:{rev}",
                                        path,
                                    }
                                }
                            }
                            Some(CenterTabKind::FileImagePreview { path }) => {
                                let rev = fs_revisions().get(&path).copied().unwrap_or(0);
                                rsx! {
                                    super::files::FileImagePreviewPane {
                                        key: "image-preview:{path}:{rev}",
                                        path,
                                    }
                                }
                            }
                            Some(CenterTabKind::FileAudioPreview { path }) => {
                                let rev = fs_revisions().get(&path).copied().unwrap_or(0);
                                rsx! {
                                    super::files::FileAudioPreviewPane {
                                        key: "audio-preview:{path}:{rev}",
                                        path,
                                    }
                                }
                            }
                            Some(CenterTabKind::FileStlPreview { path }) => {
                                let rev = fs_revisions().get(&path).copied().unwrap_or(0);
                                rsx! {
                                    super::files::FileStlPreviewPane {
                                        key: "stl-preview:{path}:{rev}",
                                        path,
                                    }
                                }
                            }
                            Some(CenterTabKind::FileOfficePreview { path }) => {
                                let rev = fs_revisions().get(&path).copied().unwrap_or(0);
                                rsx! {
                                    super::files::FileOfficePreviewPane {
                                        key: "office-preview:{path}:{rev}",
                                        path,
                                    }
                                }
                            }
                            Some(CenterTabKind::WebBrowser { url, plugin_id }) => {
                                // 多个浏览器标签共用同一渲染位：按标签 id 加 key，
                                // 切换标签时重建面板（地址栏草稿、iframe 不串到别的标签）。
                                let tab_id = active_center_id().unwrap_or_default();
                                let tab_id_nav = tab_id.clone();
                                #[cfg(all(target_arch = "wasm32", feature = "web"))]
                                let pane_key = format!("{tab_id}-{}", plugin_ticket_tick());
                                #[cfg(not(all(target_arch = "wasm32", feature = "web")))]
                                let pane_key = tab_id.clone();
                                rsx! {
                                    super::browser::WebBrowserPane {
                                        key: "{pane_key}",
                                        url,
                                        plugin_id,
                                        show_bar: browser_bar_visible,
                                        on_navigate: move |next: String| {
                                            center_tabs.with_mut(|tabs| {
                                                if let Some(tab) = tabs.iter_mut().find(|t| t.id == tab_id_nav) {
                                                    tab.title = super::browser::browser_tab_title(&next);
                                                    let plugin_id = match &tab.kind {
                                                        CenterTabKind::WebBrowser { plugin_id, .. } => plugin_id.clone(),
                                                        _ => None,
                                                    };
                                                    tab.kind = CenterTabKind::WebBrowser {
                                                        url: next.clone(),
                                                        plugin_id,
                                                    };
                                                }
                                            });
                                        },
                                    }
                                }
                            },
                            Some(CenterTabKind::FileDiff {
                                path,
                                old_text,
                                new_text,
                            }) => {
                                let open_path = path.clone();
                                let can_open = super::files::fs_available();
                                rsx! {
                                    super::files::FileEditDiffPane {
                                        key: "diff:{path}",
                                        path: path.clone(),
                                        old_text,
                                        new_text,
                                        can_open_current: can_open,
                                        on_open_current: move |_| {
                                            let resolved = reveal_and_select_workspace_file(
                                                &open_path,
                                                show_sidebar,
                                                sidebar_shutting_down,
                                                show_center,
                                                center_shutting_down,
                                                active_tab,
                                                fs_section_open,
                                                fs_root_path,
                                                fs_expanded,
                                                fs_children_cache,
                                                fs_selected_path,
                                                fs_save_notice,
                                            );
                                            if resolved.is_empty() {
                                                return;
                                            }
                                            center_tabs.with_mut(|tabs| {
                                                active_center_id.with_mut(|active| {
                                                    center_open_or_focus(
                                                        tabs,
                                                        active,
                                                        CenterTab::file_or_preview(resolved),
                                                    );
                                                });
                                            });
                                        },
                                    }
                                }
                            },
                            Some(CenterTabKind::Role) => rsx! {
                        section { class: ROLE_PANEL,
                            div { class: ROLE_HEADER,
                                div { class: ROLE_HEADING,
                                    div { class: ROLE_AVATAR,
                                        img {
                                            src: PET_PNG,
                                            alt: "",
                                            class: ROLE_AVATAR_IMG,
                                        }
                                    }
                                    div { class: ROLE_HEADING_TEXT,
                                        input {
                                            class: ROLE_NAME_INPUT,
                                            r#type: "text",
                                            placeholder: "角色名称",
                                            value: "{editing_role_name()}",
                                            oninput: move |e| editing_role_name.set(e.value()),
                                        }
                                        p { class: ROLE_SUBTITLE, "正在严格遵循以下人格提示词为您工作。" }
                                    }
                                }
                            }
                            div { class: ROLE_DIVIDER }
                            div { class: PERSONA_PROMPT_CARD,
                                div { class: PERSONA_PROMPT_HEADER,
                                    div { class: PERSONA_PROMPT_TITLE,
                                        Icon {
                                            icon: LdScrollText,
                                            width: 18,
                                            height: 18,
                                            fill: "currentColor",
                                            class: PERSONA_PROMPT_ICON,
                                        }
                                        "人格提示词"
                                    }
                                }
                                // 受控 `value`：与聊天输入框一致，确保「AI 魔法润色」读到的是当前输入，而非脱节的 initial_value。
                                textarea {
                                    key: "persona-prompt-{persona_textarea_epoch()}",
                                    class: PERSONA_TEXTAREA,
                                    rows: 10,
                                    value: "{persona_prompt()}",
                                    oninput: move |e| persona_prompt.set(e.value()),
                                }
                                if let Some(hint) = persona_polish_hint() {
                                    p {
                                        class: SETTINGS_SAVED,
                                            "data-ok": hint == "AI 润色完成，可继续调整后保存人格。"
                                                || hint == "人格设定已保存。",
                                        "{hint}"
                                    }
                                }
                            }
                            div { class: ROLE_ACTIONS,
                                button {
                                    r#type: "button",
                                    class: "{ROLE_BTN} {CHAT_TOOLBAR_PILL} {ROLE_BTN_SECONDARY}",
                                    disabled: persona_polishing(),
                                    onclick: move |_| {
                                        if persona_polishing() {
                                            return;
                                        }
                                        let current = persona_prompt().trim().to_string();
                                        if current.is_empty() {
                                            persona_polish_hint.set(Some("请先填写人格提示词，再使用 AI 润色。".into()));
                                            return;
                                        }
                                        persona_polishing.set(true);
                                        persona_polish_hint.set(None);
                                        let model_for_polish = chat_model();
                                        spawn(async move {
                                            #[cfg(all(target_arch = "wasm32", feature = "web"))]
                                            {
                                                let configured = match llm_config::fetch_llm_config().await {
                                                    Some(cfg) => {
                                                        llm_server_openai.set(Some(cfg.api_key_configured));
                                                        cfg.api_key_configured
                                                    }
                                                    None => llm_server_openai().unwrap_or(false),
                                                };
                                                if !configured {
                                                    llm_modal_api_key.set(String::new());
                                                    llm_modal_base.set(llm_config::DEFAULT_OPENAI_V1_BASE.to_string());
                                                    show_llm_modal.set(true);
                                                    persona_polishing.set(false);
                                                    return;
                                                }
                                            }

                                            let model_trim = model_for_polish.trim().to_string();
                                            if model_trim.is_empty() {
                                                persona_polish_hint.set(Some("请先在聊天栏选择模型，再使用 AI 润色。".into()));
                                                persona_polishing.set(false);
                                                return;
                                            }
                                            match persona::polish_persona_remote(
                                                &current,
                                                &model_trim,
                                            )
                                            .await
                                            {
                                                Ok(polished) => {
                                                    persona_prompt.set(polished);
                                                    persona_textarea_epoch.with_mut(|n| *n += 1);
                                                    persona_polish_hint.set(Some("AI 润色完成，可继续调整后保存人格。".into()));
                                                }
                                                Err(e) => {
                                                    persona_polish_hint.set(Some(format!("AI 润色失败：{e}")));
                                                }
                                            }
                                            persona_polishing.set(false);
                                        });
                                    },
                                    Icon {
                                        icon: LdSparkles,
                                        width: 18,
                                        height: 18,
                                        fill: "currentColor",
                                        class: ROLE_BTN_ICON,
                                    }
                                    if persona_polishing() {
                                        "润色中..."
                                    } else {
                                        "AI 魔法润色"
                                    }
                                }
                                button {
                                    r#type: "button",
                                    class: "{ROLE_BTN} {CHAT_SEND_READY}",
                                                    "data-save": true,
                                    onclick: move |_| {
                                        let text = persona_prompt();
                                        let role_name = editing_role_name();
                                        let role_id = editing_role_id();
                                        spawn(async move {
                                            if let Some(id) = role_id {
                                                match update_role(
                                                    id,
                                                    RoleUpdateRequest {
                                                        name: Some(role_name.clone()),
                                                        system_prompt: Some(text.clone()),
                                                    },
                                                )
                                                .await
                                                {
                                                    Ok(updated) => {
                                                        role_list.with_mut(|items| {
                                                            for r in items.iter_mut() {
                                                                if r.id == updated.id {
                                                                    *r = updated.clone();
                                                                }
                                                            }
                                                        });
                                                        if role_list().iter().any(|r| r.id == updated.id && r.is_active)
                                                        {
                                                            let _ = persona::save_persona_remote(&text).await;
                                                        }
                                                        toast.success("人格设定已保存");
                                                        role_error.set(None);
                                                    }
                                                    Err(e) => role_error.set(Some(e.to_string())),
                                                }
                                            } else {
                                                let _ = persona::save_persona_remote(&text).await;
                                                toast.success("人格设定已保存");
                                            }
                                        });
                                    },
                                    Icon {
                                        icon: LdSave,
                                        width: 18,
                                        height: 18,
                                        fill: "currentColor",
                                        class: ROLE_BTN_ICON,
                                    }
                                    "保存人格"
                                }
                            }
                        }
                            },
                            None => rsx! {
                                div {
                                    class: crate::shell::style::CENTER_EMPTY,
                                    div { class: crate::shell::style::CENTER_EMPTY_LOGO_WRAP,
                                        img {
                                            src: LOGO_PNG,
                                            alt: "Pusa",
                                            class: crate::shell::style::CENTER_EMPTY_LOGO,
                                        }
                                    }
                                    p { class: crate::shell::style::CENTER_EMPTY_INTRO, "万千世界，皆为梦幻泡影" }
                                    if super::files::fs_available() {
                                        div {
                                            class: crate::shell::style::CENTER_EMPTY_ACTIONS,
                                            tabindex: "0",
                                            onkeydown: move |e: KeyboardEvent| {
                                                if create_plugin_open() || create_app_open() {
                                                    return;
                                                }
                                                if is_mod_char_shortcut(&e, "o") {
                                                    e.prevent_default();
                                                    spawn(async move {
                                                        match super::files::fs_open_project_directory_dialog().await {
                                                            Ok(Some(root)) => {
                                                                apply_opened_project_root(
                                                                    root,
                                                                    fs_root_path,
                                                                    fs_expanded,
                                                                    fs_children_cache,
                                                                    fs_selected_path,
                                                                    fs_create_mode,
                                                                    fs_create_name,
                                                                    fs_create_parent,

                                                                    recent_project_dirs,
                                                                    active_tab,
                                                                    center_tabs,
                                                                    active_center_id,
                                                                    plugin_refresh_tick,
                                                                );
                                                            }
                                                            Ok(None) => {}
                                                            Err(err) => toast.error(err),
                                                        }
                                                    });
                                                } else if is_mod_char_shortcut(&e, "j") {
                                                    e.prevent_default();
                                                    create_app_name.set(String::new());
                                                    create_app_error.set(None);
                                                    create_app_open.set(true);
                                                } else if is_mod_char_shortcut(&e, "e") {
                                                    e.prevent_default();
                                                    create_plugin_name.set(String::new());
                                                    create_plugin_error.set(None);
                                                    create_plugin_open.set(true);
                                                }
                                            },
                                            button {
                                                r#type: "button",
                                                class: crate::shell::style::CENTER_EMPTY_OPEN_BTN,
                                                title: "打开项目（⌘O）",
                                                onclick: move |_| {
                                                    spawn(async move {
                                                        #[cfg(all(target_arch = "wasm32", feature = "web"))]
                                                        let result: Result<Option<String>, String> = {
                                                            let path_opt = web_sys::window()
                                                                .and_then(|w| {
                                                                    w.prompt_with_message_and_default(
                                                                        "输入服务端上的项目目录绝对路径，例如 /home/junda/my-project",
                                                                        "",
                                                                    ).ok()
                                                                })
                                                                .flatten()
                                                                .filter(|p| !p.is_empty());
                                                            match path_opt {
                                                                Some(path) => super::files::fs_set_workspace_root(&path).await.map(|s| Some(s)),
                                                                None => Ok(None),
                                                            }
                                                        };
                                                        #[cfg(not(all(target_arch = "wasm32", feature = "web")))]
                                                        let result = super::files::fs_open_project_directory_dialog().await;

                                                        match result {
                                                            Ok(Some(root)) => {
                                                                apply_opened_project_root(
                                                                    root,
                                                                    fs_root_path,
                                                                    fs_expanded,
                                                                    fs_children_cache,
                                                                    fs_selected_path,
                                                                    fs_create_mode,
                                                                    fs_create_name,
                                                                    fs_create_parent,

                                                                    recent_project_dirs,
                                                                    active_tab,
                                                                    center_tabs,
                                                                    active_center_id,
                                                                    plugin_refresh_tick,
                                                                );
                                                            }
                                                            Ok(None) => {}
                                                            Err(e) => toast.error(e),
                                                        }
                                                    });
                                                },
                                                span { class: crate::shell::style::CENTER_EMPTY_OPEN_BTN_LABEL, "打开项目" }
                                                span { class: crate::shell::style::CENTER_EMPTY_OPEN_BTN_KEYS, aria_hidden: "true",
                                                    kbd { class: crate::shell::style::CENTER_EMPTY_KBD, "⌘" }
                                                    kbd { class: crate::shell::style::CENTER_EMPTY_KBD, "O" }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: crate::shell::style::CENTER_EMPTY_OPEN_BTN,
                                                title: "创建应用（⌘J）",
                                                onclick: move |_| {
                                                    create_app_name.set(String::new());
                                                    create_app_error.set(None);
                                                    create_app_open.set(true);
                                                },
                                                span { class: crate::shell::style::CENTER_EMPTY_OPEN_BTN_LABEL, "创建应用" }
                                                span { class: crate::shell::style::CENTER_EMPTY_OPEN_BTN_KEYS, aria_hidden: "true",
                                                    kbd { class: crate::shell::style::CENTER_EMPTY_KBD, "⌘" }
                                                    kbd { class: crate::shell::style::CENTER_EMPTY_KBD, "J" }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: crate::shell::style::CENTER_EMPTY_OPEN_BTN,
                                                title: "创建插件（⌘E）",
                                                onclick: move |_| {
                                                    create_plugin_name.set(String::new());
                                                    create_plugin_error.set(None);
                                                    create_plugin_open.set(true);
                                                },
                                                span { class: crate::shell::style::CENTER_EMPTY_OPEN_BTN_LABEL, "创建插件" }
                                                span { class: crate::shell::style::CENTER_EMPTY_OPEN_BTN_KEYS, aria_hidden: "true",
                                                    kbd { class: crate::shell::style::CENTER_EMPTY_KBD, "⌘" }
                                                    kbd { class: crate::shell::style::CENTER_EMPTY_KBD, "E" }
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                        }
                    }
                }
                if show_terminal() {
                    div {
                        style: "{terminal_height_style}",
                        class: TERMINAL_PANEL_HOST,
                        {
                            #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
                            {
                                rsx! {
                                    crate::desktop::terminal::DesktopTerminal {
                                        show_terminal,
                                        pending_cd: terminal_pending_cd,
                                        pending_run: terminal_pending_run,
                                        on_resize_start: move |event: MouseEvent| {
                                            active_resize.set(Some(ConsoleResizeKind::Terminal));
                                            last_pointer_y.set(Some(event.data.client_coordinates().y));
                                        },
                                        is_maximized: (terminal_height() - AC_TERMINAL_MAX_HEIGHT_PX).abs() < 0.5,
                                        on_maximize: move |_| {
                                            let current = terminal_height();
                                            if (current - AC_TERMINAL_MAX_HEIGHT_PX).abs() >= 0.5 {
                                                terminal_pre_maximize_height.set(Some(current));
                                                terminal_height.set(AC_TERMINAL_MAX_HEIGHT_PX);
                                            }
                                        },
                                        on_minimize: move |_| {
                                            let restore = terminal_pre_maximize_height()
                                                .unwrap_or(AC_TERMINAL_DEFAULT_HEIGHT_PX)
                                                .clamp(
                                                    AC_TERMINAL_MIN_HEIGHT_PX,
                                                    AC_TERMINAL_MAX_HEIGHT_PX,
                                                );
                                            terminal_height.set(restore);
                                            terminal_pre_maximize_height.set(None);
                                        },
                                        on_add_to_pusa: move |sel: crate::desktop::terminal::TerminalSelectionPayload| {
                                            let trimmed = sel.text.trim_end().to_string();
                                            if trimmed.is_empty() {
                                                return;
                                            }
                                            show_chat.set(true);
                                            let id = chat_attachment_seq();
                                            chat_attachment_seq.set(id + 1);
                                            let att = attachment_from_terminal_selection(
                                                id,
                                                trimmed,
                                                sel.start_line,
                                                sel.end_line,
                                            );
                                            push_composer_attachment(
                                                COMPOSER_ROOT_MAIN,
                                                chat_pending,
                                                chat_can_send,
                                                att,
                                            );
                                            ce_focus_end(COMPOSER_ROOT_MAIN);
                                        },
                                    }
                                }
                            }
                            // 与上方 style 常量导入条件一致：仅 wasm32 + web 编译
                            #[cfg(all(target_arch = "wasm32", feature = "web"))]
                            {
                                rsx! {
                                    crate::web::terminal::WebTerminal {
                                        show_terminal,
                                        on_resize_start: move |event: MouseEvent| {
                                            active_resize.set(Some(ConsoleResizeKind::Terminal));
                                            last_pointer_y.set(Some(event.data.client_coordinates().y));
                                        },
                                        is_maximized: (terminal_height() - AC_TERMINAL_MAX_HEIGHT_PX).abs() < 0.5,
                                        on_maximize: move |_| {
                                            let current = terminal_height();
                                            if (current - AC_TERMINAL_MAX_HEIGHT_PX).abs() >= 0.5 {
                                                terminal_pre_maximize_height.set(Some(current));
                                                terminal_height.set(AC_TERMINAL_MAX_HEIGHT_PX);
                                            }
                                        },
                                        on_minimize: move |_| {
                                            let restore = terminal_pre_maximize_height()
                                                .unwrap_or(AC_TERMINAL_DEFAULT_HEIGHT_PX)
                                                .clamp(
                                                    AC_TERMINAL_MIN_HEIGHT_PX,
                                                    AC_TERMINAL_MAX_HEIGHT_PX,
                                                );
                                            terminal_height.set(restore);
                                            terminal_pre_maximize_height.set(None);
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            }

            aside {
                class: chat_class,
            "data-exp": chat_expanded,
            "data-tbsp": chat_titlebar_spaced,
            "data-menus": chat_model_sheet_open() || chat_agent_mode_sheet_open(),
                style: "{chat_width_style}",
                if show_center() && show_chat() {
                    div {
                        class: CHAT_RESIZER,
                        title: "拖动调整对话区域宽度",
                        onmousedown: move |event| {
                            active_resize.set(Some(ConsoleResizeKind::Chat));
                            last_pointer_x.set(Some(event.data.client_coordinates().x));
                        },
                    }
                }
                div { class: CHAT_WORKSPACE,
                    div { class: CHAT_MAIN,
                        if let Some(err) = chat_history_error() {
                            div { class: CHAT_HEADER,
                                div { class: CHAT_HISTORY_ERROR, "{err}" }
                            }
                        }
                        div {
                            class: "{CHAT_BODY} scrollbar-hide",
                    onclick: move |_| {
                        if chat_editing_msg_idx().is_some() {
                            clear_chat_message_edit(
                                chat_editing_msg_idx,
                                chat_edit_pending,
                                chat_edit_can_send,
                                chat_edit_seed,
                                chat_edit_epoch,
                            );
                        }
                    },
                    div { class: CHAT_THREAD_PANE,
                    // 左侧短条导航：最多 10 条最近的提问，点击定位。
                    if chat_nav_msg_idxs(&chat_messages.read()).len() >= 2 {
                        div { class: CHAT_NAV,
                            for (nav_pos, anchor_idx) in chat_nav_msg_idxs(&chat_messages.read())
                                .into_iter()
                                .enumerate()
                            {
                                button {
                                    key: "ac-chat-nav-{anchor_idx}",
                                    class: CHAT_NAV_DOT,
                                        "data-current": chat_active_msg_idx() == Some(anchor_idx),
                                    title: "定位到第 {nav_pos + 1} 条提问",
                                    aria_label: "定位到第 {nav_pos + 1} 条提问",
                                    onclick: move |evt| {
                                        evt.stop_propagation();
                                        #[cfg(target_arch = "wasm32")]
                                        chat_follow_bottom.set(false);
                                        scroll_chat_thread_to_msg(anchor_idx);
                                    },
                                }
                            }
                        }
                    }
                    div {
                        id: AC_CHAT_THREAD_DOM_ID,
                        class: "{CHAT_THREAD} scrollbar-hide",
                        onscroll: move |evt| {
                            // Native：可见性只由长期 JS 监听驱动，避免 onscroll eval 与之抢写。
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                let _ = evt;
                            }
                            #[cfg(target_arch = "wasm32")]
                            {
                                let _ = evt;
                                if let Some(show) =
                                    chat_thread_show_jump_from_dom(show_jump_bottom())
                                {
                                    set_show_jump_bottom(show_jump_bottom, show);
                                }
                                // 用户离开底部：切断流式自动吸底（阈值远小于「回到底部」显示阈值）。
                                if chat_thread_dist_from_dom()
                                    .is_some_and(|d| d > CHAT_FOLLOW_BREAK_PX)
                                {
                                    chat_follow_bottom.set(false);
                                }
                                // 左侧短条导航的当前项。
                                if let Some(active) = chat_thread_active_msg_from_dom() {
                                    if chat_active_msg_idx() != Some(active) {
                                        chat_active_msg_idx.set(Some(active));
                                    }
                                }
                            }
                        },
                        for (msg_idx, msg) in chat_messages.read().iter().cloned().enumerate() {
                            match msg {
                                UiChatMessage::User {
                                    content,
                                    attachments,
                                    segs,
                                    ..
                                } => {
                                    let is_editing = chat_editing_msg_idx() == Some(msg_idx);
                                    let display_segs = if segs.is_empty() {
                                        parse_user_message_segments(&content, &attachments)
                                    } else {
                                        segs
                                    };
                                    let visible_content = display_segs
                                        .iter()
                                        .filter_map(|seg| match seg {
                                            ChatUserSeg::Text(t) => Some(t.as_str()),
                                            ChatUserSeg::Attachment(_) => None,
                                        })
                                        .collect::<Vec<_>>()
                                        .join("");
                                    let content_for_click = visible_content.clone();
                                    let title_hint = visible_content.clone();
                                    let attachments_for_click = attachments.clone();
                                    let segs_for_edit = display_segs.clone();
                                    rsx! {
                                    div {
                                        class: "{CHAT_MESSAGE} {CHAT_MESSAGE_USER}",
                                        "data-ac-msg-idx": "{msg_idx}",
                                        onmousedown: move |evt| evt.stop_propagation(),
                                        onclick: move |evt| evt.stop_propagation(),
                                        if is_editing {
                                            div {
                                                class: "{CHAT_BUBBLE} {CHAT_BUBBLE_USER} {CHAT_BUBBLE_USER_EDITING}",
                                                onmousedown: move |evt| evt.stop_propagation(),
                                                onclick: move |evt| evt.stop_propagation(),
                                                ChatUserMessageEdit {
                                                    root_id: COMPOSER_ROOT_EDIT.to_string(),
                                                    epoch: chat_edit_epoch(),
                                                    seed_html: chat_edit_seed(),
                                                    disabled: chat_busy(),
                                                    busy: chat_busy,
                                                    pending: chat_edit_pending,
                                                    can_send: chat_edit_can_send,
                                                    chat_attachment_seq,
                                                    enter_tick: chat_edit_enter_tick,
                                                    paste_tick: chat_edit_paste_tick,
                                                    on_resend: {
                                                        let submit_chat = submit_chat.clone();
                                                        move |_| {
                                                            (*submit_chat.borrow_mut())(
                                                                ChatSubmitFrom::Edit { truncate_at: msg_idx },
                                                            );
                                                        }
                                                    },
                                                }
                                            }
                                        } else {
                                            div { class: CHAT_USER_STACK,
                                                div {
                                                    class: "{CHAT_BUBBLE} {CHAT_BUBBLE_USER}",
                                                    onmousedown: move |evt| evt.stop_propagation(),
                                                    onclick: move |evt| evt.stop_propagation(),
                                                    for (seg_i, seg) in display_segs.into_iter().enumerate() {
                                                        match seg {
                                                            ChatUserSeg::Text(text) => {
                                                                if !text.is_empty() {
                                                                    rsx! {
                                                                        span {
                                                                            key: "t-{seg_i}",
                                                                            class: CHAT_BUBBLE_USER_TEXT,
                                                                            "{text}"
                                                                        }
                                                                    }
                                                                } else {
                                                                    rsx! {}
                                                                }
                                                            }
                                                            ChatUserSeg::Attachment(att) => {
                                                                if let Some(url) = att.preview_url.clone() {
                                                                    rsx! {
                                                                        span {
                                                                            key: "a-{att.id}-{seg_i}",
                                                                            class: "ac-chat-attach-thumb",
                                                                            title: "{att.name}",
                                                                            img {
                                                                                class: "ac-chat-attach-thumb-img",
                                                                                src: "{url}",
                                                                                alt: "{att.name}",
                                                                                draggable: false,
                                                                            }
                                                                        }
                                                                    }
                                                                } else {
                                                                    let is_snippet = att.is_snippet();
                                                                    let title = if is_snippet {
                                                                        att.snippet_body
                                                                            .as_deref()
                                                                            .unwrap_or("")
                                                                            .lines()
                                                                            .take(6)
                                                                            .collect::<Vec<_>>()
                                                                            .join("\n")
                                                                    } else {
                                                                        att.source_path
                                                                            .clone()
                                                                            .unwrap_or_else(|| att.name.clone())
                                                                    };
                                                                    let chip_dir = att.chip_is_dir();
                                                                    let chip_kind = if is_snippet {
                                                                        "snippet"
                                                                    } else if chip_dir {
                                                                        "dir"
                                                                    } else {
                                                                        "file"
                                                                    };
                                                                    let mut chip_class = format!("ac-chat-attach-chip is-{chip_kind}");
                                                                    if att.source_path.is_some() {
                                                                        chip_class.push_str(" is-activatable");
                                                                    }
                                                                    let is_dir = att.is_dir;
                                                                    let path_for_click = att.source_path.clone();
                                                                    rsx! {
                                                                        span {
                                                                            key: "a-{att.id}-{seg_i}",
                                                                            class: "{chip_class}",
                                                                            "data-ac-attach-kind": "{chip_kind}",
                                                                            title: "{title}",
                                                                            onclick: move |evt: MouseEvent| {
                                                                                evt.stop_propagation();
                                                                                let Some(path) = path_for_click.clone() else {
                                                                                    return;
                                                                                };
                                                                                activate_pending_attachment_path(
                                                                                    &path,
                                                                                    is_dir,
                                                                                    show_sidebar,
                                                                                    sidebar_shutting_down,
                                                                                    show_center,
                                                                                    center_shutting_down,
                                                                                    active_tab,
                                                                                    fs_section_open,
                                                                                    fs_root_path,
                                                                                    fs_expanded,
                                                                                    fs_children_cache,
                                                                                    fs_selected_path,
                                                                                    fs_save_notice,
                                                                                    center_tabs,
                                                                                    active_center_id,
                                                                                    toast,
                                                                                );
                                                                            },
                                                                            span { class: "ac-chat-attach-chip-icon",
                                                                                span { class: "ac-chat-attach-chip-type-icon",
                                                                                    if is_snippet {
                                                                                        Icon {
                                                                                            icon: LdScrollText,
                                                                                            width: 14,
                                                                                            height: 14,
                                                                                            fill: "currentColor",
                                                                                        }
                                                                                    } else if chip_dir {
                                                                                        Icon {
                                                                                            icon: LdFolder,
                                                                                            width: 14,
                                                                                            height: 14,
                                                                                            fill: "currentColor",
                                                                                        }
                                                                                    } else {
                                                                                        Icon {
                                                                                            icon: TbFile,
                                                                                            width: 14,
                                                                                            height: 14,
                                                                                            fill: "currentColor",
                                                                                        }
                                                                                    }
                                                                                }
                                                                            }
                                                                            span { class: "ac-chat-attach-chip-name", "{att.name}" }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                if !chat_busy() {
                                                    div { class: CHAT_USER_ACTIONS,
                                                        button {
                                                            r#type: "button",
                                                            class: CHAT_AI_ACTION_BTN,
                                                            title: "复制",
                                                            aria_label: "复制我的消息",
                                                            onclick: {
                                                                let content = content_for_click.clone();
                                                                move |evt: MouseEvent| {
                                                                    evt.stop_propagation();
                                                                    copy_text_to_clipboard(content.clone());
                                                                }
                                                            },
                                                            Icon {
                                                                icon: LdCopy,
                                                                width: 14,
                                                                height: 14,
                                                                fill: "currentColor",
                                                                class: CHAT_AI_ACTION_ICON,
                                                            }
                                                        }
                                                        button {
                                                            r#type: "button",
                                                            class: CHAT_AI_ACTION_BTN,
                                                            title: "编辑",
                                                            aria_label: "编辑我的消息",
                                                            onclick: move |evt: MouseEvent| {
                                                                evt.stop_propagation();
                                                                chat_editing_msg_idx.set(Some(msg_idx));
                                                                chat_edit_truncate_at.set(msg_idx);
                                                                chat_edit_pending.set(attachments_for_click.clone());
                                                                chat_edit_seed.set(composer_seed_html_from_segs(
                                                                    &segs_for_edit,
                                                                ));
                                                                chat_edit_can_send.set(
                                                                    !content_for_click.trim().is_empty()
                                                                        || !attachments_for_click.is_empty(),
                                                                );
                                                                chat_edit_epoch += 1;
                                                            },
                                                            Icon {
                                                                icon: LdPencil,
                                                                width: 14,
                                                                height: 14,
                                                                fill: "currentColor",
                                                                class: CHAT_AI_ACTION_ICON,
                                                            }
                                                        }
                                                        if checkpoints_bridge::available() {
                                                            button {
                                                                r#type: "button",
                                                                class: CHAT_AI_ACTION_BTN,
                                                                title: "回撤到这条消息之前（另开窗口继续，本窗口不动）",
                                                                aria_label: "回撤到这条消息之前",
                                                                onclick: move |evt: MouseEvent| {
                                                                    evt.stop_propagation();
                                                                    let conv_id = active_conversation_id();
                                                                    let parent_title = conversations()
                                                                        .iter()
                                                                        .find(|c| c.id == conv_id)
                                                                        .map(|c| c.title.clone());
                                                                    revert_to_before_message(
                                                                        &chat_messages(),
                                                                        msg_idx,
                                                                        conv_id,
                                                                        parent_title.as_deref(),
                                                                        &title_hint,
                                                                        toast,
                                                                    );
                                                                },
                                                                Icon {
                                                                    icon: LdUndo2,
                                                                    width: 14,
                                                                    height: 14,
                                                                    fill: "currentColor",
                                                                    class: CHAT_AI_ACTION_ICON,
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    }
                                },
                                UiChatMessage::Assistant {
                                    content,
                                    agent_run_id,
                                    thinking,
                                    ..
                                } => {
                                    let answer_ready = !content.trim().is_empty();
                                    let running = matches!(
                                        thinking.status,
                                        ThinkingStatus::Running
                                    );
                                    let is_error = matches!(thinking.status, ThinkingStatus::Error);
                                    let show_bubble = answer_ready && !running;
                                    let show_thinking = thinking.has_visible_content()
                                        || (chat_busy() && !show_bubble);
                                    // 暂停 / 结束后即使还没产出正文（Endless 常见），也把复制与
                                    // tokens 一起挂在时间线末尾，避免“暂停后什么都没有”。
                                    let show_actions =
                                        !running && (answer_ready || thinking.has_visible_content());
                                    // Endless 的「复制」要带上完整思考/步骤过程 + 最终回答；
                                    // 其它模式仍以回答为主，没有正文时回退到步骤时间线，避免复制空字符串。
                                    let trace_text = trace_plain_text(&thinking);
                                    let copy_text = if matches!(
                                        chat_agent_mode(),
                                        ChatAgentMode::Endless
                                    ) {
                                        match (trace_text.trim().is_empty(), answer_ready) {
                                            (false, true) => format!("{trace_text}\n\n---\n\n{content}"),
                                            (false, false) => trace_text,
                                            (true, true) => content.clone(),
                                            (true, false) => String::new(),
                                        }
                                    } else if answer_ready {
                                        content.clone()
                                    } else {
                                        trace_text
                                    };
                                    let thinking_busy = running;
                                    rsx! {
                                    div { class: "{CHAT_MESSAGE} {CHAT_MESSAGE_AI}",
                                        ChatThinkingHydrator {
                                            msg_index: msg_idx,
                                            chat_messages,
                                        }
                                        div { class: CHAT_AI_STACK,
                                            if show_thinking {
                                                ChatThinkingPanel {
                                                    msg_index: msg_idx,
                                                    chat_messages,
                                                    thinking: thinking.clone(),
                                                    busy: thinking_busy,
                                                    endless: matches!(chat_agent_mode(), ChatAgentMode::Endless),
                                                    on_open_trace_file: {
                                                        let switch_to_conversation =
                                                            switch_to_conversation.clone();
                                                        move |action: TraceFileOpen| {
                                                        match action {
                                                            TraceFileOpen::File { path } => {
                                                                if !super::files::fs_available() {
                                                                    toast.error(
                                                                        "Web 端无法打开本机文件，请使用桌面版。",
                                                                    );
                                                                    return;
                                                                }
                                                                let resolved =
                                                                    reveal_and_select_workspace_file(
                                                                        &path,
                                                                        show_sidebar,
                                                                        sidebar_shutting_down,
                                                                        show_center,
                                                                        center_shutting_down,
                                                                        active_tab,
                                                                        fs_section_open,
                                                                        fs_root_path,
                                                                        fs_expanded,
                                                                        fs_children_cache,
                                                                        fs_selected_path,
                                                                        fs_save_notice,
                                                                    );
                                                                if resolved.is_empty() {
                                                                    return;
                                                                }
                                                                center_tabs.with_mut(|tabs| {
                                                                    active_center_id.with_mut(|active| {
                                                                        center_open_or_focus(
                                                                            tabs,
                                                                            active,
                                                                            CenterTab::file_or_preview(resolved),
                                                                        );
                                                                    });
                                                                });
                                                            }
                                                            TraceFileOpen::Diff {
                                                                path,
                                                                tool_id,
                                                                old_text,
                                                                new_text,
                                                            } => {
                                                                if !super::files::fs_available() {
                                                                    toast.error(
                                                                        "Web 端无法打开本机文件，请使用桌面版。",
                                                                    );
                                                                    return;
                                                                }
                                                                let resolved =
                                                                    reveal_and_select_workspace_file(
                                                                        &path,
                                                                        show_sidebar,
                                                                        sidebar_shutting_down,
                                                                        show_center,
                                                                        center_shutting_down,
                                                                        active_tab,
                                                                        fs_section_open,
                                                                        fs_root_path,
                                                                        fs_expanded,
                                                                        fs_children_cache,
                                                                        fs_selected_path,
                                                                        fs_save_notice,
                                                                    );
                                                                let path = if resolved.is_empty() {
                                                                    path
                                                                } else {
                                                                    resolved
                                                                };
                                                                if path.is_empty() {
                                                                    return;
                                                                }
                                                                // 无 old/new 时退化为普通打开（带行号）。
                                                                if old_text.is_empty() && new_text.is_empty() {
                                                                    center_tabs.with_mut(|tabs| {
                                                                        active_center_id.with_mut(|active| {
                                                                            center_open_or_focus(
                                                                                tabs,
                                                                                active,
                                                                                CenterTab::file_or_preview(path),
                                                                            );
                                                                        });
                                                                    });
                                                                    return;
                                                                }
                                                                center_tabs.with_mut(|tabs| {
                                                                    active_center_id.with_mut(|active| {
                                                                        center_open_or_focus(
                                                                            tabs,
                                                                            active,
                                                                            CenterTab::file_diff(
                                                                                tool_id,
                                                                                path,
                                                                                old_text,
                                                                                new_text,
                                                                            ),
                                                                        );
                                                                    });
                                                                });
                                                            }
                                                            TraceFileOpen::Conversation { id } => {
                                                                switch_to_conversation.borrow_mut()(id);
                                                                spawn(async move {
                                                                    if let Ok(list) =
                                                                        list_conversations().await
                                                                    {
                                                                        conversations.set(list);
                                                                    }
                                                                });
                                                            }
                                                        }
                                                        }
                                                    },
                                                }
                                            }
                                            if show_bubble {
                                                div { class: "{CHAT_BUBBLE} {CHAT_BUBBLE_AI}",
                                                    div {
                                                        class: CHAT_ANSWER_SCROLL,
                                                        "data-ac-inner-scroll": "true",
                                                        ChatMarkdownBody {
                                                        content: content.clone(),
                                                        // 回复里的命令块：点「运行」直接丢给终端执行。
                                                        on_run_command: move |command: String| {
                                                            #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
                                                            {
                                                                let root = fs_root_path();
                                                                let cwd = if root.trim().is_empty() {
                                                                    None
                                                                } else {
                                                                    Some(root)
                                                                };
                                                                terminal_pending_run.set(Some(
                                                                    crate::desktop::terminal::TerminalRunRequest {
                                                                        session_name: "pusa".into(),
                                                                        cwd,
                                                                        command,
                                                                     },
                                                                ));
                                                                show_terminal.set(true);
                                                            }
                                                            #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
                                                            {
                                                                let _ = command;
                                                                toast.error("命令仅桌面版可在终端执行。");
                                                            }
                                                        },
                                                        }
                                                    }
                                                }
                                            }
                                            if show_actions {
                                            div {
                                                    class: CHAT_AI_ACTIONS,
                                                    "data-error": is_error,
                                                button {
                                                    r#type: "button",
                                                    class: CHAT_AI_ACTION_BTN,
                                                    title: "复制",
                                                    aria_label: "复制助手回复",
                                                    onclick: {
                                                        let text = copy_text.clone();
                                                        move |_| copy_text_to_clipboard(text.clone())
                                                    },
                                                    Icon {
                                                        icon: LdCopy,
                                                        width: 14,
                                                        height: 14,
                                                        fill: "currentColor",
                                                        class: CHAT_AI_ACTION_ICON,
                                                    }
                                                    if is_error {
                                                        span { class: CHAT_AI_ACTION_TEXT, "复制" }
                                                    }
                                                }
                                                if is_error {
                                                    button {
                                                        r#type: "button",
                                                        class: CHAT_AI_ACTION_BTN,
                                                        title: "重试",
                                                        aria_label: "重试上一轮请求",
                                                        onclick: {
                                                            let submit_chat = submit_chat.clone();
                                                            let retry_msg_idx = msg_idx;
                                                            move |_| {
                                                                let Some(UiChatMessage::User {
                                                                    content,
                                                                    attachments,
                                                                    segs,
                                                                    ..
                                                                }) = chat_messages().get(retry_msg_idx.saturating_sub(1)).cloned() else {
                                                                    return;
                                                                };
                                                                let seed_html = if !segs.is_empty() {
                                                                    composer_seed_html_from_segs(&segs)
                                                                } else {
                                                                    composer_seed_html(&content, &attachments)
                                                                };
                                                                chat_pending.set(attachments);
                                                                chat_can_send.set(true);
                                                                chat_composer_seed.set(seed_html.clone());
                                                                let submit_chat_run = submit_chat.clone();
                                                                spawn(async move {
                                                                    ce_set_html_wait(
                                                                            COMPOSER_ROOT_MAIN,
                                                                            &seed_html,
                                                                        )
                                                                        .await;
                                                                    (*submit_chat_run.borrow_mut())(ChatSubmitFrom::Composer);
                                                                });
                                                            }
                                                        },
                                                        Icon {
                                                            icon: LdRefreshCw,
                                                            width: 14,
                                                            height: 14,
                                                            fill: "currentColor",
                                                            class: CHAT_AI_ACTION_ICON,
                                                        }
                                                        span { class: CHAT_AI_ACTION_TEXT, "重试" }
                                                    }
                                                }
                                                if developer_mode() {
                                                    if let Some(run_id) = agent_run_id {
                                                        button {
                                                            r#type: "button",
                                                            class: CHAT_AI_ACTION_BTN,
                                                            title: "查看详情",
                                                            aria_label: "查看助手回复详情",
                                                            onclick: move |_| {
                                                                agent_detail_loading.set(true);
                                                                agent_detail_error.set(None);
                                                                selected_agent_run_detail.set(None);
                                                                spawn(async move {
                                                                    match load_agent_run_detail(run_id).await {
                                                                        Ok(detail) => {
                                                                            selected_agent_run_detail.set(Some(detail));
                                                                            agent_detail_error.set(None);
                                                                        }
                                                                        Err(e) => {
                                                                            agent_detail_error.set(Some(e.to_string()));
                                                                        }
                                                                    }
                                                                    agent_detail_loading.set(false);
                                                                });
                                                            },
                                                            Icon {
                                                                icon: LdEye,
                                                                width: 14,
                                                                height: 14,
                                                                fill: "currentColor",
                                                                class: CHAT_AI_ACTION_ICON,
                                                            }
                                                        }
                                                    }
                                                }
                                                // 本轮 tokens：跟在复制 / 重试右侧，胶囊边框；耗时不再重复展示。
                                                ChatTurnMeta { usage: thinking.resolved_usage() }
                                            }
                                            }
                                        }
                                    }
                                    }
                                },
                            }
                        }
                    }
                        }
                    }
                    div {
                        class: CHAT_JUMP_HOST,
                            "data-hidden": !(show_jump_bottom()),
                        aria_hidden: if show_jump_bottom() { "false" } else { "true" },
                        button {
                            r#type: "button",
                            class: CHAT_JUMP_BOTTOM,
                            title: "回到底部",
                            aria_label: "回到底部",
                            tabindex: if show_jump_bottom() { "0" } else { "-1" },
                            onclick: move |evt| {
                                evt.stop_propagation();
                                show_jump_bottom.set(false);
                                // 用户主动回到底部：恢复默认自动吸底。
                                chat_follow_bottom.set(true);
                                schedule_chat_thread_scroll_bottom();
                            },
                            Icon {
                                icon: LdChevronsDown,
                                width: 13,
                                height: 13,
                                fill: "currentColor",
                            }
                        }
                    }
                        div {
                            class: CHAT_INPUT_WRAP,
                            onclick: move |_| {
                                if chat_editing_msg_idx().is_some() {
                                    clear_chat_message_edit(
                                        chat_editing_msg_idx,
                                        chat_edit_pending,
                                        chat_edit_can_send,
                                        chat_edit_seed,
                                        chat_edit_epoch,
                                    );
                                }
                            },
                            if let Some(turns) = new_task_hint_turns(
                                chat_messages,
                                active_conversation_id,
                                chat_new_task_hint_dismissed,
                            ) {
                                div { class: CHAT_NEW_TASK_HINT_HOST,
                                    div { class: CHAT_NEW_TASK_HINT, role: "status",
                                        p { class: CHAT_NEW_TASK_HINT_TEXT,
                                            "当前任务已达到 {turns} 轮，创建新任务可能会获得更好的结果。"
                                        }
                                        button {
                                            r#type: "button",
                                            class: CHAT_NEW_TASK_HINT_NEW,
                                            onclick: move |evt| {
                                                evt.stop_propagation();
                                                open_new_task(
                                                    active_conversation_id,
                                                    conversations,
                                                    chat_messages,
                                                    chat_messages_cache,
                                                    chat_busy,
                                                    chat_title_editing,
                                                    chat_title_editing_id,
                                                    chat_title_draft,
                                                    chat_history_error,
                                                );
                                            },
                                            "新建任务"
                                        }
                                        button {
                                            r#type: "button",
                                            class: CHAT_NEW_TASK_HINT_LATER,
                                            onclick: move |evt| {
                                                evt.stop_propagation();
                                                chat_new_task_hint_dismissed
                                                    .set(Some(active_conversation_id()));
                                            },
                                            "稍后"
                                        }
                                    }
                                }
                            }
                            if !chat_subtasks().is_empty() {
                                div { class: CHAT_SUBTASK_PANEL_HOST,
                                    div {
                                        class: CHAT_SUBTASK_PANEL,
                                        role: "status",
                                        "aria-live": "polite",
                                        div { class: CHAT_SUBTASK_PANEL_HEAD,
                                            span { class: CHAT_SUBTASK_PANEL_TITLE, "任务拆分" }
                                            span { class: CHAT_SUBTASK_PANEL_COUNT,
                                                "{chat_subtasks().iter().filter(|t| t.status == SubtaskStatus::Done).count()}/{chat_subtasks().len()} 已完成"
                                            }
                                        }
                                        for item in chat_subtasks() {
                                            div {
                                                key: "{item.index}",
                                                class: "{CHAT_SUBTASK_ROW} {subtask_row_class(item.status)}",
                                                span { class: CHAT_SUBTASK_IDX, "{item.index + 1}" }
                                                span { class: CHAT_SUBTASK_ITEM_TEXT, "{item.text}" }
                                                if item.status == SubtaskStatus::Done {
                                                    Icon {
                                                        icon: LdCheck,
                                                        width: 12,
                                                        height: 12,
                                                        fill: "currentColor",
                                                        class: CHAT_SUBTASK_CHECK,
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: CHAT_INPUT_SHELL,
                        div { class: CHAT_COMPOSER_STACK,
                            ChatComposerCe {
                                root_id: COMPOSER_ROOT_MAIN.to_string(),
                                epoch: chat_composer_epoch(),
                                seed_html: chat_composer_seed(),
                                disabled: false,
                                busy: chat_busy,
                                allow_send_while_busy: Some(composer_allow_parallel),
                                enter_tick: chat_enter_tick,
                                paste_tick: chat_paste_tick,
                            }
                            div { class: CHAT_COMPOSER_TOOLBAR,
                                div { class: CHAT_MODE_WRAP,
                                    button {
                                        r#type: "button",
                                        class: "{CHAT_TOOLBAR_PILL} {CHAT_AGENT_MODE_BTN}",
                                            "data-open": chat_agent_mode_sheet_open(),
                                        title: "{chat_agent_mode().label()} 模式",
                                        aria_label: "切换 Agent 模式",
                                        aria_expanded: chat_agent_mode_sheet_open(),
                                        aria_haspopup: "menu",
                                        disabled: chat_busy(),
                                        onclick: move |_| {
                                            if chat_busy() {
                                                return;
                                            }
                                            chat_model_sheet_open.set(false);
                                            chat_agent_mode_sheet_open.toggle();
                                        },
                                        match chat_agent_mode() {
                                            ChatAgentMode::Agent => rsx! {
                                                Icon {
                                                    icon: LdInfinity,
                                                    width: 15,
                                                    height: 15,
                                                    fill: "currentColor",
                                                    class: CHAT_AGENT_MODE_BTN_ICON,
                                                }
                                            },
                                            ChatAgentMode::Plan => rsx! {
                                                Icon {
                                                    icon: LdListTodo,
                                                    width: 15,
                                                    height: 15,
                                                    fill: "currentColor",
                                                    class: CHAT_AGENT_MODE_BTN_ICON,
                                                }
                                            },
                                            ChatAgentMode::Debug => rsx! {
                                                Icon {
                                                    icon: LdBug,
                                                    width: 15,
                                                    height: 15,
                                                    fill: "currentColor",
                                                    class: CHAT_AGENT_MODE_BTN_ICON,
                                                }
                                            },
                                            ChatAgentMode::Multitask => rsx! {
                                                Icon {
                                                    icon: BsIntersect,
                                                    width: 15,
                                                    height: 15,
                                                    fill: "currentColor",
                                                    class: CHAT_AGENT_MODE_BTN_ICON,
                                                }
                                            },
                                            ChatAgentMode::Endless => rsx! {
                                                Icon {
                                                    icon: LdRefreshCw,
                                                    width: 15,
                                                    height: 15,
                                                    fill: "currentColor",
                                                    class: CHAT_AGENT_MODE_BTN_ICON,
                                                }
                                            },
                                            ChatAgentMode::Ask => rsx! {
                                                Icon {
                                                    icon: LdMessageSquare,
                                                    width: 15,
                                                    height: 15,
                                                    fill: "currentColor",
                                                    class: CHAT_AGENT_MODE_BTN_ICON,
                                                }
                                            },
                                        }
                                        span { class: CHAT_AGENT_MODE_BTN_LABEL,
                                            "{chat_agent_mode().label()}"
                                        }
                                    }
                                    if chat_agent_mode_sheet_open() {
                                        div {
                                            class: CHAT_MODE_SHEET_BACKDROP,
                                            onclick: move |_| chat_agent_mode_sheet_open.set(false),
                                        }
                                        div {
                                            class: "{CHAT_MODE_SHEET} {CHAT_AGENT_MODE_SHEET}",
                                            role: "menu",
                                            for mode in ChatAgentMode::VISIBLE {
                                                {
                                                    let is_active = chat_agent_mode() == mode;
                                                    let label = mode.label();
                                                    rsx! {
                                                        button {
                                                            key: "{label}",
                                                            r#type: "button",
                                                            role: "menuitem",
                                                            class: CHAT_AGENT_MODE_OPT,
                                                    "data-active": is_active,
                                                            onclick: move |_| {
                                                                persist_chat_agent_mode(mode);
                                                                chat_agent_mode.set(mode);
                                                                chat_agent_mode_sheet_open.set(false);
                                                            },
                                                            span { class: CHAT_AGENT_MODE_OPT_ICON,
                                                                match mode {
                                                                    ChatAgentMode::Agent => rsx! {
                                                                        Icon {
                                                                            icon: LdInfinity,
                                                                            width: 15,
                                                                            height: 15,
                                                                            fill: "currentColor",
                                                                        }
                                                                    },
                                                                    ChatAgentMode::Plan => rsx! {
                                                                        Icon {
                                                                            icon: LdListTodo,
                                                                            width: 15,
                                                                            height: 15,
                                                                            fill: "currentColor",
                                                                        }
                                                                    },
                                                                    ChatAgentMode::Debug => rsx! {
                                                                        Icon {
                                                                            icon: LdBug,
                                                                            width: 15,
                                                                            height: 15,
                                                                            fill: "currentColor",
                                                                        }
                                                                    },
                                                                    ChatAgentMode::Multitask => rsx! {
                                                                        Icon {
                                                                            icon: BsIntersect,
                                                                            width: 15,
                                                                            height: 15,
                                                                            fill: "currentColor",
                                                                        }
                                                                    },
                                                                    ChatAgentMode::Endless => rsx! {
                                                                        Icon {
                                                                            icon: LdRefreshCw,
                                                                            width: 15,
                                                                            height: 15,
                                                                            fill: "currentColor",
                                                                        }
                                                                    },
                                                                    ChatAgentMode::Ask => rsx! {
                                                                        Icon {
                                                                            icon: LdMessageSquare,
                                                                            width: 15,
                                                                            height: 15,
                                                                            fill: "currentColor",
                                                                        }
                                                                    },
                                                                }
                                                            }
                                                            span { class: CHAT_AGENT_MODE_OPT_LABEL, "{label}" }
                                                            if is_active {
                                                                Icon {
                                                                    icon: LdCheck,
                                                                    width: 16,
                                                                    height: 16,
                                                                    fill: "currentColor",
                                                                    class: CHAT_AGENT_MODE_OPT_CHECK,
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                div {
                                                class: CHAT_MODE_WRAP,
                                                "data-model": true,
                                    button {
                                        r#type: "button",
                                        class: "{CHAT_TOOLBAR_PILL} {CHAT_MODE_TRIGGER}",
                                        // 不传 data-open：打开 / 选择模型时按钮样式保持不变。
                                        aria_expanded: chat_model_sheet_open(),
                                        aria_haspopup: "menu",
                                        onclick: move |_| {
                                            chat_agent_mode_sheet_open.set(false);
                                            chat_model_sheet_open.toggle();
                                        },
                                        span { class: CHAT_MODE_TRIGGER_LABEL,
                                            // 触发器主标题：优先用列表里命中行的 id（大写化展示），
                                            // 没命中则保留当前 chat_model 原值（已自动回落，理论上
                                            // 不会到这里）。display_name 不放进 trigger，避免按钮太宽。
                                            {
                                                let cur = chat_model();
                                                let models = chat_models.read();
                                                let label = models
                                                    .iter()
                                                    .find(|m| m.id == cur)
                                                    .map(|m| m.id.to_uppercase())
                                                    .unwrap_or_else(|| cur.to_uppercase());
                                                label
                                            }
                                        }
                                        if chat_model_sheet_open() {
                                            Icon {
                                                icon: LdChevronDown,
                                                width: 14,
                                                height: 14,
                                                fill: "currentColor",
                                                class: CHAT_MODE_TRIGGER_CHEVRON,
                                            }
                                        } else {
                                            Icon {
                                                icon: LdChevronUp,
                                                width: 14,
                                                height: 14,
                                                fill: "currentColor",
                                                class: CHAT_MODE_TRIGGER_CHEVRON,
                                            }
                                        }
                                    }
                                    if chat_model_sheet_open() {
                                        // 全屏透明 backdrop：点击除模型列表以外的任意区域即关闭弹窗。
                                        // z-index 低于 .ac-chat-mode-sheet（5001），高于普通页面元素，
                                        // 与顶栏设置菜单 (.ac-web-titlebar-menu-backdrop) 完全同模式。
                                        div {
                                            class: CHAT_MODE_SHEET_BACKDROP,
                                            onclick: move |_| chat_model_sheet_open.set(false),
                                        }
                                        div { class: CHAT_MODE_SHEET, role: "menu",
                                            // 模型列表。每行展示 id（大写化）+ 可选的 display_name 副标题。
                                            // .read().clone() 转 owned，避免在 rsx for / closure 里持
                                            // 有 Signal 的 Ref 借用。
                                            if let Some(hint) = chat_models_load_hint() {
                                                span {
                                                    class: CHAT_SHEET_SUB,
                                                    style: "padding: 0.35rem 0.72rem 0.15rem;",
                                                    "{hint}"
                                                }
                                            }
                                            {
                                                let model_groups = build_chat_model_groups(
                                                    &chat_models(),
                                                    &saved_llm_keys(),
                                                );
                                                rsx! {
                                                    for group in model_groups {
                                                        {
                                                            let group_key = group.key.clone();
                                                            let group_key_toggle = group.key.clone();
                                                            let group_title = group.title.clone();
                                                            let group_count = group.models.len();
                                                            let is_open = chat_model_group_open()
                                                                .as_deref()
                                                                == Some(group_key.as_str());
                                                            let models_in_group = group.models.clone();
                                                            let models_for_probe = group.models.clone();
                                                            let group_cred_id = group
                                                                .key
                                                                .strip_prefix("cred:")
                                                                .map(|v| v.to_string());
                                                            let group_probing = chat_model_group_checking()
                                                                .as_deref()
                                                                == group_cred_id.as_deref();
                                                            let toggle_key_click = group_key_toggle.clone();
                                                            let toggle_key_kbd = group_key_toggle.clone();
                                                            rsx! {
                                                                div {
                                                                    key: "{group_key}",
                                                                    class: CHAT_SHEET_GROUP,
                                                        "data-open": is_open,
                                                                    div {
                                                                        class: CHAT_SHEET_GROUP_HEAD,
                                                                        role: "button",
                                                                        tabindex: "0",
                                                                        aria_expanded: is_open,
                                                                        onclick: move |e| {
                                                                            e.stop_propagation();
                                                                            let next = toggle_key_click.clone();
                                                                            chat_model_group_remembered.set(true);
                                                                            if chat_model_group_open().as_deref()
                                                                                == Some(next.as_str())
                                                                            {
                                                                                chat_model_group_open.set(None);
                                                                            } else {
                                                                                // 手风琴：只保留当前分组展开。
                                                                                chat_model_group_open.set(Some(next));
                                                                            }
                                                                        },
                                                                        onkeydown: move |e: KeyboardEvent| {
                                                                            let is_enter = e.key() == Key::Enter;
                                                                            let is_space = matches!(e.key(), Key::Character(ref c) if c == " ");
                                                                            if !is_enter && !is_space {
                                                                                return;
                                                                            }
                                                                            e.prevent_default();
                                                                            e.stop_propagation();
                                                                            let next = toggle_key_kbd.clone();
                                                                            chat_model_group_remembered.set(true);
                                                                            if chat_model_group_open().as_deref()
                                                                                == Some(next.as_str())
                                                                            {
                                                                                chat_model_group_open.set(None);
                                                                            } else {
                                                                                chat_model_group_open.set(Some(next));
                                                                            }
                                                                        },
                                                                        span { class: CHAT_SHEET_GROUP_CHEVRON,
                                                                            if is_open {
                                                                                Icon {
                                                                                    icon: LdChevronDown,
                                                                                    width: 14,
                                                                                    height: 14,
                                                                                    fill: "currentColor",
                                                                                }
                                                                            } else {
                                                                                Icon {
                                                                                    icon: LdChevronRight,
                                                                                    width: 14,
                                                                                    height: 14,
                                                                                    fill: "currentColor",
                                                                                }
                                                                            }
                                                                        }
                                                                        span { class: CHAT_SHEET_GROUP_TITLE, "{group_title}" }
                                                                        // 供应商名后紧跟一个检测图标：只探测这一家，不打扰其它分组。
                                                                        if let Some(cred_id) = group_cred_id.clone() {
                                                                            button {
                                                                                r#type: "button",
                                                                                class: CHAT_SHEET_GROUP_PROBE,
                                                                                "data-busy": group_probing,
                                                                                title: if group_probing {
                                                                                    "正在检测该供应商网络…"
                                                                                } else {
                                                                                    "检测该供应商网络"
                                                                                },
                                                                                aria_label: "检测该供应商网络",
                                                                                disabled: group_probing,
                                                                                onclick: {
                                                                                    let cred_for_guard = cred_id.clone();
                                                                                    let cred_for_task = cred_id.clone();
                                                                                    let models = models_for_probe.clone();
                                                                                    move |e: MouseEvent| {
                                                                                        e.stop_propagation();
                                                                                        if chat_model_group_checking()
                                                                                            .as_deref()
                                                                                            == Some(cred_for_guard.as_str())
                                                                                        {
                                                                                            return;
                                                                                        }
                                                                                        chat_model_group_checking
                                                                                            .set(Some(cred_for_guard.clone()));
                                                                                        let cred = cred_for_task.clone();
                                                                                        let models = models.clone();
                                                                                        spawn(async move {
                                                                                            let status = probe_chat_group_network(&cred, &models).await;
                                                                                            chat_model_net.with_mut(|map| {
                                                                                                for (id, ok) in status {
                                                                                                    map.insert(id, ok);
                                                                                                }
                                                                                            });
                                                                                            chat_model_group_checking.set(None);
                                                                                        });
                                                                                    }
                                                                                },
                                                                                if group_probing {
                                                                                    Icon {
                                                                                        icon: LdRefreshCw,
                                                                                        width: 13,
                                                                                        height: 13,
                                                                                        fill: "currentColor",
                                                                                        class: CHAT_SHEET_SPIN,
                                                                                    }
                                                                                } else {
                                                                                    Icon {
                                                                                        icon: LdWifi,
                                                                                        width: 13,
                                                                                        height: 13,
                                                                                        fill: "currentColor",
                                                                                    }
                                                                                }
                                                                            }
                                                                        }
                                                                        span { class: CHAT_SHEET_GROUP_COUNT, "{group_count}" }
                                                                    }
                                                                    if is_open {
                                                                        div { class: CHAT_SHEET_GROUP_BODY,
                                                                            for m in models_in_group {
                                                                                {
                                                                                    let id = m.id.clone();
                                                                                    let id_for_click = id.clone();
                                                                                    let id_for_class = id.clone();
                                                                                    let id_for_delete = id.clone();
                                                                                    let id_for_edit = id.clone();
                                                                                    let id_for_save = id.clone();
                                                                                    let id_for_net = id.clone();
                                                                                    let is_custom = m.custom;
                                                                                    let is_editing = is_custom
                                                                                        && editing_custom_id().as_deref()
                                                                                            == Some(id.as_str());
                                                                                    let custom_name =
                                                                                        m.display_name.clone().unwrap_or_default();
                                                                                    let title = if is_custom
                                                                                        && !custom_name.trim().is_empty()
                                                                                    {
                                                                                        custom_name.clone()
                                                                                    } else {
                                                                                        id.to_uppercase()
                                                                                    };
                                                                                    let sub = if is_custom {
                                                                                        if custom_name.trim().is_empty() {
                                                                                            String::new()
                                                                                        } else {
                                                                                            id.clone()
                                                                                        }
                                                                                    } else {
                                                                                        m.display_name
                                                                                            .clone()
                                                                                            .unwrap_or_default()
                                                                                    };
                                                                                    let bound_cred = m
                                                                                        .source_credential_id
                                                                                        .clone()
                                                                                        .unwrap_or_default();
                                                                                    let cred_for_edit = bound_cred.clone();
                                                                                    let keys_for_row = saved_llm_keys();
                                                                                    let net_ok = chat_model_net().get(&id_for_net).copied();
                                                                                    rsx! {
                                                                                        div {
                                                                                            key: "{id}",
                                                                                            class: CHAT_SHEET_OPT_ROW,
                                                                                            "data-active": chat_model() == id_for_class,
                                                                                            "data-custom": is_custom,
                                                                                            div { class: CHAT_SHEET_OPT_MAIN,
                                                                                                button {
                                                                                                    r#type: "button",
                                                                                                    role: "menuitem",
                                                                                                    class: CHAT_SHEET_OPT,
                                                            "data-active": chat_model() == id_for_class,
                                                                                                    onclick: move |_| {
                                                                                                        persist_chat_model(&id_for_click);
                                                                                                        chat_model.set(id_for_click.clone());
                                                                                                        chat_model_sheet_open.set(false);
                                                                                                    },
                                                                                                    span { class: CHAT_SHEET_TITLE_ROW,
                                                                                                        span { class: CHAT_SHEET_TITLE, "{title}" }
                                                                                                        if let Some(ok) = net_ok {
                                                                                                            span {
                                                                                                                class: CHAT_SHEET_NET_DOT,
                                                                                                                "data-ok": ok,
                                                                                                                "data-bad": !ok,
                                                                                                                title: if ok { "网络正常" } else { "网络异常" },
                                                                                                                aria_label: if ok { "网络正常" } else { "网络异常" },
                                                                                                            }
                                                                                                        }
                                                                                                    }
                                                                                                    if !sub.is_empty() {
                                                                                                        span { class: CHAT_SHEET_SUB, "{sub}" }
                                                                                                    }
                                                                                                    if chat_model() == id_for_class {
                                                                                                        Icon {
                                                                                                            icon: LdCheck,
                                                                                                            width: 16,
                                                                                                            height: 16,
                                                                                                            fill: "currentColor",
                                                                                                            class: CHAT_SHEET_CHECK,
                                                                                                        }
                                                                                                    }
                                                                                                }
                                                                                                if is_custom && !is_editing {
                                                                                                    button {
                                                                                                        r#type: "button",
                                                                                                        class: CHAT_SHEET_EDIT,
                                                                                                        title: "编辑自定义模型",
                                                                                                        aria_label: "编辑自定义模型",
                                                                                                        onclick: move |e| {
                                                                                                            e.stop_propagation();
                                                                                                            adding_custom.set(false);
                                                                                                            edit_custom_name.set(String::new());
                                                                                                            edit_custom_cred.set(cred_for_edit.clone());
                                                                                                            editing_custom_id.set(Some(id_for_edit.clone()));
                                                                                                        },
                                                                                                        Icon {
                                                                                                            icon: LdPencil,
                                                                                                            width: 14,
                                                                                                            height: 14,
                                                                                                            fill: "currentColor",
                                                                                                        }
                                                                                                    }
                                                                                                }
                                                                                                if is_custom && is_editing {
                                                                                                    button {
                                                                                                        r#type: "button",
                                                                                                        class: CHAT_SHEET_EDIT,
                                                                                                        title: "删除自定义模型",
                                                                                                        aria_label: "删除自定义模型",
                                                                                                        onclick: move |e| {
                                                                                                            e.stop_propagation();
                                                                                                            let remove_id = id_for_delete.clone();
                                                                                                            if editing_custom_id().as_deref()
                                                                                                                == Some(remove_id.as_str())
                                                                                                            {
                                                                                                                editing_custom_id.set(None);
                                                                                                            }
                                                                                                            chat_models.with_mut(|list| {
                                                                                                                list.retain(|m| m.id != remove_id);
                                                                                                            });
                                                                                                            persist_custom_from_models(&chat_models());
                                                                                                            if chat_model() == remove_id {
                                                                                                                let next = chat_models()
                                                                                                                    .first()
                                                                                                                    .map(|m| m.id.clone())
                                                                                                                    .unwrap_or_default();
                                                                                                                persist_chat_model(&next);
                                                                                                                chat_model.set(next);
                                                                                                            }
                                                                                                        },
                                                                                                        Icon {
                                                                                                            icon: LdTrash2,
                                                                                                            width: 14,
                                                                                                            height: 14,
                                                                                                            fill: "currentColor",
                                                                                                        }
                                                                                                    }
                                                                                                }
                                                                                            }
                                                                                            if is_editing {
                                                                                                div {
                                                                                                    class: CHAT_SHEET_EDIT_PANEL,
                                                                                                    onclick: move |e| e.stop_propagation(),
                                                                                                    input {
                                                                                                        r#type: "text",
                                                                                                        class: CHAT_SHEET_CUSTOM_INPUT,
                                                                                                        placeholder: "修改模型（可选）",
                                                                                                        value: "{edit_custom_name()}",
                                                                                                        aria_label: "修改模型（可选）",
                                                                                                        oninput: move |e| edit_custom_name.set(e.value()),
                                                                                                    }
                                                                                                    select {
                                                                                                        class: CHAT_SHEET_CUSTOM_KEY,
                                                                                                        title: "绑定密钥",
                                                                                                        aria_label: "绑定密钥",
                                                                                                        onchange: move |e| edit_custom_cred.set(e.value()),
                                                                                                        {
                                                                                                            let cred_now = edit_custom_cred();
                                                                                                            let known = keys_for_row
                                                                                                                .iter()
                                                                                                                .any(|k| k.id == cred_now);
                                                                                                            let cred_fallback = cred_now.clone();
                                                                                                            rsx! {
                                                                                                                option {
                                                                                                                    value: "",
                                                                                                                    selected: if cred_now.is_empty() { true },
                                                                                                                    "不绑定密钥"
                                                                                                                }
                                                                                                                if !cred_fallback.is_empty() && !known {
                                                                                                                    option {
                                                                                                                        value: "{cred_fallback}",
                                                                                                                        selected: true,
                                                                                                                        "已绑定密钥（列表尚未加载）"
                                                                                                                    }
                                                                                                                }
                                                                                                                for k in keys_for_row {
                                                                                                                    option {
                                                                                                                        value: "{k.id}",
                                                                                                                        selected: if cred_now == k.id { true },
                                                                                                                        "{saved_key_option_label(&k)}"
                                                                                                                    }
                                                                                                                }
                                                                                                            }
                                                                                                        }
                                                                                                    }
                                                                                                    div { class: CHAT_SHEET_EDIT_ACTIONS,
                                                                                                        button {
                                                                                                            r#type: "button",
                                                                                                            class: CHAT_SHEET_EDIT_CANCEL,
                                                                                                            onclick: move |_| editing_custom_id.set(None),
                                                                                                            "取消"
                                                                                                        }
                                                                                                        button {
                                                                                                            r#type: "button",
                                                                                                            class: CHAT_SHEET_EDIT_SAVE,
                                                                                                            onclick: move |_| {
                                                                                                                apply_custom_chat_model_edit(
                                                                                                                    &id_for_save,
                                                                                                                    &edit_custom_name(),
                                                                                                                    &edit_custom_cred(),
                                                                                                                    &saved_llm_keys(),
                                                                                                                    chat_models,
                                                                                                                    chat_model,
                                                                                                                    editing_custom_id,
                                                                                                                );
                                                                                                            },
                                                                                                            "保存"
                                                                                                        }
                                                                                                    }
                                                                                                }
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            div {
                                                class: CHAT_SHEET_CUSTOM,
                                                onclick: move |e| e.stop_propagation(),
                                                if adding_custom() {
                                                    div {
                                                        class: CHAT_SHEET_EDIT_PANEL,
                                                        input {
                                                            r#type: "text",
                                                            class: CHAT_SHEET_CUSTOM_INPUT,
                                                            placeholder: "模型名称",
                                                            value: "{custom_model_draft}",
                                                            aria_label: "模型名称",
                                                            oninput: move |e| custom_model_draft.set(e.value()),
                                                            onkeydown: move |e| {
                                                                if e.key() != Key::Enter {
                                                                    return;
                                                                }
                                                                try_add_custom_chat_model(
                                                                    &custom_model_draft(),
                                                                    &add_custom_cred(),
                                                                    &saved_llm_keys(),
                                                                    chat_models,
                                                                    chat_model,
                                                                    custom_model_draft,
                                                                    add_custom_cred,
                                                                    adding_custom,
                                                                    chat_model_sheet_open,
                                                                );
                                                            },
                                                        }
                                                        select {
                                                            class: CHAT_SHEET_CUSTOM_KEY,
                                                            title: "绑定密钥",
                                                            aria_label: "绑定密钥",
                                                            onchange: move |e| add_custom_cred.set(e.value()),
                                                            {
                                                                let cred_now = add_custom_cred();
                                                                let keys_for_add = saved_llm_keys();
                                                                let known = keys_for_add.iter().any(|k| k.id == cred_now);
                                                                let cred_fallback = cred_now.clone();
                                                                rsx! {
                                                                    option {
                                                                        value: "",
                                                                        selected: if cred_now.is_empty() { true },
                                                                        "不绑定密钥"
                                                                    }
                                                                    if !cred_fallback.is_empty() && !known {
                                                                        option {
                                                                            value: "{cred_fallback}",
                                                                            selected: true,
                                                                            "已绑定密钥（列表尚未加载）"
                                                                        }
                                                                    }
                                                                    for k in keys_for_add {
                                                                        option {
                                                                            value: "{k.id}",
                                                                            selected: if cred_now == k.id { true },
                                                                            "{saved_key_option_label(&k)}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        div { class: CHAT_SHEET_EDIT_ACTIONS,
                                                            button {
                                                                r#type: "button",
                                                                class: CHAT_SHEET_EDIT_CANCEL,
                                                                onclick: move |_| {
                                                                    custom_model_draft.set(String::new());
                                                                    add_custom_cred.set(String::new());
                                                                    adding_custom.set(false);
                                                                },
                                                                "取消"
                                                            }
                                                            button {
                                                                r#type: "button",
                                                                class: CHAT_SHEET_EDIT_SAVE,
                                                                onclick: move |_| {
                                                                    try_add_custom_chat_model(
                                                                        &custom_model_draft(),
                                                                        &add_custom_cred(),
                                                                        &saved_llm_keys(),
                                                                        chat_models,
                                                                        chat_model,
                                                                        custom_model_draft,
                                                                        add_custom_cred,
                                                                        adding_custom,
                                                                        chat_model_sheet_open,
                                                                    );
                                                                },
                                                                "保存"
                                                            }
                                                        }
                                                    }
                                                } else {
                                                    div { class: CHAT_SHEET_CUSTOM_ACTIONS,
                                                        button {
                                                            r#type: "button",
                                                            class: CHAT_SHEET_PILL_BTN,
                                                            title: "添加模型",
                                                            aria_label: "添加模型",
                                                            onclick: move |_| {
                                                                editing_custom_id.set(None);
                                                                custom_model_draft.set(String::new());
                                                                add_custom_cred.set(String::new());
                                                                adding_custom.set(true);
                                                            },
                                                            Icon {
                                                                icon: LdPlus,
                                                                width: 15,
                                                                height: 15,
                                                                fill: "currentColor",
                                                            }
                                                            span { "添加模型" }
                                                        }
                                                        {
                                                            let probing = chat_model_net_checking();
                                                            let probe_title = if probing {
                                                                "正在检测网络…"
                                                            } else {
                                                                "检测网络"
                                                            };
                                                            rsx! {
                                                                button {
                                                                    r#type: "button",
                                                                    class: CHAT_SHEET_PILL_BTN,
                                                                        "data-busy": probing,
                                                                    title: "{probe_title}",
                                                                    aria_label: "检测网络",
                                                                    disabled: probing,
                                                                    onclick: move |_| {
                                                                        if chat_model_net_checking() {
                                                                            return;
                                                                        }
                                                                        chat_model_net_checking.set(true);
                                                                        chat_model_net.set(HashMap::new());
                                                                        let models = chat_models();
                                                                        spawn(async move {
                                                                            let status = probe_chat_models_network(
                                                                                &models,
                                                                            )
                                                                            .await;
                                                                            chat_model_net.set(status);
                                                                            chat_model_net_checking.set(false);
                                                                        });
                                                                    },
                                                                    if probing {
                                                                        Icon {
                                                                            icon: LdRefreshCw,
                                                                            width: 15,
                                                                            height: 15,
                                                                            fill: "currentColor",
                                                                            class: CHAT_SHEET_SPIN,
                                                                        }
                                                                    } else {
                                                                        Icon {
                                                                            icon: LdWifi,
                                                                            width: 15,
                                                                            height: 15,
                                                                            fill: "currentColor",
                                                                        }
                                                                    }
                                                                    span {
                                                                        if probing {
                                                                            "检测中…"
                                                                        } else {
                                                                            "检测网络"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        button {
                            r#type: "button",
                            class: if chat_busy() {
                                "{CHAT_SEND_BTN} {CHAT_SEND_PAUSE}"
                            } else if chat_can_send() {
                                "{CHAT_SEND_BTN} {CHAT_SEND_READY}"
                            } else {
                                "{CHAT_SEND_BTN}"
                            },
                            onclick: send_or_pause_chat,
                            if chat_busy() {
                                Icon {
                                    icon: BsStopFill,
                                    width: 16,
                                    height: 16,
                                    fill: "currentColor",
                                    class: CHAT_SEND_ICON,
                                }
                            } else {
                                Icon {
                                    icon: LdArrowUp,
                                    width: 16,
                                    height: 16,
                                    fill: "currentColor",
                                    class: CHAT_SEND_ICON,
                                }
                            }
                        }
                    }
                        }
                    }
                    div {
                        class: "{chat_history_panel_class}",
                                "data-rail": chat_history_is_rail,
                        style: "{chat_history_width_style}",
                            div {
                                class: CHAT_HISTORY_RESIZER,
                                title: "拖动调整会话历史宽度",
                                onmousedown: move |event| {
                                    chat_history_ctx_menu.set(None);
                                    chat_history_drag_width.set(Some(chat_history_width()));
                                    active_resize.set(Some(ConsoleResizeKind::ChatHistory));
                                    last_pointer_x.set(Some(event.data.client_coordinates().x));
                                },
                            }
                            button {
                                r#type: "button",
                                class: CHAT_HISTORY_CREATE,
                                title: "开启新对话",
                                aria_label: "开启新对话",
                                onclick: {
                                    move |_| {
                                        open_new_task(
                                            active_conversation_id,
                                            conversations,
                                            chat_messages,
                                            chat_messages_cache,
                                            chat_busy,
                                            chat_title_editing,
                                            chat_title_editing_id,
                                            chat_title_draft,
                                            chat_history_error,
                                        );
                                    }
                                },
                                div { class: CHAT_HISTORY_CREATE_ICON,
                                    Icon {
                                        icon: LdPlus,
                                        width: 16,
                                        height: 16,
                                        fill: "currentColor",
                                        class: CHAT_HEADER_ICON,
                                    }
                                }
                            }
                            for conversation in conversations.read().iter().cloned() {
                                {
                                    let conv_id = conversation.id.clone();
                                    let is_active = conv_id == active_conversation_id();
                                    let conv_running =
                                        conversation_has_live_turn(&chat_live_turns(), &conv_id);
                                    let display_title = visible_conversation_title(&conversation.title);
                                    let is_editing = chat_title_editing_id()
                                        .as_deref()
                                        .map(|id| id == conv_id)
                                        .unwrap_or(false);
                                    rsx! {
                                        div {
                                            class: CHAT_HISTORY_ROW,
                                                "data-editing": is_editing,
                                            if is_editing {
                                                div { class: CHAT_HISTORY_EDIT_WRAP,
                                                    input {
                                                        class: CHAT_HISTORY_TITLE_INPUT,
                                                        value: "{chat_title_draft()}",
                                                        maxlength: "48",
                                                        disabled: chat_title_saving(),
                                                        oninput: move |e| chat_title_draft.set(e.value()),
                                                        onkeydown: {
                                                            let conv_id = conv_id.clone();
                                                            move |e: KeyboardEvent| {
                                                                if e.key() == Key::Enter {
                                                                    e.prevent_default();
                                                                    let id = conv_id.clone();
                                                                    let title = chat_title_draft();
                                                                    chat_title_saving.set(true);
                                                                    spawn(async move {
                                                                        match update_conversation_title(id, title).await {
                                                                            Ok(updated) => {
                                                                                let mut list = conversations();
                                                                                if let Some(item) = list.iter_mut().find(|item| item.id == updated.id) {
                                                                                    *item = updated;
                                                                                }
                                                                                conversations.set(list);
                                                                                chat_title_editing.set(false);
                                                                                chat_title_editing_id.set(None);
                                                                                chat_title_draft.set(String::new());
                                                                                chat_history_error.set(None);
                                                                            }
                                                                            Err(e) => chat_history_error.set(Some(e.to_string())),
                                                                        }
                                                                        chat_title_saving.set(false);
                                                                    });
                                                                } else if e.key() == Key::Escape {
                                                                    chat_title_editing.set(false);
                                                                    chat_title_editing_id.set(None);
                                                                    chat_title_draft.set(String::new());
                                                                }
                                                            }
                                                        }
                                                    }
                                                    div { class: CHAT_HISTORY_EDIT_ACTIONS,
                                                        button {
                                                            r#type: "button",
                                                            class: CHAT_HISTORY_EDIT_ACTION,
                                                            title: "保存标题",
                                                            aria_label: "保存标题",
                                                            disabled: chat_title_saving(),
                                                            onclick: {
                                                                let conv_id = conv_id.clone();
                                                                move |_| {
                                                                    let id = conv_id.clone();
                                                                    let title = chat_title_draft();
                                                                    chat_title_saving.set(true);
                                                                    spawn(async move {
                                                                        match update_conversation_title(id, title).await {
                                                                            Ok(updated) => {
                                                                                let mut list = conversations();
                                                                                if let Some(item) = list.iter_mut().find(|item| item.id == updated.id) {
                                                                                    *item = updated;
                                                                                }
                                                                                conversations.set(list);
                                                                                chat_title_editing.set(false);
                                                                                chat_title_editing_id.set(None);
                                                                                chat_title_draft.set(String::new());
                                                                                chat_history_error.set(None);
                                                                            }
                                                                            Err(e) => chat_history_error.set(Some(e.to_string())),
                                                                        }
                                                                        chat_title_saving.set(false);
                                                                    });
                                                                }
                                                            },
                                                            Icon {
                                                                icon: LdCheck,
                                                                width: 13,
                                                                height: 13,
                                                                fill: "currentColor",
                                                                class: CHAT_HEADER_ICON,
                                                            }
                                                        }
                                                        button {
                                                            r#type: "button",
                                                            class: CHAT_HISTORY_EDIT_ACTION,
                                                            title: "取消编辑",
                                                            aria_label: "取消编辑标题",
                                                            disabled: chat_title_saving(),
                                                            onclick: move |_| {
                                                                chat_title_editing.set(false);
                                                                chat_title_editing_id.set(None);
                                                                chat_title_draft.set(String::new());
                                                            },
                                                            Icon {
                                                                icon: LdX,
                                                                width: 13,
                                                                height: 13,
                                                                fill: "currentColor",
                                                                class: CHAT_HEADER_ICON,
                                                            }
                                                        }
                                                    }
                                                }
                                            } else {
                                                div {
                                                    class: CHAT_HISTORY_ITEM,
                                                    "data-active": is_active,
                                                    "data-running": conv_running,
                                                    title: if let Some(title) = display_title.clone() {
                                                        title
                                                    } else if conversation.last_message_preview.trim().is_empty() {
                                                        "暂无消息".to_string()
                                                    } else {
                                                        conversation.last_message_preview.clone()
                                                    },
                                                    onclick: {
                                                        let conv_id = conv_id.clone();
                                                        let switch_to_conversation =
                                                            switch_to_conversation.clone();
                                                        move |_| {
                                                            chat_history_ctx_menu.set(None);
                                                            if is_active {
                                                                if conversation_has_live_turn(
                                                                    &chat_live_turns(),
                                                                    &conv_id,
                                                                ) {
                                                                    return;
                                                                }
                                                                let id = conv_id.clone();
                                                                spawn(async move {
                                                                    match load_conversation_messages(id.clone(), 200).await {
                                                                        Ok(messages) => {
                                                                            if active_conversation_id() != id {
                                                                                return;
                                                                            }
                                                                            chat_messages.set(stored_messages_to_ui(
                                                                                checkpoints_bridge::with_fork_prefix(&id, messages),
                                                                            ));
                                                                            chat_title_editing.set(false);
                                                                            chat_title_editing_id.set(None);
                                                                            chat_title_draft.set(String::new());
                                                                            chat_history_error.set(None);
                                                                            chat_scroll_bottom_request += 1;
                                                                        }
                                                                        Err(e) => chat_history_error.set(Some(e.to_string())),
                                                                    }
                                                                });
                                                            } else {
                                                                switch_to_conversation.borrow_mut()(conv_id.clone());
                                                            }
                                                        }
                                                    },
                                                    oncontextmenu: {
                                                        let conv_id = conv_id.clone();
                                                        move |evt| {
                                                            evt.prevent_default();
                                                            evt.stop_propagation();
                                                            let coords = evt.data.client_coordinates();
                                                            chat_history_ctx_menu.set(Some(ChatHistoryCtxMenu {
                                                                conversation_id: conv_id.clone(),
                                                                x: coords.x,
                                                                y: coords.y,
                                                            }));
                                                        }
                                                    },
                                                    ondoubleclick: {
                                                        let conv_id = conv_id.clone();
                                                        let display_title = display_title.clone();
                                                        move |evt| {
                                                            evt.stop_propagation();
                                                            if chat_busy() {
                                                                return;
                                                            }
                                                            // 改名需要可读宽度：过窄时加宽到默认，标题仍用连续裁切布局。
                                                            if chat_history_width() < AC_CHAT_HISTORY_MIN_WIDTH_PX {
                                                                chat_history_width.set(AC_CHAT_HISTORY_DEFAULT_WIDTH_PX);
                                                            }
                                                            chat_history_open.set(true);
                                                            chat_title_editing.set(true);
                                                            chat_title_editing_id.set(Some(conv_id.clone()));
                                                            chat_title_draft.set(display_title.clone().unwrap_or_default());
                                                        }
                                                    },
                                                    // 图标 + 标题始终同排；窄栏时标题被 overflow 裁切渐进露出
                                                    div {
                                                        class: CHAT_HISTORY_RAIL_ICON,
                                                        aria_hidden: "true",
                                                        Icon {
                                                            icon: LdMessageCircle,
                                                            width: 14,
                                                            height: 14,
                                                            fill: "currentColor",
                                                            class: CHAT_HEADER_ICON,
                                                        }
                                                    }
                                                    div { class: CHAT_HISTORY_ITEM_BODY,
                                                        div { class: CHAT_HISTORY_ITEM_PREVIEW_ROW,
                                                            div {
                                                                class: CHAT_HISTORY_ITEM_PREVIEW,
                                                                if conversation.last_message_preview.trim().is_empty() {
                                                                    if let Some(title) = display_title.clone() {
                                                                        "{title}"
                                                                    } else {
                                                                        "暂无消息"
                                                                    }
                                                                } else {
                                                                    if let Some(title) = display_title.clone() {
                                                                        "{title}"
                                                                    } else {
                                                                        "{conversation.last_message_preview}"
                                                                    }
                                                                }
                                                            }
                                                            if conv_running {
                                                                span { class: CHAT_HISTORY_ITEM_RUNNING, "执行中" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                    }
                }
            }

            if let Some(msg) = agent_detail_copy_notice() {
                div { class: "", "{msg}" }
            }

            if agent_detail_loading() || agent_detail_error().is_some() || selected_agent_run_detail().is_some() {
                div { class: AGENT_DETAIL_BACKDROP,
                    div { class: AGENT_DETAIL_MODAL,
                        div { class: AGENT_DETAIL_HEAD,
                            div {
                                h2 { class: AGENT_DETAIL_TITLE, "Agent 运行详情" }
                                p { class: AGENT_DETAIL_SUBTITLE, "步骤、耗时、模型输出与工具完整返回内容" }
                            }
                            button {
                                r#type: "button",
                                class: AGENT_DETAIL_CLOSE,
                                title: "关闭",
                                aria_label: "关闭详情",
                                onclick: move |_| {
                                    selected_agent_run_detail.set(None);
                                    agent_detail_error.set(None);
                                    agent_detail_loading.set(false);
                                    agent_detail_copy_notice.set(None);
                                },
                                Icon {
                                    icon: LdX,
                                    width: 17,
                                    height: 17,
                                    fill: "currentColor",
                                    class: CHAT_AI_ACTION_ICON,
                                }
                            }
                        }
                        if agent_detail_loading() {
                            div { class: AGENT_DETAIL_SKEL_WRAP,
                                div { class: AGENT_DETAIL_SKEL_META,
                                    for _ in 0..3 {
                                        div { class: "{AGENT_DETAIL_SKEL_CHIP} ac-skeleton-base" }
                                    }
                                }
                                div { class: AGENT_DETAIL_SKEL_BODY,
                                    for i in 0..8 {
                                        div {
                                            class: if i % 3 == 2 {
                                                "{AGENT_DETAIL_SKEL_LINE} {AGENT_DETAIL_SKEL_LINE_SHORT} ac-skeleton-base"
                                            } else {
                                                "{AGENT_DETAIL_SKEL_LINE} ac-skeleton-base"
                                            }
                                        }
                                    }
                                }
                            }
                        } else if let Some(err) = agent_detail_error() {
                            div { class: AGENT_DETAIL_ERROR, "{err}" }
                        } else if let Some(detail) = selected_agent_run_detail() {
                            div { class: AGENT_DETAIL_META,
                                span { "模型: {detail.model}" }
                                span { "状态: {detail.status}" }
                                span { "总耗时: {format_duration_ms(detail.total_duration_ms)}" }
                                button {
                                    r#type: "button",
                                    class: AGENT_DETAIL_COPY,
                                    title: "复制全文",
                                    aria_label: "复制全文",
                                    onclick: {
                                        let detail = detail.clone();
                                        move |_| {
                                            copy_text_to_clipboard(build_agent_run_full_text(&detail));
                                            agent_detail_copy_notice
                                                .set(Some("已复制完整运行详情".to_string()));
                                            spawn(async move {
                                                ui_sleep_ms(1200).await;
                                                agent_detail_copy_notice.set(None);
                                            });
                                        }
                                    },
                                    Icon {
                                        icon: LdCopy,
                                        width: 12,
                                        height: 12,
                                        fill: "currentColor",
                                        class: CHAT_AI_ACTION_ICON,
                                    }
                                    "复制全文"
                                }
                            }
                            div { class: "{AGENT_DETAIL_BODY} scrollbar-hide",
                                for step in detail.steps.iter().cloned() {
                                    section { class: AGENT_DETAIL_STEP,
                                        div { class: AGENT_DETAIL_STEP_HEAD,
                                            strong { "步骤 #{step.index}" }
                                            span { "{step.phase} · {format_duration_ms(step.duration_ms)}" }
                                        }
                                        div { class: AGENT_DETAIL_TIMING,
                                            span { "CPU {format_stored_duration_ms(step.cpu_ms)}" }
                                            span { "IO {format_stored_duration_ms(step.io_ms)}" }
                                            span { "阻塞 {format_stored_duration_ms(step.block_ms)}" }
                                        }
                                        if !step.model_output.trim().is_empty() {
                                            div { class: AGENT_DETAIL_BLOCK_TITLE, "模型输出" }
                                            pre { class: AGENT_DETAIL_PRE, "{step.model_output}" }
                                        }
                                        for tool in step.tools.iter().cloned() {
                                            div { class: AGENT_DETAIL_TOOL,
                                                div { class: AGENT_DETAIL_STEP_HEAD,
                                                    strong { "{tool.name}" }
                                                    span { "{format_duration_ms(tool.duration_ms)}" }
                                                }
                                                div { class: AGENT_DETAIL_BLOCK_TITLE, "参数" }
                                                pre { class: AGENT_DETAIL_PRE, "{tool.args}" }
                                                div { class: AGENT_DETAIL_BLOCK_TITLE, "完整返回" }
                                                pre { class: AGENT_DETAIL_PRE, "{tool.result}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }



            if create_plugin_open() {
                div {
                    class: "{API_MODAL_BACKDROP} {DELETE_ROLE_MODAL_BACKDROP}",
                    onclick: move |_| {
                        create_plugin_open.set(false);
                        create_plugin_error.set(None);
                    },
                    div {
                        class: API_MODAL,
                        onclick: move |evt| evt.stop_propagation(),
                        h2 { class: API_MODAL_TITLE, "创建插件" }
                        p { class: API_MODAL_DESC,
                        "data-desc": true,
                            "将在插件目录下新建插件目录，并写入 README 与 manifest 脚手架（dev 为项目 extensions/，正式版为用户插件目录）。"
                        }
                        div { class: API_MODAL_FIELD,
                            input {
                                class: API_MODAL_INPUT,
                                r#type: "text",
                                placeholder: "插件名称，例如 my-plugin",
                                value: "{create_plugin_name()}",
                                oninput: move |e| {
                                    create_plugin_name.set(e.value());
                                    create_plugin_error.set(None);
                                },
                                onkeydown: move |e| {
                                    if e.key() == Key::Enter {
                                        let name = create_plugin_name();
                                        match super::files::fs_scaffold_extension_plugin(&name) {
                                            Ok(path) => {
                                                create_plugin_open.set(false);
                                                create_plugin_error.set(None);
                                                apply_created_extension_plugin(
                                                    path,
                                                    fs_root_path,
                                                    fs_expanded,
                                                    fs_children_cache,
                                                    fs_selected_path,
                                                    toast,
                                                    active_tab,
                                                    fs_section_open,
                                                );
                                            }
                                            Err(err) => create_plugin_error.set(Some(err)),
                                        }
                                    }
                                },
                            }
                            p { class: API_MODAL_HELP, "留空则使用默认名 my-plugin。" }
                        }
                        if let Some(err) = create_plugin_error() {
                            p { class: API_MODAL_DESC, "data-desc": true, style: "color: var(--danger-color, #b91c1c);", "{err}" }
                        }
                        div { class: API_MODAL_ACTIONS,
                            button {
                                r#type: "button",
                                class: "{ROLE_BTN} {CHAT_TOOLBAR_PILL} {ROLE_BTN_SECONDARY}",
                                onclick: move |_| {
                                    create_plugin_open.set(false);
                                    create_plugin_error.set(None);
                                },
                                "取消"
                            }
                            button {
                                r#type: "button",
                                class: "{ROLE_BTN} {CHAT_SEND_READY}",
                                onclick: move |_| {
                                    let name = create_plugin_name();
                                    match super::files::fs_scaffold_extension_plugin(&name) {
                                        Ok(path) => {
                                            create_plugin_open.set(false);
                                            create_plugin_error.set(None);
                                            apply_created_extension_plugin(
                                                path,
                                                fs_root_path,
                                                fs_expanded,
                                                fs_children_cache,
                                                fs_selected_path,
                                                toast,
                                                active_tab,
                                                fs_section_open,
                                            );
                                        }
                                        Err(err) => create_plugin_error.set(Some(err)),
                                    }
                                },
                                "创建"
                            }
                        }
                    }
                }
            }

            if create_app_open() {
                div {
                    class: "{API_MODAL_BACKDROP} {DELETE_ROLE_MODAL_BACKDROP}",
                    onclick: move |_| {
                        create_app_open.set(false);
                        create_app_error.set(None);
                    },
                    div {
                        class: API_MODAL,
                        onclick: move |evt| evt.stop_propagation(),
                        h2 { class: API_MODAL_TITLE, "创建应用" }
                        p { class: API_MODAL_DESC,
                        "data-desc": true,
                            "将在工作区 applications/ 下新建应用目录，创建后自动打开为当前项目。"
                        }
                        div { class: API_MODAL_FIELD,
                            input {
                                class: API_MODAL_INPUT,
                                r#type: "text",
                                placeholder: "应用名称，例如 my-app",
                                value: "{create_app_name()}",
                                oninput: move |e| {
                                    create_app_name.set(e.value());
                                    create_app_error.set(None);
                                },
                                onkeydown: move |e| {
                                    if e.key() == Key::Enter {
                                        let name = create_app_name();
                                        match super::files::fs_scaffold_local_application(&name) {
                                            Ok(path) => {
                                                create_app_open.set(false);
                                                create_app_error.set(None);
                                                apply_created_local_application(
                                                    path,
                                                    fs_root_path,
                                                    fs_expanded,
                                                    fs_children_cache,
                                                    fs_selected_path,
                                                    fs_create_mode,
                                                    fs_create_name,
                                                    fs_create_parent,

                                                    recent_project_dirs,
                                                    active_tab,
                                                    center_tabs,
                                                    active_center_id,
                                                    fs_section_open,
                                                    toast,
                                                    plugin_refresh_tick,
                                                );
                                            }
                                            Err(err) => create_app_error.set(Some(err)),
                                        }
                                    }
                                },
                            }
                        }
                        if let Some(err) = create_app_error() {
                            p { class: API_MODAL_DESC, "data-desc": true, style: "color: var(--danger-color, #b91c1c);", "{err}" }
                        }
                        div { class: API_MODAL_ACTIONS,
                            button {
                                r#type: "button",
                                class: "{ROLE_BTN} {CHAT_TOOLBAR_PILL} {ROLE_BTN_SECONDARY}",
                                onclick: move |_| {
                                    create_app_open.set(false);
                                    create_app_error.set(None);
                                },
                                "取消"
                            }
                            button {
                                r#type: "button",
                                class: "{ROLE_BTN} {CHAT_SEND_READY}",
                                onclick: move |_| {
                                    let name = create_app_name();
                                    match super::files::fs_scaffold_local_application(&name) {
                                        Ok(path) => {
                                            create_app_open.set(false);
                                            create_app_error.set(None);
                                            apply_created_local_application(
                                                path,
                                                fs_root_path,
                                                fs_expanded,
                                                fs_children_cache,
                                                fs_selected_path,
                                                fs_create_mode,
                                                fs_create_name,
                                                fs_create_parent,

                                                recent_project_dirs,
                                                active_tab,
                                                center_tabs,
                                                active_center_id,
                                                fs_section_open,
                                                toast,
                                                plugin_refresh_tick,
                                            );
                                        }
                                        Err(err) => create_app_error.set(Some(err)),
                                    }
                                },
                                "创建"
                            }
                        }
                    }
                }
            }

            if let Some(ctx) = center_tabs_ctx_menu() {
                {
                    let menu_style = format!("left: {:.0}px; top: {:.0}px;", ctx.x, ctx.y);
                    let target_id = ctx.tab_id.clone();
                    let target_tab = target_id.as_ref().and_then(|id| {
                        center_tabs().into_iter().find(|t| t.id == *id)
                    });
                    let target_path = target_tab
                        .as_ref()
                        .and_then(|t| center_tab_display_path(&t.kind).map(str::to_string));
                    let can_close_right = target_id.as_ref().is_some_and(|id| {
                        center_tabs()
                            .iter()
                            .position(|t| t.id == *id)
                            .is_some_and(|i| i + 1 < center_tabs().len())
                    });
                    let has_others = target_id
                        .as_ref()
                        .is_some_and(|id| center_tabs().iter().any(|t| t.id != *id));
                    let has_saved = center_tabs()
                        .iter()
                        .any(|t| !center_tab_is_dirty(t, &fs_dirty()));
                    let reveal_label = super::files::fs_reveal_label();
                    let root_now = fs_root_path();
                    let quick_only = ctx.quick_only;
                    rsx! {
                        div {
                            class: CTX_BACKDROP,
                            onclick: move |_| center_tabs_ctx_menu.set(None),
                            oncontextmenu: move |evt| {
                                evt.prevent_default();
                                center_tabs_ctx_menu.set(None);
                            },
                        }
                        div {
                            class: "{CTX_MENU} min-w-[14.5rem]",
                            role: "menu",
                            style: "{menu_style}",
                            onclick: move |evt| evt.stop_propagation(),

                            if !quick_only {
                            if let Some(tid) = target_id.clone() {
                                button {
                                    r#type: "button",
                                    class: CTX_ITEM,
                                    role: "menuitem",
                                    onclick: {
                                        let tid = tid.clone();
                                        move |_| {
                                            center_tabs_ctx_menu.set(None);
                                            let removed = center_tabs.with_mut(|tabs| {
                                                active_center_id.with_mut(|active| {
                                                    center_close_tab(tabs, active, &tid)
                                                        .into_iter()
                                                        .collect::<Vec<_>>()
                                                })
                                            });
                                            center_apply_closed_tabs_side_effects(
                                                &removed,
                                                selected_skill_key,
                                                selected_plugin_key,
                                                fs_drafts,
                                                fs_baselines,
                                                fs_dirty,
                                                fs_load_errors,
                                                fs_save_notice,
                                            );
                                        }
                                    },
                                    span { class: crate::shell::style::CENTER_TAB_CTX_LABEL, "关闭" }
                                    span { class: crate::shell::style::CENTER_TAB_CTX_KBD, "⌘W" }
                                }
                                button {
                                    r#type: "button",
                                    class: CTX_ITEM,
                                    role: "menuitem",
                                    disabled: !has_others,
                                    onclick: {
                                        let tid = tid.clone();
                                        move |_| {
                                            center_tabs_ctx_menu.set(None);
                                            let removed = center_tabs.with_mut(|tabs| {
                                                active_center_id.with_mut(|active| {
                                                    center_close_others(tabs, active, &tid)
                                                })
                                            });
                                            center_apply_closed_tabs_side_effects(
                                                &removed,
                                                selected_skill_key,
                                                selected_plugin_key,
                                                fs_drafts,
                                                fs_baselines,
                                                fs_dirty,
                                                fs_load_errors,
                                                fs_save_notice,
                                            );
                                        }
                                    },
                                    span { class: crate::shell::style::CENTER_TAB_CTX_LABEL, "关闭其他" }
                                    span { class: crate::shell::style::CENTER_TAB_CTX_KBD, "⌥⌘T" }
                                }
                                button {
                                    r#type: "button",
                                    class: CTX_ITEM,
                                    role: "menuitem",
                                    disabled: !can_close_right,
                                    onclick: {
                                        let tid = tid.clone();
                                        move |_| {
                                            center_tabs_ctx_menu.set(None);
                                            let removed = center_tabs.with_mut(|tabs| {
                                                active_center_id.with_mut(|active| {
                                                    center_close_to_the_right(tabs, active, &tid)
                                                })
                                            });
                                            center_apply_closed_tabs_side_effects(
                                                &removed,
                                                selected_skill_key,
                                                selected_plugin_key,
                                                fs_drafts,
                                                fs_baselines,
                                                fs_dirty,
                                                fs_load_errors,
                                                fs_save_notice,
                                            );
                                        }
                                    },
                                    span { class: crate::shell::style::CENTER_TAB_CTX_LABEL, "关闭右侧标签页" }
                                }
                                button {
                                    r#type: "button",
                                    class: CTX_ITEM,
                                    role: "menuitem",
                                    disabled: !has_saved,
                                    onclick: move |_| {
                                        center_tabs_ctx_menu.set(None);
                                        let dirty_now = fs_dirty();
                                        let removed = center_tabs.with_mut(|tabs| {
                                            active_center_id.with_mut(|active| {
                                                center_close_saved(tabs, active, &dirty_now)
                                            })
                                        });
                                        center_apply_closed_tabs_side_effects(
                                            &removed,
                                            selected_skill_key,
                                            selected_plugin_key,
                                            fs_drafts,
                                            fs_baselines,
                                            fs_dirty,
                                            fs_load_errors,
                                            fs_save_notice,
                                        );
                                    },
                                    span { class: crate::shell::style::CENTER_TAB_CTX_LABEL, "关闭已保存" }
                                }
                                button {
                                    r#type: "button",
                                    class: CTX_ITEM,
                                    role: "menuitem",
                                    onclick: move |_| {
                                        center_tabs_ctx_menu.set(None);
                                        let removed = center_tabs.with_mut(|tabs| {
                                            active_center_id.with_mut(|active| {
                                                center_close_all(tabs, active)
                                            })
                                        });
                                        center_apply_closed_tabs_side_effects(
                                            &removed,
                                            selected_skill_key,
                                            selected_plugin_key,
                                            fs_drafts,
                                            fs_baselines,
                                            fs_dirty,
                                            fs_load_errors,
                                            fs_save_notice,
                                        );
                                    },
                                    span { class: crate::shell::style::CENTER_TAB_CTX_LABEL, "全部关闭" }
                                }

                                if let Some(path) = target_path.clone() {
                                    div { class: FS_CTX_SEP, role: "separator" }
                                    button {
                                        r#type: "button",
                                        class: CTX_ITEM,
                                        role: "menuitem",
                                        onclick: {
                                            let path = path.clone();
                                            move |_| {
                                                center_tabs_ctx_menu.set(None);
                                                match super::files::fs_clipboard_set_text(&path) {
                                                    Ok(()) => toast.success("已复制路径"),
                                                    Err(e) => toast.error(e),
                                                }
                                            }
                                        },
                                        span { class: crate::shell::style::CENTER_TAB_CTX_LABEL, "复制路径" }
                                        span { class: crate::shell::style::CENTER_TAB_CTX_KBD, "⌥⌘C" }
                                    }
                                    button {
                                        r#type: "button",
                                        class: CTX_ITEM,
                                        role: "menuitem",
                                        onclick: {
                                            let path = path.clone();
                                            let root = root_now.clone();
                                            move |_| {
                                                center_tabs_ctx_menu.set(None);
                                                let rel = super::files::fs_relative_to_root(&root, &path);
                                                match super::files::fs_clipboard_set_text(&rel) {
                                                    Ok(()) => toast.success("已复制相对路径"),
                                                    Err(e) => toast.error(e),
                                                }
                                            }
                                        },
                                        span { class: crate::shell::style::CENTER_TAB_CTX_LABEL, "复制相对路径" }
                                        span { class: crate::shell::style::CENTER_TAB_CTX_KBD, "⌥⇧⌘C" }
                                    }

                                    div { class: FS_CTX_SEP, role: "separator" }
                                    button {
                                        r#type: "button",
                                        class: CTX_ITEM,
                                        role: "menuitem",
                                        onclick: {
                                            let path = path.clone();
                                            move |_| {
                                                center_tabs_ctx_menu.set(None);
                                                match super::files::fs_open_in_default_app(&path) {
                                                    Ok(()) => {}
                                                    Err(e) => toast.error(e),
                                                }
                                            }
                                        },
                                        "用系统默认应用打开"
                                    }
                                    button {
                                        r#type: "button",
                                        class: CTX_ITEM,
                                        role: "menuitem",
                                        onclick: {
                                            let path = path.clone();
                                            move |_| {
                                                center_tabs_ctx_menu.set(None);
                                                if pending_has_path(&chat_pending(), &path) {
                                                    show_chat.set(true);
                                                    return;
                                                }
                                                let id = chat_attachment_seq();
                                                chat_attachment_seq.set(id + 1);
                                                let att = attachment_from_path(id, path.clone());
                                                push_composer_attachment(
                                                    COMPOSER_ROOT_MAIN,
                                                    chat_pending,
                                                    chat_can_send,
                                                    att,
                                                );
                                                show_chat.set(true);
                                            }
                                        },
                                        "添加到聊天"
                                    }

                                    div { class: FS_CTX_SEP, role: "separator" }
                                    button {
                                        r#type: "button",
                                        class: CTX_ITEM,
                                        role: "menuitem",
                                        onclick: {
                                            let path = path.clone();
                                            move |_| {
                                                center_tabs_ctx_menu.set(None);
                                                match super::files::fs_reveal_in_os(&path) {
                                                    Ok(()) => {}
                                                    Err(e) => toast.error(e),
                                                }
                                            }
                                        },
                                        "{reveal_label}"
                                    }
                                    button {
                                        r#type: "button",
                                        class: CTX_ITEM,
                                        role: "menuitem",
                                        onclick: {
                                            let path = path.clone();
                                            move |_| {
                                                center_tabs_ctx_menu.set(None);
                                                let _ = reveal_and_select_workspace_file(
                                                    &path,
                                                    show_sidebar,
                                                    sidebar_shutting_down,
                                                    show_center,
                                                    center_shutting_down,
                                                    active_tab,
                                                    fs_section_open,
                                                    fs_root_path,
                                                    fs_expanded,
                                                    fs_children_cache,
                                                    fs_selected_path,
                                                    fs_save_notice,
                                                );
                                            }
                                        },
                                        "在资源管理器视图中显示"
                                    }
                                }

                                div { class: FS_CTX_SEP, role: "separator" }
                            }
                            }

                            div { class: FS_CTX_SEP, role: "separator" }
                            button {
                                r#type: "button",
                                class: CTX_ITEM,
                                role: "menuitem",
                                onclick: move |_| {
                                    center_tabs_ctx_menu.set(None);
                                    run_tab_strip_action(super::browser::TabStripMenuAction::OpenBrowser);
                                },
                                Icon { icon: LdGlobe, width: 14, height: 14, fill: "currentColor", class: CHAT_HEADER_ICON }
                                "打开 Pusa 浏览器"
                            }
                            button {
                                r#type: "button",
                                class: CTX_ITEM,
                                role: "menuitem",
                                onclick: move |_| {
                                    center_tabs_ctx_menu.set(None);
                                    run_tab_strip_action(super::browser::TabStripMenuAction::ShowSearchBar);
                                },
                                Icon { icon: LdSearch, width: 14, height: 14, fill: "currentColor", class: CHAT_HEADER_ICON }
                                "显示搜索栏"
                            }
                            button {
                                r#type: "button",
                                class: CTX_ITEM,
                                role: "menuitem",
                                disabled: target_path.is_none(),
                                onclick: move |_| {
                                    center_tabs_ctx_menu.set(None);
                                    run_tab_strip_action(super::browser::TabStripMenuAction::EditFile);
                                },
                                Icon { icon: LdPencil, width: 14, height: 14, fill: "currentColor", class: CHAT_HEADER_ICON }
                                "编辑文件"
                            }
                            button {
                                r#type: "button",
                                class: CTX_ITEM,
                                role: "menuitem",
                                disabled: target_path.is_none(),
                                onclick: move |_| {
                                    center_tabs_ctx_menu.set(None);
                                    run_tab_strip_action(super::browser::TabStripMenuAction::PreviewFile);
                                },
                                Icon { icon: LdEye, width: 14, height: 14, fill: "currentColor", class: CHAT_HEADER_ICON }
                                "预览文件"
                            }
                        }
                    }
                }
            }

            if let Some(ctx) = chat_history_ctx_menu() {
                {
                    let target_id = ctx.conversation_id.clone();
                    // 菜单锚在指针左侧，避免贴右缘被裁切（right 边对齐 clientX）。
                    let menu_style = format!(
                        "right: calc(100vw - {:.0}px); top: {:.0}px; left: auto;",
                        ctx.x, ctx.y
                    );
                    rsx! {
                        div {
                            class: CTX_BACKDROP,
                            onclick: move |_| chat_history_ctx_menu.set(None),
                            oncontextmenu: move |evt| {
                                evt.prevent_default();
                                chat_history_ctx_menu.set(None);
                            },
                        }
                        div {
                            class: CTX_MENU,
                            role: "menu",
                            style: "{menu_style}",
                            onclick: move |evt| evt.stop_propagation(),
                            button {
                                r#type: "button",
                                class: CTX_ITEM,
                                role: "menuitem",
                                disabled: chat_busy(),
                                onclick: {
                                    let target_id = target_id.clone();
                                    move |_| {
                                        chat_history_ctx_menu.set(None);
                                        if chat_busy() {
                                            return;
                                        }
                                        let draft = conversations()
                                            .iter()
                                            .find(|item| item.id == target_id)
                                            .and_then(|item| visible_conversation_title(&item.title))
                                            .unwrap_or_default();
                                        if chat_history_width() < AC_CHAT_HISTORY_MIN_WIDTH_PX {
                                            chat_history_width.set(AC_CHAT_HISTORY_DEFAULT_WIDTH_PX);
                                        }
                                        chat_history_open.set(true);
                                        chat_title_editing.set(true);
                                        chat_title_editing_id.set(Some(target_id.clone()));
                                        chat_title_draft.set(draft);
                                    }
                                },
                                Icon {
                                    icon: LdPencil,
                                    width: 14,
                                    height: 14,
                                    fill: "currentColor",
                                    class: CHAT_HEADER_ICON,
                                }
                                "编辑名称"
                            }
                            button {
                                r#type: "button",
                                class: CTX_ITEM_DANGER,
                                role: "menuitem",
                                disabled: false,
                                onclick: move |_| {
                                    chat_history_ctx_menu.set(None);
                                    spawn_delete_conversation_and_refresh(
                                        target_id.clone(),
                                        conversations,
                                        active_conversation_id,
                                        chat_messages,
                                        chat_scroll_bottom_request,
                                        chat_title_editing,
                                        chat_title_editing_id,
                                        chat_title_draft,
                                        chat_history_error,
                                        chat_messages_cache,
                                        chat_live_turns,
                                        chat_busy,
                                        abort_stream_controllers_for.clone(),
                                    );
                                },
                                Icon {
                                    icon: LdTrash2,
                                    width: 14,
                                    height: 14,
                                    fill: "currentColor",
                                    class: CHAT_HEADER_ICON,
                                }
                                "删除对话"
                            }
                        }
                    }
                }
            }

            if let Some((pending_rid, pending_name)) = delete_role_confirm() {
                div {
                    class: "{API_MODAL_BACKDROP} {DELETE_ROLE_MODAL_BACKDROP}",
                    onclick: move |_| delete_role_confirm.set(None),
                    div {
                        class: API_MODAL,
                        onclick: move |evt| evt.stop_propagation(),
                        h2 { class: API_MODAL_TITLE, "删除角色" }
                        p { class: API_MODAL_DESC,
                        "data-desc": true,
                            "确定删除角色「"
                            "{pending_name}"
                            "」？此操作不可恢复。"
                        }
                        div { class: API_MODAL_ACTIONS,
                            button {
                                r#type: "button",
                                class: "{ROLE_BTN} {CHAT_TOOLBAR_PILL} {ROLE_BTN_SECONDARY}",
                                onclick: move |_| delete_role_confirm.set(None),
                                "取消"
                            }
                            button {
                                r#type: "button",
                                class: "{ROLE_BTN} {CHAT_SEND_READY}",
                                onclick: move |_| {
                                    delete_role_confirm.set(None);
                                    role_loading.set(true);
                                    spawn(async move {
                                        match delete_role(pending_rid).await {
                                            Ok(()) => {
                                                match load_roles().await {
                                                    Ok(roles) => {
                                                        role_list.set(roles.clone());
                                                        role_error.set(None);
                                                        if let Some(eid) = editing_role_id() {
                                                            if !roles.iter().any(|r| r.id == eid) {
                                                                if let Some(r) = roles
                                                                    .iter()
                                                                    .find(|r| r.is_active)
                                                                    .or(roles.first())
                                                                {
                                                                    editing_role_id.set(Some(r.id));
                                                                    editing_role_name.set(r.name.clone());
                                                                    persona_prompt.set(r.system_prompt.clone());
                                                                    persona_textarea_epoch.with_mut(|x| *x += 1);
                                                                } else {
                                                                    editing_role_id.set(None);
                                                                }
                                                            }
                                                        }
                                                    }
                                                    Err(e) => role_error.set(Some(e.to_string())),
                                                }
                                            }
                                            Err(e) => role_error.set(Some(e.to_string())),
                                        }
                                        role_loading.set(false);
                                    });
                                },
                                "删除"
                            }
                        }
                    }
                }
            }

            OpenAiSetupModal {
                modal_visible: show_llm_modal,
                api_key: llm_modal_api_key,
                base: llm_modal_base,
                llm_server_openai,
            }

            // 编辑器里框选文字后右键：菜单由这一层弹出，正文点「加入对话」时才从草稿切出。
            {
                #[cfg(all(feature = "native", not(target_arch = "wasm32")))]
                {
                    rsx! {
                        super::files::EditorSelectionBridge {
                            drafts: fs_drafts,
                            on_add_selection: move |sel: super::files::EditorSelectionPayload| {
                                let id = chat_attachment_seq();
                                chat_attachment_seq.set(id + 1);
                                let att = crate::chat::attachment_from_editor_selection(
                                    id,
                                    sel.path,
                                    sel.text,
                                    sel.start_line,
                                    sel.end_line,
                                );
                                push_composer_attachment(
                                    COMPOSER_ROOT_MAIN,
                                    chat_pending,
                                    chat_can_send,
                                    att,
                                );
                                show_chat.set(true);
                            },
                        }
                    }
                }
                #[cfg(not(all(feature = "native", not(target_arch = "wasm32"))))]
                {
                    rsx! {}
                }
            }
        }
    }
}
