//! 聊天区本地 UI 状态（与 [`protocol`] 传输类型分离）。

use protocol::AgentRunDetailDto;

/// 思考面板整体状态。
#[derive(Clone, PartialEq)]
pub enum ThinkingStatus {
    Running,
    Done,
    Error,
}

/// 单步阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepPhase {
    Thinking,
    Observing,
    Done,
    Error,
}

/// 工具调用行状态。
#[derive(Clone, PartialEq)]
pub enum ToolStatus {
    Running,
    Done,
}

#[derive(Clone, PartialEq)]
pub struct UiThinkingTool {
    pub id: String,
    pub name: String,
    pub args: String,
    pub summary: Option<String>,
    pub status: ToolStatus,
}

#[derive(Clone, PartialEq)]
pub struct UiThinkingStep {
    pub index: usize,
    pub phase: StepPhase,
    pub model_text: String,
    pub tools: Vec<UiThinkingTool>,
    pub duration_ms: Option<i64>,
    /// 这一步上游调用回传的 token 用量；核心没拿到 `usage` 时为 `None`。
    pub usage: Option<protocol::TokenUsageDto>,
}

#[derive(Clone, PartialEq)]
pub struct UiAgentThinking {
    pub status: ThinkingStatus,
    /// 步骤详情是否展开（运行中强制展开；结束后可折叠）。
    pub expanded: bool,
    pub steps: Vec<UiThinkingStep>,
    /// 整轮 Agent 耗时（历史回填或从 step 汇总）。
    pub total_duration_ms: Option<i64>,
    /// 历史消息是否已请求过 agent run 详情回填。
    pub hydrate_requested: bool,
    /// 已废弃：回答到达后仍保留时间线；保留字段以免大面积改动序列化兼容。
    pub dismissing: bool,
    pub dismissed: bool,
}

impl UiAgentThinking {
    pub fn running() -> Self {
        Self {
            status: ThinkingStatus::Running,
            expanded: true,
            steps: Vec::new(),
            total_duration_ms: None,
            hydrate_requested: false,
            dismissing: false,
            dismissed: false,
        }
    }

    pub fn idle() -> Self {
        Self {
            status: ThinkingStatus::Done,
            expanded: false,
            steps: Vec::new(),
            total_duration_ms: None,
            hydrate_requested: false,
            dismissing: false,
            dismissed: false,
        }
    }

    pub fn from_agent_run_detail(detail: &AgentRunDetailDto) -> Self {
        let steps: Vec<UiThinkingStep> = detail
            .steps
            .iter()
            .map(|step| {
                let phase = match step.phase.as_str() {
                    "thinking" => StepPhase::Thinking,
                    "done" => StepPhase::Done,
                    "error" => StepPhase::Error,
                    _ => StepPhase::Observing,
                };
                UiThinkingStep {
                    index: step.index,
                    phase,
                    model_text: step.model_output.clone(),
                    tools: step
                        .tools
                        .iter()
                        .map(|tool| UiThinkingTool {
                            id: tool.tool_call_id.clone(),
                            name: tool.name.clone(),
                            args: tool.args.clone(),
                            summary: if tool.summary.trim().is_empty() {
                                None
                            } else {
                                Some(tool.summary.clone())
                            },
                            status: ToolStatus::Done,
                        })
                        .collect(),
                    duration_ms: step.duration_ms,
                    usage: step.usage,
                }
            })
            .collect();
        let summed: i64 = steps.iter().filter_map(|s| s.duration_ms).sum();
        let total_duration_ms =
            detail
                .total_duration_ms
                .or(if summed > 0 { Some(summed) } else { None });
        Self {
            status: if detail.status == "completed" {
                ThinkingStatus::Done
            } else if detail.status == "error" {
                ThinkingStatus::Error
            } else {
                ThinkingStatus::Running
            },
            // 历史默认折叠，点摘要展开。
            expanded: false,
            steps,
            total_duration_ms,
            hydrate_requested: true,
            dismissing: false,
            dismissed: false,
        }
    }

