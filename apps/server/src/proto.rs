//! JSON shapes matching `@lobby/protocol` v0 (subset the server speaks).

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL_VERSION: u32 = 0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope {
    pub v: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub message: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Inbound {
    #[serde(rename = "hello")]
    Hello {
        #[serde(rename = "maxVersion")]
        max_version: u32,
        #[serde(default)]
        client: Option<String>,
    },
    #[serde(rename = "session.create")]
    SessionCreate {
        #[serde(rename = "displayName")]
        display_name: String,
        #[serde(rename = "hostRootPath")]
        host_root_path: String,
    },
    #[serde(rename = "session.join")]
    SessionJoin {
        #[serde(rename = "displayName")]
        display_name: String,
        auth: AuthProof,
        #[serde(rename = "requestedRole")]
        requested_role: Option<String>,
    },
    #[serde(rename = "session.reconnect")]
    SessionReconnect {
        #[serde(rename = "sessionId")]
        session_id: String,
        #[serde(rename = "participantId")]
        participant_id: String,
        #[serde(rename = "reconnectToken")]
        reconnect_token: String,
    },
    #[serde(rename = "session.leave")]
    SessionLeave,
    #[serde(rename = "session.end")]
    SessionEnd {
        #[serde(default)]
        reason: Option<String>,
    },
    #[serde(rename = "ping")]
    Ping {
        #[serde(default)]
        t: Option<u64>,
    },
    #[serde(rename = "presence.update")]
    PresenceUpdate { patch: PresencePatch },
    #[serde(rename = "sync.update")]
    SyncUpdate {
        #[serde(rename = "docId")]
        doc_id: String,
        #[serde(rename = "updateBase64")]
        update_base64: String,
    },
    #[serde(rename = "sync.step1")]
    SyncStep1 {
        #[serde(rename = "docId")]
        doc_id: String,
        #[serde(rename = "stateVectorBase64")]
        state_vector_base64: String,
    },
    #[serde(rename = "tree.op")]
    TreeOp { op: Value, #[serde(default, rename = "opId")] op_id: Option<String> },
    #[serde(rename = "terminal.open")]
    TerminalOpen {
        #[serde(rename = "terminalId")]
        terminal_id: String,
        cols: u16,
        rows: u16,
        #[serde(default)]
        cwd: Option<String>,
        #[serde(default)]
        title: Option<String>,
    },
    #[serde(rename = "terminal.input")]
    TerminalInput {
        #[serde(rename = "terminalId")]
        terminal_id: String,
        #[serde(rename = "dataBase64")]
        data_base64: String,
    },
    #[serde(rename = "terminal.resize")]
    TerminalResize {
        #[serde(rename = "terminalId")]
        terminal_id: String,
        cols: u16,
        rows: u16,
    },
    #[serde(rename = "terminal.close")]
    TerminalClose {
        #[serde(rename = "terminalId")]
        terminal_id: String,
        #[serde(default)]
        reason: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "method")]
pub enum AuthProof {
    #[serde(rename = "join_code")]
    JoinCode {
        #[serde(rename = "joinCode")]
        join_code: String,
    },
    #[serde(rename = "account")]
    Account { token: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PresencePatch {
    #[serde(rename = "displayName", default)]
    pub display_name: Option<String>,
    #[serde(rename = "activePath", default)]
    pub active_path: Option<Option<String>>,
    #[serde(default)]
    pub cursor: Option<Option<Value>>,
    #[serde(default)]
    pub selection: Option<Option<Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Participant {
    pub id: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
    pub role: String,
    #[serde(rename = "joinedAt")]
    pub joined_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionView {
    pub id: String,
    #[serde(rename = "joinCode")]
    pub join_code: String,
    #[serde(rename = "hostId")]
    pub host_id: String,
    pub participants: Vec<Participant>,
    pub state: String,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "workspaceId")]
    pub workspace_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceView {
    pub id: String,
    pub mode: String,
    #[serde(rename = "hostRootPath", skip_serializing_if = "Option::is_none")]
    pub host_root_path: Option<String>,
    #[serde(rename = "ignoreGlobs")]
    pub ignore_globs: Vec<String>,
    #[serde(rename = "attachedAt")]
    pub attached_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresenceView {
    #[serde(rename = "participantId")]
    pub participant_id: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
    #[serde(rename = "activePath")]
    pub active_path: Option<String>,
    pub cursor: Option<Value>,
    pub selection: Option<Value>,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
    pub color: String,
}

pub fn envelope(id: Option<String>, message: Value) -> Envelope {
    Envelope {
        v: PROTOCOL_VERSION,
        id,
        message,
    }
}

pub fn error_msg(code: &str, message: &str, ref_id: Option<String>) -> Value {
    let mut m = serde_json::json!({
        "type": "error",
        "code": code,
        "message": message,
    });
    if let Some(r) = ref_id {
        m["ref"] = Value::String(r);
    }
    m
}
