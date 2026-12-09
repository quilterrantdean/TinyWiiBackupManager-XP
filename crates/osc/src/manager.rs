// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use crate::app::OscApp;
use anyhow::{Context, Result};
use jiff::{SignedDuration, Unit};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    time::{Duration, SystemTime},
};
use twbm_http::{get_bytes, timeout::GENERIC_DOWNLOAD};

const CONTENTS_URL: &str = "https://hbb1.oscwii.org/api/v4/contents";

#[derive(Clone, Debug)]
pub struct OscAppList {
    apps: HashMap<Box<str>, OscApp>,
    refreshed: SystemTime,
    search_term: String,
}

#[derive(Debug, Clone)]
pub enum OscAppManager {
    NotLoaded,
    Loading,
    Loaded(OscAppList),
    Errored(String),
}

impl OscAppManager {
    pub fn load(data_dir: &Path, force_refresh: bool) -> OscAppManager {
        let cache_path = data_dir.join("osc-cache.json");

        let res = load_cache(&cache_path, force_refresh, || {
            get_bytes(CONTENTS_URL, GENERIC_DOWNLOAD)
        });

        match res {
            Ok(apps) => OscAppManager::Loaded(apps),
            Err(err) => OscAppManager::Errored(format!("{err:#}")),
        }
    }

    pub fn get_by_slug(&self, slug: &str) -> Option<&OscApp> {
        match self {
            Self::Loaded(osc) => osc.apps.get(slug),
            _ => None,
        }
    }
}

fn parse_cache(bytes: &[u8], refreshed: SystemTime) -> Result<OscAppList> {
    let apps = serde_json::from_slice::<Vec<OscApp>>(bytes)
        .context("Invalid Open Shop Channel catalogue")?
        .into_iter()
        .map(|app| (app.slug().into(), app))
        .collect();
    Ok(OscAppList { apps, refreshed, search_term: String::new() })
}

// Only replace a usable cache after the new response has been fully validated.
// Keep stale data usable offline and report the actual error on a first run.
fn load_cache(
    cache_path: &Path,
    force_refresh: bool,
    fetch: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<OscAppList> {
    let cached = (|| {
        let refreshed = fs::metadata(cache_path)?.modified()?;
        let bytes = fs::read(cache_path)?;
        parse_cache(&bytes, refreshed)
    })();
    let refresh = force_refresh || cached.as_ref().ok().is_none_or(|cache| {
        cache.refreshed.elapsed().map_or(true, |age| age > Duration::from_hours(24))
    });
    if !refresh {
        return cached;
    }

    let downloaded = (|| {
        let bytes = fetch().context("Open Shop Channel download failed")?;
        let list = parse_cache(&bytes, SystemTime::now())?;
        let temporary = cache_path.with_extension("json.tmp");
        // If writing fails, the validated catalogue remains usable for this run.
        if fs::write(&temporary, &bytes).is_ok() {
            if fs::rename(&temporary, cache_path).is_err() {
                let _ = fs::remove_file(&temporary);
            }
        }
        Ok(list)
    })();
    match downloaded {
        Ok(list) => Ok(list),
        Err(error) => match cached {
            Ok(list) => Ok(list),
            Err(_) => Err(error),
        },
    }
}

impl OscAppList {
    pub fn search_term(&self) -> &str {
        &self.search_term
    }

    pub fn set_search_term(&mut self, search_term: String) {
        self.search_term = search_term;
    }

    pub fn iter(&self) -> impl Iterator<Item = &OscApp> {
        self.apps
            .values()
            .filter(|app| app.matches_search(&self.search_term))
    }

    pub fn last_refresh(&self) -> SignedDuration {
        SignedDuration::system_until(self.refreshed, SystemTime::now())
            .ok()
            .and_then(|d| d.round(Unit::Second).ok())
            .unwrap_or(SignedDuration::MAX)
    }

    pub fn reload_icon(&mut self, slug: &str, data_dir: &Path) {
        if let Some(app) = self.apps.get_mut(slug) {
            app.set_icon(data_dir);
        }
    }

    pub fn reload_all_icons(&mut self, data_dir: &Path) {
        for app in self.apps.values_mut() {
            app.set_icon(data_dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "twbm-osc-test-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn first_download_failure_reports_the_real_error() {
        let dir = temp_dir();
        let err = load_cache(&dir.join("cache.json"), false, || Err(anyhow!("TLS failure")))
            .unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains("Open Shop Channel download failed"));
        assert!(message.contains("TLS failure"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_download_never_replaces_existing_cache() {
        let dir = temp_dir();
        let path = dir.join("cache.json");
        fs::write(&path, b"[]").unwrap();
        assert!(load_cache(&path, true, || Ok(b"not JSON".to_vec())).is_ok());
        assert_eq!(fs::read(&path).unwrap(), b"[]");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fresh_download_ignores_abandoned_temporary_file() {
        let dir = temp_dir();
        let path = dir.join("cache.json");
        fs::write(path.with_extension("json.tmp"), b"partial").unwrap();
        assert!(load_cache(&path, true, || Ok(b"[]".to_vec())).is_ok());
        assert_eq!(fs::read(path).unwrap(), b"[]");
        fs::remove_dir_all(dir).unwrap();
    }
}
