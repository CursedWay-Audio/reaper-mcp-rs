//! The media a saved project uses and how it addresses them (#244): will it open elsewhere?

use std::path::{Component, Path, PathBuf};

use serde_json::{json, Value};

use crate::rpp;

/// Every file the items of the project use, once, in the order of first use, with totals.
/// `folder` is the folder of the project file. `probe` says whether a file exists, or `None`
/// when it may not be looked at.
pub fn media(
    text: &str,
    folder: &Path,
    probe: &dyn Fn(&Path) -> Option<bool>,
) -> Result<Value, String> {
    let mut files: Vec<(String, usize)> = Vec::new();
    for item in rpp::item_files(text)? {
        for file in item {
            match files.iter_mut().find(|(known, _)| *known == file) {
                Some((_, items)) => *items += 1,
                None => files.push((file, 1)),
            }
        }
    }
    let folder = match folder.to_str() {
        Some(text) if is_absolute(text) => normalize(folder),
        // `song.rpp` alone has an empty parent: the working directory.
        _ => normalize(
            &std::path::absolute(Path::new(".").join(folder))
                .map_err(|error| format!("cannot resolve the project folder: {error}"))?,
        ),
    };
    let (mut relative, mut missing, mut outside, mut unchecked) = (0, 0, 0, 0);
    let entries: Vec<Value> = files
        .iter()
        .map(|(stored, items)| {
            let is_relative = !is_absolute(stored);
            let file = if is_relative {
                // A project saved on Windows separates with backslashes.
                normalize(&folder.join(stored.replace('\\', "/")))
            } else {
                normalize(Path::new(stored))
            };
            let exists = probe(&file);
            let is_outside = !inside(&file, &folder);
            relative += usize::from(is_relative);
            missing += usize::from(exists == Some(false));
            unchecked += usize::from(exists.is_none());
            outside += usize::from(is_outside);
            json!({"path": stored, "items": items, "relative": is_relative, "exists": exists,
                   "outside_project": is_outside})
        })
        .collect();
    Ok(json!({
        "totals": {"files": entries.len(), "relative": relative,
                   "absolute": entries.len() - relative, "missing": missing,
                   "outside_project": outside, "not_checked": unchecked},
        "files": entries,
    }))
}

/// Absolute on the system that wrote it: `/x`, `\\server\x` or `C:\x`.
fn is_absolute(path: &str) -> bool {
    path.starts_with(['/', '\\']) || path.as_bytes().get(1) == Some(&b':')
}

/// Whether `file` is under `folder`; Windows paths (a drive or a share) ignore case.
fn inside(file: &Path, folder: &Path) -> bool {
    let text = folder.to_string_lossy();
    if text.as_bytes().get(1) != Some(&b':') && !text.starts_with(r"\\") {
        return file.starts_with(folder);
    }
    let fold =
        |path: &Path| PathBuf::from(path.to_string_lossy().replace('\\', "/").to_lowercase());
    fold(file).starts_with(fold(folder))
}

/// The path with `.` and `..` resolved by name, without looking at the disk.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}
