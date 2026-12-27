use crate::output::{Emitter, Failure, OutputMode};
use agent_harness::{
    ConfigMode, ErrorMetadata, Harness, HarnessError,
    live::{
        ContentBlock, FrameOutcome, LiveLaunchOptions, LiveSession, ProcessHooks, SessionSnapshot,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tokio::sync::mpsc;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

pub struct ServeOptions {
    pub harness: Harness,
    pub config_mode: ConfigMode,
    pub config_file: Option<PathBuf>,
    pub home_dir: Option<PathBuf>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub max_budget_usd: Option<f64>,
    pub resume_id: Option<String>,
    pub work_dir: Option<PathBuf>,
    pub executable: Option<PathBuf>,
    pub include_native: bool,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientCommand {
    Send {
        #[serde(default)]
        command_id: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        model: Option<String>,
        #[serde(default)]
        images: Vec<ImageInput>,
    },
    Respond {
        #[serde(default)]
        command_id: String,
        request_id: Value,
        #[serde(default)]
        result: Value,
    },
    Interrupt {
        #[serde(default)]
        command_id: String,
    },
    Close,
}

#[derive(Deserialize)]
struct ImageInput {
    data_url: String,
}

struct StreamState {
    sequence: u64,
    ready: bool,
    queued: Vec<(Value, FrameOutcome, SessionSnapshot)>,
    last_snapshot: Option<SessionSnapshot>,
    broken: bool,
    include_native: bool,
    cancel: CancellationToken,
}

impl StreamState {
    fn new(include_native: bool, cancel: CancellationToken) -> Self {
        Self {
            sequence: 0,
            ready: false,
            queued: Vec::new(),
            last_snapshot: None,
            broken: false,
            include_native,
            cancel,
        }
    }

    fn emit(
        &mut self,
        kind: &'static str,
        data: &impl serde::Serialize,
    ) -> Result<(), HarnessError> {
        if self.broken {
            return Err(HarnessError::output_failed("Cannot write output"));
        }
        self.sequence += 1;
        let record = json!({
            "sequence": self.sequence,
            "type": kind,
            "data": data,
        });
        let Ok(mut bytes) = serde_json::to_vec(&record) else {
            self.broken = true;
            self.cancel.cancel();
            return Err(HarnessError::output_failed("Cannot write output"));
        };
        bytes.push(b'\n');
        let mut stdout = io::stdout().lock();
        if stdout.write_all(&bytes).is_err() || stdout.flush().is_err() {
            self.broken = true;
            self.cancel.cancel();
            return Err(HarnessError::output_failed("Cannot write output"));
        }
        Ok(())
    }

    fn handle_frame(&mut self, frame: Value, outcome: FrameOutcome, snapshot: SessionSnapshot) {
        if !self.ready {
            self.queued.push((frame, outcome, snapshot));
            return;
        }
        self.emit_frame(frame, outcome, snapshot);
    }

    fn emit_frame(&mut self, frame: Value, outcome: FrameOutcome, snapshot: SessionSnapshot) {
        if self.include_native {
            let _ = self.emit("native", &frame);
        }
        for event in &outcome.events {
            let _ = self.emit("event", event);
        }
        for (request_id, method) in &outcome.new_requests {
            let _ = self.emit(
                "request",
                &json!({
                    "request_id": request_id,
                    "method": method,
                    "frame": frame,
                }),
            );
        }
        self.emit_state_if_changed(snapshot);
    }

    fn emit_state_if_changed(&mut self, snapshot: SessionSnapshot) {
        if self.last_snapshot.as_ref() != Some(&snapshot) {
            self.last_snapshot = Some(snapshot.clone());
            let _ = self.emit("state", &snapshot);
        }
    }

    fn mark_started(&mut self, snapshot: SessionSnapshot) -> Result<(), HarnessError> {
        self.ready = true;
        self.last_snapshot = Some(snapshot.clone());
        self.emit("started", &snapshot)?;
        let queued = std::mem::take(&mut self.queued);
        for (frame, outcome, snap) in queued {
            self.emit_frame(frame, outcome, snap);
        }
        Ok(())
    }
}

pub fn run(options: Result<ServeOptions, HarnessError>, mode: OutputMode) -> Result<(), Failure> {
    let options = match options {
        Ok(options) => options,
        Err(error) => {
            let mut stdout = io::stdout().lock();
            return Err(Emitter::new(&mut stdout, mode).failure(error));
        }
    };
    let launch = match build_launch_options(&options) {
        Ok(launch) => launch,
        Err(error) => {
            let mut stdout = io::stdout().lock();
            return Err(Emitter::new(&mut stdout, mode).failure(error));
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(_) => {
            let mut stdout = io::stdout().lock();
            return Err(Emitter::new(&mut stdout, mode)
                .failure(HarnessError::harness("Cannot start async runtime")));
        }
    };
    runtime.block_on(run_async(launch, options.include_native))
}

fn build_launch_options(options: &ServeOptions) -> Result<LiveLaunchOptions, HarnessError> {
    if let Some(resume) = &options.resume_id
        && (resume.is_empty() || resume.starts_with('-'))
    {
        return Err(HarnessError::invalid_request(
            "--session-id must be non-empty and must not start with '-'",
        ));
    }
    if let Some(budget) = options.max_budget_usd {
        if !budget.is_finite() || budget <= 0.0 {
            return Err(HarnessError::invalid_request(
                "--max-budget-usd must be a positive finite number",
            ));
        }
        if !options.harness.capabilities().max_budget_usd {
            return Err(HarnessError::unsupported(
                "Selected harness does not support --max-budget-usd",
            ));
        }
    }
    if let Some(effort) = options.effort.as_deref()
        && !options
            .harness
            .capabilities()
            .effort_levels
            .contains(&effort)
    {
        return Err(HarnessError::invalid_request(
            "Unsupported --effort value for the selected harness",
        ));
    }
    let work_dir = match &options.work_dir {
        Some(dir) => {
            if !dir.is_dir() {
                return Err(HarnessError::invalid_request(
                    "--working-dir must name an existing directory",
                ));
            }
            dir.clone()
        }
        None => std::env::current_dir()
            .map_err(|_| HarnessError::invalid_request("Cannot determine working directory"))?,
    };
    if let Some(home) = &options.home_dir
        && !home.is_dir()
    {
        return Err(HarnessError::invalid_request(
            "--harness-home-dir must name an existing directory",
        ));
    }
    if let Some(config) = &options.config_file
        && !config.is_file()
    {
        return Err(HarnessError::invalid_input(
            "--harness-config-file must name an existing file",
        ));
    }
    if let Some(executable) = &options.executable
        && !executable.is_file()
    {
        return Err(HarnessError::unavailable(
            "Configured harness executable does not exist",
        ));
    }
    let mut launch = LiveLaunchOptions::new(options.harness, work_dir);
    launch.executable = options.executable.clone();
    launch.home_dir = options.home_dir.clone();
    launch.config_mode = options.config_mode;
    launch.config_file = options.config_file.clone();
    launch.resume_id = options.resume_id.clone();
    launch.model = options.model.clone();
    launch.effort = options.effort.clone();
    launch.max_budget_usd = options.max_budget_usd;
    launch.client_name = "agent-ask".into();
    launch.client_version = env!("CARGO_PKG_VERSION").into();
    Ok(launch)
}

enum ExitReason {
    Closed,
    Cancelled,
    OutputBroken,
    HarnessExited,
}

async fn run_async(launch: LiveLaunchOptions, include_native: bool) -> Result<(), Failure> {
    let output_cancel = CancellationToken::new();
    let stream = Arc::new(Mutex::new(StreamState::new(
        include_native,
        output_cancel.clone(),
    )));
    let callback_stream = stream.clone();
    let session = match LiveSession::start(
        &launch,
        &ProcessHooks::default(),
        move |frame, outcome, snapshot| {
            callback_stream
                .lock()
                .expect("session stream")
                .handle_frame(frame, outcome, snapshot);
        },
    )
    .await
    {
        Ok(session) => session,
        Err(message) => {
            let error = classify_start_error(&message);
            return Err(deliver_error(&stream, error));
        }
    };

    let mut signals = register_shutdown_signals();
    let started = stream
        .lock()
        .expect("session stream")
        .mark_started(session.snapshot());
    if let Err(error) = started {
        session.close().await;
        return Err(error.into());
    }

    let mut lines = spawn_stdin_reader();
    let tasks = TaskTracker::new();
    let reason = loop {
        tokio::select! {
            biased;
            () = output_cancel.cancelled() => break ExitReason::OutputBroken,
            () = signals.recv() => break ExitReason::Cancelled,
            _ = session.finished() => break ExitReason::HarnessExited,
            next = lines.recv() => match next {
                Some(Ok(line)) => {
                    if line.trim().is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<ClientCommand>(&line) {
                        Ok(ClientCommand::Close) => break ExitReason::Closed,
                        Ok(command) => dispatch_command(command, &session, &stream, &tasks),
                        Err(_) => {
                            let _ = stream.lock().expect("session stream").emit(
                                "command_result",
                                &json!({ "error": "Invalid session command JSON" }),
                            );
                        }
                    }
                }
                None | Some(Err(_)) => {
                    tasks.close();
                    let exited = tokio::select! {
                        biased;
                        _ = session.finished() => true,
                        () = tasks.wait() => false,
                    };
                    if exited {
                        break ExitReason::HarnessExited;
                    }
                    let already_exited = tokio::select! {
                        biased;
                        _ = session.finished() => true,
                        () = std::future::ready(()) => false,
                    };
                    if already_exited {
                        break ExitReason::HarnessExited;
                    }
                    break ExitReason::Closed;
                }
            }
        }
    };

    match reason {
        ExitReason::Closed => {
            session.close().await;
            tasks.close();
            tasks.wait().await;
            let snapshot = session.snapshot();
            stream
                .lock()
                .expect("session stream")
                .emit("closed", &snapshot)
                .map_err(Failure::from)
        }
        ExitReason::OutputBroken => {
            session.close().await;
            tasks.close();
            tasks.wait().await;
            Err(HarnessError::output_failed("Cannot write output").into())
        }
        ExitReason::Cancelled => {
            let snapshot = session.snapshot();
            session.close().await;
            tasks.close();
            tasks.wait().await;
            let error =
                attach_snapshot_metadata(HarnessError::cancelled("Session cancelled"), &snapshot);
            Err(deliver_error(&stream, error))
        }
        ExitReason::HarnessExited => {
            tasks.close();
            tasks.wait().await;
            let snapshot = session.snapshot();
            let error = attach_snapshot_metadata(
                HarnessError::harness("Harness session exited unexpectedly"),
                &snapshot,
            );
            Err(deliver_error(&stream, error))
        }
    }
}

fn dispatch_command(
    command: ClientCommand,
    session: &Arc<LiveSession>,
    stream: &Arc<Mutex<StreamState>>,
    tasks: &TaskTracker,
) {
    match command {
        ClientCommand::Send {
            command_id,
            text,
            model,
            images,
        } => {
            let command_id = if command_id.is_empty() {
                agent_harness::live::random_id(false).unwrap_or_else(|_| "cmd".into())
            } else {
                command_id
            };
            let blocks = match build_blocks(&text, &images) {
                Ok(blocks) => blocks,
                Err(message) => {
                    let _ = stream.lock().expect("session stream").emit(
                        "command_result",
                        &json!({ "command_id": command_id, "error": message }),
                    );
                    return;
                }
            };
            let session = session.clone();
            let stream = stream.clone();
            tasks.spawn(async move {
                let payload = match session.send(&command_id, model, blocks).await {
                    Ok(delivery) => json!({ "command_id": command_id, "delivery": delivery }),
                    Err(error) => json!({ "command_id": command_id, "error": error }),
                };
                let mut guard = stream.lock().expect("session stream");
                let _ = guard.emit("command_result", &payload);
                guard.emit_state_if_changed(session.snapshot());
            });
        }
        ClientCommand::Respond {
            command_id,
            request_id,
            result,
        } => {
            let session = session.clone();
            let stream = stream.clone();
            tasks.spawn(async move {
                let mut payload = match session.respond(request_id, result).await {
                    Ok(()) => json!({ "ok": true }),
                    Err(error) => json!({ "error": error }),
                };
                if !command_id.is_empty() {
                    payload["command_id"] = json!(command_id);
                }
                let mut guard = stream.lock().expect("session stream");
                let _ = guard.emit("command_result", &payload);
                guard.emit_state_if_changed(session.snapshot());
            });
        }
        ClientCommand::Interrupt { command_id } => {
            let session = session.clone();
            let stream = stream.clone();
            tasks.spawn(async move {
                let mut payload = match session.interrupt().await {
                    Ok(()) => json!({ "ok": true }),
                    Err(error) => json!({ "error": error }),
                };
                if !command_id.is_empty() {
                    payload["command_id"] = json!(command_id);
                }
                let mut guard = stream.lock().expect("session stream");
                let _ = guard.emit("command_result", &payload);
                guard.emit_state_if_changed(session.snapshot());
            });
        }
        ClientCommand::Close => {}
    }
}

fn build_blocks(text: &str, images: &[ImageInput]) -> Result<Vec<ContentBlock>, &'static str> {
    let mut blocks = Vec::new();
    if !text.trim().is_empty() {
        blocks.push(ContentBlock::Text(text.to_owned()));
    }
    for image in images {
        let Some(rest) = image.data_url.strip_prefix("data:") else {
            return Err("Image data_url must be a base64 data URL");
        };
        let Some((media_type, base64_data)) = rest.split_once(";base64,") else {
            return Err("Image data_url must be a base64 data URL");
        };
        if media_type.is_empty() || base64_data.is_empty() {
            return Err("Image data_url must include media type and base64 payload");
        }
        blocks.push(ContentBlock::Image {
            data_url: image.data_url.clone(),
            media_type: media_type.to_owned(),
            base64_data: base64_data.to_owned(),
        });
    }
    if blocks.is_empty() {
        return Err("Send command requires non-empty text or at least one image");
    }
    Ok(blocks)
}

fn classify_start_error(message: &str) -> HarnessError {
    if message.contains("No such file or directory") || message.contains("not found") {
        HarnessError::unavailable("Selected harness executable is not available")
    } else if message.contains("settings") || message.contains("TOML") || message.contains("config")
    {
        HarnessError::configuration("Invalid native harness configuration")
    } else {
        HarnessError::harness("Cannot start live harness session")
    }
}

fn attach_snapshot_metadata(mut error: HarnessError, snapshot: &SessionSnapshot) -> HarnessError {
    let session_id =
        (!snapshot.native_session_id.is_empty()).then(|| snapshot.native_session_id.clone());
    let model = (!snapshot.model.is_empty()).then(|| snapshot.model.clone());
    if session_id.is_none() && model.is_none() {
        return error;
    }
    error.metadata = Some(Box::new(ErrorMetadata {
        session_id,
        model,
        usage: None,
        session_cost_usd: None,
    }));
    error
}

fn deliver_error(stream: &Arc<Mutex<StreamState>>, error: HarnessError) -> Failure {
    match stream.lock().expect("session stream").emit("error", &error) {
        Ok(()) => Failure {
            error: error.into(),
            delivered: true,
        },
        Err(write_error) => write_error.into(),
    }
}

fn spawn_stdin_reader() -> mpsc::UnboundedReceiver<io::Result<String>> {
    let (tx, rx) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let is_err = line.is_err();
            if tx.send(line).is_err() || is_err {
                break;
            }
        }
    });
    rx
}

#[cfg(unix)]
struct ShutdownSignals {
    sigint: tokio::signal::unix::Signal,
    sigterm: tokio::signal::unix::Signal,
}

#[cfg(unix)]
fn register_shutdown_signals() -> ShutdownSignals {
    use tokio::signal::unix::{SignalKind, signal};
    ShutdownSignals {
        sigint: signal(SignalKind::interrupt()).expect("SIGINT handler"),
        sigterm: signal(SignalKind::terminate()).expect("SIGTERM handler"),
    }
}

#[cfg(unix)]
impl ShutdownSignals {
    async fn recv(&mut self) {
        tokio::select! {
            _ = self.sigint.recv() => {}
            _ = self.sigterm.recv() => {}
        }
    }
}

#[cfg(not(unix))]
struct ShutdownSignals;

#[cfg(not(unix))]
fn register_shutdown_signals() -> ShutdownSignals {
    ShutdownSignals
}

#[cfg(not(unix))]
impl ShutdownSignals {
    async fn recv(&mut self) {
        let _ = tokio::signal::ctrl_c().await;
    }
}
