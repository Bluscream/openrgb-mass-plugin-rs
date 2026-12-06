<p align="center"><img src="docs/banner.png" alt="OpenRGB Music Assistant plugin (Rust)" width="100%"></p>

<p align="center">
  <a href="https://github.com/Bluscream/openrgb-mass-plugin-rs/releases/latest"><img src="https://img.shields.io/github/v/release/Bluscream/openrgb-mass-plugin-rs" alt="Latest release"></a>
  <a href="https://github.com/Bluscream/openrgb-mass-plugin-rs/releases"><img src="https://img.shields.io/github/downloads/Bluscream/openrgb-mass-plugin-rs/total" alt="Downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Bluscream/openrgb-mass-plugin-rs" alt="Licence"></a>
  <a href="https://github.com/Bluscream/openrgb-mass-plugin-rs/commits/main"><img src="https://img.shields.io/github/last-commit/Bluscream/openrgb-mass-plugin-rs" alt="Last commit"></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-2024_edition-CE422B?logo=rust" alt="Rust"></a>
  <a href="https://openrgb.org"><img src="https://img.shields.io/badge/OpenRGB_plugin_API-5-5B2C83" alt="OpenRGB plugin API 5"></a>
  <a href="#install"><img src="https://img.shields.io/badge/platform-Windows_x64_(Linux_pending)-0078D6" alt="Platform: Windows x64, Linux pending"></a>
</p>

# OpenRGB Music Assistant plugin (Rust)

