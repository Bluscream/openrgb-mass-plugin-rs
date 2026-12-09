//! Music Assistant plugin for OpenRGB: follows a Music Assistant player and paints the chosen
//! OpenRGB devices with the palette Music Assistant computes from the current cover art.
//! A virtual "Now Playing" device shows the six palette colours in OpenRGB.

mod form;
mod mass;
mod palette;
mod profile;
mod settings;

use mass::{ClientEvent, Player};
use openrgb_plugin::ui::{Event, Form, Update};
use openrgb_plugin::{
    Color, Device, DeviceHandler, DeviceSpec, DeviceType, Host, LogLevel, Plugin, PluginInfo,
    ZoneSpec, export_plugin,
};
use palette::Palette;
use settings::Settings;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use tokio::sync::watch;

/// The "Now Playing" device only displays the palette; colour changes made to it are ignored.
struct Ignore;
impl DeviceHandler for Ignore {
    fn on_colors(&self, _: &[Color]) {}
}

#[derive(Default)]
struct State {
    host: Option<Host>,
    settings: Settings,
    players: Vec<Player>,
    now_playing: Option<Device>,
    /// What was painted last, to skip identical repaints on every player update.
    painted: Option<String>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
}

struct Client {
    stop: watch::Sender<bool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl State {
    fn ui(&self, update: &Update) {
        if let Some(host) = &self.host {
            host.update_ui(update);
        }
    }

    fn active(&self) -> Option<&Player> {
        if self.settings.player.is_empty() {
            self.players.iter().find(|p| p.playing)
        } else {
            self.players.iter().find(|p| p.id == self.settings.player)
        }
    }

    fn refresh_players(&self) {
        let rows = form::player_rows(&self.settings, &self.players);
        self.ui(&Update::rows(form::PLAYERS, rows));
    }

    fn refresh_targets(&self) {
        if let Some(host) = &self.host {
            let rows = form::target_rows(&self.settings, &host.controllers());
            host.update_ui(&Update::rows(form::TARGETS, rows));
        }
    }

    /// Paints the targets and the "Now Playing" device if anything relevant changed.
    fn apply(&mut self, force: bool) {
        let Some(host) = self.host.clone() else {
            return;
        };
        let Some(player) = self.active().cloned() else {
            self.ui(&Update::text(form::NOW, "Nothing playing"));
            return;
        };
        self.ui(&Update::text(
            form::NOW,
            format!("{}: {} - {}", player.name, player.artist, player.title),
        ));
        let Some(palette) = player.palette else {
            return;
        };

        let key = format!("{}|{:?}|{:?}", player.id, palette, self.settings);
        if !force && self.painted.as_deref() == Some(key.as_str()) {
            return;
        }
        self.painted = Some(key);
        paint(&host, &self.settings, &palette, self.now_playing.as_ref());
    }
}

fn paint(host: &Host, settings: &Settings, palette: &Palette, now_playing: Option<&Device>) {
    if let Some(device) = now_playing {
        let roles: Vec<Color> = palette.roles().iter().map(|(_, c)| *c).collect();
        device.set_colors(&roles);
    }
    for c in host.controllers() {
        if !c.own && settings.targets.contains(&c.stable_key()) {
            let leds = usize::try_from(c.leds).unwrap_or(0);
            host.paint_controller(
                c.id,
                &palette.render(settings.fill(), leds, settings.brightness),
            );
        }
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn on_event(&self, event: ClientEvent) {
        let mut s = self.state();
        match event {
            ClientEvent::Status(text) => {
                if let Some(host) = &s.host {
                    host.log(LogLevel::Info, format!("[Music Assistant] {text}"));
                }
                s.ui(&Update::text(form::STATUS, text));
            }
            ClientEvent::Players(players) => {
                s.players = players;
                s.refresh_players();
                // OpenRGB builds the tab before its device list is complete; the initial and the
                // 30 s player refreshes keep the device table current too.
                s.refresh_targets();
                s.apply(false);
            }
            ClientEvent::Player(p) => {
                let changed = match s.players.iter_mut().find(|x| x.id == p.id) {
                    Some(old) if *old == p => false,
                    Some(old) => {
                        *old = p;
                        true
                    }
                    None => {
                        s.players.push(p);
                        true
                    }
                };
                if changed {
                    s.refresh_players();
                    s.apply(false);
                }
            }
        }
    }
}

#[derive(Default)]
struct MassPlugin {
    shared: Arc<Shared>,
    client: Mutex<Option<Client>>,
}

impl MassPlugin {
    fn restart_client(&self) {
        let mut client = self.client.lock().unwrap_or_else(PoisonError::into_inner);
        *client = None; // stops and joins the old one
        let conn = self.shared.state().settings.connection();
        if conn.token.is_empty() {
            self.shared.state().ui(&Update::text(
                form::STATUS,
                "Enter URL and token, then Save & connect",
            ));
            return;
        }
        let (stop, stop_rx) = watch::channel(false);
        let shared = Arc::clone(&self.shared);
        let thread = std::thread::Builder::new()
            .name("music-assistant".into())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    shared.on_event(ClientEvent::Status(
                        "Could not start the network runtime".into(),
                    ));
                    return;
                };
                rt.block_on(mass::run(conn, stop_rx, |e| shared.on_event(e)));
            })
            .ok();
        *client = Some(Client { stop, thread });
    }
}

