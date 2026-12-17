use axum::{Json, Router, routing::post};
use engine::application::inference::validate_endpoint;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdout, Command},
    time::timeout,
};
use uuid::Uuid;

struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("chat-test-{}", Uuid::now_v7())))
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Session {
    child: Child,
    output: Lines<BufReader<ChildStdout>>,
}

impl Session {
    async fn start(path: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_engine"))
            .args(["--transport", "stdio"])
            .arg(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut session = Self { child, output };
        assert_eq!(session.read().await, json!({"type":"ready","version":1}));
        session
    }

    async fn read(&mut self) -> Value {
        let line = timeout(Duration::from_secs(8), self.output.next_line())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        serde_json::from_str(&line).unwrap()
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = Uuid::now_v7();
        let frame = json!({"id":id,"method":method,"params":params});
        self.child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(format!("{frame}\n").as_bytes())
            .await
            .unwrap();
        let response = self.read().await;
        assert_eq!(response["id"], json!(id), "{response}");
        response
    }

    async fn call(&mut self, method: &str, params: Value) -> Value {
        let response = self.request(method, params).await;
        assert_eq!(response["type"], "result", "{response}");
        response["value"].clone()
    }

    /// Connects a custom server and returns its ID.
    async fn connect(&mut self, endpoint: &str) -> Value {
        let edit = json!({"provider":"custom","endpoint":endpoint});

        self.call("addConnection", edit).await["id"].clone()
    }

    /// Adds a server with one model, makes it the default for new chats and opens a chat on it.
    async fn configure(&mut self, endpoint: &str, model: &str) -> (Value, Value) {
        let connection = self.connect(endpoint).await;
        let settings = self
            .call("addModel", json!({"connectionId":connection,"model":model}))
            .await;
        let default = self.call("getInference", json!({})).await;
        self.call(
            "chooseModel",
            json!({"expected":default["revision"],"revision":settings["revision"]}),
        )
        .await;
        let chat = self
            .call(
                "createChat",
                json!({"title":model,"revision":settings["revision"]}),
            )
            .await;
        (chat["id"].clone(), settings["revision"].clone())
    }

    async fn close(mut self) {
        drop(self.child.stdin.take());
        assert!(
            timeout(Duration::from_secs(5), self.child.wait())
                .await
                .unwrap()
                .unwrap()
                .success()
        );
    }
}

async fn endpoint(name: &'static str) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = Router::new().route(
        "/generate",
        post(move |Json(body): Json<Value>| async move {
            assert_eq!(body["model"], name);
            assert!(body.get("chat_template_kwargs").is_none());
            let messages = body["messages"].as_array().unwrap();
            let prompt = &messages.last().unwrap()["content"];
            if prompt == "follow up" {
                assert_eq!(name, "beta");
                assert_eq!(
                    &messages[1..],
                    &[
                        json!({"role":"user","content":"hello"}),
                        json!({"role":"assistant","content":"alpha"}),
                        json!({"role":"user","content":"follow up"}),
                    ]
                );
            }
            if prompt == "wait" {
                std::future::pending::<()>().await;
            }
            let frame = json!({"choices":[{"delta":{"content":name},"finish_reason":"stop"}]});
            format!("data: {frame}\n\ndata: [DONE]\n\n")
        }),
    );
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}/generate")
}

#[tokio::test]
async fn ipc_distinguishes_invalid_and_missing_chats() {
    let dir = Directory::new();
    let mut session = Session::start(&dir.0).await;
    assert_eq!(session.call("listChats", json!({})).await, json!([]));

    for (chat, code) in [
        ("invalid".to_owned(), "invalid"),
        (Uuid::now_v7().to_string(), "notFound"),
    ] {
        let response = session
            .request("listMessages", json!({"chatId":chat}))
            .await;
        assert_eq!(response["code"], code);
    }

    session.close().await;
}

