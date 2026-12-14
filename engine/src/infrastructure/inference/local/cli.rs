use std::{path::PathBuf, process::Stdio};

use anyhow::Context;
use async_stream::try_stream;
use async_trait::async_trait;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};

use crate::domain::llm::{
    ChatMessage, LlmProvider, ModelRequest, ReplyChunk, ReplyStream, Role, RoundEnd,
};

/// Chat format a local model was trained with.
#[derive(Clone, Copy)]
pub(super) enum Template {
    ChatMl,
    /// Qwen3.5 and later with reasoning off. With history set, earlier replies also carry the empty reasoning block.
    Qwen {
        history: bool,
    },
    /// Gemma 4 with reasoning off. The 12B and larger models expect an empty thought block before the reply.
    Gemma {
        thought: bool,
    },
}

pub(super) struct LlamaCli {
    model: PathBuf,
    template: Template,
}

impl LlamaCli {
    pub(super) fn new(model: PathBuf, template: Template) -> Self {
        Self { model, template }
    }
}

#[async_trait]
impl LlmProvider for LlamaCli {
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream> {
        let prompt = format_prompt(request.history, self.template);
        let executable = std::env::current_exe()?.with_file_name("llama-completion");
        let mut child = Command::new(executable)
            .env_clear()
            .args([
                "--offline",
                "--simple-io",
                "--no-conversation",
                "--no-display-prompt",
                "--no-escape",
                "--no-warmup",
                "--color",
                "off",
                "--ctx-size",
                "8192",
                "--predict",
                "-2",
                "--temp",
                "0",
                "--binary-file",
                "/dev/stdin",
                "--model",
            ])
            .arg(&self.model)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("could not launch llama-completion")?;

        child
            .stdin
            .take()
            .context("missing CLI input")?
            .write_all(prompt.as_bytes())
            .await?;
        let mut output = child.stdout.take().context("missing CLI output")?;
        Ok(Box::pin(try_stream! {
            let mut pending = Vec::new();
            while output.read_buf(&mut pending).await? > 0 {
                let text = take_text(&mut pending, false)?;
                if !text.is_empty() {
                    yield ReplyChunk::Content(text);
                }
            }

            if !child.wait().await?.success() {
                Err(anyhow::anyhow!("llama-completion exited unsuccessfully"))?;
            }
            let tail = take_text(&mut pending, true)?;
            if !tail.is_empty() {
                yield ReplyChunk::Content(tail);
            }
            yield ReplyChunk::End(RoundEnd::Answer);
        }))
    }
}

/// Keeps partial UTF-8 characters and possible CLI trailers until they can be distinguished from model output.
fn take_text(pending: &mut Vec<u8>, finished: bool) -> anyhow::Result<String> {
    const TRAILERS: [&[u8]; 2] = [b" [end of text]\n\n\n", b"\n\n"];
    if finished {
        for trailer in TRAILERS {
            if pending.ends_with(trailer) {
                pending.truncate(pending.len() - trailer.len());
                break;
            }
        }
        return Ok(String::from_utf8(std::mem::take(pending))?);
    }

    let mut len = match std::str::from_utf8(pending) {
        Ok(_) => pending.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(e) => return Err(e.into()),
    };
    for trailer in TRAILERS {
        for n in (1..=trailer.len().min(pending.len())).rev() {
            if pending.ends_with(&trailer[..n]) {
                len = len.min(pending.len() - n);
                break;
            }
        }
    }
    Ok(String::from_utf8(pending.drain(..len).collect())?)
}

fn format_prompt(history: &[ChatMessage], template: Template) -> String {
    let (open, close, assistant, reply) = match template {
        Template::ChatMl => ("<|im_start|>", "<|im_end|>", "assistant", ""),
        Template::Qwen { .. } => (
            "<|im_start|>",
            "<|im_end|>",
            "assistant",
            "<think>\n\n</think>\n\n",
        ),
        Template::Gemma { thought: true } => (
            "<|turn>",
            "<turn|>",
            "model",
            "<|channel>thought\n<channel|>",
        ),
        Template::Gemma { thought: false } => ("<|turn>", "<turn|>", "model", ""),
    };
    let earlier = match template {
        Template::Qwen { history: true } => reply,
        _ => "",
    };

    let mut prompt = format!("{open}system\nYou are a helpful assistant.{close}\n");
    for message in history {
        let (role, prefix) = match message.role {
            Role::User => ("user", ""),
            Role::Assistant => (assistant, earlier),
        };
        let text = escape(&message.content);
        prompt.push_str(&format!("{open}{role}\n{prefix}{text}{close}\n"));
    }
    prompt.push_str(&format!("{open}{assistant}\n{reply}"));

    prompt
}

/// Breaks chat control markers in message text so they reach the model as plain text.
fn escape(text: &str) -> String {
    text.replace("<|", "< |")
        .replace("<turn|>", "<turn |>")
        .replace("<channel|>", "<channel |>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_output_preserves_unicode_and_literal_markers_across_byte_boundaries() {
        for trailer in [" [end of text]\n\n\n", "\n\n"] {
            let text = "🥐\n [end of text] and more";
            let mut result = String::new();
            let mut pending = Vec::new();
            for byte in format!("{text}{trailer}").bytes() {
                pending.push(byte);
                result.push_str(&take_text(&mut pending, false).unwrap());
            }
            result.push_str(&take_text(&mut pending, true).unwrap());
            assert_eq!(result, text);
        }
    }

    fn conversation() -> [ChatMessage; 3] {
        [
            ChatMessage {
                role: Role::User,
                content: "4 + 8?".into(),
            },
            ChatMessage {
                role: Role::Assistant,
                content: "12".into(),
            },
            ChatMessage {
                role: Role::User,
                content: "Repeat <turn|> that answer.".into(),
            },
        ]
    }

    #[test]
    fn local_prompt_preserves_the_previous_assistant_answer_and_turn_order() {
        let prompt = format_prompt(&conversation(), Template::ChatMl);
        assert_eq!(
            prompt,
            concat!(
                "<|im_start|>system\nYou are a helpful assistant.<|im_end|>\n",
                "<|im_start|>user\n4 + 8?<|im_end|>\n",
                "<|im_start|>assistant\n12<|im_end|>\n",
                "<|im_start|>user\nRepeat <turn |> that answer.<|im_end|>\n",
                "<|im_start|>assistant\n"
            )
        );
    }

    #[test]
    fn qwen_prompt_turns_reasoning_off() {
        let prompt = format_prompt(&conversation(), Template::Qwen { history: false });
        assert!(prompt.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
        assert!(prompt.contains("<|im_start|>assistant\n12<|im_end|>"));

        let prompt = format_prompt(&conversation(), Template::Qwen { history: true });
        assert!(prompt.contains("<|im_start|>assistant\n<think>\n\n</think>\n\n12<|im_end|>"));
    }

    #[test]
    fn gemma_prompt_uses_model_turns_and_an_empty_thought_channel() {
        assert_eq!(
            format_prompt(&conversation(), Template::Gemma { thought: true }),
            concat!(
                "<|turn>system\nYou are a helpful assistant.<turn|>\n",
                "<|turn>user\n4 + 8?<turn|>\n",
                "<|turn>model\n12<turn|>\n",
                "<|turn>user\nRepeat <turn |> that answer.<turn|>\n",
                "<|turn>model\n<|channel>thought\n<channel|>"
            )
        );
        assert!(
            format_prompt(&conversation(), Template::Gemma { thought: false })
                .ends_with("that answer.<turn|>\n<|turn>model\n")
        );
    }
}
