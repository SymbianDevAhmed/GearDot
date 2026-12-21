//! Release check: compares the latest GitHub release with this build.
//! The network request itself is made by the app; this module only parses and decides.
use serde::{Deserialize, Serialize};

/// GitHub API address of the latest published release.
pub const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/SymbianDevAhmed/GearDot/releases/latest";
/// Page where people download the latest release.
pub const LATEST_RELEASE_PAGE: &str = "https://github.com/SymbianDevAhmed/GearDot/releases/latest";
/// Minimum time between two automatic checks.
pub const CHECK_INTERVAL_SECONDS: u64 = 24 * 60 * 60;

const STATE_FILE: &str = "update-check.json";

/// What the last check found, kept between runs in the data folder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateState {
    /// Unix time of the last completed check.
    pub checked_at: u64,
    /// Latest published version, for example `1.0.1`.
    pub latest: Option<String>,
    /// Version a notification was already shown for.
    pub notified: Option<String>,
}

impl UpdateState {
    pub fn load() -> Self {
        crate::preferences::read_json(STATE_FILE).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        crate::preferences::write_json(STATE_FILE, self)
    }

    /// True when an automatic check is due.
    pub fn due(&self, now: u64) -> bool {
        self.checked_at == 0
            || now < self.checked_at
            || now - self.checked_at >= CHECK_INTERVAL_SECONDS
    }

    /// The newer version available to this build, if any.
    pub fn available(&self, current: &str) -> Option<&str> {
        self.latest
            .as_deref()
            .filter(|latest| is_newer(latest, current))
    }

    /// The newer version not yet announced, which a notification should mention.
    pub fn to_announce(&self, current: &str) -> Option<&str> {
        self.available(current)
            .filter(|latest| self.notified.as_deref() != Some(*latest))
    }
}

/// "just now", "5 min ago", "3 h ago", "yesterday" or "3 days ago".
pub fn time_ago(then: u64, now: u64) -> String {
    let age = now.saturating_sub(then);
    match age {
        0..60 => "just now".to_owned(),
        60..3600 => format!("{} min ago", age / 60),
        3600..86_400 => format!("{} h ago", age / 3600),
        86_400..172_800 => "yesterday".to_owned(),
        _ => format!("{} days ago", age / 86_400),
    }
}

/// "Last checked: never", "Last checked: just now", "Last checked: 3 h ago" or "… 2 days ago".
pub fn last_checked_label(checked_at: u64, now: u64) -> String {
    if checked_at == 0 {
        return "Last checked: never".into();
    }
    format!("Last checked: {}", time_ago(checked_at, now))
}

/// Reads `major.minor.patch` from a tag such as `geardot-1.0.1`, `v1.2.0` or `1.0.0-stable`.
pub fn parse_version(tag: &str) -> Option<[u32; 3]> {
    let start = tag.find(|c: char| c.is_ascii_digit())?;
    let core = tag[start..]
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .next()?;
    let mut parts = core.split('.').map(|part| part.parse::<u32>().ok());
    let version = [
        parts.next()??,
        parts.next()??,
        parts.next().flatten().unwrap_or(0),
    ];
    parts.next().is_none().then_some(version)
}

/// True when `latest` is a higher version than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

/// The version of the latest release in a GitHub `releases/latest` response.
/// Drafts and pre-releases are ignored.
pub fn latest_from_json(json: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
    }
    let release: Release = serde_json::from_str(json).ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    let [major, minor, patch] = parse_version(&release.tag_name)?;
    Some(format!("{major}.{minor}.{patch}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_from_release_tags() {
        assert_eq!(parse_version("geardot-1.0.1"), Some([1, 0, 1]));
        assert_eq!(parse_version("geardot-1.0.0-stable"), Some([1, 0, 0]));
        assert_eq!(parse_version("v2.10.3"), Some([2, 10, 3]));
        assert_eq!(parse_version("1.4"), Some([1, 4, 0]));
        assert_eq!(parse_version("nightly"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
    }

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        assert!(!is_newer("garbage", "1.0.0"));
    }

    #[test]
    fn reads_the_latest_published_release() {
        let json =
            r#"{"tag_name":"geardot-1.0.1","draft":false,"prerelease":false,"html_url":"x"}"#;
        assert_eq!(latest_from_json(json).as_deref(), Some("1.0.1"));
        let pre = r#"{"tag_name":"geardot-1.1.0","prerelease":true}"#;
        assert_eq!(latest_from_json(pre), None);
        assert_eq!(latest_from_json("not json"), None);
        assert_eq!(latest_from_json(r#"{"message":"Not Found"}"#), None);
    }

    #[test]
    fn announces_each_new_version_once() {
        let mut state = UpdateState {
            checked_at: 100,
            latest: Some("1.0.1".into()),
            notified: None,
        };
        assert_eq!(state.available("1.0.0"), Some("1.0.1"));
        assert_eq!(state.to_announce("1.0.0"), Some("1.0.1"));
        state.notified = Some("1.0.1".into());
        assert_eq!(state.to_announce("1.0.0"), None);
        assert_eq!(state.available("1.0.0"), Some("1.0.1"));
        assert_eq!(state.available("1.0.1"), None);
    }

    #[test]
    fn last_check_is_described_in_plain_words() {
        assert_eq!(last_checked_label(0, 500), "Last checked: never");
        assert_eq!(last_checked_label(1_000, 1_030), "Last checked: just now");
        assert_eq!(
            last_checked_label(1_000, 1_000 + 5 * 60),
            "Last checked: 5 min ago"
        );
        assert_eq!(
            last_checked_label(1_000, 1_000 + 3 * 3600),
            "Last checked: 3 h ago"
        );
        assert_eq!(
            last_checked_label(1_000, 1_000 + 30 * 3600),
            "Last checked: yesterday"
        );
        assert_eq!(
            last_checked_label(1_000, 1_000 + 3 * 86_400),
            "Last checked: 3 days ago"
        );
        assert_eq!(last_checked_label(2_000, 1_000), "Last checked: just now");
    }

    #[test]
    fn checks_at_most_once_a_day() {
        let state = UpdateState {
            checked_at: 1_000,
            ..UpdateState::default()
        };
        assert!(!state.due(1_000 + CHECK_INTERVAL_SECONDS - 1));
        assert!(state.due(1_000 + CHECK_INTERVAL_SECONDS));
        assert!(state.due(500), "a clock moved backwards triggers a check");
        assert!(UpdateState::default().due(0));
    }
}
