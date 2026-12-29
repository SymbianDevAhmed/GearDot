use std::time::{Duration, Instant};

pub fn taskbar_slot_origin(width: i32, cell: i32, slot: usize) -> i32 {
    width - cell * (slot as i32 + 1)
}

/// Where a window opens beside the clock, in points, and how tall it can be there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowPlace {
    pub position: [f32; 2],
    pub height: f32,
}

/// Places a window of `size` points in the display's work area (left, top, right and bottom
/// pixels). On a short display the window gets shorter instead of reaching below the screen.
pub fn window_place(work: [i32; 4], dpi: u32, size: [f32; 2]) -> WindowPlace {
    const RIGHT_GAP: f32 = 16.0;
    const BOTTOM_GAP: f32 = 48.0;
    let [left, top, right, bottom] = work.map(|edge| edge as f32 * 96.0 / dpi.max(96) as f32);
    let height = size[1].min(bottom - top);
    WindowPlace {
        position: [
            (right - size[0] - RIGHT_GAP).max(left),
            (bottom - height - BOTTOM_GAP).max(top),
        ],
        height,
    }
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
    fn the_window_opens_beside_the_clock() {
        let place = window_place([0, 0, 1920, 1040], 96, [470.0, 664.0]);
        assert_eq!(place.position, [1434.0, 328.0]);
        assert_eq!(place.height, 664.0);
        // A display to the left of the primary one, at 150%.
        let place = window_place([-2880, 0, 0, 1728], 144, [470.0, 664.0]);
        assert_eq!(place.position, [-486.0, 440.0]);
        assert_eq!(place.height, 664.0);
    }

    #[test]
    fn the_window_never_reaches_below_a_short_display() {
        // 1366 x 768 at 100% and 125%, and 1920 x 1080 at 175%, without the taskbar.
        for (work, dpi) in [
            ([0, 0, 1366, 720], 96),
            ([0, 0, 1366, 708], 120),
            ([0, 0, 1920, 996], 168),
        ] {
            let place = window_place(work, dpi, [470.0, 664.0]);
            let bottom = work[3] as f32 * 96.0 / dpi as f32;
            assert!(place.position[1] >= 0.0);
            assert!(place.position[1] + place.height <= bottom);
        }
    }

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
