//! Persisted settings (`OpenRGB.json`, key `MusicAssistantPlugin`).

use crate::mass::Connection;
use crate::palette::Fill;
use openrgb_plugin::ui::Event;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub server_url: String,
    pub token: String,
    /// Player to follow; empty = the first one that is playing.
    pub player: String,
    pub brightness: u8,
    pub gradient: bool,
    /// `Controller::stable_key()` of the OpenRGB devices to paint.
    pub targets: BTreeSet<String>,
    /// Tab layout: widths of the settings column and the tables, as last dragged; empty until
    /// the handle is first moved.
    pub tab_columns: Vec<u32>,
    /// Tab layout: heights of the player and device tables, as last dragged.
    pub tab_rows: Vec<u32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server_url: "http://homeassistant.local:8095".into(),
            token: String::new(),
            player: String::new(),
            brightness: 100,
            gradient: true,
            targets: BTreeSet::new(),
            tab_columns: Vec::new(),
            tab_rows: Vec::new(),
        }
    }
}

impl Settings {
    pub fn connection(&self) -> Connection {
        Connection {
            server_url: self.server_url.trim().to_owned(),
            token: self.token.trim().to_owned(),
        }
    }

    pub fn fill(&self) -> Fill {
        if self.gradient {
            Fill::Gradient
        } else {
            Fill::Primary
        }
    }

    pub fn apply_inputs(&mut self, event: &Event) {
        if let Some(v) = event.text("server_url") {
            v.trim().clone_into(&mut self.server_url);
        }
        if let Some(v) = event.text("token") {
            v.trim().clone_into(&mut self.token);
        }
        if let Some(v) = event.int("brightness") {
            self.brightness = u8::try_from(v.clamp(0, 100)).unwrap_or(100);
        }
        if let Some(v) = event.check("gradient") {
            self.gradient = v;
        }
    }

    /// Stores where a tab splitter came to rest; false when the event is not a complete one.
    pub fn apply_layout(&mut self, event: &Event) -> bool {
        let Some(sizes) = crate::form::resized(event) else {
            return false;
        };
        match event.id.as_str() {
            crate::form::COLUMNS => self.tab_columns = sizes,
            crate::form::ROWS => self.tab_rows = sizes,
            _ => return false,
        }
        true
    }

    /// Toggles a target device or the followed player from a table event.
    pub fn apply_toggle(&mut self, table: &str, key: &str, checked: bool) {
        match table {
            crate::form::PLAYERS => {
                if checked {
                    key.clone_into(&mut self.player);
                } else if self.player == key {
                    self.player.clear();
                }
            }
            crate::form::TARGETS => {
                if checked {
                    self.targets.insert(key.to_owned());
                } else {
                    self.targets.remove(key);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles() {
        let mut s = Settings::default();
        s.apply_toggle(crate::form::PLAYERS, "pc", true);
        assert_eq!(s.player, "pc");
        s.apply_toggle(crate::form::PLAYERS, "other", false);
        assert_eq!(
            s.player, "pc",
            "unticking another player keeps the selection"
        );
        s.apply_toggle(crate::form::PLAYERS, "pc", false);
        assert_eq!(s.player, "");

        s.apply_toggle(crate::form::TARGETS, "kb", true);
        assert!(s.targets.contains("kb"));
        s.apply_toggle(crate::form::TARGETS, "kb", false);
        assert!(s.targets.is_empty());
    }

    #[test]
    fn layout_is_kept_from_complete_resize_events() {
        let resized = |id: &str, value: &str| -> Event {
            serde_json::from_str(&format!(
                r#"{{"id":"{id}","event":"resized","value":{value},"values":{{}}}}"#
            ))
            .unwrap()
        };
        let mut s = Settings::default();
        assert!(s.apply_layout(&resized(crate::form::COLUMNS, "[380,900]")));
        assert!(s.apply_layout(&resized(crate::form::ROWS, "[200,450]")));
        assert!(!s.apply_layout(&resized(crate::form::ROWS, "[200]")));
        assert_eq!(s.tab_columns, [380, 900]);
        assert_eq!(s.tab_rows, [200, 450]);
    }

    #[test]
    fn inputs_clamp() {
        let mut s = Settings::default();
        let e: Event = serde_json::from_str(
            r#"{"id":"save","event":"clicked","values":{"server_url":" http://x:8095 ","token":"t","brightness":300,"gradient":false}}"#,
        )
        .unwrap();
        s.apply_inputs(&e);
        assert_eq!(s.server_url, "http://x:8095");
        assert_eq!(s.brightness, 100);
        assert_eq!(s.fill(), Fill::Primary);
    }
}