#[tokio::test]
async fn each_chat_streams_from_its_own_endpoint_and_replays_after_a_cursor() {
    let dir = Directory::new();
    let mut session = Session::start(&dir.0).await;
    session
        .child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"invalid\n")
        .await
        .unwrap();
    assert_eq!(session.read().await["code"], "invalid");
    let a = session.configure(&endpoint("alpha").await, "alpha").await;
    let b = session.configure(&endpoint("beta").await, "beta").await;
    for ((chat, revision), name) in [(&a, "alpha"), (&b, "beta")] {
        let prompt = json!({"chatId":chat,"revision":revision,"clientRequestId":Uuid::now_v7(),"content":"hello"});
        let reply = session.call("sendMessage", prompt.clone()).await;
        assert_eq!(reply["status"], "generating");
        let subscription = json!({"chatId":chat,"replyId":reply["id"],"subscriptionId":"window-1"});
        session.call("subscribe", subscription.clone()).await;
        let start = session.read().await;
        assert_eq!(start["event"], "started");
        assert_eq!(session.read().await["data"]["text"], name);
        assert_eq!(session.read().await["event"], "finished");
        let mut resume = subscription;
        resume["after"] = start["entryId"].clone();
        session.call("subscribe", resume).await;
        assert_eq!(session.read().await["data"]["text"], name);
        assert_eq!(session.read().await["event"], "finished");
        session.call("sendMessage", prompt).await;
        let history = session.call("listMessages", json!({"chatId":chat})).await;
        assert_eq!(history.as_array().unwrap().len(), 2);
        assert_eq!(history[1]["content"], name);
    }
    session.close().await;

    let mut session = Session::start(&dir.0).await;
    assert_eq!(
        session.call("getInference", json!({"chatId":a.0})).await["revision"],
        a.1
    );
    assert_eq!(
        session.call("getInference", json!({})).await["revision"],
        b.1
    );
    session.close().await;
}

#[tokio::test]
async fn switching_models_forwards_only_the_selected_chats_completed_history() {
    let dir = Directory::new();
    let mut session = Session::start(&dir.0).await;
    let (chat, alpha) = session.configure(&endpoint("alpha").await, "alpha").await;
    let (_, beta) = session.configure(&endpoint("beta").await, "beta").await;
    for (revision, content, answer) in [(&alpha, "hello", "alpha"), (&beta, "follow up", "beta")] {
        if revision == &beta {
            session
                .call(
                    "chooseModel",
                    json!({"chatId":chat,"expected":alpha,"revision":beta}),
                )
                .await;
        }
        let reply = session.call("sendMessage",json!({"chatId":chat,"revision":revision,"content":content,"clientRequestId":Uuid::now_v7()})).await;
        session
            .call(
                "subscribe",
                json!({"chatId":chat,"replyId":reply["id"],"subscriptionId":"window"}),
            )
            .await;
        assert_eq!(session.read().await["event"], "started");
        assert_eq!(session.read().await["data"]["text"], answer);
        assert_eq!(session.read().await["event"], "finished");
    }
    session.close().await;
}

#[tokio::test]
async fn the_library_lists_local_models_and_preserves_chat_selections() {
    let dir = Directory::new();
    let mut session = Session::start(&dir.0).await;
    let items = session.call("listModels", json!({})).await;
    let models = items.as_array().unwrap();
    assert_eq!(models.len(), 22);
    assert!(
        models
            .iter()
            .all(|m| m["status"]["state"] == "missing" && m["size"].as_u64().unwrap() > 0)
    );
    assert!(models.iter().all(|m| m["pinned"] == true));
    assert_eq!(
        session
            .request("uninstallModel", json!({"model":"Unknown"}))
            .await["code"],
        "invalid"
    );
    let local = &models[0]["revision"];
    let missing = json!({"expected":local, "revision":local});
    assert_eq!(
        session.request("chooseModel", missing).await["code"],
        "invalid"
    );
    assert_eq!(
        session
            .request("installModel", json!({"model":"unknown"}))
            .await["code"],
        "invalid"
    );

    let url = endpoint("alpha").await;
    let insecure = json!({"provider":"custom","endpoint":"http://example.com/generate"});
    assert_eq!(
        session.request("addConnection", insecure).await["code"],
        "invalid"
    );
    let keyless = json!({"provider":"anthropic"});
    assert_eq!(
        session.request("addConnection", keyless).await["code"],
        "invalid"
    );
    assert_eq!(session.call("listModels", json!({})).await, items);

    let (chat, alpha) = session.configure(&url, "alpha").await;
    let connections = session.call("listConnections", json!({})).await;
    let again = json!({"connectionId":connections[0]["id"],"model":"alpha"});
    assert_eq!(session.request("addModel", again).await["code"], "invalid");
    session
        .call("pinModel", json!({"revision":alpha,"pinned":false}))
        .await;
    let (_, beta) = session.configure(&endpoint("beta").await, "beta").await;
    let change = json!({"expected":beta,"revision":alpha});
    session.call("chooseModel", change.clone()).await;
    assert_eq!(
        session.request("chooseModel", change).await["code"],
        "conflict"
    );
    let select = json!({"expected":alpha,"revision":beta,"chatId":chat});
    session.call("chooseModel", select).await;
    assert_eq!(
        session.call("getInference", json!({})).await["revision"],
        alpha
    );
    session.call("hideModel", json!({"revision":beta})).await;
    let library = session.call("listModels", json!({})).await;
    assert_eq!(library.as_array().unwrap().len(), 23);
    assert_eq!(library[22]["revision"], alpha);
    assert_eq!(library[22]["status"]["state"], "ready");
    assert_eq!(library[22]["pinned"], false);
    assert_eq!(library[22]["connectionId"], connections[0]["id"]);
    assert_eq!(
        session.call("getInference", json!({"chatId":chat})).await["revision"],
        beta
    );
    assert_eq!(
        session
            .request("createChat", json!({"revision":beta,"title":"stale"}))
            .await["code"],
        "conflict"
    );
    session.close().await;
}

