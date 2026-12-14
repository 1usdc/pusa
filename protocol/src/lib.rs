//! JSON / SSE 负载类型：Web、Desktop（protocol）、Server、Shared 共用。

use serde::{Deserialize, Serialize};

/// 单条对话消息（请求体内）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageDto {
    pub role: String,
    pub content: String,
    /// 可选图片（`data:image/...;base64,...`），供视觉模型走多模态 content。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
}

/// 普通聊天 Agent 工具循环缺省最大步数。
pub const DEFAULT_CHAT_MAX_AGENT_STEPS: u32 = 200;

/// 聊天栏 Agent 工作模式（与 UI 工具条 Agent / Ask / Plan / Debug / Multitask / Endless 对齐）。
///
/// - [`ChatTurnMode::Agent`]：单通道工具循环（默认）。
/// - [`ChatTurnMode::Ask`]：问答，不跑工具循环（`disable_tools`）。
/// - [`ChatTurnMode::Multitask`]：父 Agent 可 `spawn_subagent` 并行拆任务；后续发送不排队。
/// - [`ChatTurnMode::Endless`]：持续工具循环，不因阶段性回答或步数上限自行结束；用户停止才收尾。
/// - 其余变体先占位，执行层暂与 Agent 相同。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChatTurnMode {
    #[default]
    Agent,
    Plan,
    Debug,
    Multitask,
    Ask,
    Endless,
}

impl ChatTurnMode {
    pub const fn is_multitask(self) -> bool {
        matches!(self, Self::Multitask)
    }

    pub const fn is_ask(self) -> bool {
        matches!(self, Self::Ask)
    }

    pub const fn is_endless(self) -> bool {
        matches!(self, Self::Endless)
    }

    /// Ask 模式不使用工具；其余模式走 Agent 工具循环。
    pub const fn allows_tools(self) -> bool {
        !self.is_ask()
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Plan => "plan",
            Self::Debug => "debug",
            Self::Multitask => "multitask",
            Self::Ask => "ask",
            Self::Endless => "endless",
        }
    }

    pub fn parse_persist(raw: &str) -> Option<Self> {
        match raw.trim() {
            "agent" => Some(Self::Agent),
            "plan" => Some(Self::Plan),
            "debug" => Some(Self::Debug),
            "multitask" => Some(Self::Multitask),
            "ask" => Some(Self::Ask),
            "endless" => Some(Self::Endless),
            _ => None,
        }
    }
}

/// 插件暴露给 Agent 的 MCP 工具描述。
/// `endpoint` / `plugin_id` / `tool` 仅用于服务端 core 内部调用，客户端不可信。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMcpToolDto {
    /// 传给模型的函数名，形如 `mcp__factory-erp-ai__panelize`。
    pub name: String,
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: serde_json::Value,
    pub plugin_id: String,
    pub endpoint: String,
    /// 插件 MCP 服务里的真实工具名。
    pub tool: String,
}

/// 本轮可用的 MCP 工具上下文。服务端覆盖客户端传值，用户身份由会话解析。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChatMcpContext {
    pub user: String,
    #[serde(default)]
    pub tools: Vec<ChatMcpToolDto>,
    /// 当前预览的插件 id；仅用于提示模型优先使用该插件的工具，由服务端校验后填充。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_plugin_id: Option<String>,
}

/// 客户端发起一轮补全（可附带历史与系统提示）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatTurnRequest {
    /// 会话 ID，默认 `default`。
    #[serde(default)]
    pub conversation_id: Option<String>,
    pub messages: Vec<ChatMessageDto>,
    #[serde(default)]
    pub system: Option<String>,
    /// LLM 模型 ID（必填，由前端选择后传入）。
    pub model: String,
    /// Agent 工具循环最大步数；缺省为 [`DEFAULT_CHAT_MAX_AGENT_STEPS`]（普通聊天）。自动化策略等可传更大值；Endless 模式忽略该值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_agent_steps: Option<u32>,
    /// 工作模式；缺省 [`ChatTurnMode::Agent`]。旧客户端不传此字段。
    #[serde(default)]
    pub mode: ChatTurnMode,
    /// Ask 模式为 true：不进入工具循环。旧 core 可忽略未知字段。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disable_tools: bool,
    /// 集成终端回滚缓冲区尾部（原始 PTY 文本，可能含 ANSI）。
    /// 仅供 `read_terminal_error` 工具使用；桌面端终端面板有输出时 UI 每轮都会附带，
    /// 为 `None` 时 core 不向模型暴露该工具。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal_scrollback: Option<String>,
    /// 服务端策略禁用的工具名（如无沙箱部署时禁用 `exec_bash`）。
    /// 服务端会以自身策略覆盖客户端传值，客户端无法借此重新开启。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_tools: Option<Vec<String>>,
    /// 服务端发现的插件 MCP 工具；客户端传值会被服务器覆盖，不能自行注入工具。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<ChatMcpContext>,
    /// 当前正在预览的插件 id。只是提示，服务端校验后才生效。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_plugin_id: Option<String>,
    /// 客户端幂等键：同一 `(conversation_id, client_turn_id)` 只允许创建一条 run。
    /// 重试同一轮时带上同一个值，core 会拒绝重复建 run 并回 `TurnRejected{duplicate_turn}`。
    /// 缺省为 `None`（旧客户端不传，按「不做幂等」处理）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_turn_id: Option<String>,
    /// Host 提供集成终端：为 true 时 core 把 `exec_bash` 委托给 UI 终端执行
    /// （经 `SseEvent::TerminalExec` + `pusa_runtime_terminal_result` 回传），
    /// 命令在用户可见的终端面板里真实运行。桌面端置 true，Web/服务端保持 false。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub terminal_host: bool,
}

