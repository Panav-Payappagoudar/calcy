//! Cross-platform self-updater fetching SHA-256 verified binaries from GitHub Releases.

use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;
use thiserror::Error;
use ureq::Agent;

const GITHUB_API_BASE: &str = "https://api.github.com";
const GITHUB_REPO: &str = "Panav-Payappagoudar/calcy";
const MAX_API_BYTES: u64 = 2 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 512 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;

/// Options controlling `calcy update`.
#[derive(Debug, Clone, Default)]
pub struct UpdateOptions {
    pub check_only: bool,
    pub force: bool,
    pub target_tag: Option<String>,
    pub api_base_url: Option<String>,
}

/// Outcome reported after checking or applying an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    AlreadyUpToDate {
        current: String,
        latest: String,
    },
    UpdateAvailable {
        current: String,
        latest: String,
    },
    Updated {
        previous: String,
        current: String,
        asset: String,
    },
}

/// Errors produced during release lookup, verification, extraction, or binary replacement.
#[derive(Debug, Error)]
pub enum UpdateError {
    #[error(
        "no GitHub releases have been published yet for {repo} (running v{current}); update from source with `cargo install --git https://github.com/{repo}.git --force`"
    )]
    NoReleasesPublished { repo: &'static str, current: String },

    #[error("self-update is not supported on target '{0}'; update with Cargo instead")]
    UnsupportedPlatform(String),

    #[error("failed querying release metadata: {0}")]
    Http(String),

    #[error("invalid version '{0}' in release metadata")]
    InvalidVersion(String),

    #[error("release '{tag}' does not contain an archive for target '{target}' ({expected})")]
    MissingAsset {
        tag: String,
        target: &'static str,
        expected: String,
    },

    #[error("release '{0}' does not provide SHA-256 checksums for '{1}'")]
    MissingChecksum(String, String),

    #[error("SHA-256 verification failed for '{asset}': expected {expected}, got {actual}")]
    ChecksumMismatch {
        asset: String,
        expected: String,
        actual: String,
    },

    #[error("failed extracting binary from release archive: {0}")]
    Archive(String),

    #[error("failed replacing executable: {0}")]
    Replace(String),
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    TarGz,
    Zip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformTarget {
    pub triple: &'static str,
    pub archive: ArchiveFormat,
    pub binary_name: &'static str,
}

/// Returns the compile-time target triple and archive convention matching `.github/workflows/release.yml`.
pub fn current_platform_target() -> Result<PlatformTarget, UpdateError> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Ok(PlatformTarget {
            triple: "x86_64-unknown-linux-gnu",
            archive: ArchiveFormat::TarGz,
            binary_name: "calcy",
        }),
        ("linux", "aarch64") => Ok(PlatformTarget {
            triple: "aarch64-unknown-linux-gnu",
            archive: ArchiveFormat::TarGz,
            binary_name: "calcy",
        }),
        ("windows", "x86_64") => Ok(PlatformTarget {
            triple: "x86_64-pc-windows-msvc",
            archive: ArchiveFormat::Zip,
            binary_name: "calcy.exe",
        }),
        ("windows", "aarch64") => Ok(PlatformTarget {
            triple: "aarch64-pc-windows-msvc",
            archive: ArchiveFormat::Zip,
            binary_name: "calcy.exe",
        }),
        ("macos", "x86_64") => Ok(PlatformTarget {
            triple: "x86_64-apple-darwin",
            archive: ArchiveFormat::TarGz,
            binary_name: "calcy",
        }),
        ("macos", "aarch64") => Ok(PlatformTarget {
            triple: "aarch64-apple-darwin",
            archive: ArchiveFormat::TarGz,
            binary_name: "calcy",
        }),
        (os, arch) => Err(UpdateError::UnsupportedPlatform(format!("{arch}-{os}"))),
    }
}

/// Checks GitHub Releases and optionally updates the running `calcy` executable in place.
pub fn run_update(opts: &UpdateOptions) -> Result<UpdateOutcome, UpdateError> {
    let target = current_platform_target()?;
    let current_exe = std::env::current_exe().map_err(|e| UpdateError::Replace(e.to_string()))?;
    run_update_for_target(opts, target, env!("CARGO_PKG_VERSION"), &current_exe, true)
}

