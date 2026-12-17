use std::sync::Arc;
use std::sync::atomic::Ordering;

use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::response::IntoResponse;
use chrono::{Duration as ChronoDuration, Utc};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use crate::proto::{
    envelope, error_msg, AuthProof, Envelope, Inbound, Participant, PresenceView, SessionView,
    WorkspaceView, PROTOCOL_VERSION,
};
use crate::rate_limit::RateLimiter;
use crate::store::{
    new_id, new_join_code, new_reconnect_token, presence_color, AppState, Peer, PeerConn, Room,
};

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    state.metrics.ws_connections.fetch_add(1, Ordering::Relaxed);
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

struct ConnCtx {
    conn_id: String,
    hello_done: bool,
    session_id: Option<String>,
    participant_id: Option<String>,
    rate: RateLimiter,
}

async fn handle_socket(socket: WebSocket, state: Arc<AppState>) {
    let conn_id = new_id();
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();

    let mut ctx = ConnCtx {
        conn_id: conn_id.clone(),
        hello_done: false,
        session_id: None,
        participant_id: None,
        rate: RateLimiter::new(state.config.rate_limit_per_sec),
    };

    info!(conn_id = %conn_id, "ws connected");

    loop {
        tokio::select! {
            outbound = rx.recv() => {
                match outbound {
                    Some(text) => {
                        state.metrics.messages_out.fetch_add(1, Ordering::Relaxed);
                        if sink.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                }
            }
            inbound = stream.next() => {
                match inbound {
                    Some(Ok(Message::Text(text))) => {
                        state.metrics.messages_in.fetch_add(1, Ordering::Relaxed);
                        if !ctx.rate.try_acquire() {
                            state.metrics.rate_limited.fetch_add(1, Ordering::Relaxed);
                            let err = envelope(None, error_msg("rate_limited", "too many messages", None));
                            let _ = tx.send(serde_json::to_string(&err).unwrap());
                            continue;
                        }
                        if let Err(e) = handle_text(&state, &tx, &mut ctx, &text).await {
                            warn!(conn_id = %ctx.conn_id, error = %e, "handler error");
                        }
                    }
                    Some(Ok(Message::Ping(p))) => {
                        let _ = sink.send(Message::Pong(p)).await;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(err)) => {
                        debug!(conn_id = %ctx.conn_id, error = %err, "ws read error");
                        break;
                    }
                }
            }
        }
    }

    on_disconnect(&state, &ctx).await;
    info!(conn_id = %ctx.conn_id, "ws disconnected");
}

async fn handle_text(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &mut ConnCtx,
    text: &str,
) -> Result<(), String> {
    let env: Envelope = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let req_id = env.id.clone();
    let inbound: Inbound = serde_json::from_value(env.message).map_err(|e| {
        let err = envelope(
            req_id.clone(),
            error_msg("bad_request", &format!("invalid message: {e}"), req_id.clone()),
        );
        let _ = send_json(tx, &err);
        e.to_string()
    })?;

    match inbound {
        Inbound::Hello { max_version, client } => {
            if max_version < PROTOCOL_VERSION {
                let msg = json!({
                    "type": "hello_err",
                    "reason": "version_unsupported",
                    "acceptedVersions": [PROTOCOL_VERSION],
                    "message": "client protocol too old",
                });
                send_json(tx, &envelope(req_id, msg))?;
                return Ok(());
            }
            ctx.hello_done = true;
            debug!(conn_id = %ctx.conn_id, ?client, "hello ok");
            let msg = json!({
                "type": "hello_ok",
                "version": PROTOCOL_VERSION,
                "heartbeatIntervalMs": state.config.heartbeat_interval_ms,
                "heartbeatTimeoutMs": state.config.heartbeat_timeout_ms,
                "reconnectGraceSecs": state.config.reconnect_grace_secs,
            });
            send_json(tx, &envelope(req_id, msg))?;
        }
        Inbound::Ping { t } => {
            send_json(tx, &envelope(req_id, json!({ "type": "pong", "t": t })))?;
        }
        other => {
            if !ctx.hello_done {
                send_json(
                    tx,
                    &envelope(
                        req_id.clone(),
                        error_msg("bad_request", "send hello first", req_id),
                    ),
                )?;
                return Ok(());
            }
            match other {
                Inbound::SessionCreate {
                    display_name,
                    host_root_path,
                } => create_session(state, tx, ctx, req_id, display_name, host_root_path)?,
                Inbound::SessionJoin {
                    display_name,
                    auth,
                    ..
                } => join_session(state, tx, ctx, req_id, display_name, auth)?,
                Inbound::SessionReconnect {
                    session_id,
                    participant_id,
                    reconnect_token,
                } => reconnect(state, tx, ctx, req_id, session_id, participant_id, reconnect_token)?,
                Inbound::SessionLeave => leave_session(state, tx, ctx, req_id, false)?,
                Inbound::SessionEnd { .. } => end_session(state, tx, ctx, req_id)?,
                Inbound::PresenceUpdate { patch } => {
                    relay_presence(state, tx, ctx, req_id, patch)?
                }
                Inbound::SyncUpdate {
                    doc_id,
                    update_base64,
                } => relay_sync(state, tx, ctx, req_id, doc_id, update_base64)?,
                Inbound::SyncStep1 {
                    doc_id,
                    state_vector_base64,
                } => sync_step1(state, tx, ctx, req_id, doc_id, state_vector_base64)?,
                Inbound::TreeOp { op, op_id } => relay_tree(state, tx, ctx, req_id, op, op_id)?,
                Inbound::TerminalOpen {
                    terminal_id,
                    cols,
                    rows,
                    cwd,
                    title,
                } => terminal_open(state, tx, ctx, req_id, terminal_id, cols, rows, cwd, title)?,
                Inbound::TerminalInput {
                    terminal_id,
                    data_base64,
                } => terminal_input(state, tx, ctx, req_id, terminal_id, data_base64)?,
                Inbound::TerminalResize {
                    terminal_id,
                    cols,
                    rows,
                } => terminal_resize(state, tx, ctx, req_id, terminal_id, cols, rows)?,
                Inbound::TerminalClose { terminal_id, .. } => {
                    terminal_close(state, tx, ctx, req_id, terminal_id)?
                }
                Inbound::Hello { .. } | Inbound::Ping { .. } => unreachable!(),
            }
        }
    }
    Ok(())
}

fn create_session(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &mut ConnCtx,
    req_id: Option<String>,
    display_name: String,
    host_root_path: String,
) -> Result<(), String> {
    if ctx.session_id.is_some() {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("conflict", "already in a session", req_id),
            ),
        );
    }
    if state.store.room_count() >= state.config.max_sessions {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("rate_limited", "server session capacity reached", req_id),
            ),
        );
    }

    let session_id = new_id();
    let workspace_id = new_id();
    let participant_id = new_id();
    let join_code = unique_join_code(state);
    let now = Utc::now();
    let reconnect_token = new_reconnect_token();

    let participant = Participant {
        id: participant_id.clone(),
        display_name: display_name.clone(),
        role: "host".into(),
        joined_at: now.to_rfc3339(),
    };

    let workspace = WorkspaceView {
        id: workspace_id,
        mode: "live_mount".into(),
        host_root_path: Some(host_root_path),
        ignore_globs: vec![
            "**/.git/**".into(),
            "**/node_modules/**".into(),
            "**/target/**".into(),
            "**/dist/**".into(),
            "**/.DS_Store".into(),
        ],
        attached_at: now.to_rfc3339(),
    };

    let presence = PresenceView {
        participant_id: participant_id.clone(),
        display_name: display_name.clone(),
        active_path: None,
        cursor: None,
        selection: None,
        updated_at: now.to_rfc3339(),
        color: presence_color(0),
    };

    let mut peers = std::collections::HashMap::new();
    peers.insert(
        participant_id.clone(),
        Peer {
            participant: participant.clone(),
            reconnect_token: reconnect_token.clone(),
            reconnect_deadline: now + ChronoDuration::seconds(state.config.reconnect_grace_secs as i64),
            presence: presence.clone(),
            conn: Some(PeerConn {
                conn_id: ctx.conn_id.clone(),
                tx: tx.clone(),
            }),
        },
    );

    let room = Room {
        session_id: session_id.clone(),
        join_code: join_code.clone(),
        host_id: participant_id.clone(),
        workspace: workspace.clone(),
        created_at: now,
        state: "active".into(),
        peers,
        last_activity: now,
        sync: lobby_sync::SessionSync::with_limits(
            env_usize("LOBBY_SYNC_MAX_FILE_BYTES", 1_048_576),
            env_usize("LOBBY_SYNC_MAX_UPDATE_BYTES", 512_000),
        ),
        ptys: crate::pty::SessionPtys::default(),
    };

    state.store.insert(room);
    state
        .metrics
        .sessions_created
        .fetch_add(1, Ordering::Relaxed);

    ctx.session_id = Some(session_id.clone());
    ctx.participant_id = Some(participant_id);

    info!(session_id = %session_id, join_code = %join_code, "session created");

    let session = SessionView {
        id: session_id,
        join_code,
        host_id: participant.id.clone(),
        participants: vec![participant.clone()],
        state: "active".into(),
        created_at: now.to_rfc3339(),
        workspace_id: workspace.id.clone(),
    };

    send_json(
        tx,
        &envelope(
            req_id,
            json!({
                "type": "session.created",
                "session": session,
                "workspace": workspace_for_peer(&workspace, true),
                "self": participant,
                "reconnectToken": reconnect_token,
            }),
        ),
    )?;
    send_json(
        tx,
        &envelope(
            None,
            json!({
                "type": "presence.state",
                "peers": [presence],
            }),
        ),
    )
}

