use super::*;
use std::collections::HashSet;

/// Extract exactly the one executable. Never unpack arbitrary paths or data files.
pub fn windows(
    bytes: &[u8],
    destination: &Path,
    expected_version: &str,
) -> Result<PathBuf, String> {
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "更新ZIPを読み取れません")?;
    if archive.len() != 2 {
        return Err("更新ZIPの内容が不正です".into());
    }
    let mut names = HashSet::new();
    for i in 0..archive.len() {
        let file = archive
            .by_index(i)
            .map_err(|_| "更新ZIPの内容を確認できません")?;
        if !names.insert(file.name().to_owned())
            || !matches!(file.name(), "Quantum Check.exe" | "update.json")
            || file.is_dir()
            || file
                .unix_mode()
                .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o100000))
        {
            return Err("更新ZIPに許可されていない項目があります".into());
        }
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Metadata {
        version: String,
        target: String,
    }
    let mut metadata = Vec::new();
    archive
        .by_name("update.json")
        .map_err(|_| "更新メタデータがありません")?
        .take(4097)
        .read_to_end(&mut metadata)
        .map_err(|_| "更新メタデータを読み取れません")?;
    if metadata.len() > 4096 {
        return Err("更新メタデータが大きすぎます".into());
    }
    let metadata: Metadata =
        serde_json::from_slice(&metadata).map_err(|_| "更新メタデータが不正です")?;
    if metadata.target != "windows-x86_64"
        || version(&metadata.version)? != version(expected_version)?
    {
        return Err("更新ZIPのOSまたはバージョンが一致しません".into());
    }
    let mut exe = archive
        .by_name("Quantum Check.exe")
        .map_err(|_| "更新EXEがありません")?;
    if exe.size() < 64 || exe.size() > MAX_UNPACKED {
        return Err("更新EXEのサイズが不正です".into());
    }
    let target = destination.join("new.exe");
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|_| "更新EXEを保存できません")?;
    let size = std::io::copy(&mut exe.by_ref().take(MAX_UNPACKED + 1), &mut output)
        .map_err(|_| "更新EXEを展開できません")?;
    if size > MAX_UNPACKED {
        return Err("更新EXEが大きすぎます".into());
    }
    output.sync_all().map_err(|_| "更新EXEを保存できません")?;
    let header =
        read_bounded(&target, MAX_UNPACKED as usize).map_err(|_| "更新EXEを確認できません")?;
    if !header.starts_with(b"MZ") {
        return Err("更新EXEの形式が不正です".into());
    }
    Ok(target)
}

/// A Tauri app contains only regular files and directories. Reject links and traversal.
pub fn macos(bytes: &[u8], destination: &Path) -> Result<PathBuf, String> {
    let decoder = flate2::read::GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);
    archive.set_mask(0o6000);
    let mut seen = HashSet::new();
    let mut total = 0u64;
    for item in archive.entries().map_err(|_| "更新アーカイブが不正です")? {
        let mut item = item.map_err(|_| "更新アーカイブを読み取れません")?;
        let path = item
            .path()
            .map_err(|_| "更新内のパスが不正です")?
            .into_owned();
        if !safe_relative(&path)
            || path
                .components()
                .next()
                .and_then(|c| c.as_os_str().to_str())
                != Some("Quantum Check.app")
            || !seen.insert(path.clone())
            || seen.len() > 4096
        {
            return Err("更新内に許可されていないパスがあります".into());
        }
        let kind = item.header().entry_type();
        if !kind.is_file() && !kind.is_dir() {
            return Err("更新内のリンクや特殊ファイルは利用できません".into());
        }
        total = total
            .checked_add(item.size())
            .ok_or("更新内容が大きすぎます")?;
        if total > MAX_UNPACKED {
            return Err("更新内容が大きすぎます".into());
        }
        if !item
            .unpack_in(destination)
            .map_err(|_| "更新を展開できません")?
        {
            return Err("更新先が範囲外です".into());
        }
    }
    let app = destination.join("Quantum Check.app");
    if !app.join("Contents/Info.plist").is_file()
        || !app.join("Contents/MacOS/quantum-check").is_file()
    {
        return Err("更新アプリの構成が不正です".into());
    }
    Ok(app)
}
