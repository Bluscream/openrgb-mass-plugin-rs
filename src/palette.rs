//! Music Assistant's album-art palette and how it is spread over LEDs.

use openrgb_plugin::Color;
use serde::Deserialize;

/// `current_media.palette` as Music Assistant computes it from the cover art.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Palette {
    pub primary: [u8; 3],
    pub accent: [u8; 3],
    pub background_dark: [u8; 3],
    pub background_light: [u8; 3],
    pub on_dark: [u8; 3],
    pub on_light: [u8; 3],
}

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::new(r, g, b)
}

/// How the palette is put on a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fill {
    /// Smooth gradient primary -> light background -> accent across the LEDs.
    #[default]
    Gradient,
    /// Every LED shows the primary colour.
    Primary,
}

impl Palette {
    /// All six roles, in the order the "Now Playing" device shows them.
    pub fn roles(&self) -> [(&'static str, Color); 6] {
        [
            ("Primary", color(self.primary)),
            ("Accent", color(self.accent)),
            ("Background dark", color(self.background_dark)),
            ("Background light", color(self.background_light)),
            ("On dark", color(self.on_dark)),
            ("On light", color(self.on_light)),
        ]
    }

    /// Colours for a device with `leds` LEDs, scaled to `brightness` percent.
    pub fn render(&self, fill: Fill, leds: usize, brightness: u8) -> Vec<Color> {
        let stops = [
            color(self.primary),
            color(self.background_light),
            color(self.accent),
        ];
        let colors: Vec<Color> = match fill {
            Fill::Primary => vec![color(self.primary); leds],
            Fill::Gradient => (0..leds).map(|i| gradient(&stops, i, leds)).collect(),
        };
        colors.into_iter().map(|c| scale(c, brightness)).collect()
    }
}

/// LED `index` of `count` along evenly spaced colour stops.
fn gradient(stops: &[Color], index: usize, count: usize) -> Color {
    let Some(&last) = stops.last() else {
        return Color::BLACK;
    };
    if count <= 1 || stops.len() == 1 {
        return stops[0];
    }
    // Fixed-point position in 1/1000 of a segment, avoiding float casts.
    let segments = stops.len() - 1;
    let position = index * segments * 1000 / (count - 1);
    let (segment, fraction) = (position / 1000, position % 1000);
    if segment >= segments {
        return last;
    }
    let (from, to) = (stops[segment], stops[segment + 1]);
    let mix = |start: u8, end: u8| -> u8 {
        let value = (usize::from(start) * (1000 - fraction) + usize::from(end) * fraction) / 1000;
        u8::try_from(value).unwrap_or(u8::MAX)
    };
    Color::new(mix(from.r, to.r), mix(from.g, to.g), mix(from.b, to.b))
}

fn scale(c: Color, percent: u8) -> Color {
    let p = u16::from(percent.min(100));
    let f = |v: u8| u8::try_from(u16::from(v) * p / 100).unwrap_or(u8::MAX);
    Color::new(f(c.r), f(c.g), f(c.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Palette {
        Palette {
            primary: [200, 0, 0],
            accent: [0, 0, 200],
            background_dark: [10, 10, 10],
            background_light: [0, 200, 0],
            on_dark: [255, 255, 255],
            on_light: [0, 0, 0],
        }
    }

    #[test]
    fn parses_music_assistant_json() {
        let p: Palette = serde_json::from_str(
            r#"{"background_dark":[50,54,37],"background_light":[198,215,147],"primary":[198,215,147],
                "accent":[19,28,39],"on_dark":[198,215,147],"on_light":[19,28,39]}"#,
        )
        .unwrap();
        assert_eq!(p.accent, [19, 28, 39]);
    }

    #[test]
    fn gradient_hits_the_stops() {
        let c = palette().render(Fill::Gradient, 5, 100);
        assert_eq!(c.len(), 5);
        assert_eq!(c[0], Color::new(200, 0, 0));
        assert_eq!(c[2], Color::new(0, 200, 0));
        assert_eq!(c[4], Color::new(0, 0, 200));
        assert_eq!(
            c[1],
            Color::new(100, 100, 0),
            "halfway between primary and light"
        );
    }

    #[test]
    fn primary_fill_and_brightness() {
        let c = palette().render(Fill::Primary, 3, 50);
        assert_eq!(c, vec![Color::new(100, 0, 0); 3]);
        assert_eq!(
            palette().render(Fill::Gradient, 0, 100),
            [] as [openrgb_plugin::Color; 0]
        );
        assert_eq!(
            palette().render(Fill::Gradient, 1, 100),
            vec![Color::new(200, 0, 0)]
        );
    }
}
