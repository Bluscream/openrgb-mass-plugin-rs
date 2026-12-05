//! Music Assistant WebSocket client: auth, player list, live `player_updated` events.

use crate::palette::Palette;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::Message;

/// What the plugin needs to know about one player.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub palette: Option<Palette>,
}

impl Player {
    /// Parses a Music Assistant player object (`players/all` item or `player_updated` data).
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = v.get("player_id")?.as_str()?.to_owned();
        let name = ["display_name", "name"]
            .iter()
            .find_map(|k| v.get(*k).and_then(Value::as_str))
            .unwrap_or(&id)
            .to_owned();
        let state = ["playback_state", "state"]
            .iter()
            .find_map(|k| v.get(*k).and_then(Value::as_str))
            .unwrap_or_default();
        let media = v.get("current_media").filter(|m| m.is_object());
        let text = |k: &str| {
            media
                .and_then(|m| m.get(k))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let palette = media
            .and_then(|m| m.get("palette"))
            .and_then(|p| serde_json::from_value(p.clone()).ok());
        Some(Self {
            playing: state == "playing",
            title: text("title"),
            artist: text("artist"),
            palette,
            name,
            id,
        })
    }
}

/// Everything the client reports.
#[derive(Debug, Clone)]
pub enum ClientEvent {
    Status(String),
    Players(Vec<Player>),
    Player(Player),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub server_url: String,
    pub token: String,
}

impl Connection {
    /// `http(s)://host:port` -> `ws(s)://host:port/ws`.
    pub fn ws_url(&self) -> Option<String> {
        let url = self.server_url.trim().trim_end_matches('/');
        let rest = url
            .strip_prefix("https://")
            .map(|r| ("wss://", r))
            .or_else(|| url.strip_prefix("http://").map(|r| ("ws://", r)))?;
        (!rest.1.is_empty()).then(|| format!("{}{}/ws", rest.0, rest.1))
    }
}

const BACKOFF_MAX: Duration = Duration::from_secs(30);
const REFRESH: Duration = Duration::from_secs(30);

/// Runs until `stop` becomes true; reconnects with back-off. Auth failures stop retrying.
pub async fn run(
    conn: Connection,
    mut stop: watch::Receiver<bool>,
    emit: impl Fn(ClientEvent) + Send + Sync,
) {
    let Some(url) = conn.ws_url() else {
        emit(ClientEvent::Status("Invalid server URL".into()));
        return;
    };
    let mut backoff = Duration::from_secs(1);
    loop {
        emit(ClientEvent::Status(format!("Connecting to {url}")));
        let outcome = tokio::select! {
            r = session(&url, &conn.token, &emit) => r,
            _ = stop.changed() => return,
        };
        match outcome {
            Ok(()) => emit(ClientEvent::Status(format!(
                "Connection closed, retrying in {} s",
                backoff.as_secs()
            ))),
            Err(SessionEnd::AuthFailed(msg)) => {
                emit(ClientEvent::Status(format!("Token rejected: {msg}")));
                return;
            }
            Err(SessionEnd::Lost(msg)) => {
                emit(ClientEvent::Status(format!(
                    "Disconnected ({msg}), retrying in {} s",
                    backoff.as_secs()
                )));
            }
        }
        tokio::select! {
            () = tokio::time::sleep(backoff) => {}
            _ = stop.changed() => return,
        }
        backoff = (backoff * 2).min(BACKOFF_MAX);
    }
}

enum SessionEnd {
    AuthFailed(String),
    Lost(String),
}

fn lost(e: impl std::fmt::Display) -> SessionEnd {
    SessionEnd::Lost(e.to_string())
}

async fn session(url: &str, token: &str, emit: &impl Fn(ClientEvent)) -> Result<(), SessionEnd> {
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.map_err(lost)?;
    let _server_info = ws
        .next()
        .await
        .ok_or_else(|| lost("closed"))?
        .map_err(lost)?;

    let auth = json!({"message_id": "auth", "command": "auth", "args": {"token": token}});
    ws.send(Message::text(auth.to_string()))
        .await
        .map_err(lost)?;
    let players_cmd = json!({"message_id": "players", "command": "players/all"}).to_string();
    let mut refresh = tokio::time::interval(REFRESH);

    loop {
        tokio::select! {
            _ = refresh.tick() => {
                ws.send(Message::text(players_cmd.clone())).await.map_err(lost)?;
            }
            msg = ws.next() => {
                let msg = msg.ok_or_else(|| lost("closed by server"))?.map_err(lost)?;
                let Message::Text(text) = msg else { continue };
                let v: Value = serde_json::from_str(&text).map_err(lost)?;
                handle(&v, emit)?;
            }
        }
    }
}

fn handle(v: &Value, emit: &impl Fn(ClientEvent)) -> Result<(), SessionEnd> {
    match v.get("message_id").and_then(Value::as_str) {
        Some("auth") => {
            if let Some(details) = v.get("error_code").and(v.get("details")) {
                return Err(SessionEnd::AuthFailed(
                    details.as_str().unwrap_or("unknown").to_owned(),
                ));
            }
            emit(ClientEvent::Status("Connected to Music Assistant".into()));
        }
        Some("players") => {
            let players = v
                .get("result")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Player::from_json).collect())
                .unwrap_or_default();
            emit(ClientEvent::Players(players));
        }
        _ => {
            if v.get("event").and_then(Value::as_str) == Some("player_updated")
                && let Some(p) = v.get("data").and_then(Player::from_json)
            {
                emit(ClientEvent::Player(p));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_player() {
        let v: Value = serde_json::from_str(
            r#"{"player_id":"pc","display_name":"Blu-PC","playback_state":"playing",
                "current_media":{"title":"Song","artist":"Band","palette":{"background_dark":[1,2,3],
                "background_light":[4,5,6],"primary":[7,8,9],"accent":[10,11,12],"on_dark":[1,1,1],
                "on_light":[2,2,2]}}}"#,
        )
        .unwrap();
        let p = Player::from_json(&v).unwrap();
        assert_eq!(p.name, "Blu-PC");
        assert!(p.playing);
        assert_eq!(p.title, "Song");
        assert_eq!(p.palette.unwrap().primary, [7, 8, 9]);
    }

    #[test]
    fn player_without_media() {
        let v: Value = serde_json::from_str(
            r#"{"player_id":"x","name":"X","state":"idle","current_media":null}"#,
        )
        .unwrap();
        let p = Player::from_json(&v).unwrap();
        assert!(!p.playing);
        assert!(p.palette.is_none());
        assert!(Player::from_json(&json!({"name": "no id"})).is_none());
    }

    #[test]
    fn ws_urls() {
        let c = |u: &str| {
            Connection {
                server_url: u.into(),
                token: String::new(),
            }
            .ws_url()
        };
        assert_eq!(
            c("http://192.168.2.11:8095/").as_deref(),
            Some("ws://192.168.2.11:8095/ws")
        );
        assert_eq!(
            c("https://music.example.org").as_deref(),
            Some("wss://music.example.org/ws")
        );
        assert_eq!(c("192.168.2.11:8095"), None);
        assert_eq!(c("http://"), None);
    }

    #[test]
    fn auth_error_stops() {
        let err = handle(
            &json!({"message_id":"auth","error_code":23,"details":"expired"}),
            &|_| {},
        );
        assert!(matches!(err, Err(SessionEnd::AuthFailed(m)) if m == "expired"));
    }
}
