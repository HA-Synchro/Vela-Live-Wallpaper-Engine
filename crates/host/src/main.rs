//! vela-host.exe — the Vela renderer sidecar.
//!
//! Responsibilities: named-pipe server, desktop attachment, one WebView2
//! surface per display, pause/resume, and state reports back to Core.
//! It owns no database and no playlist logic.
//!
//! Launch (from Core):
//!   vela-host.exe --pipe \\.\pipe\vela-host-<user>-<nonce> --token <random> --library <dir> --parent-pid <pid>
//! The session token is never logged.

#![windows_subsystem = "windows"]

mod desktop_host;
mod pipe;
mod surface;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use protocol::{
    encode_line, parse_request, token_matches, HostCommand, HostError, HostEvent, HostRequest,
    HostResponse, SurfacePatch, SurfaceStatus, PROTOCOL_VERSION,
};
use surface::{IpcMessage, SurfaceManager};

use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
};

struct HostArgs {
    pipe: String,
    token: String,
    library: PathBuf,
    parent_pid: Option<u32>,
}

fn parse_args() -> Option<HostArgs> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value_of = |name: &str| -> Option<String> {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|index| args.get(index + 1))
            .cloned()
    };
    let pipe = value_of("--pipe")?;
    let token = value_of("--token")?;
    let library = PathBuf::from(value_of("--library")?);
    let parent_pid = value_of("--parent-pid").and_then(|value| value.parse::<u32>().ok());
    Some(HostArgs {
        pipe,
        token,
        library,
        parent_pid,
    })
}

/// Core starts the host as a child process. If Core exits or crashes, stop the
/// host too, so an old renderer cannot hold the pipe or stay on the desktop.
fn spawn_parent_watchdog(parent_pid: u32) {
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Threading::{
            OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
        };
        if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) {
            let _ = WaitForSingleObject(handle, u32::MAX);
        }
        std::process::exit(0);
    });
}

struct HostState {
    authorized: bool,
    shutting_down: bool,
}