/// 会话列表中的摘要。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationSummaryDto {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub message_count: i64,
    pub last_message_preview: String,
}

/// PUT `/v1/chat/conversations/:id/title` 正文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationTitleBody {
    pub title: String,
}

/// 已持久化的聊天消息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredChatMessageDto {
    pub id: i64,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_run_id: Option<i64>,
}

/// Agent 运行详情。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentRunDetailDto {
    pub id: i64,
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_message_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant_message_id: Option<i64>,
    pub status: String,
    pub model: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_duration_ms: Option<i64>,
    pub steps: Vec<AgentRunStepDetailDto>,
}

/// 单次模型调用的 token 用量，全部取自上游响应的 `usage` 字段（真值，不估算）。
///
/// 细节字段按厂商能力可选：OpenAI 形代理缺 `prompt_tokens_details` /
/// `completion_tokens_details` 时为 `None`，UI 据此隐藏对应占比，而不是当作 0。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsageDto {
    /// 输入总量：OpenAI `prompt_tokens`；Anthropic `input_tokens` + 缓存两类。
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// 命中上下文缓存的输入 token（OpenAI `cached_tokens`；Anthropic `cache_read_input_tokens`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input_tokens: Option<i64>,
    /// 思考/推理输出 token（OpenAI `reasoning_tokens`；Anthropic 不单独上报，故为 `None`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_output_tokens: Option<i64>,
}

impl TokenUsageDto {
    /// 把另一个样本按字段取较大值合并。
    ///
    /// 同一次调用里 `usage` 可能出现在多帧且为累计语义（部分代理每帧都带），
    /// 相加会翻倍，因此统一用 max 合并。
    pub fn merge_max(&mut self, other: &TokenUsageDto) {
        self.input_tokens = self.input_tokens.max(other.input_tokens);
        self.output_tokens = self.output_tokens.max(other.output_tokens);
        self.cached_input_tokens = max_opt(self.cached_input_tokens, other.cached_input_tokens);
        self.reasoning_output_tokens =
            max_opt(self.reasoning_output_tokens, other.reasoning_output_tokens);
    }

    /// 输入与输出都是 0（上游没回 usage）时视为无数据，UI 不显示。
    pub fn is_empty(&self) -> bool {
        self.input_tokens == 0 && self.output_tokens == 0
    }
}

fn max_opt(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (x, y) => x.or(y),
    }
}

/// 单轮 Agent 循环详情。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentRunStepDetailDto {
    pub id: i64,
    pub index: usize,
    pub phase: String,
    pub model_output: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    /// 墙钟总耗时（CPU + IO + 阻塞）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
    /// 模型推理 / 流式生成耗时（含工具结果摘要的 LLM 调用）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_ms: Option<i64>,
    /// 工具执行耗时（文件/终端/网络等，并行时取墙钟）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub io_ms: Option<i64>,
    /// 调度间隙、锁等待等剩余阻塞耗时。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_ms: Option<i64>,
    /// 本步模型调用的 token 用量（核心从上游 `usage` 原样回传）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsageDto>,
    pub tools: Vec<AgentToolCallDetailDto>,
}

/// 单个工具调用详情。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentToolCallDetailDto {
    pub id: i64,
    pub tool_call_id: String,
    pub name: String,
    pub args: String,
    pub result: String,
    pub summary: String,
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
}

/// 自动拆分子任务的执行状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SubtaskStatus {
    /// 还没开始。
    #[default]
    Pending,
    /// 正在执行。
    Running,
    /// 已完成（UI 上文字划掉并变灰）。
    Done,
    /// 执行失败/中断。
    Failed,
}

/// 一条自动拆分出来的子任务。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtaskDto {
    /// 0 起的序号，与 `SubtaskUpdate` 对应。
    pub index: usize,
    /// 子任务描述（一句话，来自拆分模型）。
    pub text: String,
    #[serde(default)]
    pub status: SubtaskStatus,
}

/// Agent 单次运行的状态。落库为 `agent_runs.status` 的文本值。
///
/// 状态机（只允许下列迁移，其它一律拒绝）：
/// ```text
/// queued  -> running | cancelled
/// running -> completed | error | cancelled | interrupted
/// 其余终态 -> 无（终态不可再迁移）
/// ```
/// 兼容说明：历史库里失败态写作 `error`，因此 [`Self::Failed`] 的文本值仍是 `error`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRunStatus {
    /// 已创建 run（已写入 user 消息），正在抢占会话互斥。
    Queued,
    /// 已抢到会话互斥，Agent 循环执行中。
    Running,
    Completed,
    /// 失败（历史值 `error`）。
    Failed,
    /// 主动取消（用户停止 / 上层取消）。
    Cancelled,
    /// 进程崩溃或心跳超时后被回收。
    Interrupted,
}