/// Internal testable entrypoint allowing target, version, and replacement binary path overrides.
pub fn run_update_for_target(
    opts: &UpdateOptions,
    target: PlatformTarget,
    current_version_str: &str,
    _target_exe_hint: &Path,
    perform_self_replace: bool,
) -> Result<UpdateOutcome, UpdateError> {
    let current_ver = parse_semver(current_version_str)?;
    let api_base = opts
        .api_base_url
        .clone()
        .or_else(|| std::env::var("CALCY_UPDATE_API_URL").ok())
        .unwrap_or_else(|| GITHUB_API_BASE.to_string());
    let api_base = api_base.trim_end_matches('/');

    let endpoint = match opts.target_tag {
        Some(ref tag) => format!("{api_base}/repos/{GITHUB_REPO}/releases/tags/{tag}"),
        None => format!("{api_base}/repos/{GITHUB_REPO}/releases/latest"),
    };

    let config = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .build();
    let agent: Agent = config.into();

    let user_agent = format!("calcy/{current_version_str}");
    let release = fetch_release(&agent, &endpoint, &user_agent, current_version_str)?;
    let latest_ver = parse_semver(&release.tag_name)?;

    if !opts.force && opts.target_tag.is_none() && latest_ver <= current_ver {
        return Ok(UpdateOutcome::AlreadyUpToDate {
            current: current_ver.to_string(),
            latest: latest_ver.to_string(),
        });
    }

    if opts.check_only {
        return Ok(UpdateOutcome::UpdateAvailable {
            current: current_ver.to_string(),
            latest: latest_ver.to_string(),
        });
    }

    let ext = match target.archive {
        ArchiveFormat::TarGz => "tar.gz",
        ArchiveFormat::Zip => "zip",
    };
    let expected_asset_name = format!("calcy-{}-{}.{ext}", release.tag_name, target.triple);
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == expected_asset_name)
        .ok_or_else(|| UpdateError::MissingAsset {
            tag: release.tag_name.clone(),
            target: target.triple,
            expected: expected_asset_name.clone(),
        })?;

    let expected_hash =
        resolve_expected_sha256(&agent, &release, &asset.name, &user_agent, api_base)?;
    validate_download_url(&asset.browser_download_url, api_base)?;

    let archive_bytes = download_bytes(
        &agent,
        &asset.browser_download_url,
        &user_agent,
        MAX_ARCHIVE_BYTES,
    )?;

    let actual_hash = sha256_hex(&archive_bytes);
    if !actual_hash.eq_ignore_ascii_case(&expected_hash) {
        return Err(UpdateError::ChecksumMismatch {
            asset: asset.name.clone(),
            expected: expected_hash,
            actual: actual_hash,
        });
    }

    let temp_bin = extract_binary_to_temp(&archive_bytes, target)?;

    if perform_self_replace {
        let replace_res = self_replace::self_replace(&temp_bin);
        let _ = fs::remove_file(&temp_bin);
        replace_res.map_err(|e| UpdateError::Replace(e.to_string()))?;
    } else {
        let _ = fs::remove_file(&temp_bin);
    }

    Ok(UpdateOutcome::Updated {
        previous: current_ver.to_string(),
        current: latest_ver.to_string(),
        asset: asset.name.clone(),
    })
}

fn fetch_release(
    agent: &Agent,
    endpoint: &str,
    user_agent: &str,
    current_version: &str,
) -> Result<GitHubRelease, UpdateError> {
    let mut resp = match agent
        .get(endpoint)
        .header("User-Agent", user_agent)
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => {
            return Err(UpdateError::NoReleasesPublished {
                repo: GITHUB_REPO,
                current: current_version.to_string(),
            });
        }
        Err(err) => return Err(UpdateError::Http(err.to_string())),
    };

    resp.body_mut()
        .with_config()
        .limit(MAX_API_BYTES)
        .read_json::<GitHubRelease>()
        .map_err(|e| UpdateError::Http(e.to_string()))
}

fn resolve_expected_sha256(
    agent: &Agent,
    release: &GitHubRelease,
    asset_name: &str,
    user_agent: &str,
    api_base: &str,
) -> Result<String, UpdateError> {
    let per_file_name = format!("{asset_name}.sha256");

    if let Some(sums_asset) = release.assets.iter().find(|a| a.name == "SHA256SUMS.txt") {
        validate_download_url(&sums_asset.browser_download_url, api_base)?;
        let bytes = download_bytes(
            agent,
            &sums_asset.browser_download_url,
            user_agent,
            MAX_CHECKSUM_BYTES,
        )?;
        let text = String::from_utf8(bytes)
            .map_err(|_| UpdateError::Archive("SHA256SUMS.txt is not valid UTF-8".to_string()))?;
        if let Some(hash) = parse_sha256_manifest(&text, asset_name) {
            return Ok(hash);
        }
    }

    if let Some(single_asset) = release.assets.iter().find(|a| a.name == per_file_name) {
        validate_download_url(&single_asset.browser_download_url, api_base)?;
        let bytes = download_bytes(
            agent,
            &single_asset.browser_download_url,
            user_agent,
            MAX_CHECKSUM_BYTES,
        )?;
        let text = String::from_utf8(bytes)
            .map_err(|_| UpdateError::Archive(format!("{per_file_name} is not valid UTF-8")))?;
        if let Some(hash) = parse_sha256_manifest(&text, asset_name) {
            return Ok(hash);
        }
    }

    Err(UpdateError::MissingChecksum(
        release.tag_name.clone(),
        asset_name.to_string(),
    ))
}

