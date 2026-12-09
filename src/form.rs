//! The settings tab.

use crate::mass::Player;
use crate::settings::Settings;
use openrgb_plugin::Controller;
use openrgb_plugin::ui::{Event, Form, Item, Row, Split};

pub const STATUS: &str = "status";
/// Splitter between the settings column and the tables.
pub const COLUMNS: &str = "columns";
/// Splitter between the player and device tables.
pub const ROWS: &str = "rows";

/// Smallest widths of the settings column and the tables.
const MIN_COLUMNS: [u32; 2] = [260, 360];
/// Smallest heights of the player and device panes.
const MIN_ROWS: [u32; 2] = [90, 120];
pub const NOW: &str = "now";
pub const PLAYERS: &str = "players";
pub const TARGETS: &str = "targets";

pub fn player_rows(settings: &Settings, players: &[Player]) -> Vec<Row> {
    players
        .iter()
        .map(|p| Row {
            key: p.id.clone(),
            checked: Some(settings.player == p.id),
            cells: vec![
                p.name.clone(),
                if p.playing { "playing" } else { "idle" }.into(),
                if p.title.is_empty() {
                    String::new()
                } else {
                    format!("{} - {}", p.artist, p.title)
                },
            ],
            tooltip: "Follow this player (none ticked: the first one playing)".into(),
        })
        .collect()
}

pub fn target_rows(settings: &Settings, controllers: &[Controller]) -> Vec<Row> {
    controllers
        .iter()
        .filter(|c| !c.own)
        .map(|c| Row {
            key: c.stable_key(),
            checked: Some(settings.targets.contains(&c.stable_key())),
            cells: vec![c.name.clone(), c.device_type.clone(), c.leds.to_string()],
            tooltip: "Paint this device with the album-art palette".into(),
        })
        .collect()
}

fn connection(s: &Settings) -> Item {
    Item::Group {
        title: "Music Assistant".into(),
        form: true,
        stretch: false,
        items: vec![
            Item::Text {
                id: "server_url".into(),
                label: "Server URL".into(),
                value: s.server_url.clone(),
                placeholder: "http://homeassistant.local:8095".into(),
                tooltip: String::new(),
            },
            Item::Password {
                id: "token".into(),
                label: "Token".into(),
                value: s.token.clone(),
                placeholder: "Music Assistant > Settings > Profile > long-lived token".into(),
                tooltip: String::new(),
            },
            Item::Int {
                id: "brightness".into(),
                label: "Brightness".into(),
                value: i64::from(s.brightness),
                min: 0,
                max: 100,
                step: 5,
                suffix: " %".into(),
                tooltip: String::new(),
            },
            Item::Check {
                id: "gradient".into(),
                label: "Gradient across the LEDs (off: primary colour only)".into(),
                value: s.gradient,
                tooltip: String::new(),
            },
            Item::Button {
                id: "save".into(),
                label: "Save && connect".into(),
            },
            Item::Label {
                id: STATUS.into(),
                text: "Not connected".into(),
            },
            Item::Label {
                id: NOW.into(),
                text: "Nothing playing".into(),
            },
        ],
    }
}

fn table(title: &str, id: &str, columns: &[&str], rows: Vec<Row>, extra: Vec<Item>) -> Item {
    let mut items = extra;
    items.push(Item::Table {
        id: id.into(),
        columns: columns.iter().map(|c| (*c).to_owned()).collect(),
        rows,
        stretch: true,
    });
    Item::Group {
        title: title.into(),
        form: false,
        stretch: true,
        items,
    }
}

/// Pane sizes to start with: the saved ones when complete (kept above the minimums), else
/// none, so Qt sizes the panes from their contents.
fn pane_sizes(saved: &[u32], min: [u32; 2]) -> Vec<u32> {
    if saved.len() == min.len() && saved.iter().all(|s| *s > 0) {
        saved.iter().zip(min).map(|(s, m)| (*s).max(m)).collect()
    } else {
        Vec::new()
    }
}

/// The pane sizes a splitter's `resized` event reports, if there is one per pane.
pub fn resized(event: &Event) -> Option<Vec<u32>> {
    let sizes: Vec<u32> = event
        .value
        .as_ref()?
        .as_array()?
        .iter()
        .filter_map(|v| v.as_u64().and_then(|s| u32::try_from(s).ok()))
        .collect();
    (sizes.len() == 2).then_some(sizes)
}

pub fn build(s: &Settings, players: &[Player], controllers: &[Controller]) -> Form {
    // Settings on the left, the two tables stacked on the right; both handles drag, and the
    // sizes they rest at are kept in the settings.
    Form {
        items: vec![Item::Split(Split {
            id: COLUMNS.into(),
            sizes: pane_sizes(&s.tab_columns, MIN_COLUMNS),
            min_sizes: MIN_COLUMNS.to_vec(),
            vertical: false,
            stretch: true,
            items: vec![
                connection(s),
                Item::Split(Split {
                    id: ROWS.into(),
                    sizes: pane_sizes(&s.tab_rows, MIN_ROWS),
                    min_sizes: MIN_ROWS.to_vec(),
                    vertical: true,
                    stretch: true,
                    items: vec![
                        table(
                            "Player to follow",
                            PLAYERS,
                            &["Follow", "Player", "State", "Now playing"],
                            player_rows(s, players),
                            Vec::new(),
                        ),
                        table(
                            "OpenRGB devices to paint",
                            TARGETS,
                            &["Paint", "Device", "Type", "LEDs"],
                            target_rows(s, controllers),
                            vec![Item::Button {
                                id: "refresh".into(),
                                label: "Refresh device list".into(),
                            }],
                        ),
                    ],
                }),
            ],
        })],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panes_split_and_keep_saved_sizes_above_the_minimum() {
        let value = |s: &Settings| serde_json::to_value(build(s, &[], &[])).unwrap();
        let fresh = value(&Settings::default());
        let columns = &fresh["items"][0];
        assert_eq!(columns["kind"], "split");
        assert_eq!(columns["id"], COLUMNS);
        assert_eq!(
            columns["sizes"],
            serde_json::json!([]),
            "Qt sizes a fresh tab"
        );
        let rows = &columns["items"][1];
        assert_eq!(rows["id"], ROWS);
        assert_eq!(rows["vertical"], true);
        assert_eq!(rows["items"][0]["title"], "Player to follow");
        assert_eq!(rows["items"][1]["title"], "OpenRGB devices to paint");

        let saved = Settings {
            tab_columns: vec![10, 900],
            tab_rows: vec![300, 400],
            ..Settings::default()
        };
        let restored = value(&saved);
        assert_eq!(restored["items"][0]["sizes"], serde_json::json!([260, 900]));
        assert_eq!(
            restored["items"][0]["items"][1]["sizes"],
            serde_json::json!([300, 400])
        );
    }
}
