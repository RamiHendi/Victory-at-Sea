use crate::rooms::RoomRegistry;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::IntoResponse;
use axum::Json;
use futures_util::{SinkExt, StreamExt};
use game_core::{
    decode_bincode_payload, decode_json, encode_bincode_frame, encode_json, ClientMessage,
    PlayerId, ProtocolErrorCode, ServerMessage, PROTOCOL_VERSION,
};
use serde::Serialize;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

#[derive(Debug, Clone)]
pub struct AppState {
    pub registry: RoomRegistry,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub version: &'static str,
    pub protocol_version: u16,
    pub active_rooms: usize,
}

pub async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let active_rooms = state.registry.active_room_count().await;
    Json(HealthResponse {
        status: "ok",
        version: game_core::VERSION,
        protocol_version: PROTOCOL_VERSION,
        active_rooms,
    })
}

pub async fn ws_upgrade_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state.registry))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WireFormat {
    JsonText,
    BincodeBinary,
}

struct SessionContext {
    player_name: String,
    room_code: Option<String>,
    player_id: Option<PlayerId>,
}

async fn handle_socket(socket: WebSocket, registry: RoomRegistry) {
    let (mut ws_sender, mut ws_receiver) = socket.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<ServerMessage>();

    // Track whether the client prefers JSON text frames or binary Bincode frames
    let (fmt_tx, mut fmt_rx) = tokio::sync::watch::channel(WireFormat::JsonText);

    // Dedicated outbound writer task
    let writer_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            let format = *fmt_rx.borrow_and_update();
            let frame_result = match format {
                WireFormat::JsonText => encode_json(&msg).map(|s| Message::Text(s.into())),
                WireFormat::BincodeBinary => {
                    encode_bincode_frame(&msg).map(|b| Message::Binary(b.into()))
                }
            };

            match frame_result {
                Ok(ws_msg) => {
                    if ws_sender.send(ws_msg).await.is_err() {
                        break;
                    }
                }
                Err(err) => {
                    warn!("failed to encode outbound server message: {err}");
                }
            }
        }
    });

    let mut ctx = SessionContext {
        player_name: "Commander".to_string(),
        room_code: None,
        player_id: None,
    };

    while let Some(incoming) = ws_receiver.next().await {
        let ws_msg = match incoming {
            Ok(m) => m,
            Err(err) => {
                debug!("websocket receive error: {err}");
                break;
            }
        };

        let parsed: Result<ClientMessage, String> = match ws_msg {
            Message::Text(text) => {
                let _ = fmt_tx.send(WireFormat::JsonText);
                decode_json(&text).map_err(|e| e.to_string())
            }
            Message::Binary(bytes) => {
                let _ = fmt_tx.send(WireFormat::BincodeBinary);
                // Support both raw bincode payload and 4-byte length-prefixed frames
                let payload = if bytes.len() >= 4 {
                    let declared = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
                    if declared == bytes.len() - 4 {
                        &bytes[4..]
                    } else {
                        &bytes[..]
                    }
                } else {
                    &bytes[..]
                };
                decode_bincode_payload(payload).map_err(|e| e.to_string())
            }
            Message::Ping(_) | Message::Pong(_) => continue,
            Message::Close(_) => break,
        };

        let client_msg = match parsed {
            Ok(m) => m,
            Err(err) => {
                let _ = out_tx.send(ServerMessage::Error {
                    code: ProtocolErrorCode::MalformedPacket,
                    message: format!("Malformed client packet: {err}"),
                });
                continue;
            }
        };

        match client_msg {
            ClientMessage::Hello {
                protocol_version,
                app_version,
                player_name,
                platform,
            } => {
                if protocol_version != PROTOCOL_VERSION {
                    let _ = out_tx.send(ServerMessage::Error {
                        code: ProtocolErrorCode::VersionMismatch,
                        message: format!(
                            "Protocol mismatch: server expects v{PROTOCOL_VERSION}, client sent v{protocol_version}."
                        ),
                    });
                    break;
                }
                let sanitized = player_name.trim();
                if !sanitized.is_empty() {
                    ctx.player_name = sanitized.chars().take(24).collect();
                }
                info!(
                    player = %ctx.player_name,
                    app_version = %app_version,
                    platform = ?platform,
                    "WAN peer handshake accepted"
                );
            }

            ClientMessage::CreateRoom { preferred_color } => {
                if let (Some(old_code), Some(old_id)) = (ctx.room_code.take(), ctx.player_id.take()) {
                    registry
                        .handle_disconnect(&old_code, old_id, "Left to host a new room.".into())
                        .await;
                }
                let (code, pid, color) = registry
                    .create_room(ctx.player_name.clone(), preferred_color, out_tx.clone())
                    .await;
                info!(room_code = %code, host = %ctx.player_name, color = ?color, "WAN room created");
                ctx.room_code = Some(code);
                ctx.player_id = Some(pid);
            }

            ClientMessage::JoinRoom { room_code } => {
                if let (Some(old_code), Some(old_id)) = (ctx.room_code.take(), ctx.player_id.take()) {
                    registry
                        .handle_disconnect(&old_code, old_id, "Left to join another room.".into())
                        .await;
                }
                match registry
                    .join_room(&room_code, ctx.player_name.clone(), out_tx.clone())
                    .await
                {
                    Ok((normalized, pid, color)) => {
                        info!(
                            room_code = %normalized,
                            guest = %ctx.player_name,
                            color = ?color,
                            "WAN guest joined room"
                        );
                        ctx.room_code = Some(normalized);
                        ctx.player_id = Some(pid);
                    }
                    Err((code, message)) => {
                        let _ = out_tx.send(ServerMessage::Error { code, message });
                    }
                }
            }

            ClientMessage::SubmitFleet { placements } => {
                let Some((code, pid)) = ctx.room_code.as_deref().zip(ctx.player_id) else {
                    let _ = out_tx.send(ServerMessage::Error {
                        code: ProtocolErrorCode::RoomNotFound,
                        message: "Join or create a room before submitting your fleet.".to_string(),
                    });
                    continue;
                };
                if let Err((err_code, message)) = registry.submit_fleet(code, pid, placements).await {
                    let _ = out_tx.send(ServerMessage::Error {
                        code: err_code,
                        message,
                    });
                }
            }

            ClientMessage::CommitTurnVolley { targets } => {
                let Some((code, pid)) = ctx.room_code.as_deref().zip(ctx.player_id) else {
                    let _ = out_tx.send(ServerMessage::Error {
                        code: ProtocolErrorCode::RoomNotFound,
                        message: "Join or create a room before committing a volley.".to_string(),
                    });
                    continue;
                };
                if let Err((err_code, message)) =
                    registry.commit_turn_volley(code, pid, targets).await
                {
                    let _ = out_tx.send(ServerMessage::Error {
                        code: err_code,
                        message,
                    });
                }
            }

            ClientMessage::RequestRematch => {
                if let Some((code, pid)) = ctx.room_code.as_deref().zip(ctx.player_id) {
                    if let Err((err_code, message)) = registry.request_rematch(code, pid).await {
                        let _ = out_tx.send(ServerMessage::Error {
                            code: err_code,
                            message,
                        });
                    }
                }
            }

            ClientMessage::Ping { timestamp_ms } => {
                let _ = out_tx.send(ServerMessage::Pong { timestamp_ms });
            }
        }
    }

    // Clean up room membership on socket close
    if let (Some(code), Some(pid)) = (ctx.room_code, ctx.player_id) {
        info!(room_code = %code, player = ?pid, "WAN peer disconnected");
        registry
            .handle_disconnect(&code, pid, "Opponent disconnected.".to_string())
            .await;
    }

    drop(out_tx);
    let _ = writer_task.await;
}