fn download_bytes(
    agent: &Agent,
    url: &str,
    user_agent: &str,
    limit: u64,
) -> Result<Vec<u8>, UpdateError> {
    let mut resp = agent
        .get(url)
        .header("User-Agent", user_agent)
        .call()
        .map_err(|e| UpdateError::Http(e.to_string()))?;

    resp.body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| UpdateError::Http(e.to_string()))
}

fn validate_download_url(url: &str, api_base: &str) -> Result<(), UpdateError> {
    if url.starts_with("https://") {
        return Ok(());
    }
    if (api_base.starts_with("http://127.0.0.1") || api_base.starts_with("http://localhost"))
        && (url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"))
    {
        return Ok(());
    }
    Err(UpdateError::Http(format!(
        "refusing insecure non-HTTPS download URL '{url}'"
    )))
}

/// Parses a `sha256sum` / `Get-FileHash` manifest line matching `asset_name`.
#[must_use]
pub fn parse_sha256_manifest(manifest: &str, asset_name: &str) -> Option<String> {
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file_token) = parts.next() else {
            continue;
        };
        let cleaned_file = file_token.trim_start_matches('*');
        if (cleaned_file == asset_name
            || Path::new(cleaned_file)
                .file_name()
                .is_some_and(|n| n == OsStr::new(asset_name)))
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Computes lowercase SHA-256 hex digest of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn parse_semver(raw: &str) -> Result<Version, UpdateError> {
    let cleaned = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
    Version::parse(cleaned).map_err(|_| UpdateError::InvalidVersion(raw.to_string()))
}

/// Extracts the target executable from a verified `.tar.gz` or `.zip` release archive into a temp file.
pub fn extract_binary_to_temp(
    archive_bytes: &[u8],
    target: PlatformTarget,
) -> Result<PathBuf, UpdateError> {
    let temp_path = unique_temp_binary_path(target.binary_name);
    let extracted_bytes = match target.archive {
        ArchiveFormat::TarGz => extract_from_tar_gz(archive_bytes, target.binary_name)?,
        ArchiveFormat::Zip => extract_from_zip(archive_bytes, target.binary_name)?,
    };

    fs::write(&temp_path, &extracted_bytes)
        .map_err(|e| UpdateError::Archive(format!("could not write temporary binary: {e}")))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temp_path, fs::Permissions::from_mode(0o755))
            .map_err(|e| UpdateError::Archive(format!("could not set executable bit: {e}")))?;
    }

    Ok(temp_path)
}

fn extract_from_tar_gz(archive_bytes: &[u8], binary_name: &str) -> Result<Vec<u8>, UpdateError> {
    let gz = flate2::read::GzDecoder::new(Cursor::new(archive_bytes));
    let mut archive = tar::Archive::new(gz);
    let entries = archive
        .entries()
        .map_err(|e| UpdateError::Archive(e.to_string()))?;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| UpdateError::Archive(e.to_string()))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .map_err(|e| UpdateError::Archive(e.to_string()))?;
        if path.file_name() == Some(OsStr::new(binary_name)) {
            let mut buf = Vec::new();
            entry
                .by_ref()
                .take(MAX_ARCHIVE_BYTES + 1)
                .read_to_end(&mut buf)
                .map_err(|e| UpdateError::Archive(e.to_string()))?;
            if buf.len() as u64 > MAX_ARCHIVE_BYTES {
                return Err(UpdateError::Archive(
                    "extracted binary exceeds maximum size limit".to_string(),
                ));
            }
            return Ok(buf);
        }
    }

    Err(UpdateError::Archive(format!(
        "binary '{binary_name}' not found inside tar.gz archive"
    )))
}

fn extract_from_zip(archive_bytes: &[u8], binary_name: &str) -> Result<Vec<u8>, UpdateError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive_bytes))
        .map_err(|e| UpdateError::Archive(e.to_string()))?;

    for idx in 0..archive.len() {
        let mut file = archive
            .by_index(idx)
            .map_err(|e| UpdateError::Archive(e.to_string()))?;
        if !file.is_file() {
            continue;
        }
        let Some(safe_path) = file.enclosed_name() else {
            continue;
        };
        if safe_path.file_name() == Some(OsStr::new(binary_name)) {
            let mut buf = Vec::new();
            let mut limited = (&mut file).take(MAX_ARCHIVE_BYTES + 1);
            io::Read::read_to_end(&mut limited, &mut buf)
                .map_err(|e| UpdateError::Archive(e.to_string()))?;
            if buf.len() as u64 > MAX_ARCHIVE_BYTES {
                return Err(UpdateError::Archive(
                    "extracted binary exceeds maximum size limit".to_string(),
                ));
            }
            return Ok(buf);
        }
    }

    Err(UpdateError::Archive(format!(
        "binary '{binary_name}' not found inside zip archive"
    )))
}

fn unique_temp_binary_path(binary_name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!(
        "calcy-update-{}-{}-{binary_name}",
        std::process::id(),
        nonce
    ))
}
