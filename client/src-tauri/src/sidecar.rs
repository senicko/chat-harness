use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, process::Stdio, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State, Webview, ipc::Channel};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
    sync::{Mutex, mpsc, oneshot},
    time::timeout,
};

type Reply = Result<Value, Value>;
const UNAVAILABLE: &str = "Chat engine disconnected. Reload to reconnect.";
const MAX_FRAME: usize = 16 * 1024 * 1024;

#[derive(Default)]
pub struct Sidecar(Mutex<Option<mpsc::Sender<Action>>>);

struct Request {
    method: Method,
    params: Value,
    owner: String,
    events: Option<Channel<Value>>,
    reply: oneshot::Sender<Reply>,
}

enum Action {
    Request(Request),
    Closed(String),
    Quit(oneshot::Sender<()>),
}

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    ListChats,
    CreateChat,
    ListMessages,
    SendMessage,
    StopReply,
    SendNow,
    Subscribe,
    Unsubscribe,
    GetInference,
    AddEndpoint,
    ListModels,
    ChooseModel,
    HideModel,
    InstallModel,
    CancelInstall,
}

struct Pending {
    response: oneshot::Sender<Reply>,
    subscription: Option<String>,
    notify: bool,
}

#[derive(Default)]
struct Bridge {
    pending: HashMap<String, Pending>,
    streams: HashMap<String, (String, Channel<Value>)>,
    sequence: u64,
}

impl Bridge {
    fn encode(&mut self, request: Request) -> Option<Vec<u8>> {
        let Request {
            method,
            mut params,
            owner,
            events,
            reply,
        } = request;
        self.sequence += 1;
        let id = self.sequence.to_string();
        let notify = matches!(
            method,
            Method::AddEndpoint
                | Method::InstallModel
                | Method::CancelInstall
                | Method::ChooseModel
                | Method::HideModel
                | Method::SendMessage
                | Method::SendNow
                | Method::CreateChat
        );
        let mut subscription = None;

        if matches!(method, Method::Subscribe | Method::Unsubscribe) {
            let Some(client_id) = params["subscriptionId"].as_str() else {
                let _ = reply.send(Err("Missing subscription ID".into()));
                return None;
            };
            let key = format!("{owner}/{client_id}");
            params["subscriptionId"] = json!(key);
            if matches!(method, Method::Subscribe) {
                let Some(channel) = events else {
                    let _ = reply.send(Err("Missing subscription channel".into()));
                    return None;
                };
                self.streams.insert(key.clone(), (owner, channel));
                subscription = Some(key);
            } else {
                self.streams.remove(&key);
            }
        }

        let frame = json!({"type":"request","id":id,"method":method,"params":params});
        let mut bytes = frame.to_string().into_bytes();
        bytes.push(b'\n');
        if bytes.len() > MAX_FRAME || self.pending.len() >= 128 {
            if let Some(key) = subscription {
                self.streams.remove(&key);
            }
            let _ = reply.send(Err("Request too large or too many pending requests.".into()));
            return None;
        }

        self.pending.insert(
            id,
            Pending {
                response: reply,
                subscription,
                notify,
            },
        );
        Some(bytes)
    }

    fn close_window(&mut self, label: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.streams.retain(|key, (owner, _)| {
            if owner != label {
                return true;
            }
            let frame =
                json!({"id":"cleanup","method":"unsubscribe","params":{"subscriptionId":key}});
            bytes.extend_from_slice(frame.to_string().as_bytes());
            bytes.push(b'\n');
            false
        });
        bytes
    }

    fn dispatch(&mut self, mut frame: Value) -> bool {
        if let Some(key) = frame["subscriptionId"].as_str() {
            if let Some((_, channel)) = self.streams.get(key) {
                let terminal = matches!(
                    frame["event"].as_str(),
                    Some("failed" | "finished" | "interrupted" | "disconnected")
                );
                if channel.send(frame.clone()).is_err() || terminal {
                    self.streams.remove(key);
                }
            }
            return false;
        }

        let Some(request) = frame["id"].as_str().and_then(|id| self.pending.remove(id)) else {
            return false;
        };
        let success = frame["type"] == "result";
        let notify = success && request.notify || frame["code"] == "conflict";
        let result = if success {
            Ok(frame["value"].take())
        } else {
            if let Some(key) = request.subscription {
                self.streams.remove(&key);
            }
            Err(json!({"code":frame["code"],"message":frame["message"]}))
        };
        let _ = request.response.send(result);
        notify
    }
}

