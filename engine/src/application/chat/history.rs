use crate::domain::{
    chat::{Role, tool::ToolDefinition},
    inference::llm::ChatMessage,
};

/// The most tokens kept free for tool results and the reply. Smaller windows keep half free.
const MAX_RESERVE: u32 = 24_576;
/// Tokens a chat template adds around each message.
const MESSAGE_TOKENS: usize = 4;

/// Estimates the tokens of a text. Most text needs fewer.
fn estimate(text: &str) -> usize {
    text.len().div_ceil(3)
}

/// Estimates the tokens the system prompt and tool definitions take.
pub(super) fn prompt_tokens(system_prompt: Option<&str>, tools: &[ToolDefinition]) -> usize {
    let tools: usize = tools
        .iter()
        .map(|tool| {
            estimate(&tool.name)
                + estimate(&tool.description)
                + estimate(&tool.input_schema.to_string())
        })
        .sum();

    system_prompt.map_or(0, estimate) + tools
}

/// Returns the newest messages that fit in the context window next to the prompt, leaving room
/// for tool results and the reply. The result keeps the last message and starts with a user
/// message whenever an earlier one is kept.
pub(super) fn fit(history: &[ChatMessage], window: u32, prompt_tokens: usize) -> &[ChatMessage] {
    let reserve = (window / 2).min(MAX_RESERVE);
    let budget = ((window - reserve) as usize).saturating_sub(prompt_tokens);
    let mut used = 0;
    let mut start = history.len();

    while start > 0 {
        let tokens = estimate(&history[start - 1].content) + MESSAGE_TOKENS;

        if used + tokens > budget && start < history.len() {
            break;
        }

        used += tokens;
        start -= 1;
    }

    while start + 1 < history.len() && history[start].role != Role::User {
        start += 1;
    }

    &history[start..]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(role: Role, tokens: usize) -> ChatMessage {
        ChatMessage {
            role,
            content: "abc".repeat(tokens - MESSAGE_TOKENS),
        }
    }

    #[test]
    fn a_history_that_fits_is_kept_whole() {
        let history = [message(Role::User, 100), message(Role::Assistant, 100)];

        assert_eq!(fit(&history, 8_192, 0).len(), 2);
    }

    #[test]
    fn the_oldest_messages_are_dropped_from_a_user_message_on() {
        let history = [
            message(Role::User, 1_500),
            message(Role::Assistant, 1_500),
            message(Role::User, 1_500),
            message(Role::Assistant, 1_500),
            message(Role::User, 500),
        ];

        let kept = fit(&history, 8_192, 0);

        assert_eq!(kept.len(), 3);
        assert_eq!(kept[0].role, Role::User);
    }

    #[test]
    fn the_prompt_and_reserve_shrink_the_budget() {
        let history = [
            message(Role::User, 1_900),
            message(Role::Assistant, 1_900),
            message(Role::User, 100),
        ];

        assert_eq!(fit(&history, 8_192, 0).len(), 3);
        assert_eq!(fit(&history, 8_192, 2_000).len(), 1);
        assert_eq!(fit(&history, 131_072, 0).len(), 3);
    }

    #[test]
    fn the_last_message_is_kept_even_when_it_is_too_long() {
        let history = [
            message(Role::User, 100),
            message(Role::Assistant, 100),
            message(Role::User, 9_000),
        ];

        assert_eq!(fit(&history, 8_192, 0).len(), 1);
    }
}