#[tokio::test]
async fn editing_a_connection_replaces_its_models_and_moves_chats_only_to_the_same_url() {
    let dir = Directory::new();
    let mut session = Session::start(&dir.0).await;
    let url = endpoint("alpha").await;
    let (chat, alpha) = session.configure(&url, "alpha").await;
    let id = session.call("listConnections", json!({})).await[0]["id"].clone();
    let external = |library: &Value| -> Vec<Value> {
        library
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["provider"] != "local")
            .map(|item| item["revision"].clone())
            .collect()
    };

    let same_url = json!({"id":id,"provider":"custom","endpoint":url});
    session.call("updateConnection", same_url).await;
    let [same] = external(&session.call("listModels", json!({})).await)
        .try_into()
        .unwrap();
    assert_ne!(same, alpha);
    assert_eq!(
        session.call("getInference", json!({"chatId":chat})).await["revision"],
        same
    );
    assert_eq!(
        session.call("getInference", json!({})).await["revision"],
        same
    );

    let moved = json!({"id":id,"provider":"custom","endpoint":endpoint("alpha").await});
    session.call("updateConnection", moved).await;
    let library = session.call("listModels", json!({})).await;
    let [new_url] = external(&library).try_into().unwrap();
    assert_eq!(
        session.call("getInference", json!({"chatId":chat})).await["revision"],
        same
    );
    assert_eq!(
        session.call("getInference", json!({})).await["revision"],
        new_url
    );

    let broken = json!({"id":id,"provider":"custom","endpoint":"http://example.com/generate"});
    assert_eq!(
        session.request("updateConnection", broken).await["code"],
        "invalid"
    );
    let hosted = json!({"id":id,"provider":"openai","key":"sk-test"});
    assert_eq!(
        session.request("updateConnection", hosted).await["code"],
        "invalid"
    );
    assert_eq!(session.call("listModels", json!({})).await, library);

    session.call("removeConnection", json!({"id":id})).await;
    assert!(external(&session.call("listModels", json!({})).await).is_empty());
    assert_eq!(
        session.call("getInference", json!({"chatId":chat})).await["revision"],
        same
    );
    session.close().await;
}

#[tokio::test]
async fn stop_pauses_and_recovery_preserves_the_queue() {
    let dir = Directory::new();
    let mut session = Session::start(&dir.0).await;
    let url = endpoint("alpha").await;
    let (chat, revision) = session.configure(&url, "alpha").await;
    let prompt = || json!({"chatId":chat,"revision":revision,"clientRequestId":Uuid::now_v7(),"content":"wait"});
    let active = session.call("sendMessage", prompt()).await;
    let queued = session.call("sendMessage", prompt()).await;
    assert_eq!(queued["status"], "queued");
    let (_, other) = session.configure(&endpoint("beta").await, "beta").await;
    let edit = json!({"chatId":chat,"expected":revision,"revision":other});
    assert_eq!(
        session.request("chooseModel", edit.clone()).await["code"],
        "conflict"
    );
    let target = json!({"chatId":chat,"replyId":active["id"]});
    session.call("stopReply", target).await;
    session
        .call(
            "subscribe",
            json!({"chatId":chat,"replyId":active["id"],"subscriptionId":"s"}),
        )
        .await;
    assert_eq!(session.read().await["event"], "started");
    assert_eq!(session.read().await["event"], "interrupted");
    let saved = session.call("chooseModel", edit.clone()).await;
    assert_eq!(
        session.request("chooseModel", edit).await["code"],
        "conflict"
    );
    assert_eq!(
        session.request("sendMessage", prompt()).await["code"],
        "conflict"
    );
    let resume = json!({"chatId":chat,"revision":saved["revision"],"queuedId":queued["id"]});
    assert_eq!(session.call("sendNow", resume).await["action"], "started");
    let mut next = prompt();
    next["revision"] = saved["revision"].clone();
    session.call("sendMessage", next).await;
    session.child.kill().await.unwrap();

    let mut session = Session::start(&dir.0).await;
    let history = session.call("listMessages", json!({"chatId":chat})).await;
    assert_eq!(history[3]["status"], "failed");
    assert_eq!(history[4]["status"], "queued");
    session.close().await;
}