impl Sidecar {
    async fn connect(&self, app: &AppHandle) -> Result<mpsc::Sender<Action>, String> {
        let mut state = self.0.lock().await;
        if let Some(tx) = state.as_ref().filter(|tx| !tx.is_closed()) {
            return Ok(tx.clone());
        }
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("engine");
        let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
        let mut child = Command::new(path)
            .args(["--transport", "stdio"])
            .arg(data)
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not start chat engine: {e}"))?;
        let mut input = child.stdin.take().unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let ready = timeout(Duration::from_secs(15), lines.next_line())
            .await
            .map_err(|_| "Engine startup timed out.")?
            .ok()
            .flatten()
            .ok_or("Could not open chat storage. Check whether another instance is running.")?;
        if serde_json::from_str::<Value>(&ready).ok() != Some(json!({"type":"ready","version":1})) {
            return Err("Incompatible chat engine. Reinstall the app.".into());
        }

        let (tx, mut rx) = mpsc::channel(128);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut bridge = Bridge::default();
            let shutdown = loop {
                tokio::select! {
                    action = rx.recv() => {
                        let bytes = match action {
                            Some(Action::Request(request)) => bridge.encode(request),
                            Some(Action::Closed(label)) => Some(bridge.close_window(&label)),
                            Some(Action::Quit(done)) => break Some(done),
                            None => break None,
                        };
                        if let Some(bytes) = bytes && input.write_all(&bytes).await.is_err() {
                            break None;
                        }
                    }
                    line = lines.next_line() => {
                        let Ok(Some(line)) = line else { break None };
                        let Ok(frame) = serde_json::from_str::<Value>(&line) else { break None };
                        if bridge.dispatch(frame) {
                            let _ = app.emit("chat-changed", ());
                        }
                    }
                }
            };
            rx.close();
            drop(input);
            drop(bridge.pending);
            for (_, (_, channel)) in bridge.streams {
                let _ = channel.send(json!({"event":"disconnected"}));
            }

            if timeout(Duration::from_secs(3), child.wait()).await.is_err() {
                let _ = child.kill().await;
            }
            if let Some(done) = shutdown {
                let _ = done.send(());
            } else {
                let _ = app.emit("chat-changed", ());
            }
        });
        *state = Some(tx.clone());
        Ok(tx)
    }

    pub async fn close_window(&self, label: String) {
        if let Some(tx) = self.0.lock().await.as_ref() {
            let _ = tx.send(Action::Closed(label)).await;
        }
    }

    pub async fn shutdown(&self) {
        if let Some(tx) = self.0.lock().await.take() {
            let (done, wait) = oneshot::channel();
            let _ = tx.send(Action::Quit(done)).await;
            let _ = timeout(Duration::from_secs(4), wait).await;
        }
    }
}

#[tauri::command]
pub async fn chat_request(
    window: Webview,
    state: State<'_, Sidecar>,
    method: Method,
    params: Value,
    events: Option<tauri::ipc::JavaScriptChannelId>,
) -> Reply {
    let seconds = if matches!(method, Method::AddEndpoint) {
        105
    } else {
        30
    };
    let tx = state.connect(window.app_handle()).await?;
    let (reply, rx) = oneshot::channel();
    tx.send(Action::Request(Request {
        method,
        params,
        owner: window.label().to_owned(),
        events: events.map(|id| id.channel_on(window)),
        reply,
    }))
    .await
    .map_err(|_| UNAVAILABLE)?;
    timeout(Duration::from_secs(seconds), rx)
        .await
        .map_err(|_| "Chat request timed out.")?
        .map_err(|_| UNAVAILABLE)?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(owner: &str, method: Method) -> (Request, oneshot::Receiver<Reply>) {
        let (reply, rx) = oneshot::channel();
        (
            Request {
                method,
                params: json!({"subscriptionId":"events"}),
                owner: owner.into(),
                events: Some(Channel::new(|_| Ok(()))),
                reply,
            },
            rx,
        )
    }

    #[test]
    fn closing_a_window_keeps_other_subscriptions_alive() {
        let mut bridge = Bridge::default();
        for owner in ["main", "chat-1"] {
            let (request, _) = request(owner, Method::Subscribe);
            let bytes = bridge.encode(request).unwrap();
            let frame: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(frame["params"]["subscriptionId"], format!("{owner}/events"));
        }

        let cleanup: Value = serde_json::from_slice(&bridge.close_window("main")).unwrap();
        assert_eq!(cleanup["method"], "unsubscribe");
        assert_eq!(cleanup["params"]["subscriptionId"], "main/events");
        assert_eq!(bridge.streams.len(), 1);

        bridge.dispatch(json!({"subscriptionId":"chat-1/events","event":"finished"}));
        assert!(bridge.streams.is_empty());
    }

    #[test]
    fn responses_follow_request_ids_even_when_the_engine_reorders_them() {
        let mut bridge = Bridge::default();
        let (first, mut a) = request("main", Method::AddEndpoint);
        let (second, mut b) = request("main", Method::ListChats);
        bridge.encode(first).unwrap();
        bridge.encode(second).unwrap();

        assert!(!bridge.dispatch(json!({"id":"2","type":"result","value":[]})));
        assert_eq!(b.try_recv().unwrap().unwrap(), json!([]));
        assert!(
            bridge.dispatch(json!({"id":"1","type":"error","code":"conflict","message":"stale"}))
        );
        assert_eq!(
            a.try_recv().unwrap().unwrap_err(),
            json!({"code":"conflict","message":"stale"})
        );
        assert!(bridge.pending.is_empty());
    }
}
