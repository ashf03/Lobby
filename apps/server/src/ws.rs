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
                } => relay_sync(state, ctx, req_id, doc_id, update_base64)?,
                Inbound::SyncStep1 { doc_id, .. } => {
                    // Catch-up without yrs store yet: empty update (clients still converge via live updates).
                    send_json(
                        tx,
                        &envelope(
                            req_id,
                            json!({
                                "type": "sync.step2",
                                "docId": doc_id,
                                "updateBase64": "",
                            }),
                        ),
                    )?;
                }
                Inbound::TreeOp { op, op_id } => relay_tree(state, ctx, req_id, op, op_id)?,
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
    room.last_activity = now;

    let session = room.session_view();
    let workspace = workspace_for_peer(&room.workspace, peer.participant.role == "host");
    let self_p = peer.participant.clone();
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
    room.last_activity = Utc::now();

    let presence = peer.presence.clone();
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
    ctx: &ConnCtx,
    req_id: Option<String>,
    doc_id: String,
    update_base64: String,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.as_ref(), ctx.participant_id.as_ref())
    else {
        return Ok(());
    };
    let Some(room_arc) = state.store.get(session_id) else {
        return Ok(());
    };
    let room = room_arc.lock();
    let Some(peer) = room.peers.get(participant_id) else {
        return Ok(());
    };
    if peer.participant.role == "viewer" {
        // no tx here easily for error — skip (viewers shouldn't send)
        let _ = req_id;
        return Ok(());
    }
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

fn relay_tree(
    state: &Arc<AppState>,
    ctx: &ConnCtx,
    _req_id: Option<String>,
    op: Value,
    op_id: Option<String>,
) -> Result<(), String> {
    let (Some(session_id), Some(participant_id)) =
        (ctx.session_id.as_ref(), ctx.participant_id.as_ref())
    else {
        return Ok(());
    };
    let Some(room_arc) = state.store.get(session_id) else {
        return Ok(());
    };
    let room = room_arc.lock();
    let Some(peer) = room.peers.get(participant_id) else {
        return Ok(());
    };
    if peer.participant.role == "viewer" {
        return Ok(());
    }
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

fn detach_peer(state: &Arc<AppState>, session_id: &str, participant_id: &str, remove: bool) {
    let Some(room_arc) = state.store.get(session_id) else {
        return;
    };
    let mut room = room_arc.lock();
    let now = Utc::now();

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

    // If host fully left (removed), end session. If only disconnected, keep for reconnect.
    if remove && room.host_id == participant_id {
        let end = envelope(
            None,
            json!({
                "type": "session.end",
                "reason": "host_ended",
            }),
        );
        let payload = serde_json::to_string(&end).unwrap();
        room.broadcast(None, &payload);
        drop(room);
        state.store.remove(session_id);
        state.metrics.sessions_ended.fetch_add(1, Ordering::Relaxed);
        return;
    }

    if room.participant_count_connected() == 0 && room.peers.is_empty() {
        drop(room);
        state.store.remove(session_id);
        state.metrics.sessions_ended.fetch_add(1, Ordering::Relaxed);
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