    /// 无工具调用且 `model_text` 与最终气泡正文相同：清除该步思考文案（避免「思考」与回答双显）。
    pub fn clear_thoughts_duplicating_answer(&mut self, answer: &str) {
        let answer = normalize_chat_cmp(answer);
        if answer.is_empty() {
            return;
        }
        for step in &mut self.steps {
            if step.tools.is_empty() && normalize_chat_cmp(&step.model_text) == answer {
                step.model_text.clear();
            }
        }
    }

    pub fn has_visible_content(&self) -> bool {
        if matches!(self.status, ThinkingStatus::Running) {
            return true;
        }
        self.steps
            .iter()
            .any(|s| !s.tools.is_empty() || !s.model_text.trim().is_empty())
    }

    /// 优先用落库总耗时，否则汇总各 step。
    pub fn resolved_duration_ms(&self) -> Option<i64> {
        if let Some(ms) = self.total_duration_ms {
            return Some(ms);
        }
        let sum: i64 = self.steps.iter().filter_map(|s| s.duration_ms).sum();
        if sum > 0 {
            Some(sum)
        } else {
            None
        }
    }

    /// 整轮 token 用量：各步相加（每步是一次独立的上游调用，各自计费）。
    ///
    /// 明细（缓存命中 / 思考）只在**每一步都上报**时才汇总：任何一步缺失就整体
    /// 返回 `None`，让 UI 收起那个百分比，而不是把未知当 0 算出偏低的命中率。
    pub fn resolved_usage(&self) -> Option<protocol::TokenUsageDto> {
        let mut total: Option<protocol::TokenUsageDto> = None;
        for step in &self.steps {
            let Some(sample) = step.usage else { continue };
            match total.as_mut() {
                Some(acc) => {
                    acc.input_tokens += sample.input_tokens;
                    acc.output_tokens += sample.output_tokens;
                    acc.cached_input_tokens =
                        add_if_both(acc.cached_input_tokens, sample.cached_input_tokens);
                    acc.reasoning_output_tokens =
                        add_if_both(acc.reasoning_output_tokens, sample.reasoning_output_tokens);
                }
                None => total = Some(sample),
            }
        }
        total
    }
}

fn add_if_both(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x + y),
        _ => None,
    }
}

/// 悬浮明细里的一行（某个方向的一个组成部分）。
#[derive(Clone, PartialEq)]
pub struct UiUsageRow {
    pub label: &'static str,
    pub tokens: i64,
    /// 该方向的总量，作分母。
    pub total: i64,
}

impl UiUsageRow {
    /// 占比 0..=100；总量为 0 时没有意义，返回 `None`。
    pub fn percent(&self) -> Option<f64> {
        if self.total <= 0 {
            return None;
        }
        Some(((self.tokens.min(self.total).max(0)) as f64 / self.total as f64) * 100.0)
    }
}

/// 输入拆「缓存命中 / 未命中」，输出拆「思考 / 回复」；缺明细字段则给空列表。
///
/// 部分代理会把 `cached_tokens` 报得比 `prompt_tokens` 还大（两侧语义混发），
/// 占比按 [`UiUsageRow::percent`] 夹到 100%，剩余量按差值兜底不为负。
pub fn usage_breakdown(usage: &protocol::TokenUsageDto) -> (Vec<UiUsageRow>, Vec<UiUsageRow>) {
    let mut input = Vec::new();
    if let Some(cached) = usage.cached_input_tokens {
        let hit = cached.min(usage.input_tokens).max(0);
        input.push(UiUsageRow {
            label: "缓存命中",
            tokens: hit,
            total: usage.input_tokens,
        });
        input.push(UiUsageRow {
            label: "未命中",
            tokens: usage.input_tokens - hit,
            total: usage.input_tokens,
        });
    }
    let mut output = Vec::new();
    if let Some(thinking) = usage.reasoning_output_tokens {
        let spent = thinking.min(usage.output_tokens).max(0);
        output.push(UiUsageRow {
            label: "思考",
            tokens: spent,
            total: usage.output_tokens,
        });
        output.push(UiUsageRow {
            label: "回复",
            tokens: usage.output_tokens - spent,
            total: usage.output_tokens,
        });
    }
    (input, output)
}

fn normalize_chat_cmp(s: &str) -> String {
    s.trim().chars().filter(|c| *c != '\r').collect::<String>()
}

