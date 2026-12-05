//! Compiles the OpenRGB plugin shim. Needs Qt 6 matching your OpenRGB: set `QMAKE`.

fn main() -> Result<(), openrgb_plugin_build::Error> {
    openrgb_plugin_build::PluginBuild::new(
        "org.bluscream.openrgb-mass-plugin-rs",
        "Music Assistant",
    )
    .url("https://github.com/Bluscream/openrgb-mass-plugin-rs")
    .build()
}
