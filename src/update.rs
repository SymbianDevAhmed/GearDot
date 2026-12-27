//! Release check: compares the latest GitHub release with this build.
//! The network request itself is made by the app; this module only parses and decides.
use serde::{Deserialize, Serialize};

/// GitHub API address of the latest published release.
pub const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/SymbianDevAhmed/GearDot/releases/latest";
/// Page where people download the latest release.
pub const LATEST_RELEASE_PAGE: &str = "https://github.com/SymbianDevAhmed/GearDot/releases/latest";
/// Minimum time between two automatic checks.
pub const CHECK_INTERVAL_SECONDS: u64 = 6 * 60 * 60;
/// Where the files of every release are.
const RELEASE_FILES: &str = "https://github.com/SymbianDevAhmed/GearDot/releases/download/";
const SETUP_FILE: &str = "GearDot-Setup-x64.exe";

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
    /// Version whose installer was started from About, until GearDot starts again.
    pub installing: Option<String>,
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

    /// The version whose installer ran before this start, and whether `current` shows that it
    /// was installed.
    pub fn finish_installing(&mut self, current: &str) -> Option<(String, bool)> {
        let version = self.installing.take()?;
        let installed = !is_newer(&version, current);
        Some((version, installed))
    }
}

/// The installer of a release, with what is needed to check the downloaded file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    pub version: String,
    pub url: String,
    /// SHA-256 of the file as GitHub reports it, in lower case.
    pub sha256: String,
    pub size: u64,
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

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

/// Reads a GitHub `releases/latest` response. Drafts and pre-releases are ignored.
fn latest_release(json: &str) -> Option<(String, Vec<Asset>)> {
    let release: Release = serde_json::from_str(json).ok()?;
    if release.draft || release.prerelease {
        return None;
    }
    let [major, minor, patch] = parse_version(&release.tag_name)?;
    Some((format!("{major}.{minor}.{patch}"), release.assets))
}

/// The version of the latest release in a GitHub `releases/latest` response.
pub fn latest_from_json(json: &str) -> Option<String> {
    latest_release(json).map(|(version, _)| version)
}

/// The installer of the latest release. `None` when the release has none, or when GitHub gives
/// no usable checksum for it.
pub fn setup_from_json(json: &str) -> Option<Setup> {
    let (version, assets) = latest_release(json)?;
    let asset = assets.into_iter().find(|asset| asset.name == SETUP_FILE)?;
    let sha256 = asset.digest?.strip_prefix("sha256:")?.to_ascii_lowercase();
    let usable = asset.size > 0
        && sha256.len() == 64
        && sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        && asset.browser_download_url.starts_with(RELEASE_FILES);
    usable.then_some(Setup {
        version,
        url: asset.browser_download_url,
        sha256,
        size: asset.size,
    })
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

    fn release(change: impl Fn(&mut serde_json::Value)) -> String {
        let mut json = serde_json::json!({
            "tag_name": "geardot-1.3.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "GearDot-Portable.zip",
                    "size": 5,
                    "digest": format!("sha256:{}", "0".repeat(64)),
                    "browser_download_url": "https://github.com/SymbianDevAhmed/GearDot/releases/download/geardot-1.3.0/GearDot-Portable.zip",
                },
                {
                    "name": "GearDot-Setup-x64.exe",
                    "size": 5_032_638,
                    "digest": format!("sha256:{}", "a1".repeat(32)),
                    "browser_download_url": "https://github.com/SymbianDevAhmed/GearDot/releases/download/geardot-1.3.0/GearDot-Setup-x64.exe",
                },
            ],
        });
        change(&mut json);
        json.to_string()
    }

    #[test]
    fn finds_the_installer_of_the_latest_release() {
        assert_eq!(
            setup_from_json(&release(|_| {})),
            Some(Setup {
                version: "1.3.0".into(),
                url: "https://github.com/SymbianDevAhmed/GearDot/releases/download/geardot-1.3.0/GearDot-Setup-x64.exe".into(),
                sha256: "a1".repeat(32),
                size: 5_032_638,
            })
        );
    }

    #[test]
    fn an_installer_that_cannot_be_checked_is_not_offered() {
        let changes: [fn(&mut serde_json::Value); 8] = [
            |json| json["draft"] = true.into(),
            |json| json["prerelease"] = true.into(),
            |json| json["assets"][1]["name"] = "Other.exe".into(),
            |json| json["assets"][1]["digest"] = serde_json::Value::Null,
            |json| json["assets"][1]["digest"] = "sha256:a1".into(),
            |json| json["assets"][1]["digest"] = format!("sha256:{}", "zz".repeat(32)).into(),
            |json| json["assets"][1]["size"] = 0.into(),
            |json| {
                json["assets"][1]["browser_download_url"] =
                    "https://github.com/SomeoneElse/GearDot/releases/download/geardot-1.3.0/GearDot-Setup-x64.exe".into()
            },
        ];
        for (index, change) in changes.into_iter().enumerate() {
            assert_eq!(setup_from_json(&release(change)), None, "change {index}");
        }
    }

    #[test]
    fn tells_once_what_became_of_an_update() {
        for (current, installed) in [("1.3.0", true), ("1.4.0", true), ("1.2.0", false)] {
            let mut state = UpdateState {
                installing: Some("1.3.0".into()),
                ..UpdateState::default()
            };
            assert_eq!(
                state.finish_installing(current),
                Some(("1.3.0".into(), installed))
            );
            assert_eq!(state.finish_installing(current), None);
        }
    }

    #[test]
    fn announces_each_new_version_once() {
        let mut state = UpdateState {
            checked_at: 100,
            latest: Some("1.0.1".into()),
            ..UpdateState::default()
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
    fn checks_every_six_hours() {
        let state = UpdateState {
            checked_at: 1_000,
            ..UpdateState::default()
        };
        assert!(!state.due(1_000 + 6 * 3600 - 1));
        assert!(state.due(1_000 + 6 * 3600));
        assert!(state.due(500), "a clock moved backwards triggers a check");
        assert!(UpdateState::default().due(0));
    }
}
