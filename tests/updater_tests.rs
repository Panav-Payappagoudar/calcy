use calcy::updater::{
    ArchiveFormat, PlatformTarget, UpdateError, UpdateOptions, UpdateOutcome,
    extract_binary_to_temp, parse_sha256_manifest, run_update_for_target, sha256_hex,
};
use flate2::Compression;
use flate2::write::GzEncoder;
use std::collections::HashMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_calcy")
}

fn build_zip_bytes(entry_name: &str, payload: &[u8]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file(entry_name, opts).unwrap();
        writer.write_all(payload).unwrap();
        writer.finish().unwrap();
    }
    buf.into_inner()
}

fn build_tar_gz_bytes(entry_name: &str, payload: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    {
        let mut tar = tar::Builder::new(&mut encoder);
        let mut header = tar::Header::new_gnu();
        header.set_size(payload.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append_data(&mut header, entry_name, Cursor::new(payload))
            .unwrap();
        tar.finish().unwrap();
    }
    encoder.finish().unwrap()
}

fn spawn_mock_server(
    routes: HashMap<String, (u16, &'static str, Vec<u8>)>,
) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let routes = Arc::new(routes);
    let handle = thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut req_buf = [0u8; 4096];
            let n = stream.read(&mut req_buf).unwrap_or(0);
            if n == 0 {
                continue;
            }
            let req = String::from_utf8_lossy(&req_buf[..n]);
            let path = req
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .unwrap_or("/");

            let (status, content_type, body) = routes.get(path).cloned().unwrap_or_else(|| {
                (
                    404,
                    "application/json",
                    br#"{"message":"Not Found"}"#.to_vec(),
                )
            });
            let reason = match status {
                200 => "OK",
                404 => "Not Found",
                _ => "Error",
            };
            let header = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&body);
            let _ = stream.flush();
            if path == "/__shutdown" {
                break;
            }
        }
    });
    (format!("http://{addr}"), handle)
}

#[test]
fn parses_sha256_manifest_formats() {
    let hash = "a".repeat(64);
    let gnu = format!("{hash}  calcy-v2.0.1-x86_64-unknown-linux-gnu.tar.gz\n");
    assert_eq!(
        parse_sha256_manifest(&gnu, "calcy-v2.0.1-x86_64-unknown-linux-gnu.tar.gz"),
        Some(hash.clone())
    );

    let win = format!(
        "{} *calcy-v2.0.1-x86_64-pc-windows-msvc.zip\n",
        hash.to_uppercase()
    );
    assert_eq!(
        parse_sha256_manifest(&win, "calcy-v2.0.1-x86_64-pc-windows-msvc.zip"),
        Some(hash)
    );
}

#[test]
fn extracts_binary_from_zip_and_tar_gz_archives() {
    let payload = b"dummy-calcy-binary";

    let zip_bytes = build_zip_bytes("calcy.exe", payload);
    let win_target = PlatformTarget {
        triple: "x86_64-pc-windows-msvc",
        archive: ArchiveFormat::Zip,
        binary_name: "calcy.exe",
    };
    let extracted_win = extract_binary_to_temp(&zip_bytes, win_target).unwrap();
    assert_eq!(fs::read(&extracted_win).unwrap(), payload);
    let _ = fs::remove_file(extracted_win);

    let tgz_bytes = build_tar_gz_bytes("calcy-v2.0.1-x86_64-unknown-linux-gnu/calcy", payload);
    let linux_target = PlatformTarget {
        triple: "x86_64-unknown-linux-gnu",
        archive: ArchiveFormat::TarGz,
        binary_name: "calcy",
    };
    let extracted_linux = extract_binary_to_temp(&tgz_bytes, linux_target).unwrap();
    assert_eq!(fs::read(&extracted_linux).unwrap(), payload);
    let _ = fs::remove_file(extracted_linux);
}