fn join_session(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &mut ConnCtx,
    req_id: Option<String>,
    display_name: String,
    auth: AuthProof,
) -> Result<(), String> {
    if ctx.session_id.is_some() {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("conflict", "already in a session", req_id),
            ),
        );
    }

    let join_code = match auth {
        AuthProof::JoinCode { join_code } => join_code.to_ascii_uppercase(),
        AuthProof::Account { .. } => {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "account auth not supported yet", req_id),
                ),
            );
        }
    };

    let Some(room_arc) = state.store.get_by_join_code(&join_code) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "invalid join code", req_id),
            ),
        );
    };

    let mut room = room_arc.lock();
    if room.state != "active" {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session is closed", req_id),
            ),
        );
    }
    if room.participant_count_connected() >= state.config.max_peers_per_session {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("rate_limited", "session is full", req_id),
            ),
        );
    }

    let now = Utc::now();
    let participant_id = new_id();
    let reconnect_token = new_reconnect_token();
    let color = presence_color(room.peers.len());

    let participant = Participant {
        id: participant_id.clone(),
        display_name: display_name.clone(),
        role: "editor".into(),
        joined_at: now.to_rfc3339(),
    };

    let presence = PresenceView {
        participant_id: participant_id.clone(),
        display_name: display_name.clone(),
        active_path: None,
        cursor: None,
        selection: None,
        updated_at: now.to_rfc3339(),
        color,
    };

    let peer_joined = envelope(
        None,
        json!({
            "type": "session.peer_joined",
            "participant": participant,
        }),
    );
    let peer_joined_s = serde_json::to_string(&peer_joined).unwrap();
    room.broadcast(None, &peer_joined_s);

    let presence_peer = envelope(
        None,
        json!({
            "type": "presence.peer",
            "presence": presence,
        }),
    );
    let presence_peer_s = serde_json::to_string(&presence_peer).unwrap();
    room.broadcast(None, &presence_peer_s);

    room.peers.insert(
        participant_id.clone(),
        Peer {
            participant: participant.clone(),
            reconnect_token: reconnect_token.clone(),
            reconnect_deadline: now
                + ChronoDuration::seconds(state.config.reconnect_grace_secs as i64),
            presence: presence.clone(),
            conn: Some(PeerConn {
                conn_id: ctx.conn_id.clone(),
                tx: tx.clone(),
            }),
        },
    );
    room.last_activity = now;

    let session = room.session_view();
    let workspace = workspace_for_peer(&room.workspace, false);
    let presence_list = room.presence_list();
    let session_id = room.session_id.clone();
    drop(room);

    ctx.session_id = Some(session_id.clone());
    ctx.participant_id = Some(participant_id);
    state.metrics.joins.fetch_add(1, Ordering::Relaxed);
    info!(session_id = %session_id, "peer joined");

    send_json(
        tx,
        &envelope(
            req_id,
            json!({
                "type": "session.joined",
                "session": session,
                "workspace": workspace,
                "self": participant,
                "reconnectToken": reconnect_token,
            }),
        ),
    )?;
    send_json(
        tx,
        &envelope(
            None,
            json!({
                "type": "presence.state",
                "peers": presence_list,
            }),
        ),
    )
}