impl AgentRunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "error",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }

    /// 解析落库文本；未知值按 [`Self::Failed`] 处理（宁可视为异常结束，也不当成进行中）。
    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "queued" => Self::Queued,
            "running" => Self::Running,
            "completed" => Self::Completed,
            "cancelled" => Self::Cancelled,
            "interrupted" => Self::Interrupted,
            _ => Self::Failed,
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Cancelled | Self::Interrupted
        )
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match self {
            Self::Queued => matches!(next, Self::Running | Self::Cancelled),
            Self::Running => matches!(
                next,
                Self::Completed | Self::Failed | Self::Cancelled | Self::Interrupted
            ),
            _ => false,
        }
    }
}

/// 一条带序号的事件帧：`seq` 在会话内单调递增，用于断线续传与事件日志对齐。
///
/// 线上格式 = [`SseEvent`] 的 JSON 对象再并入一个 `"seq"` 字段；旧客户端解析时
/// 未知字段会被忽略，因此向后兼容。
#[derive(Debug, Clone, PartialEq)]
pub struct SseFrame {
    pub seq: u64,
    pub event: SseEvent,
}

impl SseFrame {
    pub fn new(seq: u64, event: SseEvent) -> Self {
        Self { seq, event }
    }

    /// 序列化为「事件对象 + seq」的 JSON 值。
    pub fn to_json_value(&self) -> serde_json::Value {
        let mut value = serde_json::to_value(&self.event).unwrap_or(serde_json::Value::Null);
        if let serde_json::Value::Object(map) = &mut value {
            map.insert("seq".to_string(), serde_json::Value::from(self.seq));
        }
        value
    }

    /// 从「事件对象 + seq」的 JSON 值还原；缺 `seq` 时按 0 处理（兼容旧事件）。
    pub fn from_json_value(value: serde_json::Value) -> Option<Self> {
        let seq = value.get("seq").and_then(|v| v.as_u64()).unwrap_or(0);
        let event = serde_json::from_value::<SseEvent>(value).ok()?;
        Some(Self { seq, event })
    }
}

/// 会话事件日志中的一条（`conversation_events` 的行）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationEventDto {
    pub conversation_id: String,
    pub seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<i64>,
    /// 事件类型，等于 [`SseEvent`] 的 `type` 标签（如 `answer_delta`）。
    pub kind: String,
    /// 完整事件 JSON（含 `seq`），可直接交给客户端当 SSE 帧消费。
    pub payload: String,
    pub created_at: i64,
}

/// 会话当前占用的 run 摘要（用于重连或「先到先得」判断）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveAgentRunDto {
    pub run_id: i64,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heartbeat_at: Option<i64>,
}

/// SSE `data:` 行 JSON（与 UI 事件一一对应）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SseEvent {
    AgentStepStart {
        index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step_id: Option<i64>,
    },
    AgentThinking {
        index: usize,
    },
    AgentObserving {
        index: usize,
    },
    AgentStepDone {
        index: usize,
        #[serde(default)]
        model_output: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_ms: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cpu_ms: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        io_ms: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        block_ms: Option<i64>,
        /// 本步模型调用的 token 用量；上游没回 usage 时缺省。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usage: Option<TokenUsageDto>,
    },
    AgentFinalizing,
    /// 当前 Agent 步的模型输出增量（仅思考面板）。
    ThinkingDelta {
        step_index: usize,
        text: String,
    },
    /// 最终回复增量（主聊天气泡）。
    AnswerDelta {
        text: String,
    },
    /// 追加增量正文（兼容旧客户端；新实现请用 ThinkingDelta / AnswerDelta）。
    Delta {
        text: String,
    },
    ToolStart {
        id: String,
        name: String,
        #[serde(default)]
        args: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step_index: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool_db_id: Option<i64>,
    },
    ToolResult {
        id: String,
        summary: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_ms: Option<i64>,
    },
    TurnPersisted {
        conversation_id: String,
        user_message_id: i64,
        assistant_message_id: i64,
        agent_run_id: i64,
    },
    /// 长任务自动拆分的结果：一次下发全部子任务（初始均为 pending）。
    SubtaskPlan {
        tasks: Vec<SubtaskDto>,
    },
    /// 单条子任务的进度变更（running / done / failed）。
    SubtaskUpdate {
        index: usize,
        status: SubtaskStatus,
    },
    /// 心跳：模型长时间无输出时由服务端定时下发，只用于保活/判活。
    /// 客户端收到即视为链路活跃，可以直接忽略其内容。
    Heartbeat,
    Done,
    Error {
        message: String,
    },
    /// 本轮 run 正式开始：已创建 run、已抢到会话互斥、状态机进入 `running`。
    /// 客户端可据此把 `run_id` 绑定到当前气泡，用于后续取消 / 重连 / 对账。
    RunStarted {
        run_id: i64,
        conversation_id: String,
    },
    /// 本轮被取消（用户停止、会话互斥丢失或收到取消指令）。
    /// `reason` 是机器可读码：`user_cancel` / `conversation_busy` / `shutdown`。
    RunCancelled {
        run_id: i64,
        reason: String,
    },
    /// core 请求在宿主（UI 集成终端）里执行一条命令。
    /// 宿主执行完后必须调用 `pusa_runtime_terminal_result(id, exit_code, output)` 回传，
    /// 否则 core 在超时后回落到自己进程内执行。
    TerminalExec {
        /// 本轮内唯一的请求 id，回传时原样带回。
        id: i64,
        command: String,
        cwd: String,
        timeout_sec: u64,
        /// 发起该命令的工具调用 id（终端面板可用它做命名/去重）。
        #[serde(default)]
        tool_call_id: String,
    },
    /// 本轮未能进入执行：会话被别的 run 占用、重复提交或状态机拒绝。
    /// 客户端应拉一次消息/run 详情自愈，而不是继续等流。
    TurnRejected {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        run_id: Option<i64>,
        /// 机器可读原因：`conversation_busy` / `duplicate_turn` / `invalid_state`。
        reason: String,
        #[serde(default)]
        detail: String,
    },
}

