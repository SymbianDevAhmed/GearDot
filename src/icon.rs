//! Compact battery gauge for the Windows notification area.
use tray_icon::Icon;
use wireless_battery_monitor::{battery::Connection, palette::Rgb, preferences::InputKind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceGlyph {
    Headset,
    Mouse,
    Earbuds,
    Keyboard,
    Gamepad,
    #[default]
    Bluetooth,
}

impl DeviceGlyph {
    pub fn label(self) -> &'static str {
        match self {
            Self::Headset => "Headset",
            Self::Mouse => "Mouse",
            Self::Earbuds => "Earbuds",
            Self::Keyboard => "Keyboard",
            Self::Gamepad => "Controller",
            Self::Bluetooth => "Device",
        }
    }

    pub fn tint(self, light: bool) -> Rgb {
        match (self, light) {
            (Self::Mouse, true) => (37, 122, 30),
            (Self::Mouse, false) => (105, 218, 88),
            (Self::Headset | Self::Earbuds, true) => (172, 69, 12),
            (Self::Headset | Self::Earbuds, false) => (255, 140, 64),
            (Self::Gamepad, true) => (30, 87, 198),
            (Self::Gamepad, false) => (93, 149, 255),
            (Self::Keyboard, true) => (0, 108, 151),
            (Self::Keyboard, false) => (62, 194, 244),
            (Self::Bluetooth, true) => (111, 56, 187),
            (Self::Bluetooth, false) => (187, 142, 249),
        }
    }

    pub fn tint_for_device(self, name: &str, light: bool) -> Rgb {
        let brand = name
            .split_ascii_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match (brand.as_str(), light) {
            ("logitech", true) => (0, 105, 137),
            ("logitech", false) => (77, 208, 245),
            ("razer" | "xbox", true) => (28, 109, 29),
            ("razer" | "xbox", false) => (109, 216, 82),
            ("corsair", true) => (127, 93, 7),
            ("corsair", false) => (246, 206, 86),
            ("hyperx", true) => (167, 37, 47),
            ("hyperx", false) => (251, 107, 114),
            ("sony", true) => (22, 75, 172),
            ("sony", false) => (107, 156, 255),
            _ => self.tint(light),
        }
    }

    pub fn for_input(kind: InputKind) -> Self {
        match kind {
            InputKind::Headset => Self::Headset,
            InputKind::Mouse => Self::Mouse,
            InputKind::Keyboard => Self::Keyboard,
            InputKind::Gamepad => Self::Gamepad,
            InputKind::Other => Self::Bluetooth,
        }
    }

    /// Whether devices of this type stop answering after a short time without use.
    pub fn sleeps(self) -> bool {
        matches!(self, Self::Mouse | Self::Keyboard)
    }

    pub fn for_detected(name: &str, kind: InputKind, connection: Connection) -> Self {
        if connection == Connection::Bluetooth {
            Self::for_bluetooth(name, Some(kind))
        } else if kind == InputKind::Headset && is_earbud_name(&name.to_ascii_lowercase()) {
            Self::Earbuds
        } else {
            Self::for_input(kind)
        }
    }

    pub fn for_bluetooth(name: &str, kind: Option<InputKind>) -> Self {
        let name = name.to_ascii_lowercase();
        if matches!(kind, None | Some(InputKind::Headset | InputKind::Other))
            && is_earbud_name(&name)
        {
            Self::Earbuds
        } else if let Some(kind) = kind {
            Self::for_input(kind)
        } else if [
            "keyboard", "keychron", "mx keys", "k380", "k480", "k580", "k780",
        ]
        .iter()
        .any(|word| name.contains(word))
        {
            Self::Keyboard
        } else if [
            "controller",
            "gamepad",
            "dualsense",
            "dualshock",
            "8bitdo",
            "joy-con",
        ]
        .iter()
        .any(|word| name.contains(word))
        {
            Self::Gamepad
        } else if name.contains("mouse") || name.contains("cd23") {
            Self::Mouse
        } else if name.contains("headset") || name.contains("headphone") {
            Self::Headset
        } else {
            Self::Bluetooth
        }
    }
}

fn is_earbud_name(name: &str) -> bool {
    [
        "freearc",
        "k20i",
        "life p2 mini",
        "earbud",
        "airpods",
        // FreeBuds, Pixel Buds, and "Ahmed's Buds3 Pro", as Samsung names Galaxy Buds.
        "buds",
        "wf-1000",
        "wf-c",
        "nothing ear",
        "space travel",
    ]
    .iter()
    .any(|model| name.contains(model))
}

pub fn taskbar_charge_ink(light: bool) -> Rgb {
    if light {
        (143, 71, 0)
    } else {
        (255, 214, 102)
    }
}