#[test]
fn updater_handles_check_download_sha256_verification_and_404() {
    let target = PlatformTarget {
        triple: "x86_64-pc-windows-msvc",
        archive: ArchiveFormat::Zip,
        binary_name: "calcy.exe",
    };
    let asset_name = "calcy-v2.1.0-x86_64-pc-windows-msvc.zip";
    let zip_bytes = build_zip_bytes("calcy.exe", b"new-binary-v2.1.0");
    let valid_sha = sha256_hex(&zip_bytes);
    let sums = format!("{valid_sha}  {asset_name}\n").into_bytes();

    let mut routes = HashMap::new();
    let placeholder_base = "http://127.0.0.1";
    let _ = placeholder_base;

    // Spin up listener first so release JSON embeds exact download URLs.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let _ = addr;

    let (base_url, _handle) = {
        let mut r = HashMap::new();
        r.insert("/health".to_string(), (200, "text/plain", b"ok".to_vec()));
        spawn_mock_server(r)
    };
    drop(base_url);

    // Build mock server with dynamic self-referential URLs using `OnceLock` via second server helper.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");

    let release_json = format!(
        r#"{{"tag_name":"v2.1.0","assets":[{{"name":"{asset_name}","browser_download_url":"{base}/dl/{asset_name}"}},{{"name":"SHA256SUMS.txt","browser_download_url":"{base}/dl/SHA256SUMS.txt"}}]}}"#
    );
    let bad_sums = format!("{}  {asset_name}\n", "0".repeat(64)).into_bytes();

    routes.insert(
        "/repos/Panav-Payappagoudar/calcy/releases/latest".to_string(),
        (200, "application/json", release_json.into_bytes()),
    );
    routes.insert(
        format!("/dl/{asset_name}"),
        (200, "application/octet-stream", zip_bytes),
    );
    routes.insert("/dl/SHA256SUMS.txt".to_string(), (200, "text/plain", sums));
    routes.insert(
        "/bad/repos/Panav-Payappagoudar/calcy/releases/latest".to_string(),
        (
            200,
            "application/json",
            format!(
                r#"{{"tag_name":"v2.1.0","assets":[{{"name":"{asset_name}","browser_download_url":"{base}/dl/{asset_name}"}},{{"name":"SHA256SUMS.txt","browser_download_url":"{base}/bad/SHA256SUMS.txt"}}]}}"#
            )
            .into_bytes(),
        ),
    );
    routes.insert(
        "/bad/SHA256SUMS.txt".to_string(),
        (200, "text/plain", bad_sums),
    );

    let routes = Arc::new(routes);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut req_buf = [0u8; 4096];
            let n = stream.read(&mut req_buf).unwrap_or(0);
            if n == 0 {
                continue;
            }
            let req = String::from_utf8_lossy(&req_buf[..n]);
            let path = req
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .unwrap_or("/");
            let (status, content_type, body) = routes.get(path).cloned().unwrap_or((
                404,
                "application/json",
                br#"{"message":"Not Found"}"#.to_vec(),
            ));
            let reason = if status == 200 { "OK" } else { "Not Found" };
            let header = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&body);
            let _ = stream.flush();
        }
    });

    // Already up to date when running v2.1.0
    let up_to_date = run_update_for_target(
        &UpdateOptions {
            check_only: false,
            force: false,
            target_tag: None,
            api_base_url: Some(base.clone()),
        },
        target,
        "2.1.0",
        Path::new("calcy.exe"),
        false,
    )
    .unwrap();
    assert_eq!(
        up_to_date,
        UpdateOutcome::AlreadyUpToDate {
            current: "2.1.0".into(),
            latest: "2.1.0".into(),
        }
    );

    // Check-only detects newer release
    let check = run_update_for_target(
        &UpdateOptions {
            check_only: true,
            force: false,
            target_tag: None,
            api_base_url: Some(base.clone()),
        },
        target,
        "2.0.0",
        Path::new("calcy.exe"),
        false,
    )
    .unwrap();
    assert_eq!(
        check,
        UpdateOutcome::UpdateAvailable {
            current: "2.0.0".into(),
            latest: "2.1.0".into(),
        }
    );

    // Full download, SHA-256 verification, and archive extraction succeed
    let updated = run_update_for_target(
        &UpdateOptions {
            check_only: false,
            force: false,
            target_tag: None,
            api_base_url: Some(base.clone()),
        },
        target,
        "2.0.0",
        Path::new("calcy.exe"),
        false,
    )
    .unwrap();
    assert_eq!(
        updated,
        UpdateOutcome::Updated {
            previous: "2.0.0".into(),
            current: "2.1.0".into(),
            asset: asset_name.into(),
        }
    );

    // Tampered SHA-256 is rejected
    let mismatch = run_update_for_target(
        &UpdateOptions {
            check_only: false,
            force: false,
            target_tag: None,
            api_base_url: Some(format!("{base}/bad")),
        },
        target,
        "2.0.0",
        Path::new("calcy.exe"),
        false,
    )
    .unwrap_err();
    assert!(matches!(mismatch, UpdateError::ChecksumMismatch { .. }));

    // 404 yields helpful NoReleasesPublished error
    let missing = run_update_for_target(
        &UpdateOptions {
            check_only: false,
            force: false,
            target_tag: None,
            api_base_url: Some(format!("{base}/none")),
        },
        target,
        "2.0.0",
        Path::new("calcy.exe"),
        false,
    )
    .unwrap_err();
    assert!(matches!(missing, UpdateError::NoReleasesPublished { .. }));

    // Real binary CLI `calcy update --check` with CALCY_UPDATE_API_URL works and preserves normal math args
    let cli_check = Command::new(bin_path())
        .args(["update", "--check"])
        .env("CALCY_UPDATE_API_URL", &base)
        .output()
        .unwrap();
    assert_eq!(cli_check.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&cli_check.stdout).contains("Update available"));

    let math_args = Command::new(bin_path())
        .args(["--no-config", "2", "+", "3"])
        .output()
        .unwrap();
    assert_eq!(math_args.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&math_args.stdout).trim(), "5");
}
