mod commands;
mod protocol;
mod subscriptions;

use anyhow::Context;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    sync::{Semaphore, mpsc, oneshot},
};

use crate::application::{chat_service::ChatService, inference::InferenceService};
use protocol::{Request, failure, result};

const MAX_FRAME: u64 = 16 * 1024 * 1024;
type Output = mpsc::Sender<Value>;
type Subscriptions = Arc<Mutex<HashMap<String, oneshot::Sender<()>>>>;

struct Server {
    chats: Arc<ChatService>,
    inference: Arc<InferenceService>,
    output: Output,
    subscriptions: Subscriptions,
}

async fn write_frames(mut rx: mpsc::Receiver<Value>) -> anyhow::Result<()> {
    let mut stdout = tokio::io::stdout();
    while let Some(frame) = rx.recv().await {
        let mut bytes = serde_json::to_vec(&frame)?;
        if bytes.len() as u64 >= MAX_FRAME {
            bytes = serde_json::to_vec(
                &json!({"type":"error","id":frame["id"],"code":"oversize","message":"Response exceeds the frame limit."}),
            )?;
        }
        bytes.push(b'\n');
        stdout.write_all(&bytes).await?;
        stdout.flush().await?;
    }
    Ok(())
}

pub async fn serve(
    chats: Arc<ChatService>,
    inference: Arc<InferenceService>,
) -> anyhow::Result<()> {
    let (output, rx) = mpsc::channel(512);
    let server = Arc::new(Server {
        chats,
        inference,
        output: output.clone(),
        subscriptions: Default::default(),
    });
    let writer = tokio::spawn(write_frames(rx));
    output.send(json!({"type":"ready","version":1})).await?;
    let mut stdin = BufReader::new(tokio::io::stdin());
    let capacity = Arc::new(Semaphore::new(64));

    loop {
        let mut line = Vec::new();
        let n = (&mut stdin)
            .take(MAX_FRAME)
            .read_until(b'\n', &mut line)
            .await?;
        if n == 0 {
            break;
        }
        if !line.ends_with(b"\n") {
            output.send(json!({"type":"error","code":"oversize","message":"Request exceeds the frame limit."})).await?;
            while !line.ends_with(b"\n") {
                line.clear();
                if (&mut stdin)
                    .take(MAX_FRAME)
                    .read_until(b'\n', &mut line)
                    .await?
                    == 0
                {
                    break;
                }
            }
            continue;
        }
        let frame = serde_json::from_slice::<Value>(&line).unwrap_or_default();
        let id = frame["id"].as_str().unwrap_or_default().to_owned();
        let Ok(request) = serde_json::from_value::<Request>(frame) else {
            output
                .send(json!({"type":"error","id":id,"code":"invalid","message":"Invalid request."}))
                .await?;
            continue;
        };
        let permit = capacity.clone().acquire_owned().await?;
        let server = server.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let response = match server.execute(request).await {
                Ok(Some(value)) => result(&id, value),
                Ok(None) => return,
                Err(e) => failure(&id, e),
            };
            let _ = server.output.send(response).await;
        });
    }

    server.subscriptions.lock().unwrap().clear();
    drop(server);
    drop(output);
    tokio::time::timeout(std::time::Duration::from_secs(2), writer)
        .await
        .context("shutdown timed out")???;
    Ok(())
}
