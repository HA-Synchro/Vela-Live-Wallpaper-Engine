//! Per-user named pipe server.
//!
//! One pipe per signed-in user. Core connects as the client, sends JSON lines
//! and reads JSON lines back (responses and events). Messages over 1 MB are
//! rejected by the protocol layer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use protocol::MAX_MESSAGE_BYTES;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PeekNamedPipe, PIPE_READMODE_BYTE,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};

const BUFFER_SIZE: u32 = 64 * 1024;

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Start the pipe server on its own thread. Inbound lines go to `inbound`;
/// lines queued on `outbound` are written to the connected client.
pub fn start_pipe_server(
    pipe_name: String,
    inbound: Sender<String>,
    outbound: Receiver<String>,
    running: Arc<AtomicBool>,
) {
    thread::spawn(move || pipe_loop(&pipe_name, &inbound, &outbound, &running));
}

fn pipe_loop(
    pipe_name: &str,
    inbound: &Sender<String>,
    outbound: &Receiver<String>,
    running: &Arc<AtomicBool>,
) {
    let name = wide(pipe_name);
    while running.load(Ordering::SeqCst) {
        let handle = unsafe {
            CreateNamedPipeW(
                PCWSTR(name.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                BUFFER_SIZE,
                BUFFER_SIZE,
                0,
                None,
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            // The name can be busy for a moment. Keep trying: returning here
            // would drop `inbound`, and the host would exit with code 0 while
            // Core is still waiting for it to start.
            thread::sleep(Duration::from_millis(25));
            continue;
        }

        let connected = unsafe { ConnectNamedPipe(handle, None) };
        let is_connected = connected.is_ok()
            || unsafe { windows::Win32::Foundation::GetLastError() } == ERROR_PIPE_CONNECTED;

        if is_connected {
            serve_connection(handle, inbound, outbound, running);
        }

        unsafe {
            let _ = FlushFileBuffers(handle);
            let _ = DisconnectNamedPipe(handle);
            let _ = CloseHandle(handle);
        }

        if is_connected {
            // Core is the only client. When the connection ends, Core is gone
            // or is shutting down. Stop the host so it cannot stay behind as
            // an orphan that keeps drawing on the desktop.
            break;
        }
    }
}

fn write_line(handle: HANDLE, line: &str) -> bool {
    let data = format!("{line}\n");
    let bytes = data.as_bytes();
    let mut written = 0u32;
    unsafe { WriteFile(handle, Some(bytes), Some(&mut written), None).is_ok() }
}

fn serve_connection(
    handle: HANDLE,
    inbound: &Sender<String>,
    outbound: &Receiver<String>,
    running: &Arc<AtomicBool>,
) {
    let mut pending = String::new();
    let mut buffer = [0u8; 8192];

    while running.load(Ordering::SeqCst) {
        // 1. Write queued responses and events.
        let mut wrote = false;
        loop {
            match outbound.try_recv() {
                Ok(line) => {
                    if !write_line(handle, &line) {
                        return;
                    }
                    wrote = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        // 2. Read whatever the client sent.
        let mut available = 0u32;
        let peeked = unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut available), None) };
        if peeked.is_err() {
            return; // broken pipe: wait for a new client
        }

        let mut read_any = false;
        if available > 0 {
            let mut read = 0u32;
            let result =
                unsafe { ReadFile(handle, Some(buffer.as_mut_slice()), Some(&mut read), None) };
            match result {
                Ok(()) => {
                    read_any = true;
                    let chunk = String::from_utf8_lossy(&buffer[..read as usize]);
                    pending.push_str(&chunk);
                    while let Some(position) = pending.find('\n') {
                        let line: String = pending.drain(..=position).collect();
                        let trimmed = line.trim();
                        if !trimmed.is_empty() && inbound.send(trimmed.to_string()).is_err() {
                            return;
                        }
                    }
                    if pending.len() > MAX_MESSAGE_BYTES * 2 {
                        // The protocol rejects this line too. Send it so Core
                        // receives one clear error instead of silence.
                        let _ = inbound.send("{\"id\":\"\",\"cmd\":\"__oversized__\"}".to_string());
                        pending.clear();
                    }
                }
                Err(_) => return,
            }
        }

        if !wrote && !read_any && available == 0 {
            thread::sleep(Duration::from_millis(2));
        }
    }
}
