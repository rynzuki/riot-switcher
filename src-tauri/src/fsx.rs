//! Folder replacement that never leaves the target half-written.

use std::{fs, io, path::Path};

fn sibling(to: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    to.with_file_name(name)
}

pub fn copy_dir_all(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// Replaces `to` with a copy of `from` (or an empty folder when `from` is None):
///   1. copy into `<to>.swap-new` and check `must_contain` arrived
///   2. rename `to` -> `<to>.swap-old`, then `<to>.swap-new` -> `to`
///   3. delete `<to>.swap-old`
/// Renames on one volume are atomic, and renaming a folder fails while another
/// process holds a file in it, so on any error `to` is left (or put back) as it was.
pub fn replace_dir(from: Option<&Path>, to: &Path, must_contain: Option<&str>) -> io::Result<()> {
    let tmp = sibling(to, ".swap-new");
    let old = sibling(to, ".swap-old");
    for d in [&tmp, &old] {
        if d.exists() {
            fs::remove_dir_all(d)?;
        }
    }

    fs::create_dir_all(&tmp)?;
    if let Some(from) = from.filter(|f| f.exists()) {
        if let Err(e) = copy_dir_all(from, &tmp) {
            let _ = fs::remove_dir_all(&tmp);
            return Err(e);
        }
    }
    if let Some(file) = must_contain {
        if !tmp.join(file).exists() {
            let _ = fs::remove_dir_all(&tmp);
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("copy check failed: {file} missing, nothing was changed"),
            ));
        }
    }

    let had_old = to.exists();
    if had_old {
        if let Err(e) = fs::rename(to, &old) {
            let _ = fs::remove_dir_all(&tmp);
            return Err(e);
        }
    }
    if let Err(e) = fs::rename(&tmp, to) {
        if had_old {
            let _ = fs::rename(&old, to);
        }
        return Err(e);
    }
    if had_old {
        let _ = fs::remove_dir_all(&old);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sandbox(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("riot-switcher-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = sandbox(name);
        let (src, dst) = (root.join("src"), root.join("dst"));
        fs::create_dir_all(src.join("Sessions")).unwrap();
        fs::write(src.join("s.yaml"), "new").unwrap();
        fs::write(src.join("Sessions").join("x"), "nested").unwrap();
        fs::create_dir_all(&dst).unwrap();
        fs::write(dst.join("s.yaml"), "old").unwrap();
        (root, src, dst)
    }

    #[test]
    fn swaps_contents_including_subfolders() {
        let (root, src, dst) = setup("swap");
        replace_dir(Some(&src), &dst, Some("s.yaml")).unwrap();
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "new");
        assert_eq!(
            fs::read_to_string(dst.join("Sessions").join("x")).unwrap(),
            "nested"
        );
        assert!(!sibling(&dst, ".swap-new").exists() && !sibling(&dst, ".swap-old").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_required_file_changes_nothing() {
        let (root, _, dst) = setup("missing");
        let empty = root.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(replace_dir(Some(&empty), &dst, Some("s.yaml")).is_err());
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "old");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn locked_file_changes_nothing() {
        use std::os::windows::fs::OpenOptionsExt;
        let (root, src, dst) = setup("locked");
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(dst.join("s.yaml"))
            .unwrap();
        assert!(replace_dir(Some(&src), &dst, Some("s.yaml")).is_err());
        drop(lock);
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "old");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn empty_source_clears_folder() {
        let (root, _, dst) = setup("clear");
        replace_dir(None, &dst, None).unwrap();
        assert!(dst.exists() && fs::read_dir(&dst).unwrap().next().is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repairs_interrupted_swap() {
        let (root, _, dst) = setup("repair");
        fs::rename(&dst, sibling(&dst, ".swap-old")).unwrap();
        repair_interrupted(&dst);
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "old");
        fs::remove_dir_all(root).unwrap();
    }
}

/// If the app died between the two renames, put the old folder back.
pub fn repair_interrupted(to: &Path) {
    let tmp = sibling(to, ".swap-new");
    let old = sibling(to, ".swap-old");
    if !to.exists() && old.exists() {
        let _ = fs::rename(&old, to);
    }
    for d in [tmp, old] {
        if d.exists() {
            let _ = fs::remove_dir_all(d);
        }
    }
}