impl SseEvent {
    /// 事件类型标签（与 serde 的 `type` 标签一致），用于事件日志的 `kind` 列。
    pub fn kind(&self) -> &'static str {
        match self {
            Self::AgentStepStart { .. } => "agent_step_start",
            Self::AgentThinking { .. } => "agent_thinking",
            Self::AgentObserving { .. } => "agent_observing",
            Self::AgentStepDone { .. } => "agent_step_done",
            Self::AgentFinalizing => "agent_finalizing",
            Self::ThinkingDelta { .. } => "thinking_delta",
            Self::AnswerDelta { .. } => "answer_delta",
            Self::Delta { .. } => "delta",
            Self::ToolStart { .. } => "tool_start",
            Self::ToolResult { .. } => "tool_result",
            Self::TurnPersisted { .. } => "turn_persisted",
            Self::SubtaskPlan { .. } => "subtask_plan",
            Self::SubtaskUpdate { .. } => "subtask_update",
            Self::Heartbeat => "heartbeat",
            Self::Done => "done",
            Self::Error { .. } => "error",
            Self::RunStarted { .. } => "run_started",
            Self::RunCancelled { .. } => "run_cancelled",
            Self::TurnRejected { .. } => "turn_rejected",
            Self::TerminalExec { .. } => "terminal_exec",
        }
    }
}

/// GET/PUT `/v1/persona` 正文。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonaBody {
    pub system_prompt: String,
}

/// POST `/v1/persona/polish` 请求体。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonaPolishRequest {
    pub system_prompt: String,
    /// LLM 模型 ID（必填，由前端选择后传入）。
    pub model: String,
}

/// POST `/v1/persona/polish` 响应体。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonaPolishResponse {
    pub system_prompt: String,
}

/// 智能 UI 中的可执行动作（启动项目 / 跑脚本等）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSmartUiActionDto {
    pub id: String,
    pub label: String,
    /// 在插件根目录执行的 shell 命令（如 `npm start`、`cargo run`）。
    pub command: String,
    #[serde(default)]
    pub description: Option<String>,
    /// 长驻进程（dev server 等）为 true：后台启动，不阻塞等待退出。
    #[serde(default)]
    pub detached: bool,
}

/// 插件目录内 `.pusa-smart-ui.json` / LLM 生成的可视化操作面板。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSmartUiDto {
    pub title: String,
    #[serde(default)]
    pub summary: String,
    pub actions: Vec<PluginSmartUiActionDto>,
    #[serde(default)]
    pub generated_at: Option<i64>,
}

/// 角色实体（多 persona）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleDto {
    pub id: i64,
    pub name: String,
    pub system_prompt: String,
    pub is_active: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// POST `/v1/roles` 正文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleCreateRequest {
    pub name: String,
    pub system_prompt: String,
}

/// PUT `/v1/roles/:id` 正文（部分更新）；删除角色另见 `DELETE /v1/roles/:id` 与 `POST /v1/roles/:id/delete`（后者供 Web 规避 405）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleUpdateRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
}

/// GET `/v1/about`：本机/部署信息（版本默认取自 `desktop/Cargo.toml`，可用 `VERSION_FILE` 覆盖）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AboutInfoDto {
    pub version: String,
    pub runtime_os: String,
    pub runtime_arch: String,
}

/// GET `/v1/system/server-ip`：当前部署服务器的公网 IP（由后端调 ip.sb 查询并缓存）。
///
/// 用于交易所 API 弹窗向用户提示"将该 IP 添加到对应 API 密钥的白名单"。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerIpDto {
    pub ip: String,
}

/// GET `/v1/llm/status`：服务端是否已配置 OpenAI（环境变量或数据库）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmStatusBody {
    pub server_openai_configured: bool,
}

/// 聊天模型选择器的一项。
///
/// 数据来自 OpenAI 兼容接口 `GET {base}/models`
///（形如 `{ "data": [ { "id": "gpt-5.4", ... } ] }`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatModelDto {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// `GET …/v1/models` 响应外壳。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatModelsResponse {
    #[serde(default)]
    pub data: Vec<ChatModelDto>,
}

/// LLM 密钥格式 / 厂商偏好。
///
/// - [`LlmApiProvider::Openai`]：`POST {base}/chat/completions`，`Authorization: Bearer`
/// - [`LlmApiProvider::Anthropic`]：经内置兼容网关转成 Anthropic Messages
///   （`POST {base}/messages`，`x-api-key` + `anthropic-version`）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LlmApiProvider {
    #[default]
    Openai,
    Anthropic,
}

impl LlmApiProvider {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "anthropic" => Self::Anthropic,
            _ => Self::Openai,
        }
    }

    /// OpenAI：`sk-…`；Anthropic：`sk-ant-…`。
    pub fn key_placeholder(self) -> &'static str {
        match self {
            Self::Openai => "sk-…",
            Self::Anthropic => "sk-ant-…",
        }
    }

    pub fn default_v1_base(self) -> &'static str {
        match self {
            Self::Openai => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com/v1",
        }
    }
}