/// 单条气泡展示。
#[derive(Clone, PartialEq)]
pub enum UiChatMessage {
    User {
        id: Option<i64>,
        content: String,
        /// 本轮发送时的附件预览（历史加载由正文标记还原）。
        attachments: Vec<crate::chat::ChatPendingAttachment>,
        /// 与输入框一致的 chip/文字顺序；空则从 `content` 解析。
        segs: Vec<crate::chat::ChatUserSeg>,
    },
    Assistant {
        id: Option<i64>,
        content: String,
        agent_run_id: Option<i64>,
        thinking: UiAgentThinking,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(
        input: i64,
        output: i64,
        cached: Option<i64>,
        reasoning: Option<i64>,
    ) -> protocol::TokenUsageDto {
        protocol::TokenUsageDto {
            input_tokens: input,
            output_tokens: output,
            cached_input_tokens: cached,
            reasoning_output_tokens: reasoning,
        }
    }

    fn thinking_with(steps: Vec<Option<protocol::TokenUsageDto>>) -> UiAgentThinking {
        let mut thinking = UiAgentThinking::idle();
        thinking.steps = steps
            .into_iter()
            .enumerate()
            .map(|(i, usage)| UiThinkingStep {
                index: i + 1,
                phase: StepPhase::Done,
                model_text: String::new(),
                tools: Vec::new(),
                duration_ms: None,
                usage,
            })
            .collect();
        thinking
    }

    #[test]
    fn sums_step_usage_across_the_turn() {
        let total = thinking_with(vec![
            Some(usage(1000, 100, Some(600), Some(40))),
            Some(usage(500, 50, Some(200), Some(10))),
        ])
        .resolved_usage()
        .unwrap();
        assert_eq!(total.input_tokens, 1500);
        assert_eq!(total.output_tokens, 150);
        assert_eq!(total.cached_input_tokens, Some(800));
        assert_eq!(total.reasoning_output_tokens, Some(50));
    }

    /// 任何一步没报缓存/思考，就整体不显示那个占比：未知不能当 0 算。
    #[test]
    fn hides_ratio_when_any_step_lacks_the_detail() {
        let total = thinking_with(vec![
            Some(usage(1000, 100, Some(600), Some(40))),
            Some(usage(1000, 100, None, None)),
        ])
        .resolved_usage()
        .unwrap();
        assert_eq!(total.input_tokens, 2000);
        assert_eq!(total.output_tokens, 200);
        assert_eq!(total.cached_input_tokens, None);
        assert_eq!(total.reasoning_output_tokens, None);
    }

    #[test]
    fn no_usage_at_all_yields_no_total_so_the_row_stays_hidden() {
        assert_eq!(thinking_with(vec![None, None]).resolved_usage(), None);
    }

    #[test]
    fn breakdown_splits_each_direction_by_percentage() {
        let (input, output) = usage_breakdown(&usage(1200, 80, Some(1024), Some(30)));
        assert_eq!(input[0].label, "缓存命中");
        assert_eq!(input[0].percent(), Some(1024.0 / 1200.0 * 100.0));
        assert_eq!(input[1].label, "未命中");
        assert_eq!(input[1].tokens, 176);
        assert_eq!(output[0].label, "思考");
        assert_eq!(output[0].tokens, 30);
        assert_eq!(output[1].label, "回复");
        assert_eq!(output[1].tokens, 50);
    }

    /// 缺明细字段时不编造占比行；总量为 0 时百分比无意义也返回 None。
    #[test]
    fn breakdown_is_empty_without_details() {
        let (input, output) = usage_breakdown(&usage(1200, 80, None, None));
        assert!(input.is_empty() && output.is_empty());
        let row = UiUsageRow {
            label: "缓存命中",
            tokens: 0,
            total: 0,
        };
        assert_eq!(row.percent(), None);
    }

    /// 有的代理会把 cached 报得比输入总量还大：夹到 100%，未命中不为负。
    #[test]
    fn clamps_impossible_ratios() {
        let (input, _) = usage_breakdown(&usage(100, 10, Some(4096), None));
        assert_eq!(input[0].tokens, 100);
        assert_eq!(input[0].percent(), Some(100.0));
        assert_eq!(input[1].tokens, 0);
    }
}
