use std::time::{Duration, Instant};

pub fn taskbar_slot_origin(width: i32, cell: i32, slot: usize) -> i32 {
    width - cell * (slot as i32 + 1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarFit {
    Standard,
    Rings,
    Tray,
}

pub fn taskbar_fit(count: i32, width: i32, standard_cell: i32, ring_cell: i32) -> TaskbarFit {
    if count <= width / standard_cell.max(1) {
        TaskbarFit::Standard
    } else if count <= width / ring_cell.max(1) {
        TaskbarFit::Rings
    } else {
        TaskbarFit::Tray
    }
}

/// A layered window lets clicks through fully transparent pixels.
pub fn taskbar_hit_pixel(pixel: u32) -> u32 {
    if pixel >> 24 == 0 {
        0x0100_0000
    } else {
        pixel
    }
}

#[derive(Default)]
pub struct TaskbarAnchor {
    current: Option<i32>,
    candidate: Option<(i32, Instant)>,
}

impl TaskbarAnchor {
    pub fn position(&mut self, measured: Option<i32>, fallback: i32, now: Instant) -> i32 {
        let Some(current) = self.current else {
            let first = measured.unwrap_or(fallback);
            self.current = Some(first);
            return first;
        };
        let Some(measured) = measured.filter(|&position| position != current) else {
            self.candidate = None;
            return current;
        };
        if let Some((candidate, since)) = self.candidate {
            if candidate == measured {
                if now.duration_since(since) >= Duration::from_millis(350) {
                    self.current = Some(measured);
                    self.candidate = None;
                    return measured;
                }
                return current;
            }
        }
        self.candidate = Some((measured, now));
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_layout_fits_every_device_before_selecting_the_strip() {
        assert_eq!(taskbar_fit(3, 171, 57, 30), TaskbarFit::Standard);
        assert_eq!(taskbar_fit(3, 90, 57, 30), TaskbarFit::Rings);
        assert_eq!(taskbar_fit(3, 89, 57, 30), TaskbarFit::Tray);
    }

    #[test]
    fn blank_pixels_between_taskbar_icons_receive_clicks_without_covering_background() {
        assert_eq!(taskbar_hit_pixel(0), 0x0100_0000);
        assert_eq!(taskbar_hit_pixel(0xAA20_4060), 0xAA20_4060);
    }

    #[test]
    fn adding_a_device_leaves_existing_icons_at_the_same_screen_coordinates() {
        let right = 1000;
        let cell = 57;
        let screen_x = |count, slot| {
            let width = count * cell;
            right - width + taskbar_slot_origin(width, cell, slot)
        };
        assert_eq!(screen_x(1, 0), screen_x(3, 0));
        assert_eq!(screen_x(2, 1), screen_x(3, 1));
    }

    #[test]
    fn temporary_shell_geometry_preserves_the_visible_anchor() {
        let mut anchor = TaskbarAnchor::default();
        let now = Instant::now();
        assert_eq!(anchor.position(Some(1700), 1600, now), 1700);
        assert_eq!(
            anchor.position(None, 1600, now + Duration::from_millis(120)),
            1700
        );
        assert_eq!(
            anchor.position(Some(1750), 1600, now + Duration::from_millis(240)),
            1700
        );
        assert_eq!(
            anchor.position(Some(1700), 1600, now + Duration::from_millis(360)),
            1700
        );
    }

    #[test]
    fn sustained_shell_geometry_moves_the_anchor() {
        let mut anchor = TaskbarAnchor::default();
        let now = Instant::now();
        assert_eq!(anchor.position(None, 1600, now), 1600);
        assert_eq!(anchor.position(Some(1700), 1600, now), 1600);
        assert_eq!(
            anchor.position(Some(1700), 1600, now + Duration::from_millis(350)),
            1700
        );
    }
}