fn main() {
    let Some(args) = parse_args() else {
        std::process::exit(2);
    };

    desktop_host::enable_per_monitor_dpi_awareness();
    if let Some(parent_pid) = args.parent_pid {
        spawn_parent_watchdog(parent_pid);
    }

    let running = Arc::new(AtomicBool::new(true));
    let (inbound_tx, inbound_rx) = mpsc::channel::<String>();
    let (outbound_tx, outbound_rx) = mpsc::channel::<String>();
    let (ipc_tx, ipc_rx) = mpsc::channel::<IpcMessage>();

    pipe::start_pipe_server(args.pipe.clone(), inbound_tx, outbound_rx, running.clone());

    let mut manager = SurfaceManager::new(args.library.clone(), ipc_tx);
    let mut state = HostState {
        authorized: false,
        shutting_down: false,
    };

    let mut last_heartbeat = Instant::now();
    let mut heartbeat_seq: u64 = 0;
    let mut last_maintenance = Instant::now();

    while !state.shutting_down {
        pump_messages();

        // Requests from Core.
        loop {
            match inbound_rx.try_recv() {
                Ok(line) => {
                    handle_line(&line, &args.token, &mut state, &mut manager, &outbound_tx);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    state.shutting_down = true;
                    break;
                }
            }
        }

        // Messages posted by surface pages.
        loop {
            match ipc_rx.try_recv() {
                Ok(message) => {
                    let transitions = manager.handle_ipc(message);
                    emit_transitions(&outbound_tx, transitions);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }

        // Maintenance: start timeouts and recovery after Explorer restarts.
        if last_maintenance.elapsed() >= Duration::from_millis(500) {
            last_maintenance = Instant::now();
            let transitions = manager.tick();
            emit_transitions(&outbound_tx, transitions);
        }

        // Heartbeat: Core kills a host that misses three of these.
        if last_heartbeat.elapsed() >= Duration::from_secs(1) {
            last_heartbeat = Instant::now();
            heartbeat_seq = heartbeat_seq.wrapping_add(1);
            send_event(&outbound_tx, &HostEvent::Heartbeat { seq: heartbeat_seq });
        }

        std::thread::sleep(Duration::from_millis(4));
    }

    // Clean shutdown: remove surfaces, give Core a moment to read the reply.
    let transitions = manager.stop_all();
    emit_transitions(&outbound_tx, transitions);
    std::thread::sleep(Duration::from_millis(150));
    running.store(false, Ordering::SeqCst);
}

fn pump_messages() {
    let mut message = MSG::default();
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn handle_line(
    line: &str,
    token: &str,
    state: &mut HostState,
    manager: &mut SurfaceManager,
    outbound: &Sender<String>,
) {
    let request = match parse_request(line) {
        Ok(request) => request,
        Err(error) => {
            let id = extract_id(line);
            send_response(
                outbound,
                HostResponse::failure(
                    id,
                    HostError {
                        code: "BAD_REQUEST".to_string(),
                        message: error.to_string(),
                        detail: None,
                        retryable: false,
                    },
                ),
            );
            return;
        }
    };
    let HostRequest { id, command } = request;

    if !state.authorized {
        match command {
            HostCommand::Hello {
                token: given,
                protocol,
            } => {
                if protocol != PROTOCOL_VERSION {
                    send_response(
                        outbound,
                        HostResponse::failure(
                            id,
                            HostError::new(
                                "VERSION_MISMATCH",
                                format!("Host speaks protocol {PROTOCOL_VERSION}, Core asked for {protocol}."),
                                false,
                            ),
                        ),
                    );
                    return;
                }
                if !token_matches(token, &given) {
                    send_response(
                        outbound,
                        HostResponse::failure(
                            id,
                            HostError::new(
                                "UNAUTHORIZED",
                                "The session token did not match.",
                                false,
                            ),
                        ),
                    );
                    return;
                }
                state.authorized = true;
                send_response(
                    outbound,
                    HostResponse::success(
                        id,
                        Some(
                            serde_json::json!({ "protocol": PROTOCOL_VERSION, "host": "vela-host" }),
                        ),
                    ),
                );
            }
            _ => send_response(
                outbound,
                HostResponse::failure(
                    id,
                    HostError::new(
                        "NOT_AUTHORIZED",
                        "Send hello before any other command.",
                        false,
                    ),
                ),
            ),
        }
        return;
    }

    match command {
        HostCommand::Hello { .. } => {
            send_response(
                outbound,
                HostResponse::success(
                    id,
                    Some(serde_json::json!({ "protocol": PROTOCOL_VERSION })),
                ),
            );
        }
        HostCommand::Apply { config } => match manager.apply(config) {
            Ok(mut transitions) => {
                let status = transitions.remove(0);
                emit_transitions(outbound, transitions);
                send_response(
                    outbound,
                    HostResponse::success(id, serde_json::to_value(status).ok()),
                );
            }
            Err(error) => send_response(outbound, HostResponse::failure(id, error)),
        },
        HostCommand::Pause { display_key } => {
            let transitions = manager.pause(display_key.as_deref());
            send_response(outbound, HostResponse::success(id, None));
            emit_transitions(outbound, transitions);
        }
        HostCommand::Resume { display_key } => {
            let transitions = manager.resume(display_key.as_deref());
            send_response(outbound, HostResponse::success(id, None));
            emit_transitions(outbound, transitions);
        }
        HostCommand::SetConfig { display_key, patch } => {
            match manager.set_config(&display_key, patch) {
                Ok(transitions) => {
                    send_response(outbound, HostResponse::success(id, None));
                    emit_transitions(outbound, transitions);
                }
                Err(error) => send_response(outbound, HostResponse::failure(id, error)),
            }
        }
        HostCommand::Snapshot => {
            let statuses = manager.snapshot();
            send_response(
                outbound,
                HostResponse::success(id, Some(serde_json::json!({ "surfaces": statuses }))),
            );
        }
        HostCommand::Stop { display_key } => {
            let transitions = manager.stop(&display_key);
            send_response(outbound, HostResponse::success(id, None));
            emit_transitions(outbound, transitions);
        }
        HostCommand::StopAll => {
            let transitions = manager.stop_all();
            send_response(outbound, HostResponse::success(id, None));
            emit_transitions(outbound, transitions);
        }
        HostCommand::Shutdown => {
            send_response(outbound, HostResponse::success(id, None));
            state.shutting_down = true;
        }
    }
}

fn extract_id(line: &str) -> String {
    serde_json::from_str::<serde_json::Value>(line)
        .ok()
        .and_then(|value| {
            value
                .get("id")
                .and_then(|id| id.as_str())
                .map(str::to_string)
        })
        .unwrap_or_default()
}

fn send_response(outbound: &Sender<String>, response: HostResponse) {
    if let Ok(line) = encode_line(&response) {
        let _ = outbound.send(line);
    }
}

fn send_event(outbound: &Sender<String>, event: &HostEvent) {
    if let Ok(line) = encode_line(event) {
        let _ = outbound.send(line);
    }
}

fn emit_transitions(outbound: &Sender<String>, transitions: Vec<SurfaceStatus>) {
    for status in transitions {
        send_event(
            outbound,
            &HostEvent::State {
                display_key: status.display_key,
                state: status.state,
                reason: status.reason,
                title: status.title,
                error: status.error,
            },
        );
    }
}

// Keep the unused-import lint quiet for types only used in signatures.
#[allow(dead_code)]
fn _type_anchor(_: HostCommand, _: SurfacePatch, _: Receiver<String>) {}
