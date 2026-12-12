//! Signed, consent-based updates. No installers, registry writes or elevation.
use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

pub mod package;
#[cfg(feature = "desktop")]
pub mod runtime;
pub mod transaction;
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const ENDPOINT: &str =
    "https://github.com/nagoring/TaiRyoushiAngouChecker/releases/latest/download/latest.json";
pub const PUBLIC_KEY: &str = include_str!("../../updater.pub");
pub const MAX_PACKAGE: usize = 32 * 1024 * 1024;
pub const MAX_UNPACKED: u64 = 128 * 1024 * 1024;
pub const REPOSITORY: &str = "/nagoring/TaiRyoushiAngouChecker/releases/";

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub url: String,
    pub signature: String,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub pub_date: Option<String>,
    pub platforms: std::collections::BTreeMap<String, Asset>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    pub check_on_startup: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub check_on_startup: bool,
    pub last_result: Option<&'static str>,
}
#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub version: String,
    pub current_version: String,
    pub notes: String,
}
#[derive(Clone)]
pub struct Pending {
    pub info: Info,
    pub asset: Asset,
}

pub fn platform() -> &'static str {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        return "windows-x86_64";
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        return "darwin-aarch64";
    }
    #[allow(unreachable_code)]
    "unsupported"
}
pub fn version(value: &str) -> Result<Version, String> {
    let v = Version::parse(value).map_err(|_| "更新バージョンの形式が不正です")?;
    if !v.pre.is_empty() || !v.build.is_empty() {
        return Err("正式版以外の更新は受け付けません".into());
    }
    Ok(v)
}
pub fn select(bytes: &[u8], current: &str, target: &str) -> Result<Option<Pending>, String> {
    if bytes.len() > 128 * 1024 {
        return Err("更新情報が大きすぎます".into());
    }
    let manifest: Manifest =
        serde_json::from_slice(bytes).map_err(|_| "更新情報の形式を確認できません")?;
    let next = version(&manifest.version)?;
    if next <= version(current)? {
        return Ok(None);
    }
    let asset = manifest
        .platforms
        .get(target)
        .ok_or("このOS向けの更新ファイルがありません")?
        .clone();
    let suffix = match target {
        "windows-x86_64" => "windows-x64-update.zip",
        "darwin-aarch64" => "aarch64.app.tar.gz",
        _ => return Err("このOSの自動更新は対象外です".into()),
    };
    let expected =
        format!("https://github.com{REPOSITORY}download/v{next}/Quantum.Check_{next}_{suffix}");
    if asset.url != expected || asset.signature.len() > 4096 || manifest.notes.len() > 8192 {
        return Err("更新の配布先または署名情報が不正です".into());
    }
    Ok(Some(Pending {
        info: Info {
            version: next.to_string(),
            current_version: current.into(),
            notes: manifest.notes,
        },
        asset,
    }))
}
pub fn verify(data: &[u8], signature: &str, expected: &str, key: &str) -> Result<(), String> {
    if data.is_empty() || data.len() > MAX_PACKAGE {
        return Err("更新ファイルのサイズが不正です".into());
    }
    let decode = |text: &str| -> Result<String, String> {
        let bytes = STANDARD
            .decode(text.trim())
            .map_err(|_| "更新署名の形式が不正です")?;
        String::from_utf8(bytes).map_err(|_| "更新署名の形式が不正です".into())
    };
    let public = PublicKey::decode(&decode(key)?).map_err(|_| "更新公開鍵が不正です")?;
    let signature = Signature::decode(&decode(signature)?).map_err(|_| "更新署名が不正です")?;
    public
        .verify(data, &signature, true)
        .map_err(|_| "更新ファイルの署名が一致しません。更新を中止しました")?;
    let signed: Vec<_> = signature
        .trusted_comment()
        .split('\t')
        .filter_map(|s| s.strip_prefix("version:"))
        .collect();
    if signed.len() != 1 || version(signed[0])? != version(expected)? {
        return Err("署名されたバージョンが更新情報と一致しません".into());
    }
    Ok(())
}
pub fn ordinary(path: &Path) -> io::Result<std::fs::Metadata> {
    let meta = std::fs::symlink_metadata(path)?;
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let linked = meta.file_type().is_symlink();
    if linked {
        return Err(io::Error::other("Linked update path refused"));
    }
    Ok(meta)
}
pub fn basename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':', '\0'])
        && name != "."
        && name != ".."
        && !name.ends_with([' ', '.'])
}
pub fn read_bounded(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    let meta = ordinary(path)?;
    if !meta.is_file() || meta.len() > max as u64 {
        return Err(io::Error::other("Invalid update file size"));
    }
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(max as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > max {
        return Err(io::Error::other("Update file too large"));
    }
    Ok(data)
}
pub fn write_new(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(data)?;
    file.sync_all()
}
pub fn safe_relative(path: &Path) -> bool {
    path.components().all(|p| matches!(p, Component::Normal(_))) && path.components().count() <= 32
}
pub fn preference_path() -> Result<PathBuf, String> {
    #[cfg(windows)]
    let root = crate::portable::prepare().map_err(|_| "dataフォルダを利用できません")?;
    #[cfg(not(windows))]
    let root = {
        let home = std::env::var_os("HOME").ok_or("設定の保存先を確認できません")?;
        let root = PathBuf::from(home).join("Library/Application Support/app.nago.quantumcheck");
        std::fs::create_dir_all(&root).map_err(|_| "設定フォルダを作成できません")?;
        root
    };
    ordinary(&root).map_err(|_| "設定フォルダのリンクは利用できません")?;
    Ok(root.join("updates.json"))
}
pub fn preferences() -> Result<Preferences, String> {
    let path = preference_path()?;
    match read_bounded(&path, 4096) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| "更新設定を読み取れません。自動確認は行いません".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Preferences {
            check_on_startup: false,
        }),
        Err(_) => Err("更新設定を読み取れません。自動確認は行いません".into()),
    }
}
pub fn save_preferences(value: bool) -> Result<(), String> {
    let path = preference_path()?;
    if path.exists() {
        ordinary(&path).map_err(|_| "設定ファイルのリンクは利用できません")?;
    }
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap())
        .map_err(|_| "更新設定を保存できません")?;
    serde_json::to_writer(
        &mut temp,
        &Preferences {
            check_on_startup: value,
        },
    )
    .map_err(|_| "更新設定を保存できません")?;
    temp.as_file()
        .sync_all()
        .map_err(|_| "更新設定を保存できません")?;
    temp.persist(path).map_err(|_| "更新設定を保存できません")?;
    Ok(())
}

#[cfg(test)]
mod tests;