/// Coverage of a lightning bolt, independent of fonts and Windows emoji rendering.
pub fn charging_bolt(x: i32, y: i32, width: i32, height: i32) -> f32 {
    if !(0..width).contains(&x) || !(0..height).contains(&y) {
        return 0.0;
    }
    const POINTS: [(f32, f32); 6] = [
        (0.66, 0.0),
        (0.0, 0.60),
        (0.43, 0.60),
        (0.34, 1.0),
        (1.0, 0.39),
        (0.57, 0.39),
    ];
    let mut hits = 0;
    for offset_x in [0.25, 0.75] {
        for offset_y in [0.25, 0.75] {
            let px = (x as f32 + offset_x) / width as f32;
            let py = (y as f32 + offset_y) / height as f32;
            let mut inside = false;
            for index in 0..POINTS.len() {
                let (ax, ay) = POINTS[index];
                let (bx, by) = POINTS[(index + 1) % POINTS.len()];
                if (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax {
                    inside = !inside;
                }
            }
            hits += u8::from(inside);
        }
    }
    f32::from(hits) / 4.0
}

pub struct BatteryIcon;

impl BatteryIcon {
    pub fn render_level(
        level: Option<u8>,
        ink: Rgb,
        surface: Rgb,
        border: Rgb,
        charge_ink: Option<Rgb>,
    ) -> Result<Icon, Box<dyn std::error::Error>> {
        const SIZE: usize = 32;
        const DIGITS: [[u8; 5]; 10] = [
            [7, 5, 5, 5, 7],
            [2, 6, 2, 2, 7],
            [7, 1, 7, 4, 7],
            [7, 1, 7, 1, 7],
            [5, 5, 7, 1, 1],
            [7, 4, 7, 1, 7],
            [7, 4, 7, 5, 7],
            [7, 1, 2, 2, 2],
            [7, 5, 7, 5, 7],
            [7, 5, 7, 1, 7],
        ];
        let mut rgba = vec![0; SIZE * SIZE * 4];
        let mut pixel = |x, y, (r, g, b)| {
            let start = (y * SIZE + x) * 4;
            rgba[start..start + 4].copy_from_slice(&[r, g, b, 255]);
        };
        // Use most of the notification slot so the number stays legible at 100% DPI.
        for y in 1usize..31 {
            for x in 1usize..31 {
                let dx = x.abs_diff(x.clamp(5, 26));
                let dy = y.abs_diff(y.clamp(5, 26));
                if dx * dx + dy * dy <= 16 {
                    pixel(x, y, surface);
                }
            }
        }

        let level = level.map(|value| value.min(100));
        let label = level.map_or_else(|| "–".into(), |value| value.to_string());
        let count = label.chars().count();
        let dot_width = if count == 3 { 2 } else { 3 };
        let digit_width = dot_width * 3;
        let gap = if count == 3 { 2 } else { 3 };
        let total_width = count * digit_width + (count - 1) * gap;
        let (digit_top, row_height, bar_width) = if charge_ink.is_some() {
            (3, 3, 12)
        } else {
            (5, 4, 20)
        };
        for (index, character) in label.chars().enumerate() {
            let rows = character
                .to_digit(10)
                .map_or([0, 0, 7, 0, 0], |digit| DIGITS[digit as usize]);
            let left = (SIZE - total_width) / 2 + index * (digit_width + gap);
            for (row, mask) in rows.into_iter().enumerate() {
                for col in 0..3 {
                    if mask & (4 >> col) != 0 {
                        let top = digit_top + row * row_height;
                        for y in top..top + row_height {
                            for x in left + col * dot_width..left + (col + 1) * dot_width {
                                pixel(x, y, ink);
                            }
                        }
                    }
                }
            }
        }
        let fill = level.map_or(0, |value| (bar_width * usize::from(value) + 50) / 100);
        for x in 0..bar_width {
            let colour = if x < fill { ink } else { border };
            pixel(x + 6, 26, colour);
            pixel(x + 6, 27, colour);
        }
        if let Some(ink) = charge_ink {
            let mix = |fg: u8, bg: u8, coverage: f32| {
                (f32::from(bg) + (f32::from(fg) - f32::from(bg)) * coverage).round() as u8
            };
            for y in 0..11 {
                for x in 0..10 {
                    let coverage = charging_bolt(x, y, 10, 11);
                    if coverage > 0.0 {
                        pixel(
                            x as usize + 18,
                            y as usize + 18,
                            (
                                mix(ink.0, surface.0, coverage),
                                mix(ink.1, surface.1, coverage),
                                mix(ink.2, surface.2, coverage),
                            ),
                        );
                    }
                }
            }
        }
        Ok(Icon::from_rgba(rgba, SIZE as u32, SIZE as u32)?)
    }

    pub fn render(status: Option<Rgb>) -> Result<Icon, Box<dyn std::error::Error>> {
        let mut rgba = include_bytes!(concat!(env!("OUT_DIR"), "/tray-icon.rgba")).to_vec();
        if let Some((r, g, b)) = status {
            // The detached capsule lives in the upper-right corner of the mark.
            for (index, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                if index % 32 >= 22 && index / 32 < 12 && pixel[3] != 0 {
                    pixel[..3].copy_from_slice(&[r, g, b]);
                }
            }
        }
        Ok(Icon::from_rgba(rgba, 32, 32)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earbuds_are_known_by_name_without_a_level_for_each_side() {
        for name in [
            "Ahmed's Buds3 Pro",
            "Galaxy Buds2",
            "HUAWEI FreeBuds 6i",
            "Pixel Buds Pro",
        ] {
            let glyph = DeviceGlyph::for_bluetooth(name, Some(InputKind::Headset));
            assert_eq!(glyph, DeviceGlyph::Earbuds, "{name}");
        }
        let headset = DeviceGlyph::for_bluetooth("G435 Gaming Headset", Some(InputKind::Headset));
        assert_eq!(headset, DeviceGlyph::Headset);
        let mouse = DeviceGlyph::for_bluetooth("LIFT", Some(InputKind::Mouse));
        assert_eq!(mouse, DeviceGlyph::Mouse);
    }
}
