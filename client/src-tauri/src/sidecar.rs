use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    process::Stdio,
    sync::{
        PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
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
const MAX_PENDING: usize = 128;

/// The chat engine process shared by every window.
#[derive(Default)]
pub struct Sidecar {
    engine: Mutex<Option<mpsc::Sender<Action>>>,
    /// Owner ID of each open window by label. A window that reuses a label gets a new ID.
    owners: std::sync::Mutex<HashMap<String, u64>>,
    last_owner: AtomicU64,
    last_request: AtomicU64,
}

struct Request {
    id: u64,
    method: Method,
    params: Value,
    owner: u64,
    events: Option<Channel<Value>>,
    reply: oneshot::Sender<Reply>,
}

enum Action {
    Request(Request),
    Cancel(u64),
    Closed(u64),
    Quit(oneshot::Sender<()>),
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    ListChats,
    ListArchivedChats,
    CreateChat,
    ArchiveChat,
    RestoreChat,
    DeleteChat,
    ListMessages,
    SendMessage,
    StopReply,
    SendNow,
    Subscribe,
    Unsubscribe,
    GetInference,
    ListConnections,
    AddConnection,
    UpdateConnection,
    RemoveConnection,
    AddModel,
    ListModels,
    ChooseModel,
    HideModel,
    GetExtractionModel,
    ChooseExtractionModel,
    GetThinking,
    SetThinking,
    GetContextSize,
    SetContextSize,
    InstallModel,
    PauseModel,
    UninstallModel,
    PinModel,
    ListAttachments,
    AttachDocument,
    RelinkAttachment,
    DetachAttachment,
    IndexDocument,
}

impl Method {
    /// Whether a successful call changes data that every window shows.
    fn changes_shared_state(&self) -> bool {
        matches!(
            self,
            Method::AddConnection
                | Method::UpdateConnection
                | Method::RemoveConnection
                | Method::AddModel
                | Method::InstallModel
                | Method::PauseModel
                | Method::UninstallModel
                | Method::PinModel
                | Method::ChooseModel
                | Method::ChooseExtractionModel
                | Method::SetThinking
                | Method::SetContextSize
                | Method::HideModel
                | Method::SendMessage
                | Method::SendNow
                | Method::CreateChat
                | Method::ArchiveChat
                | Method::RestoreChat
                | Method::DeleteChat
                | Method::AttachDocument
                | Method::RelinkAttachment
                | Method::DetachAttachment
                | Method::IndexDocument
        )
    }
}

struct Pending {
    response: oneshot::Sender<Reply>,
    subscription: Option<String>,
    method: Method,
}

#[derive(Default)]
struct Bridge {
    pending: HashMap<u64, Pending>,
    streams: HashMap<String, (u64, Channel<Value>)>,
}

fn line(frame: &Value) -> Vec<u8> {
    let mut bytes = frame.to_string().into_bytes();

    bytes.push(b'\n');

    bytes
}

fn unsubscribe(key: &str) -> Vec<u8> {
    line(&json!({"id":"cleanup","method":"unsubscribe","params":{"subscriptionId":key}}))
}

impl Bridge {
    fn encode(&mut self, request: Request) -> Option<Vec<u8>> {
        let Request {
            id,
            method,
            mut params,
            owner,
            events,
            reply,
        } = request;

        let subscription = match self.bind_subscription(&method, &mut params, owner, events) {
            Ok(subscription) => subscription,
            Err(message) => {
                let _ = reply.send(Err(message.into()));
                return None;
            }
        };

        let bytes =
            line(&json!({"type":"request","id":id.to_string(),"method":method,"params":params}));

        if bytes.len() > MAX_FRAME || self.pending.len() >= MAX_PENDING {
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
                method,
            },
        );

        Some(bytes)
    }

    /// Scopes a subscription ID to its window and registers or drops its event stream.
    /// Returns the scoped ID of a new subscription.
    fn bind_subscription(
        &mut self,
        method: &Method,
        params: &mut Value,
        owner: u64,
        events: Option<Channel<Value>>,
    ) -> Result<Option<String>, &'static str> {
        if !matches!(method, Method::Subscribe | Method::Unsubscribe) {
            return Ok(None);
        }

        let client_id = params["subscriptionId"]
            .as_str()
            .ok_or("Missing subscription ID")?;
        let key = format!("{owner}/{client_id}");

        params["subscriptionId"] = json!(key);

        if matches!(method, Method::Unsubscribe) {
            self.streams.remove(&key);
            return Ok(None);
        }

        let channel = events.ok_or("Missing subscription channel")?;

        self.streams.insert(key.clone(), (owner, channel));

        Ok(Some(key))
    }

    /// Forgets a request that its caller stopped waiting for and ends its event stream.
    fn cancel(&mut self, id: u64) -> Vec<u8> {
        let Some(key) = self
            .pending
            .remove(&id)
            .and_then(|pending| pending.subscription)
        else {
            return Vec::new();
        };

        self.streams.remove(&key);

        unsubscribe(&key)
    }

    fn close_window(&mut self, owner: u64) -> Vec<u8> {
        let mut bytes = Vec::new();

        self.streams.retain(|key, (stream_owner, _)| {
            if *stream_owner != owner {
                return true;
            }

            bytes.extend(unsubscribe(key));
            false
        });

        bytes
    }

    /// Routes an engine frame to its caller or event stream.
    /// Returns the method whose result other windows need to reload.
    fn dispatch(&mut self, mut frame: Value) -> Option<Method> {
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

            return None;
        }

        let request = frame["id"]
            .as_str()
            .and_then(|id| id.parse::<u64>().ok())
            .and_then(|id| self.pending.remove(&id))?;

        let success = frame["type"] == "result";
        let conflict = frame["code"] == "conflict";
        let notify = (success && request.method.changes_shared_state()) || conflict;

        let result = if success {
            Ok(frame["value"].take())
        } else {
            if let Some(key) = request.subscription {
                self.streams.remove(&key);
            }

            Err(json!({"code":frame["code"],"message":frame["message"]}))
        };

        let _ = request.response.send(result);

        notify.then_some(request.method)
    }
}