fn reconnect(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &mut ConnCtx,
    req_id: Option<String>,
    session_id: String,
    participant_id: String,
    reconnect_token: String,
) -> Result<(), String> {
    if ctx.session_id.is_some() {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("conflict", "already in a session", req_id),
            ),
        );
    }

    let Some(room_arc) = state.store.get(&session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };

    let mut room = room_arc.lock();
    let now = Utc::now();
    let (new_token, is_host, self_p) = {
        let Some(peer) = room.peers.get_mut(&participant_id) else {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "unknown participant", req_id),
                ),
            );
        };

        if peer.reconnect_token != reconnect_token || now > peer.reconnect_deadline {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "reconnect token invalid or expired", req_id),
                ),
            );
        }

        let new_token = new_reconnect_token();
        peer.reconnect_token = new_token.clone();
        peer.reconnect_deadline =
            now + ChronoDuration::seconds(state.config.reconnect_grace_secs as i64);
        peer.conn = Some(PeerConn {
            conn_id: ctx.conn_id.clone(),
            tx: tx.clone(),
        });
        let is_host = peer.participant.role == "host";
        let self_p = peer.participant.clone();
        (new_token, is_host, self_p)
    };
    room.last_activity = now;

    let session = room.session_view();
    let workspace = workspace_for_peer(&room.workspace, is_host);
    let presence_list = room.presence_list();
    drop(room);

    ctx.session_id = Some(session_id);
    ctx.participant_id = Some(participant_id);

    send_json(
        tx,
        &envelope(
            req_id,
            json!({
                "type": "session.resumed",
                "session": session,
                "workspace": workspace,
                "self": self_p,
                "reconnectToken": new_token,
            }),
        ),
    )?;
    send_json(
        tx,
        &envelope(
            None,
            json!({
                "type": "presence.state",
                "peers": presence_list,
            }),
        ),
    )
}

