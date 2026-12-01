use crate::error::{Error, Result};
use std::process::ExitCode;
use std::time::Duration;
use semver::Version;
use serde::Deserialize;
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
    let latest = parse(tag).map_err(|source| Error::InvalidReleaseTag { tag: tag.into(), source })?;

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
        return Ok(ExitCode::SUCCESS)
    };

    match compare(CURRENT_VERSION, &release.tag_name)? {
        Status::UpToDate => println!("{BIN_NAME} {CURRENT_VERSION} is up to date"),
        Status::Available(v) => println!("{BIN_NAME} {v} is available (currently installed: {CURRENT_VERSION})\n\t{}", release.html_url),
        Status::Ahead(v) => println!("{BIN_NAME} {CURRENT_VERSION} is newer than the latest release {v}"),
    }

    Ok(ExitCode::SUCCESS)
}