An [OpenRGB](https://openrgb.org) plugin that follows a [Music Assistant](https://music-assistant.io)
player and paints the OpenRGB devices you choose with the colours of the current album art.

Music Assistant already computes a palette for every cover (`current_media.palette`: primary,
accent, dark/light background, text colours). The plugin uses it directly, so it needs no image
processing of its own, and updates within a moment of a track change.

Written in Rust with [openrgb-plugin-rs](https://github.com/Bluscream/openrgb-plugin-rs), created
from [openrgb-plugin-template-rs](https://github.com/Bluscream/openrgb-plugin-template-rs).

<details><summary><b>Click to show the screenshots</b></summary>

<table>
<tr><td width="50%" valign="top"><sub>Plugin tab</sub><br><b>Music Assistant tab, connected to a mock server with made-up players</b><br><a href="docs/screenshots/tab-music-assistant.png"><img src="docs/screenshots/tab-music-assistant.png" alt="Music Assistant tab, connected to a mock server with made-up players" width="100%"></a></td><td width="50%" valign="top"><sub>OpenRGB</sub><br><b>The plugin's entry in Settings > Plugins</b><br><a href="docs/screenshots/plugin-list.png"><img src="docs/screenshots/plugin-list.png" alt="The plugin's entry in Settings > Plugins" width="100%"></a></td></tr>
</table>

Regenerate with `pwsh tools/screenshots.ps1` after a release build. It runs a separate OpenRGB with a throwaway configuration and placeholder data (`tools/screenshots/`), so nothing personal shows up.

</details>

> [!NOTE]
> This project was written largely by AI coding agents (Anthropic's Claude) under the maintainer's direction and review. It has unit tests and was tested live (see *Tested*), but expect rough edges; issues and reports are welcome.

## Features

- Connects to Music Assistant's WebSocket API with a long-lived token; live `player_updated`
  events plus a 30 s refresh; reconnects with back-off (1-30 s); stops retrying on a rejected token.
- **Player to follow**: tick one in the table, or none to follow the first player that is playing.
- **Devices to paint**: every OpenRGB device (hardware and other plugins') with a checkbox. Ticked
  devices are switched to their direct mode and painted with a gradient primary -> light background
  -> accent across their LEDs, or the primary colour only; brightness 0-100 %.
- A virtual **"Music Assistant Now Playing"** device shows the six palette colours, one LED each.
- Settings in OpenRGB's `OpenRGB.json` under `MusicAssistantPlugin` (the token in plain text, like
  other plugin settings; use a dedicated token).

## Profiles

Tick the plugin under "Include In Profile" when saving an OpenRGB profile to store the followed
player, the devices to paint, brightness and the gradient switch with it. Loading the profile
applies them, repaints and keeps them as the current settings. The server URL and token are never
written into a profile; profiles saved without the plugin leave its settings alone.

## Install

One line, from the latest release (Windows x64 builds only so far; on other systems the script
says so and stops):

```powershell
# PowerShell (Windows PowerShell 5.1 or PowerShell 7)
irm https://raw.githubusercontent.com/Bluscream/openrgb-mass-plugin-rs/main/tools/install.ps1 | iex
```

```sh
# sh (Git Bash / MSYS2 on Windows; Linux and macOS once builds exist)
curl -fsSL https://raw.githubusercontent.com/Bluscream/openrgb-mass-plugin-rs/main/tools/install.sh | sh
```

The scripts verify the download against the release's `SHA256SUMS` and copy the DLL into OpenRGB's
plugins folder (`%APPDATA%\OpenRGB\plugins`, elsewhere `$XDG_CONFIG_HOME/OpenRGB/plugins` or
`~/.config/OpenRGB/plugins`). If OpenRGB is running they ask whether to restart it (default no;
it is closed gracefully, then started again with the same arguments). Options:

| PowerShell | sh | Environment | Effect |
|---|---|---|---|
| `-PluginsDir <dir>` | `--plugins-dir <dir>` | `OPENRGB_PLUGINS_DIR` | install into another folder |
| `-Yes` | `--yes` | `OPENRGB_RESTART=yes` | restart a running OpenRGB without asking |
| `-NoRestart` | `--no-restart` | `OPENRGB_RESTART=no` | never restart; only warn |

Options with the one-liners: `& ([scriptblock]::Create((irm <url>))) -Yes` and
`curl -fsSL <url> | sh -s -- --yes`. Without a terminal (CI, no `/dev/tty`) they never ask.

Or by hand:

Download **[openrgb_mass_plugin-windows-x64.zip](https://github.com/Bluscream/openrgb-mass-plugin-rs/releases/latest/download/openrgb_mass_plugin-windows-x64.zip)**
from the [latest release](https://github.com/Bluscream/openrgb-mass-plugin-rs/releases/latest),
put `openrgb_mass_plugin.dll` into `%APPDATA%\OpenRGB\plugins`, restart OpenRGB, open the **Music
Assistant** tab, enter the server URL (e.g. `http://homeassistant.local:8095`) and a long-lived token
(Music Assistant > Settings > Profile), then *Save & connect*. Tick the player and the devices.

Built for OpenRGB 1.1+ on Windows (Qt 6.8.3, MSVC).

## Build

MSVC Rust toolchain on Windows (GCC/Clang on Linux) and Qt 6 matching your OpenRGB:

```sh
QMAKE=/path/to/Qt/6.8.3/<kit>/bin/qmake cargo build --release
```

Unit tests link the Qt shim: put Qt's `bin` directory on `PATH` (Windows), then `cargo test`.

## Notes

- Painting takes devices out of whatever mode or effect they were in; untick a device to stop
  painting it (its colours stay until something else changes them).
- The device table refreshes after connecting and every 30 s (OpenRGB builds the tab before its
  device list is complete); *Refresh device list* updates it immediately.

## Tested

Windows, OpenRGB 1.1+ (Qt 6.8.3, MSVC), Music Assistant 2.10.15: connects with a long-lived token,
lists all players with what they play, follows the first playing player automatically, and a
target device (a virtual strip from another plugin) showed the player's palette primary colour on
its first LED. Not tested yet: wss://, reconnect after a server restart, painting real hardware,
Linux.

## Logos and trademarks

The plugin icon (`docs/icon.png`, regenerated by `tools/icon/make-icon.ps1`) combines:

- The Music Assistant icon (`src/assets/icon.png` from [music-assistant/frontend](https://github.com/music-assistant/frontend), Apache-2.0), unmodified apart from scaling. The logo belongs to the Music Assistant project (Open Home Foundation) and is used here only to identify the integration; this plugin is not affiliated with or endorsed by it.
- The [Rust logo](https://github.com/rust-lang/rust-artwork/tree/master/logo) (`rust-logo.svg`) by the Rust Foundation, licensed [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/); changed: recoloured to Rust orange (#CE422B), rotated and scaled (`tools/icon/make-badge.ps1`). Rust and the Rust logo are trademarks of the Rust Foundation; this project is not official or endorsed by the Rust Project.

## License

The source is [0BSD](LICENSE): use it for anything, no attribution needed. The logos in `tools/icon` and `docs/icon.png` keep their own licences (see *Logos and trademarks*).

Built plugins are a different matter: the DLL / .so links OpenRGB's GPL-2.0-or-later plugin interface (vendored in [openrgb-plugin-rs](https://github.com/Bluscream/openrgb-plugin-rs)) and Qt (LGPL-3.0), and is loaded into OpenRGB (GPL-2.0-or-later). Whoever distributes a built plugin should treat the binary as GPL-2.0-or-later and comply with the Qt licence. This is a summary, not legal advice.
