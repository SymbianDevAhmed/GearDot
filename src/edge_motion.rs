use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EdgeTiming {
    pub slide_ms: u16,
    pub fill_ms: u16,
    pub hover_ms: u16,
    pub hide_ms: u16,
    pub replay_fill: bool,
    pub detail_ms: u16,
    pub detail_delay_ms: u16,
}

impl Default for EdgeTiming {
    fn default() -> Self {
        Self {
            slide_ms: 180,
            fill_ms: 960,
            hover_ms: 80,
            hide_ms: 320,
            replay_fill: false,
            detail_ms: 180,
            detail_delay_ms: 75,
        }
    }
}

impl EdgeTiming {
    pub fn validated(mut self) -> Self {
        self.slide_ms = self.slide_ms.clamp(60, 700);
        self.fill_ms = self.fill_ms.clamp(150, 2000);
        self.hover_ms = self.hover_ms.min(600);
        self.hide_ms = self.hide_ms.min(1500);
        self.detail_ms = self.detail_ms.clamp(60, 600);
        self.detail_delay_ms = self.detail_delay_ms.min(600);
        self
    }
}

#[derive(Clone, Copy)]
pub struct EdgeFrame {
    pub opening: f32,
    pub fill: f32,
}

impl EdgeFrame {
    pub fn reveal(self, width: i32, grip_width: i32) -> i32 {
        ((width - grip_width) as f32 * self.opening).round() as i32
    }

    pub fn progress(self, level: f32) -> u16 {
        (10.0 * level * self.fill).round() as u16
    }
}

#[derive(Default)]
pub struct EdgeMotion {
    last_frame: Option<Instant>,
    presence: Option<(bool, Instant)>,
    opening: f32,
    fill_started: Option<Instant>,
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl EdgeMotion {
    pub fn step(
        &mut self,
        now: Instant,
        hovered: bool,
        pinned: bool,
        timing: EdgeTiming,
        reduce_motion: bool,
    ) -> EdgeFrame {
        let previous = self.last_frame.replace(now).unwrap_or(now);
        let since = match self.presence {
            Some((was_hovered, since)) if was_hovered == hovered => since,
            _ => {
                self.presence = Some((hovered, now));
                now
            }
        };
        let delay = if hovered {
            timing.hover_ms
        } else {
            timing.hide_ms
        };
        let ready = since + Duration::from_millis(u64::from(delay));
        if pinned || now >= ready {
            let start = if pinned {
                previous
            } else {
                previous.max(ready)
            };
            let amount = if reduce_motion {
                1.0
            } else {
                now.saturating_duration_since(start).as_secs_f32() * 1000.0
                    / f32::from(timing.slide_ms)
            };
            if hovered || pinned {
                self.opening = (self.opening + amount).min(1.0);
            } else {
                self.opening = (self.opening - amount).max(0.0);
            }
        }
        if self.opening == 0.0 {
            self.fill_started = None;
        } else if self.opening == 1.0 && self.fill_started.is_none() {
            self.fill_started = Some(now + Duration::from_millis(55));
        }
        let fill = if reduce_motion || !timing.replay_fill {
            1.0
        } else {
            self.fill_started.map_or(0.0, |start| {
                ease(
                    (now.saturating_duration_since(start).as_secs_f32() * 1000.0
                        / f32::from(timing.fill_ms))
                    .min(1.0),
                )
            })
        };
        EdgeFrame {
            opening: ease(self.opening),
            fill,
        }
    }
}

/// Position and opacity of the device card as it slides away from its icon.
pub fn detail_progress(elapsed: Duration, delay_ms: u16, duration_ms: u16) -> f32 {
    let delay = Duration::from_millis(u64::from(delay_ms));
    if elapsed < delay {
        0.0
    } else if duration_ms == 0 {
        1.0
    } else {
        let t = ((elapsed - delay).as_secs_f32() * 1000.0 / f32::from(duration_ms)).min(1.0);
        1.0 - (1.0 - t).powi(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_slide_respects_the_hover_delay_and_reduced_motion() {
        let at = |ms| detail_progress(Duration::from_millis(ms), 75, 180);
        assert_eq!(at(70), 0.0);
        assert_eq!(at(75), 0.0);
        assert!(at(135) > 0.5 && at(135) < 1.0);
        assert_eq!(at(255), 1.0);
        assert_eq!(detail_progress(Duration::ZERO, 0, 0), 1.0);
    }

    #[test]
    fn hover_then_slide_then_fill_and_reverse_without_resetting_the_ring() {
        let mut motion = EdgeMotion::default();
        let now = Instant::now();
        let timing = EdgeTiming {
            replay_fill: true,
            ..EdgeTiming::default()
        };
        let mut frame =
            |ms, hover| motion.step(now + Duration::from_millis(ms), hover, false, timing, false);
        assert_eq!(frame(0, true).opening, 0.0);
        assert_eq!(frame(80, true).opening, 0.0);
        assert!((frame(170, true).opening - 0.5).abs() < 0.001);
        assert_eq!(frame(260, true).fill, 0.0);
        assert_eq!(frame(795, true).progress(80.0), 400);
        assert_eq!(frame(1275, true).progress(80.0), 800);
        assert_eq!(frame(1300, false).opening, 1.0);
        assert!(frame(1670, false).opening < 1.0);
        assert_eq!(frame(1690, true).fill, 1.0);
        assert_eq!(frame(1900, true).opening, 1.0);
        frame(2000, false);
        assert_eq!(frame(2600, false).opening, 0.0);
        frame(2700, true);
        assert_eq!(frame(2960, true).fill, 0.0);
    }

    #[test]
    fn older_preferences_get_defaults_and_fill_can_be_disabled() {
        use crate::preferences::Settings;

        let legacy: Settings = serde_json::from_str(r#"{"edge_slider":false}"#).unwrap();
        assert_eq!(legacy.slider_options().edge_timing, EdgeTiming::default());
        assert!(!legacy.slider_options().edge);

        let timing = EdgeTiming {
            replay_fill: false,
            ..EdgeTiming::default()
        };
        let mut motion = EdgeMotion::default();
        let now = Instant::now();
        motion.step(now, true, false, timing, false);
        let mid_slide = motion.step(now + Duration::from_millis(170), true, false, timing, false);
        assert!((mid_slide.opening - 0.5).abs() < 0.001);
        assert_eq!(mid_slide.progress(66.0), 660);
    }

    #[test]
    fn reduced_motion_preserves_hover_delay() {
        let mut motion = EdgeMotion::default();
        let now = Instant::now();
        let timing = EdgeTiming::default();
        assert_eq!(motion.step(now, true, false, timing, true).opening, 0.0);
        let visible = motion.step(now + Duration::from_millis(80), true, false, timing, true);
        assert_eq!(visible.opening, 1.0);
        assert_eq!(visible.progress(66.0), 660);
    }
}