fn leave_session(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &mut ConnCtx,
    req_id: Option<String>,
    from_disconnect: bool,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.clone(), ctx.participant_id.clone())
    else {
        if !from_disconnect {
            send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("bad_request", "not in a session", req_id),
                ),
            )?;
        }
        return Ok(());
    };

    detach_peer(state, &session_id, &participant_id, !from_disconnect);
    ctx.session_id = None;
    ctx.participant_id = None;
    if !from_disconnect {
        // ack via empty ok — protocol has no leave_ok; client just stops
        let _ = req_id;
    }
    Ok(())
}

fn end_session(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &mut ConnCtx,
    req_id: Option<String>,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.clone(), ctx.participant_id.clone())
    else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };

    let Some(room_arc) = state.store.get(&session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };

    {
        let room = room_arc.lock();
        let Some(peer) = room.peers.get(&participant_id) else {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("forbidden", "not a participant", req_id),
                ),
            );
        };
        if peer.participant.role != "host" {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("forbidden", "only host can end session", req_id),
                ),
            );
        }
        let end = envelope(
            None,
            json!({
                "type": "session.end",
                "reason": "host_ended",
            }),
        );
        let end_s = serde_json::to_string(&end).unwrap();
        room.broadcast(None, &end_s);
    }

    state.store.remove(&session_id);
    state.metrics.sessions_ended.fetch_add(1, Ordering::Relaxed);
    ctx.session_id = None;
    ctx.participant_id = None;
    info!(session_id = %session_id, "session ended by host");
    let _ = tx;
    let _ = req_id;
    Ok(())
}

