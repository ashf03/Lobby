mod config;
mod http;
mod proto;
mod pty;
mod rate_limit;
mod store;
mod ws;

use std::sync::Arc;
use std::time::Duration;

use axum::routing::get;
use axum::Router;
use chrono::{Duration as ChronoDuration, Utc};
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::store::AppState;

#[tokio::main]
async fn main() {
    let config = Config::from_env();
    init_tracing(&config.log_level);
    let _ = lobby_sync::sync_crate_version();

    let state = Arc::new(AppState::new(config.clone()));
    spawn_reaper(state.clone());

    let app = Router::new()
        .route("/health", get(http::health))
        .route("/metrics", get(http::metrics))
        .route("/v0/ws", get(ws::ws_handler))
        .layer(TraceLayer::new_for_http())
        .with_state(state.clone());

    let addr = config.bind_addr();
    let listener = TcpListener::bind(addr).await.expect("bind failed");
    info!(
        %addr,
        topology = "server_centric",
        "lobby-server listening (WebSocket /v0/ws)"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");

    info!("lobby-server shut down gracefully");
}

fn init_tracing(level: &str) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(format!("lobby_server={level},tower_http=info")));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .json()
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("shutdown signal received");
}

fn spawn_reaper(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;
            reap_sessions(&state);
        }
    });
}

fn reap_sessions(state: &AppState) {
    let idle = state.config.session_idle_secs;
    let max_age = state.config.session_max_age_secs;
    if idle == 0 && max_age == 0 {
        return;
    }

    let now = Utc::now();
    let mut to_remove = Vec::new();

    for entry in state.store.by_id.iter() {
        let room = entry.value().lock();
        let empty = room.participant_count_connected() == 0;
        let idle_expired = idle > 0
            && empty
            && now - room.last_activity > ChronoDuration::seconds(idle as i64);
        let age_expired = max_age > 0
            && now - room.created_at > ChronoDuration::seconds(max_age as i64);

        // Drop peers whose reconnect grace expired while disconnected.
        // (Handled lightly: if all peers disconnected past grace and idle, remove.)
        let all_grace_dead = room.peers.values().all(|p| {
            p.conn.is_none() && now > p.reconnect_deadline
        });

        if age_expired || (idle_expired && (all_grace_dead || room.peers.is_empty())) {
            to_remove.push(room.session_id.clone());
        }
    }

    for id in to_remove {
        if let Some(room_arc) = state.store.get(&id) {
            let room = room_arc.lock();
            let end = crate::proto::envelope(
                None,
                serde_json::json!({
                    "type": "session.end",
                    "reason": "idle_expired",
                }),
            );
            if let Ok(payload) = serde_json::to_string(&end) {
                room.broadcast(None, &payload);
            }
            warn!(session_id = %id, "reaping session");
        }
        state.store.remove(&id);
        state
            .metrics
            .sessions_ended
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}