impl Sidecar {
    async fn connect(&self, app: &AppHandle) -> Result<mpsc::Sender<Action>, String> {
        let mut state = self.engine.lock().await;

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
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("Could not connect to the chat engine.".into());
        };
        let mut lines = BufReader::new(output).lines();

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
                            Some(Action::Cancel(id)) => Some(bridge.cancel(id)),
                            Some(Action::Closed(owner)) => Some(bridge.close_window(owner)),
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

                        if let Some(method) = bridge.dispatch(frame) {
                            let _ = app.emit("chat-changed", method);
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

    /// The owner ID of a window, kept until the window is destroyed.
    fn owner(&self, label: &str) -> u64 {
        let mut owners = self.owners.lock().unwrap_or_else(PoisonError::into_inner);

        *owners
            .entry(label.to_owned())
            .or_insert_with(|| self.last_owner.fetch_add(1, Ordering::Relaxed) + 1)
    }

    fn forget_window(&self, label: &str) -> Option<u64> {
        self.owners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(label)
    }

    /// Ends the event streams of a destroyed window.
    /// A window opened later with the same label keeps its own streams.
    pub fn close_window(&self, app: &AppHandle, label: &str) {
        let Some(owner) = self.forget_window(label) else {
            return;
        };

        let app = app.clone();

        tauri::async_runtime::spawn(async move {
            if let Some(tx) = app.state::<Sidecar>().engine.lock().await.as_ref() {
                let _ = tx.send(Action::Closed(owner)).await;
            }
        });
    }

    pub async fn shutdown(&self) {
        if let Some(tx) = self.engine.lock().await.take() {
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
    let seconds = if matches!(method, Method::AddConnection | Method::UpdateConnection) {
        105
    } else {
        30
    };
    let owner = state.owner(window.label());
    let id = state.last_request.fetch_add(1, Ordering::Relaxed) + 1;

    let tx = state.connect(window.app_handle()).await?;
    let (reply, rx) = oneshot::channel();

    tx.send(Action::Request(Request {
        id,
        method,
        params,
        owner,
        events: events.map(|id| id.channel_on(window)),
        reply,
    }))
    .await
    .map_err(|_| UNAVAILABLE)?;

    let Ok(response) = timeout(Duration::from_secs(seconds), rx).await else {
        let _ = tx.send(Action::Cancel(id)).await;
        return Err("Chat request timed out.".into());
    };

    response.map_err(|_| UNAVAILABLE)?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(id: u64, owner: u64, method: Method) -> (Request, oneshot::Receiver<Reply>) {
        let (reply, rx) = oneshot::channel();

        (
            Request {
                id,
                method,
                params: json!({"subscriptionId":"events"}),
                owner,
                events: Some(Channel::new(|_| Ok(()))),
                reply,
            },
            rx,
        )
    }

    #[test]
    fn chat_and_attachment_changes_notify_other_windows() {
        let mut bridge = Bridge::default();

        for (id, (method, name, notify)) in [
            (Method::ListArchivedChats, "listArchivedChats", false),
            (Method::ArchiveChat, "archiveChat", true),
            (Method::RestoreChat, "restoreChat", true),
            (Method::DeleteChat, "deleteChat", true),
            (Method::ListAttachments, "listAttachments", false),
            (Method::AttachDocument, "attachDocument", true),
            (Method::RelinkAttachment, "relinkAttachment", true),
            (Method::DetachAttachment, "detachAttachment", true),
            (Method::IndexDocument, "indexDocument", true),
        ]
        .into_iter()
        .enumerate()
        {
            let id = id as u64 + 1;
            let (request, _) = request(id, 1, method);
            let frame: Value = serde_json::from_slice(&bridge.encode(request).unwrap()).unwrap();

            assert_eq!(frame["id"], id.to_string());
            assert_eq!(frame["method"], name);
            assert_eq!(bridge.pending[&id].method.changes_shared_state(), notify);
        }
    }

    #[test]
    fn closing_a_window_keeps_other_subscriptions_alive() {
        let mut bridge = Bridge::default();

        for owner in [1, 2] {
            let (request, _) = request(owner, owner, Method::Subscribe);
            let bytes = bridge.encode(request).unwrap();
            let frame: Value = serde_json::from_slice(&bytes).unwrap();

            assert_eq!(frame["params"]["subscriptionId"], format!("{owner}/events"));
        }

        let cleanup: Value = serde_json::from_slice(&bridge.close_window(1)).unwrap();

        assert_eq!(cleanup["method"], "unsubscribe");
        assert_eq!(cleanup["params"]["subscriptionId"], "1/events");
        assert_eq!(bridge.streams.len(), 1);

        bridge.dispatch(json!({"subscriptionId":"2/events","event":"finished"}));

        assert!(bridge.streams.is_empty());
    }

    #[test]
    fn a_window_that_reuses_a_label_gets_a_new_owner() {
        let sidecar = Sidecar::default();
        let first = sidecar.owner("chat-1");

        assert_eq!(sidecar.owner("chat-1"), first);
        assert_ne!(sidecar.owner("main"), first);
        assert_eq!(sidecar.forget_window("chat-1"), Some(first));
        assert_ne!(sidecar.owner("chat-1"), first);
        assert_eq!(sidecar.forget_window("missing"), None);
    }

    #[test]
    fn a_cancelled_request_frees_its_slot_and_stream() {
        let mut bridge = Bridge::default();
        let (subscribe, _) = request(1, 1, Method::Subscribe);
        let (list, _) = request(2, 1, Method::ListChats);

        bridge.encode(subscribe).unwrap();
        bridge.encode(list).unwrap();

        let cleanup: Value = serde_json::from_slice(&bridge.cancel(1)).unwrap();

        assert_eq!(cleanup["params"]["subscriptionId"], "1/events");
        assert!(bridge.streams.is_empty());
        assert!(bridge.cancel(2).is_empty());
        assert!(bridge.pending.is_empty());
        assert!(
            bridge
                .dispatch(json!({"id":"1","type":"result","value":{}}))
                .is_none()
        );
    }

    #[test]
    fn responses_follow_request_ids_even_when_the_engine_reorders_them() {
        let mut bridge = Bridge::default();
        let (first, mut a) = request(1, 1, Method::AddConnection);
        let (second, mut b) = request(2, 1, Method::ListChats);

        bridge.encode(first).unwrap();
        bridge.encode(second).unwrap();

        assert!(
            bridge
                .dispatch(json!({"id":"2","type":"result","value":[]}))
                .is_none()
        );
        assert_eq!(b.try_recv().unwrap().unwrap(), json!([]));
        assert!(matches!(
            bridge.dispatch(json!({"id":"1","type":"error","code":"conflict","message":"stale"})),
            Some(Method::AddConnection)
        ));
        assert_eq!(
            a.try_recv().unwrap().unwrap_err(),
            json!({"code":"conflict","message":"stale"})
        );
        assert!(bridge.pending.is_empty());
    }
}
