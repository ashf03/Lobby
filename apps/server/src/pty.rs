//! Local PTY multiplexing for self-host (`LOBBY_PTY_MODE=local`).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;
use std::thread;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use parking_lot::Mutex;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use tracing::{debug, warn};

use crate::proto::envelope;
use crate::store::AppState;

pub struct PtyHandle {
    writer: Mutex<Box<dyn Write + Send>>,
    _master: Box<dyn MasterPty + Send>,
    _child: Box<dyn Child + Send + Sync>,
    pub cols: u16,
    pub rows: u16,
}

pub struct SessionPtys {
    tabs: HashMap<String, PtyHandle>,
}

impl Default for SessionPtys {
    fn default() -> Self {
        Self {
            tabs: HashMap::new(),
        }
    }
}

impl SessionPtys {
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.tabs.contains_key(id)
    }

    pub fn open(
        &mut self,
        state: Arc<AppState>,
        session_id: String,
        terminal_id: String,
        cols: u16,
        rows: u16,
        cwd: Option<String>,
    ) -> Result<(), String> {
        if self.tabs.contains_key(&terminal_id) {
            return Err("terminalId already open".into());
        }

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())?;

        let shell = default_shell();
        let mut cmd = CommandBuilder::new(&shell);
        if let Some(dir) = cwd {
            cmd.cwd(dir);
        }
        #[cfg(unix)]
        {
            cmd.env("TERM", "xterm-256color");
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| e.to_string())?;

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;

        let tid = terminal_id.clone();
        let sid = session_id.clone();
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let b64 = B64.encode(&buf[..n]);
                        broadcast_output(&state, &sid, &tid, &b64);
                    }
                    Err(err) => {
                        debug!(error = %err, terminal_id = %tid, "pty read ended");
                        break;
                    }
                }
            }
            broadcast_close(&state, &sid, &tid, "error");
        });

        self.tabs.insert(
            terminal_id,
            PtyHandle {
                writer: Mutex::new(writer),
                _master: pair.master,
                _child: child,
                cols,
                rows,
            },
        );
        Ok(())
    }

    pub fn write(&self, terminal_id: &str, data: &[u8]) -> Result<(), String> {
        let Some(tab) = self.tabs.get(terminal_id) else {
            return Err("unknown terminalId".into());
        };
        let mut w = tab.writer.lock();
        w.write_all(data).map_err(|e| e.to_string())?;
        w.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn resize(&mut self, terminal_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let Some(tab) = self.tabs.get_mut(terminal_id) else {
            return Err("unknown terminalId".into());
        };
        tab._master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())?;
        tab.cols = cols;
        tab.rows = rows;
        Ok(())
    }

    pub fn close(&mut self, terminal_id: &str) -> bool {
        self.tabs.remove(terminal_id).is_some()
    }

    pub fn close_all(&mut self) -> Vec<String> {
        self.tabs.drain().map(|(id, _)| id).collect()
    }
}

fn broadcast_output(state: &AppState, session_id: &str, terminal_id: &str, data_b64: &str) {
    let Some(room) = state.store.get(session_id) else {
        return;
    };
    let room = room.lock();
    let msg = envelope(
        None,
        serde_json::json!({
            "type": "terminal.output",
            "terminalId": terminal_id,
            "dataBase64": data_b64,
        }),
    );
    if let Ok(payload) = serde_json::to_string(&msg) {
        room.broadcast(None, &payload);
    }
}

fn broadcast_close(state: &AppState, session_id: &str, terminal_id: &str, reason: &str) {
    let Some(room) = state.store.get(session_id) else {
        return;
    };
    let mut room = room.lock();
    room.ptys.close(terminal_id);
    let msg = envelope(
        None,
        serde_json::json!({
            "type": "terminal.close",
            "terminalId": terminal_id,
            "reason": reason,
        }),
    );
    if let Ok(payload) = serde_json::to_string(&msg) {
        room.broadcast(None, &payload);
    }
}

fn default_shell() -> String {
    std::env::var("LOBBY_PTY_SHELL").unwrap_or_else(|_| {
        if cfg!(windows) {
            "powershell.exe".into()
        } else {
            std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into())
        }
    })
}

pub fn close_all_and_notify(state: &AppState, session_id: &str, reason: &str) {
    let Some(room_arc) = state.store.get(session_id) else {
        return;
    };
    let ids = {
        let mut room = room_arc.lock();
        room.ptys.close_all()
    };
    let room = room_arc.lock();
    for id in ids {
        let msg = envelope(
            None,
            serde_json::json!({
                "type": "terminal.close",
                "terminalId": id,
                "reason": reason,
            }),
        );
        if let Ok(payload) = serde_json::to_string(&msg) {
            room.broadcast(None, &payload);
        } else {
            warn!("failed to encode terminal.close");
        }
    }
}
