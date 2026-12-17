use std::sync::Arc;
use std::sync::atomic::Ordering;

use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

use crate::store::AppState;

pub async fn health(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(json!({
        "ok": true,
        "service": "lobby-server",
        "version": env!("CARGO_PKG_VERSION"),
        "sessions": state.store.room_count(),
    }))
}

pub async fn metrics(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(json!({
        "sessions_active": state.store.room_count(),
        "sessions_created": state.metrics.sessions_created.load(Ordering::Relaxed),
        "sessions_ended": state.metrics.sessions_ended.load(Ordering::Relaxed),
        "joins": state.metrics.joins.load(Ordering::Relaxed),
        "ws_connections": state.metrics.ws_connections.load(Ordering::Relaxed),
        "messages_in": state.metrics.messages_in.load(Ordering::Relaxed),
        "messages_out": state.metrics.messages_out.load(Ordering::Relaxed),
        "rate_limited": state.metrics.rate_limited.load(Ordering::Relaxed),
        "max_sessions": state.config.max_sessions,
        "max_peers_per_session": state.config.max_peers_per_session,
    }))
}
