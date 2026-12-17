use std::{
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};

use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, ChildStderr, Command},
    sync::{oneshot, watch},
};

use super::{
    LlamaServer, Process, STARTUP, catalog::EMBEDDING, downloads::watch_downloads,
    embedding::EMBEDDING_PRESET,
};
use crate::domain::inference::ContextSize;

const STOP_GRACE: Duration = Duration::from_secs(3);

impl LlamaServer {
    /// Launches a server process with the given context size and makes it the latest one.
    pub(super) async fn spawn(&self, context: ContextSize) -> anyhow::Result<()> {
        let launch = &self.launch;

        tokio::fs::write(&launch.preset, preset_file(context)).await?;
        let _ = tokio::fs::remove_file(&launch.socket).await;

        let child = Command::new(&launch.executable)
            .env_clear()
            .env("LLAMA_CACHE", &launch.cache)
            .args([
                "--no-ui",
                "--no-mmproj",
                "--reasoning",
                "auto",
                "--models-max",
                "2",
            ])
            .args(["--sleep-idle-seconds", "600", "--models-preset"])
            .arg(&launch.preset)
            .arg("--host")
            .arg(&launch.socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .inspect_err(|error| tracing::warn!("could not launch llama-server: {error}"))
            .ok();

        let (exit, exited) = watch::channel(child.is_none());
        let (resume, resumed) = watch::channel(child.is_none());
        let mut process = Process {
            launched: child.as_ref().map(|_| Instant::now()),
            exited: exited.clone(),
            resumed,
            stop: None,
            context,
        };

        let Some(mut child) = child else {
            *self.process.lock() = process;

            return Ok(());
        };

        if let Some(pid) = child.id()
            && let Err(error) = tokio::fs::write(&launch.pid_file, pid.to_string()).await
        {
            tracing::warn!("could not record the llama-server process: {error}");
        }

        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(forward_output(stderr));
        }

        let (stop, stopped) = oneshot::channel();
        process.stop = Some(stop);
        *self.process.lock() = process;

        tokio::spawn(supervise(child, exit, stopped));
        tokio::spawn(watch_downloads(
            self.client.clone(),
            self.progress.clone(),
            exited,
        ));

        if let Some(this) = self.this.upgrade() {
            tokio::spawn(this.resume_downloads(resume));
        }

        Ok(())
    }

    /// Whether the server is restarting, or running and may still be starting.
    pub(super) fn starting(&self) -> bool {
        let process = self.process.lock();

        self.restarting.try_lock().is_err()
            || process.launched.is_some_and(|at| at.elapsed() < STARTUP)
                && !*process.exited.borrow()
    }
}

/// Stops the server whose process id an earlier run recorded, when that process is still this
/// data directory's llama-server. Asks it to stop first and kills it after a grace period.
pub(super) async fn stop_leftover(pid_file: &Path, executable: &Path, socket: &Path) {
    let Some(pid) = tokio::fs::read_to_string(pid_file)
        .await
        .ok()
        .and_then(|pid| pid.trim().parse::<u32>().ok())
    else {
        return;
    };

    if !is_server(pid, executable, socket).await {
        return;
    }

    tracing::warn!("stopping llama-server {pid} left by an earlier run");
    signal(pid, "TERM").await;

    let deadline = Instant::now() + STOP_GRACE;

    while Instant::now() < deadline {
        if !signal(pid, "0").await {
            return;
        }

        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    signal(pid, "KILL").await;
}

/// Whether a process runs the given server executable on the given socket.
async fn is_server(pid: u32, executable: &Path, socket: &Path) -> bool {
    let output = Command::new("/bin/ps")
        .args(["-o", "command=", "-p", &pid.to_string()])
        .output()
        .await;

    output.is_ok_and(|output| {
        server_command(&String::from_utf8_lossy(&output.stdout), executable, socket)
    })
}

/// Whether a command line starts the given server executable on the given socket.
fn server_command(command: &str, executable: &Path, socket: &Path) -> bool {
    let command = command.trim();

    command.starts_with(&*executable.to_string_lossy())
        && command.ends_with(&format!("--host {}", socket.display()))
}

/// Sends a signal to a process and reports whether it was delivered.
async fn signal(pid: u32, name: &str) -> bool {
    let status = Command::new("/bin/kill")
        .args([&format!("-{name}"), &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .await;

    status.is_ok_and(|status| status.success())
}

/// Logs the output of the server.
async fn forward_output(output: ChildStderr) {
    let mut lines = BufReader::new(output).lines();

    loop {
        match lines.next_line().await {
            Ok(Some(line)) => tracing::debug!("llama-server: {line}"),
            Ok(None) => return,
            Err(error) => {
                tracing::debug!("stopped reading llama-server output: {error}");

                return;
            }
        }
    }
}

/// Records when the server exits, and stops it once the stop handle is dropped.
async fn supervise(mut child: Child, exit: watch::Sender<bool>, stopped: oneshot::Receiver<()>) {
    tokio::select! {
        status = child.wait() => match status {
            Ok(status) => tracing::error!("llama-server exited: {status}"),
            Err(error) => tracing::error!("could not wait for llama-server: {error}"),
        },
        _ = stopped => stop(&mut child).await,
    }

    exit.send_replace(true);
}

/// Asks the server to stop together with the models it runs, and kills it after a grace period.
async fn stop(child: &mut Child) {
    if let Some(pid) = child.id() {
        signal(pid, "TERM").await;
    }

    if tokio::time::timeout(STOP_GRACE, child.wait()).await.is_ok() {
        return;
    }

    if let Err(error) = child.kill().await {
        tracing::warn!("could not stop llama-server: {error}");
    }
}

/// Gives every model the fixed context size, or with Auto leaves each model at its trained
/// context reduced to fit in memory. The embedding model runs in embedding mode with a context
/// that fits its longest input.
fn preset_file(context: ContextSize) -> String {
    let shared = match context.tokens() {
        Some(tokens) => format!("[*]\nctx-size = {tokens}\n\n"),
        None => String::new(),
    };

    format!(
        "version = 1\n\n{shared}[{EMBEDDING_PRESET}]\nhf-repo = {}\nembeddings = true\nctx-size = 2048\nbatch-size = 2048\nubatch-size = 2048\n",
        EMBEDDING.download.reference
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_context_size_applies_to_every_model_but_the_embedding_model() {
        let preset = preset_file(ContextSize::Fixed(65_536));

        assert!(preset.contains("[*]\nctx-size = 65536\n"));
        assert!(preset.contains("embeddings = true\nctx-size = 2048\n"));
    }

    #[test]
    fn auto_leaves_the_context_size_of_chat_models_unset() {
        let preset = preset_file(ContextSize::Auto);

        assert!(!preset.contains("[*]"));
        assert_eq!(preset.matches("ctx-size").count(), 1);
    }

    #[test]
    fn leftovers_are_recognized_by_executable_and_socket() {
        let executable = Path::new("/app/llama-server");
        let socket = Path::new("/data dir/llama-server.sock");
        let ours = "/app/llama-server --no-ui --models-preset /data dir/llama-server.ini --host /data dir/llama-server.sock\n";

        assert!(server_command(ours, executable, socket));
        assert!(!server_command(
            "/app/llama-server --host /other/llama-server.sock",
            executable,
            socket
        ));
        assert!(!server_command(
            "/app/llama-server --host 127.0.0.1 --port 54634 --alias model",
            executable,
            socket
        ));
        assert!(!server_command(
            "/usr/bin/vim notes.txt",
            executable,
            socket
        ));
        assert!(!server_command("", executable, socket));
    }
}
