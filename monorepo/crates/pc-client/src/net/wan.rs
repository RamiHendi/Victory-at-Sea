use crate::net::{NetEvent, TransportKind};
use futures_util::{SinkExt, StreamExt};
use game_core::{
    decode_bincode_payload, decode_json, encode_json, ClientMessage, ClientPlatform, PlayerColor,
    ServerMessage, PROTOCOL_VERSION, VERSION,
};
use std::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_tungstenite::tungstenite::Message;

/// Connects to the zero-database `crates/relay-server` WAN WebSocket endpoint (`ws://<host>:7878/ws`),
/// performs the `Hello` handshake, and either creates a new 6-char room code (e.g. `NAVY-42`)
/// or joins an existing room code.
pub async fn run_wan_client(
    relay_url: String,
    player_name: String,
    join_code: Option<String>,
    preferred_color: PlayerColor,
    mut out_rx: UnboundedReceiver<ClientMessage>,
    ev_tx: mpsc::Sender<NetEvent>,
) {
    let (ws_stream, _) = match tokio_tungstenite::connect_async(&relay_url).await {
        Ok(res) => res,
        Err(e) => {
            let _ = ev_tx.send(NetEvent::Error(format!(
                "WAN relay connection failed ({relay_url}): {e}"
            )));
            return;
        }
    };

    let _ = ev_tx.send(NetEvent::Connected {
        transport: TransportKind::WanRelay,
        endpoint: relay_url.clone(),
    });

    let (mut ws_tx, mut ws_rx) = ws_stream.split();

    // 1. Protocol Hello Handshake
    let hello = ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        app_version: VERSION.to_string(),
        player_name,
        platform: ClientPlatform::PcDesktop16x9,
    };
    if let Err(e) = send_ws_json(&mut ws_tx, &hello).await {
        let _ = ev_tx.send(NetEvent::Error(format!("WAN Hello failed: {e}")));
        return;
    }

    // 2. CreateRoom or JoinRoom with normalized 6-char code
    let room_req = match join_code {
        Some(code) => ClientMessage::JoinRoom {
            room_code: normalize_room_code(&code),
        },
        None => ClientMessage::CreateRoom {
            preferred_color: Some(preferred_color),
        },
    };
    if let Err(e) = send_ws_json(&mut ws_tx, &room_req).await {
        let _ = ev_tx.send(NetEvent::Error(format!("WAN room request failed: {e}")));
        return;
    }

    // 3. Full-duplex gameplay message forwarding
    loop {
        tokio::select! {
            outbound = out_rx.recv() => {
                let Some(msg) = outbound else { break; };
                if let Err(e) = send_ws_json(&mut ws_tx, &msg).await {
                    let _ = ev_tx.send(NetEvent::Disconnected { reason: e });
                    break;
                }
            }
            inbound = ws_rx.next() => {
                match inbound {
                    Some(Ok(Message::Text(text))) => {
                        match decode_json::<ServerMessage>(&text) {
                            Ok(msg) => { let _ = ev_tx.send(NetEvent::ServerMsg(msg)); }
                            Err(e) => { let _ = ev_tx.send(NetEvent::Error(e.to_string())); }
                        }
                    }
                    Some(Ok(Message::Binary(bin))) => {
                        match decode_bincode_payload::<ServerMessage>(&bin) {
                            Ok(msg) => { let _ = ev_tx.send(NetEvent::ServerMsg(msg)); }
                            Err(e) => { let _ = ev_tx.send(NetEvent::Error(e.to_string())); }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        let _ = ev_tx.send(NetEvent::Disconnected {
                            reason: "WAN relay closed the session".to_string(),
                        });
                        break;
                    }
                    Some(Err(e)) => {
                        let _ = ev_tx.send(NetEvent::Disconnected {
                            reason: format!("WebSocket error: {e}"),
                        });
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
}

async fn send_ws_json<S>(sink: &mut S, msg: &ClientMessage) -> Result<(), String>
where
    S: SinkExt<Message> + Unpin,
    S::Error: std::fmt::Display,
{
    let text = encode_json(msg).map_err(|e| e.to_string())?;
    sink.send(Message::Text(text.into()))
        .await
        .map_err(|e| e.to_string())
}

/// Normalizes user-typed room codes (e.g. `navy42` -> `NAVY-42`).
pub fn normalize_room_code(input: &str) -> String {
    let clean: String = input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if clean.len() == 6 {
        format!("{}-{}", &clean[0..4], &clean[4..6])
    } else {
        input.trim().to_ascii_uppercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_six_char_wan_room_codes() {
        assert_eq!(normalize_room_code("navy42"), "NAVY-42");
        assert_eq!(normalize_room_code(" hull-09 "), "HULL-09");
    }
}