/// 根据密钥前缀推断厂商；无法识别时回落 OpenAI。
pub fn infer_llm_provider_from_key(api_key: &str) -> LlmApiProvider {
    if api_key.trim().starts_with("sk-ant-") {
        LlmApiProvider::Anthropic
    } else {
        LlmApiProvider::Openai
    }
}

/// GET `/v1/llm/config`：当前 LLM 配置（来自服务端数据库；已登录用户可读回已存密钥）。
///
/// `prefer_custom_key` 用来持久化「设置弹窗 → 自定义 API Key」switch 的开关状态。
/// 单纯靠 `api_key` 与平台 token prefix 比对会出现死循环：用户关掉 switch 但 `api_key`
/// 仍是自定义值时，下次进入设置会再次被推断成「自定义」。新增此字段后，UI 的初始
/// switch 状态完全由本字段决定，与 `api_key` 的内容解耦。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfigDto {
    pub api_key_configured: bool,
    /// 已保存的 API Key；未配置时为空字符串。
    pub api_key: String,
    pub openai_v1_base: String,
    /// 设置弹窗 switch 状态：true=自定义模式，false=自动（平台分配）模式。
    /// 旧后端不返回此字段时按 `false`（默认自动模式）反序列化。
    #[serde(default)]
    pub prefer_custom_key: bool,
    /// 密钥格式偏好（OpenAI / Anthropic）。旧后端不返回时默认 OpenAI。
    #[serde(default)]
    pub provider: LlmApiProvider,
    /// 已保存的全部密钥组。旧后端不返回时为空。
    /// 对话默认走 `active_credential_id`；UI 可同时开启多组，并合并其模型列表。
    #[serde(default)]
    pub credentials: Vec<LlmCredentialDto>,
    /// 核心库当前用于对话的密钥组 id；空表示尚未配置。与 UI 多选开关独立。
    #[serde(default)]
    pub active_credential_id: String,
}

/// 一组 LLM 凭证（厂商 + API Key + Base URL）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmCredentialDto {
    pub id: String,
    pub provider: LlmApiProvider,
    pub api_key: String,
    pub openai_v1_base: String,
    #[serde(default)]
    pub label: String,
}

/// 新增或更新一组凭证。`id` 为空则新建。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmCredentialUpsertBody {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub provider: LlmApiProvider,
    pub api_key: String,
    pub openai_v1_base: String,
    #[serde(default)]
    pub label: String,
}

/// PUT `/v1/llm/config`：更新服务端数据库中的 LLM 配置。
///
/// `prefer_custom_key` 为 `None` 时表示「不触动 switch 偏好」，仅写入 `api_key` /
/// `openai_v1_base`。前端在 toggle 切换时显式传 `Some(true/false)`，常规保存（点
/// 「保存」按钮）传 `None` 以免误覆盖。
///
/// `provider` 为 `None` 时不改厂商偏好；`Some` 时写入。
///
/// `clear_api_key` / `clear_openai_v1_base`：显式声明「我要清空这个字段」。后端的
/// 写入规则是：
/// - 字段非空 → 直接写入；
/// - 字段为空 + `clear_*=true` → 把 DB 里的旧值真正覆盖为空字符串（下次读出来
///   等价于"无配置"）；
/// - 字段为空 + `clear_*=false`（**默认**） → 维持「空=no-op」的兼容语义，DB 旧值
///   保留不动。这条默认行为保护「toggle switch 偏好时不动 api_key/base」等只更新
///   一部分字段的调用路径（典型如 `save_llm_prefer_custom_key`）。
///
/// 旧前端不传这两个字段时按 `false` 反序列化，与历史行为一致。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfigUpsertBody {
    pub api_key: String,
    pub openai_v1_base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefer_custom_key: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<LlmApiProvider>,
    #[serde(default, skip_serializing_if = "is_false_default")]
    pub clear_api_key: bool,
    #[serde(default, skip_serializing_if = "is_false_default")]
    pub clear_openai_v1_base: bool,
}

#[inline]
fn is_false_default(b: &bool) -> bool {
    !*b
}

/// POST `/v1/auth/register`、POST `/v1/auth/login` 请求体。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthCredentialsBody {
    pub username: String,
    pub password: String,
}

/// 注册或登录成功后返回 JWT。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthTokenBody {
    pub token: String,
}

/// 技能市场来源。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillRegistryDto {
    pub id: String,
    pub name: String,
    pub homepage: String,
}

/// 技能市场卡片。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillMarketItemDto {
    pub source: String,
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_url: Option<String>,
    /// 技能封面图 URL（绝对地址）；缺省或空串时 UI 使用默认占位图标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    pub downloads: i64,
    pub stars: i64,
    pub version: String,
    pub installed: bool,
    pub installable: bool,
}

/// GET `/v1/skills/market` 查询参数。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkillMarketQuery {
    #[serde(default)]
    pub q: Option<String>,
}

/// GET `/v1/skills/market` 响应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillMarketResponse {
    pub registries: Vec<SkillRegistryDto>,
    pub items: Vec<SkillMarketItemDto>,
    pub warnings: Vec<String>,
}

/// POST `/v1/skills/install` 正文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInstallRequest {
    pub source: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// POST `/v1/skills/install` 响应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInstallResponse {
    pub ok: bool,
    pub name: String,
    pub path: String,
    pub message: String,
}

