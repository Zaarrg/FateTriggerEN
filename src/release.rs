// This app's GitHub repository and the check for a newer release. Only versions are compared:
// downloading stays on the GitHub releases page.
use anyhow::{Context, Result};

/// `owner/name` of the repository, usable in `concat!`.
macro_rules! repository {
    () => {
        "Zaarrg/FateTriggerEN"
    };
}
pub(crate) use repository;

pub const RELEASES_PAGE: &str = concat!("https://github.com/", repository!(), "/releases/latest");
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Version of the latest published release, e.g. `1.0.2`.
pub fn latest() -> Result<String> {
    let url = concat!("https://api.github.com/repos/", repository!(), "/releases/latest");
    let body = ureq::get(url).header("User-Agent", "FateTriggerEN").call()?.body_mut().read_to_string()?;
    let release: serde_json::Value = serde_json::from_str(&body)?;
    Ok(release["tag_name"].as_str().context("Latest release has no tag")?.trim_start_matches('v').to_string())
}

/// Compares dotted version numbers, e.g. `1.0.10` is newer than `1.0.9`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parts(candidate) > parts(current)
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("1.0.2", "1.0.1"));
        assert!(is_newer("1.0.10", "1.0.9"));
        assert!(is_newer("2.0.0", "1.9.9"));
        assert!(!is_newer("1.0.1", "1.0.1"));
        assert!(!is_newer("1.0.0", "1.0.1"));
    }
}