fn relay_presence(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &ConnCtx,
    req_id: Option<String>,
    patch: crate::proto::PresencePatch,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.as_ref(), ctx.participant_id.as_ref())
    else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };

    let Some(room_arc) = state.store.get(session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };

    let mut room = room_arc.lock();
    let presence = {
        let Some(peer) = room.peers.get_mut(participant_id) else {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "not a participant", req_id),
                ),
            );
        };

        let now = Utc::now().to_rfc3339();
        if let Some(name) = patch.display_name {
            peer.presence.display_name = name.clone();
            peer.participant.display_name = name;
        }
        if let Some(path) = patch.active_path {
            peer.presence.active_path = path;
        }
        if let Some(cursor) = patch.cursor {
            peer.presence.cursor = cursor;
        }
        if let Some(selection) = patch.selection {
            peer.presence.selection = selection;
        }
        peer.presence.updated_at = now;
        peer.presence.clone()
    };
    room.last_activity = Utc::now();

    let msg = envelope(
        None,
        json!({
            "type": "presence.peer",
            "presence": presence,
        }),
    );
    let payload = serde_json::to_string(&msg).unwrap();
    room.broadcast(Some(&ctx.conn_id), &payload);
    Ok(())
}

fn relay_sync(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &ConnCtx,
    req_id: Option<String>,
    doc_id: String,
    update_base64: String,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.as_ref(), ctx.participant_id.as_ref())
    else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };
    let Some(room_arc) = state.store.get(session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };
    let mut room = room_arc.lock();
    let role = match room.peers.get(participant_id) {
        Some(peer) => peer.participant.role.clone(),
        None => {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "not a participant", req_id),
                ),
            );
        }
    };
    if role == "viewer" {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("forbidden", "viewers cannot sync writes", req_id),
            ),
        );
    }

    if let Err(e) = room.sync.docs.apply_update_b64(&doc_id, &update_base64) {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", &e.to_string(), req_id),
            ),
        );
    }
    room.last_activity = Utc::now();

    let msg = envelope(
        None,
        json!({
            "type": "sync.update",
            "docId": doc_id,
            "updateBase64": update_base64,
        }),
    );
    let payload = serde_json::to_string(&msg).unwrap();
    room.broadcast(Some(&ctx.conn_id), &payload);
    Ok(())
}

fn sync_step1(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &ConnCtx,
    req_id: Option<String>,
    doc_id: String,
    state_vector_base64: String,
) -> Result<(), String> {
    let Some(session_id) = ctx.session_id.as_ref() else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };
    let Some(room_arc) = state.store.get(session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };
    let mut room = room_arc.lock();
    match room
        .sync
        .docs
        .encode_catchup_b64(&doc_id, &state_vector_base64)
    {
        Ok(update_base64) => send_json(
            tx,
            &envelope(
                req_id,
                json!({
                    "type": "sync.step2",
                    "docId": doc_id,
                    "updateBase64": update_base64,
                }),
            ),
        ),
        Err(e) => send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", &e.to_string(), req_id),
            ),
        ),
    }
}