/// GET `/v1/skills/equipped` 与装备操作后的响应：已标记为优先进入 Agent 检索的技能目录名（与 `skills/<slug>` 对应）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquippedSkillsDto {
    pub slugs: Vec<String>,
}

/// POST `/v1/skills/equipped` 正文：切换单个技能的「装备」状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillEquipToggleRequest {
    pub slug: String,
    pub equipped: bool,
}

/// 本地已挂载技能（仅技能市场下载目录，与项目 `skills/` 无关）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledSkillDto {
    pub slug: String,
    pub title: String,
    pub description: String,
    /// `http(s)://...` 或同源 API 路径（如 `/v1/skills/installed/{slug}/icon`）；缺省或空串时用占位图标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
}

/// GET `/v1/skills/installed` 响应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledSkillsResponse {
    pub skills: Vec<InstalledSkillDto>,
}

/// POST `/v1/credentials`：保存指定交易所凭证。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredentialUpsertRequest {
    pub exchange: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binance_api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binance_secret_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passphrase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator_api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_api_key: Option<String>,
}

/// GET `/v1/credentials/:exchange`：仅返回是否已配置与更新时间（不返回明文）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredentialStatusDto {
    pub exchange: String,
    pub configured: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<i64>,
}

fn default_strategy_llm_model() -> String {
    "gpt-5.5".to_string()
}

/// 自动化策略（交易 / 雷达）持久化实体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyDto {
    pub id: i64,
    pub view: String,
    pub exchange: String,
    pub title: String,
    pub prompt: String,
    pub frequency_seconds: i64,
    pub status: String,
    pub last_event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_run_at: Option<i64>,
    /// 该策略调度执行时使用的 LLM 模型 ID。
    #[serde(default = "default_strategy_llm_model")]
    pub model: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 策略执行记录（用于执行看板）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyRunDto {
    pub id: i64,
    pub strategy_id: i64,
    pub strategy_title: String,
    pub strategy_view: String,
    pub strategy_exchange: String,
    pub status: String,
    pub started_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<i64>,
    pub error: String,
    pub summary: String,
}

/// 策略事件总线消息：`shared` 在 mutation 时广播，server 通过 SSE 转给 UI、desktop 直接订阅。
///
/// UI 收到事件即可有选择地拉取最新 `strategies` / `strategy_runs`，无需再做 30 秒整页轮询。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum StrategyEvent {
    /// 策略 CRUD（创建 / 更新 / 删除）发生。UI 应重新拉 `strategies`。
    StrategyChanged { strategy_id: i64, ts: i64 },
    /// 调度器为某策略开了一次 run。UI 应重新拉 `strategies` 与 `strategy_runs`。
    RunStarted {
        strategy_id: i64,
        strategy_run_id: i64,
        ts: i64,
    },
    /// run 完成（成功或失败）。UI 应重新拉 `strategies` 与 `strategy_runs`。
    RunFinished {
        strategy_id: i64,
        strategy_run_id: i64,
        ok: bool,
        ts: i64,
    },
    /// 订阅端检测到事件丢失（broadcast Lagged 等），通知 UI 做一次全量同步。
    Resync { ts: i64 },
}

/// POST `/v1/strategies/semantic-parse`（SSE）：根据构建器配置与用户描述流式生成策略提示词。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategySemanticParseRequest {
    /// `auto`（自动交易）或 `radar`（信号雷达）。
    pub view: String,
    pub exchange: String,
    pub scope_pairs: Vec<String>,
    pub frequency_seconds: i64,
    /// 执行模型 ID（与构建器「执行模型」一致）。
    pub model: String,
    /// 用户在大文本框中的自然语言描述（可为空）。
    #[serde(default)]
    pub user_input: String,
}

/// POST `/v1/strategies`：创建策略。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyCreateRequest {
    pub view: String,
    pub exchange: String,
    pub title: String,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_seconds: Option<i64>,
    pub status: String,
    pub last_event: String,
    /// 该策略调度执行时使用的 LLM 模型 ID（必填）。
    pub model: String,
}

/// PUT `/v1/strategies/:id`：部分更新策略。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyUpdateRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_seconds: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_event: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// 实盘资产列表中的单行。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveAssetRowDto {
    pub symbol: String,
    pub title: String,
    pub subtitle: String,
    pub value_usd: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pnl_pct: Option<f64>,
}

/// 实盘资产看板数据。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveAssetsDashboardDto {
    pub exchange: String,
    pub total_usd: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_pnl_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_pnl_pct: Option<f64>,
    pub rows: Vec<LiveAssetRowDto>,
    pub updated_at: i64,
}

/// 实盘资产看板「交易历史」列表中的单行。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveAssetTradeRowDto {
    pub market: String,
    pub symbol: String,
    pub side: String,
    pub price: f64,
    pub qty: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_qty: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub realized_pnl: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_asset: Option<String>,
    pub time: i64,
}

/// 实盘资产看板「交易历史」数据。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveAssetTradeHistoryDto {
    pub exchange: String,
    pub spot_rows: Vec<LiveAssetTradeRowDto>,
    pub futures_rows: Vec<LiveAssetTradeRowDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spot_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub futures_note: Option<String>,
    pub updated_at: i64,
}

// ============ 账号密码登录与用户管理 ============

