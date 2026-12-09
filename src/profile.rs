//! What this plugin stores in an OpenRGB profile ("Include In Profile").
//!
//! Only per-profile behaviour: the followed player, the devices to paint, brightness and the
//! gradient switch. The server URL and token never go into a profile.

use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// Format version written into every profile.
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ProfileV1 {
    version: u32,
    player: String,
    targets: BTreeSet<String>,
    brightness: u8,
    gradient: bool,
}

/// The profile data for `settings`.
pub fn save(settings: &Settings) -> Value {
    serde_json::to_value(ProfileV1 {
        version: VERSION,
        player: settings.player.clone(),
        targets: settings.targets.clone(),
        brightness: settings.brightness,
        gradient: settings.gradient,
    })
    .unwrap_or(Value::Null)
}

/// Applies profile data to `settings`. Returns `Ok(false)` when there is nothing to apply
/// (the profile was saved without this plugin), `Err` with a reason for unusable data;
/// `settings` is unchanged in both cases.
pub fn load(settings: &mut Settings, data: &Value) -> Result<bool, String> {
    if data.is_null() {
        return Ok(false);
    }
    let version = data.get("version").and_then(Value::as_u64);
    if version != Some(u64::from(VERSION)) {
        return Err(format!("unsupported profile data version {version:?}"));
    }
    let p: ProfileV1 = serde_json::from_value(data.clone()).map_err(|e| e.to_string())?;
    settings.player = p.player;
    settings.targets = p.targets;
    settings.brightness = p.brightness.min(100);
    settings.gradient = p.gradient;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Settings {
        Settings {
            server_url: "http://secret-host:8095".into(),
            token: "secret-token".into(),
            player: "kitchen".into(),
            brightness: 40,
            gradient: false,
            targets: ["kb".to_owned(), "mouse".to_owned()].into(),
            ..Settings::default()
        }
    }

    #[test]
    fn round_trip() {
        let saved = save(&sample());
        let mut s = Settings::default();
        assert_eq!(load(&mut s, &saved), Ok(true));
        assert_eq!(s.player, "kitchen");
        assert_eq!(s.brightness, 40);
        assert!(!s.gradient);
        assert_eq!(s.targets, sample().targets);
        assert_eq!(s.token, "", "connection settings are not touched");
        assert_eq!(s.server_url, Settings::default().server_url);
    }

    #[test]
    fn no_secrets() {
        let saved = save(&sample());
        let keys: Vec<&str> = saved
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            ["brightness", "gradient", "player", "targets", "version"]
        );
        let text = saved.to_string();
        assert!(!text.contains("secret"), "{text}");
    }

    #[test]
    fn invalid_ignored() {
        let before = sample();
        for bad in [
            serde_json::json!({"version": 2, "player": "x"}),
            serde_json::json!({"player": "x"}),
            serde_json::json!({"version": 1, "brightness": "loud"}),
            serde_json::json!("garbage"),
        ] {
            let mut s = before.clone();
            assert!(load(&mut s, &bad).is_err(), "{bad}");
            assert_eq!(s, before);
        }
        let mut s = before.clone();
        assert_eq!(load(&mut s, &Value::Null), Ok(false));
        assert_eq!(s, before);
    }
}