fn relay_tree(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &ConnCtx,
    req_id: Option<String>,
    op: Value,
    op_id: Option<String>,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.as_ref(), ctx.participant_id.as_ref())
    else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };
    let Some(room_arc) = state.store.get(session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };
    let mut room = room_arc.lock();
    let role = match room.peers.get(participant_id) {
        Some(peer) => peer.participant.role.clone(),
        None => {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "not a participant", req_id),
                ),
            );
        }
    };
    if role == "viewer" {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("forbidden", "viewers cannot mutate the tree", req_id),
            ),
        );
    }

    let tree_op: lobby_sync::TreeOp = match serde_json::from_value(op.clone()) {
        Ok(o) => o,
        Err(e) => {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("bad_request", &format!("invalid tree.op: {e}"), req_id),
                ),
            );
        }
    };

    if let Err(conflict) = room.sync.tree.apply(&tree_op, Some(participant_id)) {
        let msg = envelope(
            req_id,
            json!({
                "type": "tree.conflict",
                "conflict": conflict,
                "opId": op_id,
            }),
        );
        let payload = serde_json::to_string(&msg).unwrap();
        // Tell origin about the conflict; also fan out so peers can show UI.
        let _ = tx.send(payload.clone());
        room.broadcast(Some(&ctx.conn_id), &payload);
        return Ok(());
    }

    // Mirror create into blocked-doc policy when skip/lock.
    if tree_op.kind == lobby_sync::TreeOpKind::Create {
        if let Some(mode) = tree_op.sync_mode {
            match mode {
                lobby_sync::FileSyncMode::Skip => {
                    room.sync
                        .docs
                        .mark_blocked(&tree_op.path, lobby_sync::BlockReason::Skip);
                }
                lobby_sync::FileSyncMode::Lock => {
                    room.sync
                        .docs
                        .mark_blocked(&tree_op.path, lobby_sync::BlockReason::Lock);
                }
                lobby_sync::FileSyncMode::Crdt => {}
            }
        }
    }

    room.last_activity = Utc::now();
    let msg = envelope(
        None,
        json!({
            "type": "tree.op",
            "op": op,
            "opId": op_id,
        }),
    );
    let payload = serde_json::to_string(&msg).unwrap();
    room.broadcast(Some(&ctx.conn_id), &payload);
    Ok(())
}

fn terminal_open(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &ConnCtx,
    req_id: Option<String>,
    terminal_id: String,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    title: Option<String>,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.clone(), ctx.participant_id.clone())
    else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };

    let Some(room_arc) = state.store.get(&session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };

    let (role, host_root, opened_by) = {
        let room = room_arc.lock();
        let Some(peer) = room.peers.get(&participant_id) else {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "not a participant", req_id),
                ),
            );
        };
        (
            peer.participant.role.clone(),
            room.workspace.host_root_path.clone(),
            participant_id.clone(),
        )
    };

    if role == "viewer" {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("forbidden", "viewers cannot open terminals", req_id),
            ),
        );
    }

    if !state.config.pty_local() {
        // Relay mode: acknowledge + fan-out; host client owns the real PTY later.
        let opened = envelope(
            req_id,
            json!({
                "type": "terminal.opened",
                "terminalId": terminal_id,
                "cols": cols,
                "rows": rows,
                "title": title,
                "openedBy": opened_by,
            }),
        );
        let payload = serde_json::to_string(&opened).unwrap();
        let _ = tx.send(payload.clone());
        room_arc.lock().broadcast(Some(&ctx.conn_id), &payload);
        return Ok(());
    }

    {
        let room = room_arc.lock();
        if room.ptys.len() >= state.config.max_terminals_per_session {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("rate_limited", "too many terminals in session", req_id),
                ),
            );
        }
    }

    let cwd = cwd
        .or(state.config.pty_cwd.clone())
        .or(host_root);

    let mut room = room_arc.lock();
    if let Err(e) = room.ptys.open(
        state.clone(),
        session_id,
        terminal_id.clone(),
        cols.max(1),
        rows.max(1),
        cwd,
    ) {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("internal", &format!("pty open failed: {e}"), req_id),
            ),
        );
    }
    room.last_activity = Utc::now();

    let opened = envelope(
        req_id,
        json!({
            "type": "terminal.opened",
            "terminalId": terminal_id,
            "cols": cols,
            "rows": rows,
            "title": title,
            "openedBy": opened_by,
        }),
    );
    let payload = serde_json::to_string(&opened).unwrap();
    let _ = tx.send(payload.clone());
    room.broadcast(Some(&ctx.conn_id), &payload);
    Ok(())
}