/// 服务端全部可授权工具名，必须与 `pusa-core` 的 tool schema 保持一致。
pub const ALL_TOOLS: &[&str] = &[
    "Read",
    "Write",
    "Edit",
    "Grep",
    "Glob",
    "semantic_search",
    "exec_bash",
    "search_skills",
    "search_market_skills",
    "install_skill",
    "read_terminal_error",
    "spawn_subagent",
    // Web 端集成终端（服务端 PTY over WebSocket）：授权即等于可执行任意 shell 命令。
    "Terminal",
];

/// 普通用户默认权限：只保留技能检索，不含文件浏览/搜索/写入与 shell。
pub const DEFAULT_USER_TOOLS: &[&str] = &["search_skills", "search_market_skills"];

/// 仅宿主（server / UI）使用的权限键，不属于 pusa-core 的 Agent 工具。
///
/// 这些名字会出现在 [`ALL_TOOLS`] 里供管理员授权，但下发聊天请求前必须剔除，
/// 否则 core 会收到它不认识的工具名。
pub const HOST_POLICY_TOOLS: &[&str] = &["Terminal"];

/// 用户角色。只有 `Admin` 能访问 `/v1/admin/*`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    #[default]
    User,
    Admin,
}

impl UserRole {
    pub const fn is_admin(self) -> bool {
        matches!(self, Self::Admin)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Admin => "admin",
        }
    }
}

/// 登录请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

/// 登录成功响应。用 `Authorization: Bearer <token>` 携带。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginResponse {
    pub token: String,
    pub username: String,
    pub role: UserRole,
    pub expires_at: i64,
}

/// 用户列表项，绝不包含密码。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserDto {
    pub username: String,
    pub role: UserRole,
    pub enabled: bool,
    pub created_at: i64,
    /// 该用户被允许使用的工具名。管理员恒为全部工具。
    #[serde(default)]
    pub allowed_tools: Vec<String>,
}

/// 创建用户请求。密码留空时服务端生成随机密码，只在创建响应里返回一次。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserCreateRequest {
    pub username: String,
    #[serde(default)]
    pub role: UserRole,
    #[serde(default)]
    pub password: Option<String>,
    /// 不传则按默认普通用户权限；管理员恒为全部工具。
    #[serde(default)]
    pub allowed_tools: Option<Vec<String>>,
}

/// 创建用户响应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserCreateResponse {
    pub user: UserDto,
    /// 明文密码，仅此一次通过 API 返回；服务器配置文件里始终可查。
    pub generated_password: String,
}

/// 重置密码请求。密码留空时生成随机密码。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangePasswordRequest {
    #[serde(default)]
    pub password: Option<String>,
}

/// 重置密码响应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangePasswordResponse {
    pub generated_password: String,
}

/// 用户列表响应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserListResponse {
    pub users: Vec<UserDto>,
}

/// 管理员配置某个用户允许使用的工具。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserToolsUpdateRequest {
    #[serde(default)]
    pub tools: Vec<String>,
}

/// 可授权工具目录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailableToolsResponse {
    pub tools: Vec<String>,
    pub default_user_tools: Vec<String>,
}

/// `GET /v1/me` 响应；保留 `user` 字段兼容旧前端。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeResponse {
    pub user: String,
    pub role: UserRole,
    pub is_admin: bool,
}

/// 服务端扫描到的本地插件（web 端「我的扩展」列表项）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalPluginDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: Option<String>,
    pub language: Option<String>,
    pub homepage: String,
    pub icon_url: Option<String>,
    /// manifest 声明 `can_daemon` 时为 true（web 端不管理常驻服务，仅作展示）。
    pub can_daemon: bool,
    pub daemon_port: Option<u16>,
    /// manifest 声明经 Pusa 代理访问时，给出同源 UI 入口；未声明时为 None。
    #[serde(default)]
    pub proxy_url: Option<String>,
}

/// 预览插件时给 UI 展示的 MCP 能力摘要；不含 endpoint / 服务凭证。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginPreviewMcpDto {
    /// ready / disabled / unauthorized / unavailable / unreachable
    pub status: String,
    #[serde(default)]
    pub tools: Vec<PluginPreviewToolDto>,
    #[serde(default)]
    pub message: String,
}

/// 预览面板展示用工具描述，字段名与 MCP tools/list 对齐。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginPreviewToolDto {
    pub name: String,
    pub tool: String,
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: serde_json::Value,
}

/// `POST /v1/plugins/:id/access` 响应：短票据已写入 HttpOnly Cookie，返回可直接打开的 URL。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginAccessResponse {
    pub url: String,
    pub expires_in: u64,
    #[serde(default)]
    pub mcp: PluginPreviewMcpDto,
}

/// 本地插件列表响应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalPluginListResponse {
    pub plugins: Vec<LocalPluginDto>,
}

