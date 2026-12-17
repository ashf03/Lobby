//! In-memory session store. Persistence can replace `MemoryStore` later.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use dashmap::DashMap;
use parking_lot::Mutex;
use tokio::sync::mpsc;
use uuid::Uuid;

use lobby_sync::SessionSync;

use crate::config::Config;
use crate::proto::{Participant, PresenceView, SessionView, WorkspaceView};
use crate::pty::SessionPtys;

pub type ConnTx = mpsc::UnboundedSender<String>;

#[derive(Clone)]
pub struct PeerConn {
    pub conn_id: String,
    pub tx: ConnTx,
}

#[derive(Clone)]
pub struct Peer {
    pub participant: Participant,
    pub reconnect_token: String,
    pub reconnect_deadline: DateTime<Utc>,
    pub presence: PresenceView,
    pub conn: Option<PeerConn>,
}

pub struct Room {
    pub session_id: String,
    pub join_code: String,
    pub host_id: String,
    pub workspace: WorkspaceView,
    pub created_at: DateTime<Utc>,
    pub state: String,
    pub peers: HashMap<String, Peer>,
    pub last_activity: DateTime<Utc>,
    /// In-memory yrs docs + tree index for this session.
    pub sync: SessionSync,
    /// Local PTY tabs (when `LOBBY_PTY_MODE=local`).
    pub ptys: SessionPtys,
}

impl Room {
    pub fn participant_count_connected(&self) -> usize {
        self.peers.values().filter(|p| p.conn.is_some()).count()
    }

    pub fn session_view(&self) -> SessionView {
        let mut participants: Vec<_> = self
            .peers
            .values()
            .map(|p| p.participant.clone())
            .collect();
        participants.sort_by(|a, b| a.joined_at.cmp(&b.joined_at));
        SessionView {
            id: self.session_id.clone(),
            join_code: self.join_code.clone(),
            host_id: self.host_id.clone(),
            participants,
            state: self.state.clone(),
            created_at: self.created_at.to_rfc3339(),
            workspace_id: self.workspace.id.clone(),
        }
    }

    pub fn presence_list(&self) -> Vec<PresenceView> {
        self.peers.values().map(|p| p.presence.clone()).collect()
    }

    pub fn broadcast(&self, origin_conn: Option<&str>, payload: &str) {
        for peer in self.peers.values() {
            if let Some(conn) = &peer.conn {
                if origin_conn.is_some_and(|id| id == conn.conn_id) {
                    continue;
                }
                let _ = conn.tx.send(payload.to_string());
            }
        }
    }
}

/// Pluggable persistence boundary (MVP = memory only).
#[allow(dead_code)]
pub trait SessionStore: Send + Sync {
    fn room_count(&self) -> usize;
}

pub struct MemoryStore {
    pub by_id: DashMap<String, Arc<Mutex<Room>>>,
    pub by_join_code: DashMap<String, String>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self {
            by_id: DashMap::new(),
            by_join_code: DashMap::new(),
        }
    }

    pub fn get(&self, session_id: &str) -> Option<Arc<Mutex<Room>>> {
        self.by_id.get(session_id).map(|r| r.clone())
    }

    pub fn get_by_join_code(&self, code: &str) -> Option<Arc<Mutex<Room>>> {
        let id = self.by_join_code.get(&code.to_ascii_uppercase())?.clone();
        self.get(&id)
    }

    pub fn insert(&self, room: Room) -> Arc<Mutex<Room>> {
        let id = room.session_id.clone();
        let code = room.join_code.clone();
        let arc = Arc::new(Mutex::new(room));
        self.by_id.insert(id.clone(), arc.clone());
        self.by_join_code.insert(code, id);
        arc
    }

    pub fn remove(&self, session_id: &str) {
        if let Some((_, room)) = self.by_id.remove(session_id) {
            let code = room.lock().join_code.clone();
            self.by_join_code.remove(&code);
        }
    }

    pub fn room_count(&self) -> usize {
        self.by_id.len()
    }
}

impl SessionStore for MemoryStore {
    fn room_count(&self) -> usize {
        MemoryStore::room_count(self)
    }
}

pub struct Metrics {
    pub sessions_created: std::sync::atomic::AtomicU64,
    pub sessions_ended: std::sync::atomic::AtomicU64,
    pub joins: std::sync::atomic::AtomicU64,
    pub ws_connections: std::sync::atomic::AtomicU64,
    pub messages_in: std::sync::atomic::AtomicU64,
    pub messages_out: std::sync::atomic::AtomicU64,
    pub rate_limited: std::sync::atomic::AtomicU64,
}

impl Metrics {
    pub fn new() -> Self {
        Self {
            sessions_created: Default::default(),
            sessions_ended: Default::default(),
            joins: Default::default(),
            ws_connections: Default::default(),
            messages_in: Default::default(),
            messages_out: Default::default(),
            rate_limited: Default::default(),
        }
    }
}

pub struct AppState {
    pub config: Config,
    pub store: MemoryStore,
    pub metrics: Metrics,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            store: MemoryStore::new(),
            metrics: Metrics::new(),
        }
    }
}

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub fn new_join_code() -> String {
    use rand::Rng;
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

pub fn new_reconnect_token() -> String {
    Uuid::new_v4().to_string()
}

pub fn presence_color(index: usize) -> String {
    const COLORS: &[&str] = &[
        "#E06C75", "#98C379", "#E5C07B", "#61AFEF", "#C678DD", "#56B6C2", "#D19A66", "#BE5046",
    ];
    COLORS[index % COLORS.len()].to_string()
}
