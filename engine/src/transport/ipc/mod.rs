mod commands;
mod protocol;
mod subscriptions;

use std::{collections::HashMap, sync::Arc, time::Duration};

use anyhow::Context;
use parking_lot::Mutex;
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    sync::{Semaphore, mpsc, oneshot},
};

use crate::{
    application::{
        chat::ChatService, inference::InferenceService, knowledge::AttachmentService,
        knowledge::indexing::IndexingService,
    },
    transport::wire::{ErrorCode, Frame},
};
use protocol::{Request, failure, result};

const MAX_FRAME: u64 = 16 * 1024 * 1024;
const MAX_REQUESTS: usize = 64;
const SHUTDOWN: Duration = Duration::from_secs(2);

type Output = mpsc::Sender<Frame>;
type Subscriptions = Arc<Mutex<HashMap<String, oneshot::Sender<()>>>>;

/// The services the transport serves.
pub struct Services {
    pub chats: Arc<ChatService>,
    pub inference: Arc<InferenceService>,
    pub attachments: Arc<AttachmentService>,
    pub indexing: Arc<IndexingService>,
}

struct Server {
    services: Services,
    output: Output,
    subscriptions: Subscriptions,
}

/// One request line read from the input.
#[derive(Debug, PartialEq, Eq)]
enum Line {
    Request(Vec<u8>),
    /// A line longer than the limit, skipped up to its newline.
    Oversize,
    Eof,
}

/// Whether a frame encodes to fewer bytes than the limit.
fn fits(frame: &Frame) -> bool {
    frame
        .encode()
        .is_ok_and(|bytes| (bytes.len() as u64) < MAX_FRAME)
}

async fn write_frames(mut rx: mpsc::Receiver<Frame>) -> anyhow::Result<()> {
    let mut stdout = tokio::io::stdout();

    while let Some(frame) = rx.recv().await {
        let mut bytes = frame.encode()?;

        if bytes.len() as u64 >= MAX_FRAME {
            let oversize = Frame::Error {
                id: frame.id().map(str::to_owned),
                code: ErrorCode::Oversize,
                message: "Response exceeds the frame limit.".into(),
            };

            bytes = oversize.encode()?;
        }

        bytes.push(b'\n');
        stdout.write_all(&bytes).await?;
        stdout.flush().await?;
    }

    Ok(())
}

/// Reads one request line of at most limit bytes. The last line may end without a newline.
async fn read_line(input: &mut (impl AsyncBufRead + Unpin), limit: u64) -> std::io::Result<Line> {
    let mut line = Vec::new();
    let read = (&mut *input)
        .take(limit)
        .read_until(b'\n', &mut line)
        .await?;

    if read == 0 {
        return Ok(Line::Eof);
    }

    if line.ends_with(b"\n") || (line.len() as u64) < limit {
        return Ok(Line::Request(line));
    }

    loop {
        line.clear();

        let read = (&mut *input)
            .take(limit)
            .read_until(b'\n', &mut line)
            .await?;

        if read == 0 || line.ends_with(b"\n") {
            return Ok(Line::Oversize);
        }
    }
}

/// Decodes a request line, or returns the error frame that answers it.
fn parse_request(line: &[u8]) -> Result<Request, Frame> {
    let frame = serde_json::from_slice::<serde_json::Value>(line).unwrap_or_default();
    let id = frame["id"].as_str().unwrap_or_default().to_owned();

    serde_json::from_value::<Request>(frame).map_err(|_| Frame::Error {
        id: Some(id),
        code: ErrorCode::Invalid,
        message: "Invalid request.".into(),
    })
}

/// Runs a request in the background once fewer than the maximum are running.
async fn dispatch(server: &Arc<Server>, request: Request, capacity: &Arc<Semaphore>) {
    let Ok(permit) = capacity.clone().acquire_owned().await else {
        return;
    };
    let server = server.clone();

    tokio::spawn(async move {
        let _permit = permit;
        let id = request.id.clone();

        let response = match server.execute(request).await {
            Ok(Some(value)) => result(&id, value),
            Ok(None) => return,
            Err(error) => failure(&id, error),
        };

        let _ = server.output.send(response).await;
    });
}

/// Serves requests read from standard input until it closes, writing responses and events to
/// standard output as JSON lines.
pub async fn serve(services: Services) -> anyhow::Result<()> {
    let (output, rx) = mpsc::channel(512);
    let server = Arc::new(Server {
        services,
        output: output.clone(),
        subscriptions: Default::default(),
    });
    let writer = tokio::spawn(write_frames(rx));

    output.send(Frame::Ready { version: 1 }).await?;

    let mut stdin = BufReader::new(tokio::io::stdin());
    let capacity = Arc::new(Semaphore::new(MAX_REQUESTS));

    loop {
        match read_line(&mut stdin, MAX_FRAME).await? {
            Line::Eof => break,
            Line::Oversize => {
                let oversize = Frame::Error {
                    id: None,
                    code: ErrorCode::Oversize,
                    message: "Request exceeds the frame limit.".into(),
                };

                output.send(oversize).await?;
            }
            Line::Request(line) => match parse_request(&line) {
                Ok(request) => dispatch(&server, request, &capacity).await,
                Err(invalid) => output.send(invalid).await?,
            },
        }
    }

    server.subscriptions.lock().clear();
    drop(server);
    drop(output);

    tokio::time::timeout(SHUTDOWN, writer)
        .await
        .context("shutdown timed out")???;

    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    async fn lines(input: &[u8], limit: u64) -> Vec<Line> {
        let mut input = BufReader::new(input);
        let mut lines = Vec::new();

        loop {
            let line = read_line(&mut input, limit).await.unwrap();

            if line == Line::Eof {
                return lines;
            }

            lines.push(line);
        }
    }

    #[tokio::test]
    async fn lines_split_at_newlines_and_the_last_line_needs_none() {
        assert_eq!(
            lines(b"{}\n{\"a\":1}", 64).await,
            [
                Line::Request(b"{}\n".to_vec()),
                Line::Request(b"{\"a\":1}".to_vec())
            ]
        );
    }

    #[tokio::test]
    async fn oversized_lines_are_skipped_up_to_their_newline() {
        let input = [vec![b'x'; 20], b"\nok\n".to_vec(), vec![b'y'; 20]].concat();

        assert_eq!(
            lines(&input, 8).await,
            [
                Line::Oversize,
                Line::Request(b"ok\n".to_vec()),
                Line::Oversize
            ]
        );
    }

    #[test]
    fn invalid_requests_are_answered_with_their_id() {
        let encoded =
            |line: &[u8]| serde_json::to_value(parse_request(line).err().unwrap()).unwrap();

        assert_eq!(
            encoded(b"not json"),
            json!({"type": "error", "id": "", "code": "invalid", "message": "Invalid request."})
        );
        assert_eq!(encoded(br#"{"id":"7","method":"explode"}"#)["id"], "7");
        assert!(parse_request(br#"{"id":"8","method":"listChats","params":{}}"#).is_ok());
    }

    #[test]
    fn frames_fit_below_the_limit() {
        let result = |value| Frame::Result {
            id: "1".into(),
            value,
        };

        assert!(fits(&result(json!({}))));
        assert!(!fits(&result(json!("x".repeat(MAX_FRAME as usize)))));
    }
}
