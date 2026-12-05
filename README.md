# OpenRGB Music Assistant plugin (Rust)

An [OpenRGB](https://openrgb.org) plugin that follows a [Music Assistant](https://music-assistant.io)
player and paints the OpenRGB devices you choose with the colours of the current album art.

Music Assistant already computes a palette for every cover (`current_media.palette`: primary,
accent, dark/light background, text colours). The plugin uses it directly, so it needs no image
processing of its own, and updates within a moment of a track change.

Written in Rust with [openrgb-plugin-rs](https://github.com/Bluscream/openrgb-plugin-rs), created
from [openrgb-plugin-template-rs](https://github.com/Bluscream/openrgb-plugin-template-rs).

![The Music Assistant tab in OpenRGB](docs/tab.png)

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

## Install

Download the zip from the [releases](https://github.com/Bluscream/openrgb-mass-plugin-rs/releases),
put `openrgb_mass.dll` into `%APPDATA%\OpenRGB\plugins`, restart OpenRGB, open the **Music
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

## License

GPL-2.0-or-later, like OpenRGB.
