//! The settings tab.

use crate::mass::Player;
use crate::settings::Settings;
use openrgb_plugin::Controller;
use openrgb_plugin::ui::{Form, Item, Row};

pub const STATUS: &str = "status";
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

pub fn build(s: &Settings, players: &[Player], controllers: &[Controller]) -> Form {
    // Settings on the left at their natural width, the two tables stacked on the right.
    Form {
        items: vec![Item::Columns {
            stretch: true,
            items: vec![
                connection(s),
                Item::Stack {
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
                },
            ],
        }],
    }
}
