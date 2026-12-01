use crate::error::{Error, Result};
use semver::Version;
use serde::Deserialize;
use std::process::ExitCode;
use std::time::Duration;
use ureq::Agent;

const LATEST_URL: &str = "https://api.github.com/repos/Davvue/dflog/releases/latest";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const BIN_NAME: &str = env!("CARGO_PKG_NAME");

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Status {
    UpToDate,
    Available(Version),
    Ahead(Version), // local build is newer than the latest release. May occur in dev or source builds
}

fn compare(current: &str, tag: &str) -> Result<Status> {
    let parse = |s: &str| Version::parse(s.strip_prefix('v').unwrap_or(s));
    let current = parse(current).expect("CARGO_PKG_VERSION must be valid semver");
    let latest = parse(tag).map_err(|source| Error::InvalidReleaseTag {
        tag: tag.into(),
        source,
    })?;

    Ok(match latest.cmp(&current) {
        std::cmp::Ordering::Greater => Status::Available(latest),
        std::cmp::Ordering::Equal => Status::UpToDate,
        std::cmp::Ordering::Less => Status::Ahead(latest),
    })
}

fn fetch_latest() -> Result<Option<Release>> {
    let agent: Agent = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(true)
        .build()
        .into();

    let response = agent
        .get(LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", format!("{}/{}", BIN_NAME, CURRENT_VERSION))
        .call();

    match response {
        Ok(mut response) => Ok(Some(response.body_mut().read_json::<Release>()?)),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(ureq::Error::StatusCode(403 | 429)) => Err(Error::UpdateRateLimited),
        Err(e) => Err(e.into()),
    }
}

pub fn run() -> Result<ExitCode> {
    let Some(release) = fetch_latest()? else {
        println!("No release published yet (current build version: {CURRENT_VERSION})");
        return Ok(ExitCode::SUCCESS);
    };

    match compare(CURRENT_VERSION, &release.tag_name)? {
        Status::UpToDate => println!("{BIN_NAME} {CURRENT_VERSION} is up to date"),
        Status::Available(v) => println!(
            "{BIN_NAME} {v} is available (currently installed: {CURRENT_VERSION})\n\t{}",
            release.html_url
        ),
        Status::Ahead(v) => {
            println!("{BIN_NAME} {CURRENT_VERSION} is newer than the latest release {v}")
        }
    }

    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(current: &str, tag: &str) -> Status {
        compare(current, tag).unwrap()
    }

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn same_version_is_up_to_date() {
        assert_eq!(status("0.2.0", "v0.2.0"), Status::UpToDate);
        assert_eq!(status("0.2.0", "0.2.0"), Status::UpToDate);
    }

    #[test]
    fn newer_release_is_available() {
        assert_eq!(status("0.2.0", "v0.2.1"), Status::Available(v("0.2.1")));
        assert_eq!(status("0.2.0", "v0.3.0"), Status::Available(v("0.3.0")));
        assert_eq!(status("0.2.0", "v1.0.0"), Status::Available(v("1.0.0")));
    }

    #[test]
    fn older_release_means_local_build_is_ahead() {
        assert_eq!(status("0.2.0", "v0.1.9"), Status::Ahead(v("0.1.9")));
    }

    #[test]
    fn versions_compare_numerically_not_lexically() {
        // A string comparison would rank "0.9.0" above "0.10.0".
        assert_eq!(status("0.9.0", "v0.10.0"), Status::Available(v("0.10.0")));
        assert_eq!(status("0.10.0", "v0.9.0"), Status::Ahead(v("0.9.0")));
    }

    #[test]
    fn prerelease_build_vs_stable_release() {
        // A stable release supersedes its own prereleases...
        assert_eq!(
            status("0.3.0-alpha.1", "v0.3.0"),
            Status::Available(v("0.3.0"))
        );
        // ...but a prerelease of the next version is ahead of the last stable one.
        assert_eq!(status("0.3.0-alpha.1", "v0.2.0"), Status::Ahead(v("0.2.0")));
    }

    #[test]
    fn invalid_tags_are_rejected() {
        for tag in [
            "",
            "v",
            "garbage",
            "v1.2",
            "release-0.2.0",
            "vv0.2.0",
            " v0.2.0",
        ] {
            match compare("0.2.0", tag) {
                Err(Error::InvalidReleaseTag { tag: got, .. }) => assert_eq!(got, tag),
                other => panic!("tag {tag:?}: expected InvalidReleaseTag, got {other:?}"),
            }
        }
    }

    #[test]
    fn invalid_tag_error_message_names_the_tag() {
        let err = compare("0.2.0", "nightly").unwrap_err();
        assert!(err.to_string().contains("\"nightly\""), "{err}");
    }

    #[test]
    fn own_version_is_valid_semver() {
        // `compare` panics if CARGO_PKG_VERSION doesn't parse; catch that here
        // rather than at runtime after a release.
        assert_eq!(
            status(CURRENT_VERSION, &format!("v{CURRENT_VERSION}")),
            Status::UpToDate
        );
    }

    #[test]
    fn release_deserializes_from_github_response() {
        // Trimmed real-shaped response: unknown fields must be ignored.
        let json = r#"{
            "url": "https://api.github.com/repos/Davvue/dflog/releases/1",
            "html_url": "https://github.com/Davvue/dflog/releases/tag/v0.2.0",
            "id": 1,
            "tag_name": "v0.2.0",
            "name": "0.2.0",
            "draft": false,
            "prerelease": false,
            "assets": [{ "name": "dflog-x86_64-apple-darwin.tar.xz", "size": 123 }],
            "body": "notes"
        }"#;
        let release: Release = serde_json::from_str(json).unwrap();
        assert_eq!(release.tag_name, "v0.2.0");
        assert_eq!(
            release.html_url,
            "https://github.com/Davvue/dflog/releases/tag/v0.2.0"
        );
    }

    #[test]
    fn release_without_tag_name_fails_to_deserialize() {
        let json = r#"{ "html_url": "https://github.com/Davvue/dflog/releases/tag/v0.2.0" }"#;
        assert!(serde_json::from_str::<Release>(json).is_err());
    }
}