#[test]
fn accepts_only_loopback_http_and_clean_https_endpoints() {
    for endpoint in [
        "http://localhost:12434/generate",
        "http://127.0.0.1:5000",
        "http://[::1]:8000",
        "https://example.org/api",
    ] {
        assert!(validate_endpoint(endpoint).is_ok());
    }
    for endpoint in [
        "http://localhost.example.org",
        "ftp://localhost",
        "https://key@example.org",
        "https://example.org/?key=test",
        "https://example.org/#fragment",
    ] {
        assert!(validate_endpoint(endpoint).is_err());
    }
}

#[tokio::test]
async fn attachments_round_trip_over_ipc() {
    let dir = Directory::new();
    let mut session = Session::start(&dir.0).await;
    let (chat, _) = session.configure(&endpoint("alpha").await, "alpha").await;

    let path = dir.0.join("book.pdf");
    std::fs::write(&path, "%PDF-1.7\nbook").unwrap();

    let attached = session
        .call("attachDocument", json!({"chatId":chat,"path":path}))
        .await;
    assert_eq!(attached["name"], "book.pdf");
    assert_eq!(attached["available"], true);
    assert_eq!(
        session
            .call("listAttachments", json!({"chatId":chat}))
            .await,
        json!([attached])
    );

    let other = dir.0.join("other.pdf");
    std::fs::write(&other, "%PDF-1.7\nother").unwrap();
    let mismatch = session
        .request(
            "relinkAttachment",
            json!({"chatId":chat,"attachmentId":attached["id"],"path":other}),
        )
        .await;
    assert_eq!(mismatch["code"], "mismatch");

    let missing = session
        .request("listAttachments", json!({"chatId":Uuid::now_v7()}))
        .await;
    assert_eq!(missing["code"], "notFound");

    session
        .call(
            "detachAttachment",
            json!({"chatId":chat,"attachmentId":attached["id"]}),
        )
        .await;
    assert_eq!(
        session
            .call("listAttachments", json!({"chatId":chat}))
            .await,
        json!([])
    );

    session.close().await;
}

#[tokio::test]
async fn archived_chats_leave_the_list_until_restored_or_deleted() {
    let dir = Directory::new();
    let mut session = Session::start(&dir.0).await;
    let (chat, _) = session.configure(&endpoint("alpha").await, "alpha").await;

    let path = dir.0.join("book.pdf");
    std::fs::write(&path, "%PDF-1.7\nbook").unwrap();
    session
        .call("attachDocument", json!({"chatId":chat,"path":path}))
        .await;

    session.call("archiveChat", json!({"chatId":chat})).await;
    assert_eq!(session.call("listChats", json!({})).await, json!([]));
    let archived = session.call("listArchivedChats", json!({})).await;
    assert_eq!(archived[0]["id"], chat);
    assert!(archived[0]["archivedAt"].as_i64().unwrap() > 0);

    session.call("restoreChat", json!({"chatId":chat})).await;
    assert_eq!(session.call("listChats", json!({})).await[0]["id"], chat);
    assert_eq!(
        session.call("listArchivedChats", json!({})).await,
        json!([])
    );

    session.call("deleteChat", json!({"chatId":chat})).await;
    assert_eq!(session.call("listChats", json!({})).await, json!([]));
    let gone = session
        .request("listMessages", json!({"chatId":chat}))
        .await;
    assert_eq!(gone["code"], "notFound");
    let again = session.request("deleteChat", json!({"chatId":chat})).await;
    assert_eq!(again["code"], "notFound");

    session.close().await;
}
