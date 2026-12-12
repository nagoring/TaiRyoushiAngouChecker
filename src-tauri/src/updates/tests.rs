use super::*;
use std::{io::Cursor, process::Command};

pub(super) fn sign(dir: &Path, data: &[u8], signed_version: &str) -> (String, String) {
    let cli =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../node_modules/@tauri-apps/cli/tauri.js");
    let key = dir.join("test.key");
    let package = dir.join("signed-package");
    std::fs::write(&package, data).unwrap();
    if !key.exists() {
        let result = Command::new("node")
            .arg(&cli)
            .args(["signer", "generate", "--ci", "-p", "", "-w"])
            .arg(&key)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "Test key generation failed (secret output suppressed)"
        );
    }
    let result = Command::new("node")
        .arg(&cli)
        .args(["signer", "sign", "-p", "", "-f"])
        .arg(&key)
        .args(["--app-version", signed_version])
        .arg(&package)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Test signing failed (secret output suppressed)"
    );
    (
        std::fs::read_to_string(dir.join("test.key.pub")).unwrap(),
        std::fs::read_to_string(dir.join("signed-package.sig")).unwrap(),
    )
}
pub(super) fn windows_zip(exe: &[u8], version: &str) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    writer.start_file("Quantum Check.exe", options).unwrap();
    writer.write_all(exe).unwrap();
    writer.start_file("update.json", options).unwrap();
    writer
        .write_all(
            serde_json::json!({"version":version,"target":"windows-x86_64"})
                .to_string()
                .as_bytes(),
        )
        .unwrap();
    writer.finish().unwrap().into_inner()
}
#[test]
fn signatures_bind_content_and_version() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = b"signed offline update fixture";
    let (key, signature) = sign(dir.path(), bytes, "1.0.0");
    verify(bytes, &signature, "1.0.0", &key).unwrap();
    assert!(verify(b"tampered", &signature, "1.0.0", &key).is_err());
    assert!(verify(bytes, &signature, "2.0.0", &key).is_err());
    assert!(verify(bytes, "invalid", "1.0.0", &key).is_err());
    assert!(verify(bytes, &signature, "1.0.0", PUBLIC_KEY).is_err());
}
#[test]
fn manifest_refuses_downgrades_and_arbitrary_downloads() {
    let asset = |url| {
        serde_json::json!({"version":"1.0.0","notes":"fixture","platforms":{"windows-x86_64":{"url":url,"signature":"fixture"}}}).to_string().into_bytes()
    };
    let expected = "https://github.com/nagoring/TaiRyoushiAngouChecker/releases/download/v1.0.0/Quantum.Check_1.0.0_windows-x64-update.zip";
    assert!(select(&asset(expected), "0.1.4", "windows-x86_64")
        .unwrap()
        .is_some());
    assert!(select(&asset(expected), "1.0.0", "windows-x86_64")
        .unwrap()
        .is_none());
    assert!(select(&asset(expected), "2.0.0", "windows-x86_64")
        .unwrap()
        .is_none());
    for url in [
        "http://github.com/file",
        "https://evil.example/update.zip",
        "https://github.com/other/repository/update.zip",
    ] {
        assert!(select(&asset(url), "0.1.4", "windows-x86_64").is_err());
    }
    assert!(select(b"{}", "0.1.4", "windows-x86_64").is_err());
    assert!(version("1.0.0-beta").is_err());
}
#[test]
fn windows_archive_is_bounded_and_does_not_touch_data() {
    let dir = tempfile::tempdir().unwrap();
    let exe = [b"MZ".as_slice(), &[0; 128]].concat();
    let zip = windows_zip(&exe, "1.0.0");
    assert!(package::windows(&zip, dir.path(), "2.0.0").is_err());
    assert!(dir.path().read_dir().unwrap().next().is_none());
    let output = package::windows(&zip, dir.path(), "1.0.0").unwrap();
    assert_eq!(std::fs::read(output).unwrap(), exe);
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    for name in ["../escape.exe", "/escape.exe", "data/settings.json"] {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&exe).unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        assert!(package::windows(&bytes, dir.path(), "1.0.0").is_err());
    }
}
#[test]
fn invalid_paths_and_links_are_rejected() {
    for name in [
        "../foo", "foo/bar", "foo\\bar", "C:foo", "..", "foo.", "foo ",
    ] {
        assert!(!basename(name));
    }
    for name in ["../escape", "/escape", "Quantum Check.app/../../escape"] {
        assert!(!safe_relative(Path::new(name)));
    }
    #[cfg(unix)]
    {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("linked")).unwrap();
        assert!(ordinary(&dir.path().join("linked")).is_err());
    }
}
#[test]
fn failed_replacement_keeps_original() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("app");
    let staged = dir.path().join("stage/new");
    let backup = dir.path().join("stage/backup");
    std::fs::write(&target, b"original").unwrap();
    std::fs::create_dir(dir.path().join("stage")).unwrap();
    std::fs::write(&staged, b"new").unwrap();
    // A source nested inside the target cannot replace its own parent.
    let parent = dir.path().join("directory");
    std::fs::create_dir(&parent).unwrap();
    let child = parent.join("child");
    std::fs::create_dir(&child).unwrap();
    assert!(transaction::replace(&parent, &child, &dir.path().join("backup-dir")).is_err());
    assert!(parent.join("child").is_dir());
    assert!(!dir.path().join("backup-dir").exists());
    transaction::replace(&target, &staged, &backup).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"new");
    assert_eq!(std::fs::read(&backup).unwrap(), b"original");
}

#[test]
fn mac_archive_refuses_links_and_parent_paths() {
    for link in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut archive = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        header.set_mode(0o644);
        if link {
            header.set_path("Quantum Check.app/Contents/link").unwrap();
            header.set_entry_type(tar::EntryType::Symlink);
            header.set_link_name("/outside").unwrap();
            header.set_size(0);
            header.set_cksum();
            archive.append(&header, std::io::empty()).unwrap();
        } else {
            header.set_entry_type(tar::EntryType::Regular);
            header.set_size(1);
            header.as_mut_bytes()[..9].copy_from_slice(b"../escape");
            header.set_cksum();
            archive.append(&header, &b"x"[..]).unwrap();
        }
        let bytes = archive.into_inner().unwrap().finish().unwrap();
        assert!(package::macos(&bytes, dir.path()).is_err());
        assert!(dir.path().read_dir().unwrap().next().is_none());
    }
}
