//! Limits how often the monitor starts again by itself after a crash.

const LIMIT: u32 = 3;
/// Seconds after the first crash in which `LIMIT` applies.
const WINDOW: u64 = 10 * 60;
const FLAG: &str = "--after-crash=";

/// The restarts since a first crash. Each monitor passes them to the next one as an argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Restarts {
    count: u32,
    since: u64,
}

impl Restarts {
    /// The restart that a crash at `now` leads to, or none when the monitor keeps crashing.
    pub fn next(previous: Option<Self>, now: u64) -> Option<Self> {
        match previous.filter(|earlier| now.abs_diff(earlier.since) <= WINDOW) {
            Some(earlier) if earlier.count >= LIMIT => None,
            Some(earlier) => Some(Self {
                count: earlier.count + 1,
                ..earlier
            }),
            None => Some(Self {
                count: 1,
                since: now,
            }),
        }
    }

    pub fn count(self) -> u32 {
        self.count
    }

    pub fn argument(self) -> String {
        format!("{FLAG}{},{}", self.count, self.since)
    }

    pub fn from_args(args: impl IntoIterator<Item = String>) -> Option<Self> {
        args.into_iter().find_map(|arg| {
            let (count, since) = arg.strip_prefix(FLAG)?.split_once(',')?;
            Some(Self {
                count: count.parse().ok()?,
                since: since.parse().ok()?,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_restarts_three_times_and_then_stops() {
        let first = Restarts::next(None, 1000).unwrap();
        let second = Restarts::next(Some(first), 1020).unwrap();
        let third = Restarts::next(Some(second), 1040).unwrap();
        assert_eq!([first, second, third].map(Restarts::count), [1, 2, 3]);
        assert_eq!(Restarts::next(Some(third), 1060), None);
        assert_eq!(Restarts::next(Some(third), 1600), None);
    }

    #[test]
    fn a_crash_after_ten_quiet_minutes_counts_as_the_first() {
        let third = (0..3).fold(None, |previous, _| Restarts::next(previous, 1000));
        assert_eq!(third.map(Restarts::count), Some(3));
        assert_eq!(Restarts::next(third, 1601).map(Restarts::count), Some(1));
        // The clock can be set back in between.
        assert_eq!(Restarts::next(third, 100).map(Restarts::count), Some(1));
    }

    #[test]
    fn the_count_reaches_the_next_monitor_through_its_arguments() {
        let second = Restarts::next(Restarts::next(None, 1000), 1020).unwrap();
        let args = ["GearDot.exe", "--background", &second.argument()].map(String::from);
        assert_eq!(Restarts::from_args(args), Some(second));
        for other in [
            "--background",
            "--after-crash=",
            "--after-crash=x,1000",
            "--after-crash=1",
        ] {
            assert_eq!(Restarts::from_args([other.to_owned()]), None);
        }
    }
}