fn terminal_input(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &ConnCtx,
    req_id: Option<String>,
    terminal_id: String,
    data_base64: String,
) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};

    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.as_ref(), ctx.participant_id.as_ref())
    else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };
    let Some(room_arc) = state.store.get(session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };

    let room = room_arc.lock();
    let role = match room.peers.get(participant_id) {
        Some(p) => p.participant.role.clone(),
        None => {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "not a participant", req_id),
                ),
            );
        }
    };
    if role == "viewer" {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("forbidden", "viewers cannot write to terminals", req_id),
            ),
        );
    }

    if !state.config.pty_local() {
        // Fan-out input to peers (host bridge consumes it).
        let msg = envelope(
            None,
            json!({
                "type": "terminal.input",
                "terminalId": terminal_id,
                "dataBase64": data_base64,
            }),
        );
        let payload = serde_json::to_string(&msg).unwrap();
        room.broadcast(Some(&ctx.conn_id), &payload);
        return Ok(());
    }

    let raw = match B64.decode(&data_base64) {
        Ok(b) => b,
        Err(_) => {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("bad_request", "invalid dataBase64", req_id),
                ),
            );
        }
    };
    if let Err(e) = room.ptys.write(&terminal_id, &raw) {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", &e, req_id),
            ),
        );
    }
    Ok(())
}

fn terminal_resize(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &ConnCtx,
    req_id: Option<String>,
    terminal_id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.as_ref(), ctx.participant_id.as_ref())
    else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };
    let Some(room_arc) = state.store.get(session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };
    let mut room = room_arc.lock();
    let role = match room.peers.get(participant_id) {
        Some(p) => p.participant.role.clone(),
        None => {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "not a participant", req_id),
                ),
            );
        }
    };
    if role == "viewer" {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("forbidden", "viewers cannot resize terminals", req_id),
            ),
        );
    }

    if state.config.pty_local() {
        if let Err(e) = room.ptys.resize(&terminal_id, cols.max(1), rows.max(1)) {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("not_found", &e, req_id),
                ),
            );
        }
    }

    let msg = envelope(
        None,
        json!({
            "type": "terminal.resize",
            "terminalId": terminal_id,
            "cols": cols,
            "rows": rows,
        }),
    );
    let payload = serde_json::to_string(&msg).unwrap();
    room.broadcast(Some(&ctx.conn_id), &payload);
    let _ = req_id;
    Ok(())
}

fn terminal_close(
    state: &Arc<AppState>,
    tx: &mpsc::UnboundedSender<String>,
    ctx: &ConnCtx,
    req_id: Option<String>,
    terminal_id: String,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.as_ref(), ctx.participant_id.as_ref())
    else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("bad_request", "not in a session", req_id),
            ),
        );
    };
    let Some(room_arc) = state.store.get(session_id) else {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("not_found", "session not found", req_id),
            ),
        );
    };
    let mut room = room_arc.lock();
    let role = match room.peers.get(participant_id) {
        Some(p) => p.participant.role.clone(),
        None => {
            return send_json(
                tx,
                &envelope(
                    req_id.clone(),
                    error_msg("unauthorized", "not a participant", req_id),
                ),
            );
        }
    };
    if role == "viewer" {
        return send_json(
            tx,
            &envelope(
                req_id.clone(),
                error_msg("forbidden", "viewers cannot close terminals", req_id),
            ),
        );
    }

    room.ptys.close(&terminal_id);
    let msg = envelope(
        req_id,
        json!({
            "type": "terminal.close",
            "terminalId": terminal_id,
            "reason": "client",
        }),
    );
    let payload = serde_json::to_string(&msg).unwrap();
    let _ = tx.send(payload.clone());
    room.broadcast(Some(&ctx.conn_id), &payload);
    Ok(())
}