/// 统一错误响应体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiErrorBody {
    pub error: String,
    #[serde(default)]
    pub retry_after: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_events_round_trip_with_metadata() {
        let ev = SseEvent::ToolResult {
            id: "call-1".into(),
            summary: "ok".into(),
            duration_ms: Some(42),
        };
        let json = serde_json::to_string(&ev).unwrap();
        let decoded: SseEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, ev);
    }

    #[test]
    fn thinking_and_answer_delta_round_trip() {
        let thinking = SseEvent::ThinkingDelta {
            step_index: 2,
            text: "分析中…".into(),
        };
        let thinking_json = serde_json::to_string(&thinking).unwrap();
        assert_eq!(
            serde_json::from_str::<SseEvent>(&thinking_json).unwrap(),
            thinking
        );

        let done = SseEvent::AgentStepDone {
            index: 1,
            model_output: "step text".into(),
            duration_ms: Some(99),
            cpu_ms: Some(80),
            io_ms: Some(10),
            block_ms: Some(9),
            usage: Some(TokenUsageDto {
                input_tokens: 1200,
                output_tokens: 80,
                cached_input_tokens: Some(1024),
                reasoning_output_tokens: Some(30),
            }),
        };
        let done_json = serde_json::to_string(&done).unwrap();
        assert_eq!(serde_json::from_str::<SseEvent>(&done_json).unwrap(), done);
    }

    #[test]
    fn agent_run_detail_round_trip() {
        let detail = AgentRunDetailDto {
            id: 1,
            conversation_id: "default".into(),
            user_message_id: Some(10),
            assistant_message_id: Some(11),
            status: "completed".into(),
            model: "gpt-4o-mini".into(),
            created_at: 100,
            completed_at: Some(101),
            total_duration_ms: Some(1200),
            steps: vec![AgentRunStepDetailDto {
                id: 2,
                index: 1,
                phase: "done".into(),
                model_output: "thinking".into(),
                created_at: 100,
                completed_at: Some(101),
                duration_ms: Some(1200),
                cpu_ms: Some(900),
                io_ms: Some(250),
                block_ms: Some(50),
                usage: Some(TokenUsageDto {
                    input_tokens: 5000,
                    output_tokens: 320,
                    cached_input_tokens: None,
                    reasoning_output_tokens: Some(200),
                }),
                tools: vec![AgentToolCallDetailDto {
                    id: 3,
                    tool_call_id: "call-1".into(),
                    name: "read_file".into(),
                    args: "{\"path\":\"README.md\"}".into(),
                    result: "content".into(),
                    summary: "content".into(),
                    created_at: 100,
                    completed_at: Some(101),
                    duration_ms: Some(250),
                }],
            }],
        };
        let json = serde_json::to_string(&detail).unwrap();
        let decoded: AgentRunDetailDto = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, detail);
    }

    /// 旧核心（vendor 里的 cdylib）不会带 `usage`，新 UI 必须仍能解出来。
    #[test]
    fn agent_step_done_without_usage_decodes_as_none() {
        let legacy = r#"{"type":"agent_step_done","index":1,"model_output":"x","duration_ms":12}"#;
        let ev = serde_json::from_str::<SseEvent>(legacy).unwrap();
        match ev {
            SseEvent::AgentStepDone { usage, .. } => assert_eq!(usage, None),
            other => panic!("unexpected event: {other:?}"),
        }
    }

    /// 同一轮多帧 usage 是累计语义，合并取较大值而不是相加。
    #[test]
    fn token_usage_merge_keeps_largest_sample() {
        let mut acc = TokenUsageDto {
            input_tokens: 1000,
            output_tokens: 10,
            cached_input_tokens: Some(512),
            reasoning_output_tokens: None,
        };
        acc.merge_max(&TokenUsageDto {
            input_tokens: 1000,
            output_tokens: 40,
            cached_input_tokens: None,
            reasoning_output_tokens: Some(25),
        });
        assert_eq!(
            acc,
            TokenUsageDto {
                input_tokens: 1000,
                output_tokens: 40,
                cached_input_tokens: Some(512),
                reasoning_output_tokens: Some(25),
            }
        );
        assert!(TokenUsageDto::default().is_empty());
    }

    #[test]
    fn chat_turn_ask_mode_serializes_disable_tools() {
        let req = ChatTurnRequest {
            conversation_id: Some("c1".into()),
            messages: vec![],
            system: None,
            model: "gpt".into(),
            max_agent_steps: Some(1),
            mode: ChatTurnMode::Ask,
            disable_tools: true,
            terminal_scrollback: None,
            disabled_tools: None,
            mcp: None,
            preview_plugin_id: None,
            client_turn_id: None,
            terminal_host: false,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"mode\":\"ask\""));
        assert!(json.contains("\"disable_tools\":true"));
        let decoded: ChatTurnRequest = serde_json::from_str(&json).unwrap();
        assert!(decoded.mode.is_ask());
        assert!(decoded.disable_tools);
        assert!(!decoded.mode.allows_tools());
    }

    #[test]
    fn chat_turn_endless_mode_roundtrips() {
        assert_eq!(ChatTurnMode::Endless.as_str(), "endless");
        assert_eq!(
            ChatTurnMode::parse_persist("endless"),
            Some(ChatTurnMode::Endless)
        );
        assert!(ChatTurnMode::Endless.is_endless());
        assert!(ChatTurnMode::Endless.allows_tools());

        let req = ChatTurnRequest {
            conversation_id: Some("c1".into()),
            messages: vec![],
            system: None,
            model: "gpt".into(),
            max_agent_steps: None,
            mode: ChatTurnMode::Endless,
            disable_tools: false,
            terminal_scrollback: None,
            disabled_tools: None,
            mcp: None,
            preview_plugin_id: None,
            client_turn_id: None,
            terminal_host: false,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"mode\":\"endless\""));
        let decoded: ChatTurnRequest = serde_json::from_str(&json).unwrap();
        assert!(decoded.mode.is_endless());
        assert!(decoded.max_agent_steps.is_none());
    }
}