fn now_playing_spec() -> DeviceSpec {
    DeviceSpec {
        name: "Music Assistant Now Playing".into(),
        vendor: "Music Assistant".into(),
        description: "Album-art palette of the followed player (display only)".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        serial: "mass-now-playing".into(),
        location: "openrgb-mass-plugin-rs".into(),
        device_type: DeviceType::Virtual,
        zones: vec![ZoneSpec {
            led_names: [
                "Primary",
                "Accent",
                "Background dark",
                "Background light",
                "On dark",
                "On light",
            ]
            .map(String::from)
            .to_vec(),
            ..ZoneSpec::linear("Palette", 6)
        }],
    }
}

/// Plugin-list icon, generated by `tools/icon/make-icon.ps1`.
const ICON_PNG: &[u8] = include_bytes!("../docs/icon.png");

impl Plugin for MassPlugin {
    fn info(&self) -> PluginInfo {
        PluginInfo {
            description: "Paints devices with the album-art palette of what Music Assistant plays"
                .into(),
            version: env!("CARGO_PKG_VERSION").into(),
            url: "https://github.com/Bluscream/openrgb-mass-plugin-rs".into(),
            tab_label: "Music Assistant".into(),
            icon_png: ICON_PNG.to_vec(),
            ..PluginInfo::new("MusicAssistantPlugin", "Music Assistant Rust Plugin")
        }
    }

    fn load(&self, host: Host) {
        let settings = host.settings::<Settings>().unwrap_or_else(|e| {
            host.log(
                LogLevel::Warning,
                format!("[Music Assistant] settings reset: {e}"),
            );
            Settings::default()
        });
        let device = host.create_device(&now_playing_spec(), Arc::new(Ignore));
        {
            let mut s = self.shared.state();
            match device {
                Ok(d) => s.now_playing = Some(d),
                Err(e) => host.log(LogLevel::Error, format!("[Music Assistant] {e}")),
            }
            s.settings = settings;
            s.host = Some(host);
        }
        self.restart_client();
    }

    fn unload(&self) {
        *self.client.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let mut s = self.shared.state();
        s.now_playing = None;
        s.host = None;
    }

    fn ui(&self) -> Option<Form> {
        let s = self.shared.state();
        let controllers = s.host.as_ref().map(Host::controllers).unwrap_or_default();
        Some(form::build(&s.settings, &s.players, &controllers))
    }

    fn on_ui_event(&self, event: Event) {
        if event.event == "resized" {
            // A dragged splitter came to rest: only saved, nothing to repaint or reconnect.
            let mut s = self.shared.state();
            if s.settings.apply_layout(&event)
                && let Some(host) = &s.host
                && let Err(e) = host.save_settings(&s.settings)
            {
                host.log(
                    LogLevel::Warning,
                    format!("[Music Assistant] saving settings: {e}"),
                );
            }
            return;
        }
        let reconnect = {
            let mut s = self.shared.state();
            s.settings.apply_inputs(&event);
            if let (Some(key), Some(checked)) = (event.key.as_deref(), event.checked) {
                s.settings.apply_toggle(&event.id, key, checked);
            }
            if let Some(host) = &s.host
                && let Err(e) = host.save_settings(&s.settings)
            {
                host.log(
                    LogLevel::Warning,
                    format!("[Music Assistant] saving settings: {e}"),
                );
            }
            match event.id.as_str() {
                "refresh" => s.refresh_targets(),
                form::PLAYERS => s.refresh_players(),
                _ => {}
            }
            s.apply(true);
            // "Save & connect" always reconnects, also to retry after a failure.
            event.id == "save"
        };
        if reconnect {
            self.restart_client();
        }
    }

    fn on_profile_save(&self) -> serde_json::Value {
        profile::save(&self.shared.state().settings)
    }

    fn on_profile_load(&self, data: serde_json::Value) {
        let mut s = self.shared.state();
        match profile::load(&mut s.settings, &data) {
            Ok(false) => return,
            Ok(true) => {}
            Err(e) => {
                if let Some(host) = &s.host {
                    host.log(
                        LogLevel::Warning,
                        format!("[Music Assistant] ignoring profile data: {e}"),
                    );
                }
                return;
            }
        }
        if let Some(host) = &s.host
            && let Err(e) = host.save_settings(&s.settings)
        {
            host.log(
                LogLevel::Warning,
                format!("[Music Assistant] saving settings: {e}"),
            );
        }
        s.ui(&Update::value(
            "brightness",
            i64::from(s.settings.brightness),
        ));
        s.ui(&Update::value("gradient", s.settings.gradient));
        s.refresh_players();
        s.refresh_targets();
        s.apply(true);
    }
}

export_plugin!(MassPlugin::default());

#[cfg(test)]
mod icon_tests {
    /// The embedded plugin-list icon is a 525x525 RGBA PNG (the size the official OpenRGB
    /// Effects plugin uses).
    #[test]
    fn icon_is_525_rgba_png() {
        let png = super::ICON_PNG;
        assert_eq!(png.get(..8), Some(&b"\x89PNG\r\n\x1a\n"[..]));
        assert_eq!(png.get(12..16), Some(&b"IHDR"[..]));
        // Width, height (big-endian 525 = 0x020D), bit depth 8, colour type 6 (RGBA).
        assert_eq!(png.get(16..26), Some(&[0, 0, 2, 13, 0, 0, 2, 13, 8, 6][..]));
    }
}