fn env_usize(key: &str, default: usize) -> usize {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn detach_peer(state: &Arc<AppState>, session_id: &str, participant_id: &str, remove: bool) {
    let Some(room_arc) = state.store.get(session_id) else {
        return;
    };
    let now = Utc::now();

    let is_host = {
        let mut room = room_arc.lock();

        if remove {
            if let Some(peer) = room.peers.remove(participant_id) {
                let left = envelope(
                    None,
                    json!({
                        "type": "session.peer_left",
                        "participantId": participant_id,
                        "reason": "leave",
                    }),
                );
                let _ = peer;
                let payload = serde_json::to_string(&left).unwrap();
                room.broadcast(None, &payload);
            }
        } else if let Some(peer) = room.peers.get_mut(participant_id) {
            peer.conn = None;
            peer.reconnect_deadline =
                now + ChronoDuration::seconds(state.config.reconnect_grace_secs as i64);
            let left = envelope(
                None,
                json!({
                    "type": "session.peer_left",
                    "participantId": participant_id,
                    "reason": "disconnect",
                }),
            );
            let payload = serde_json::to_string(&left).unwrap();
            room.broadcast(None, &payload);
        }

        room.last_activity = now;
        room.host_id == participant_id
    };

    // Host drop: kill PTYs (reconnect does not restore shells).
    if is_host {
        crate::pty::close_all_and_notify(state, session_id, "host_disconnect");
    }

    // If host fully left (removed), end session. If only disconnected, keep for reconnect.
    if remove && is_host {
        if let Some(room_arc) = state.store.get(session_id) {
            let room = room_arc.lock();
            let end = envelope(
                None,
                json!({
                    "type": "session.end",
                    "reason": "host_ended",
                }),
            );
            let payload = serde_json::to_string(&end).unwrap();
            room.broadcast(None, &payload);
        }
        state.store.remove(session_id);
        state.metrics.sessions_ended.fetch_add(1, Ordering::Relaxed);
        return;
    }

    if let Some(room_arc) = state.store.get(session_id) {
        let room = room_arc.lock();
        if room.participant_count_connected() == 0 && room.peers.is_empty() {
            drop(room);
            state.store.remove(session_id);
            state.metrics.sessions_ended.fetch_add(1, Ordering::Relaxed);
        }
    }
}

async fn on_disconnect(state: &Arc<AppState>, ctx: &ConnCtx) {
    if let (Some(session_id), Some(participant_id)) = (&ctx.session_id, &ctx.participant_id) {
        detach_peer(state, session_id, participant_id, false);
    }
}

fn unique_join_code(state: &AppState) -> String {
    for _ in 0..32 {
        let code = new_join_code();
        if state.store.by_join_code.get(&code).is_none() {
            return code;
        }
    }
    new_id()[..6].to_ascii_uppercase()
}

fn workspace_for_peer(ws: &WorkspaceView, is_host: bool) -> WorkspaceView {
    let mut out = ws.clone();
    if !is_host {
        out.host_root_path = None;
    }
    out
}

fn send_json(tx: &mpsc::UnboundedSender<String>, env: &Envelope) -> Result<(), String> {
    let s = serde_json::to_string(env).map_err(|e| e.to_string())?;
    tx.send(s).map_err(|e| e.to_string())
}
