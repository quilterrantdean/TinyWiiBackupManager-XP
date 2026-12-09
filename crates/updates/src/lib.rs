// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Context, Result, bail};
use semver::Version;
use twbm_http::{get_response, get_string, timeout::GENERIC_API};

const fn parse_u64(s: &str) -> u64 {
    match u64::from_str_radix(s, 10) {
        Ok(v) => v,
        Err(_) => panic!("invalid CARGO_PKG_VERSION component"),
    }
}

const CURRENT_VERSION: Version = Version::new(
    parse_u64(env!("CARGO_PKG_VERSION_MAJOR")),
    parse_u64(env!("CARGO_PKG_VERSION_MINOR")),
    parse_u64(env!("CARGO_PKG_VERSION_PATCH")),
);

pub const RELEASES_URL: &str = "https://github.com/quilterrantdean/TinyWiiBackupManager-XP/releases";
const LATEST_API_URL: &str = "https://api.github.com/repos/quilterrantdean/TinyWiiBackupManager-XP/releases/latest";
const RELEASES_API_URL: &str = "https://api.github.com/repos/quilterrantdean/TinyWiiBackupManager-XP/releases?per_page=1";

#[derive(Debug, Clone)]
pub enum UpdatesManager {
    Loading,
    NoUpdateAvailable,
    UpdateAvailable(Version),
    Errored(String),
}

#[derive(serde::Deserialize)]
struct Response<'a> {
    tag_name: &'a str,
}

impl UpdatesManager {
    pub fn check() -> Self {
        if std::env::var("TWBM_DISABLE_UPDATES").is_ok_and(|v| v == "1") {
            return Self::NoUpdateAvailable;
        }

        let res = (|| {
            let response = get_response(LATEST_API_URL, GENERIC_API)
                .context("Could not check for updates")?;
            classify_response(response.status_code, response.as_str()?, || {
                get_string(RELEASES_API_URL, GENERIC_API)
                    .context("Could not verify the repository's releases")
            })
        })();

        match res {
            Ok(Some(v)) if v > CURRENT_VERSION => Self::UpdateAvailable(v),
            Ok(_) => Self::NoUpdateAvailable,
            Err(e) => Self::Errored(format!("{e:#}")),
        }
    }
}

// GitHub returns 404 both when a repository is missing/inaccessible and when it
// has no published stable release. Verify that the releases endpoint is
// reachable before treating the latter case as "no update".
fn classify_response(
    status: u16,
    body: &str,
    verify_releases: impl FnOnce() -> Result<String>,
) -> Result<Option<Version>> {
    if status == 404 {
        let releases = verify_releases()?;
        let _: Vec<serde_json::Value> = serde_json::from_str(&releases)
            .context("Invalid releases list from GitHub")?;
        return Ok(None);
    }
    if !(200..300).contains(&status) {
        bail!("GitHub update check returned HTTP {status}");
    }
    let response = serde_json::from_str::<Response<'_>>(body)
        .context("Invalid latest release response")?;
    let tag = response.tag_name.strip_prefix('v').unwrap_or(response.tag_name);
    Ok(Some(Version::parse(tag).context("Invalid release version")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;

    #[test]
    fn latest_versions_and_errors() {
        assert_eq!(classify_response(200, r#"{"tag_name":"v6.3.0"}"#, || unreachable!()).unwrap(), Some(Version::new(6, 3, 0)));
        assert!(classify_response(200, r#"{"tag_name":"broken"}"#, || unreachable!()).is_err());
        assert!(classify_response(403, "{}", || unreachable!()).is_err());
    }

    #[test]
    fn missing_latest_requires_accessible_releases_list() {
        assert_eq!(classify_response(404, "{}", || Ok("[]".into())).unwrap(), None);
        assert!(classify_response(404, "{}", || Err(anyhow!("repository inaccessible"))).is_err());
        assert!(classify_response(404, "{}", || Ok("not json".into())).is_err());
    }
}
