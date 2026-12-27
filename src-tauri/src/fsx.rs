//! Folder replacement that never leaves the target half-written.

use crate::locks;
use std::{
    fs, io,
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn sibling(to: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    to.with_file_name(name)
}

/// Writes `bytes` to `path` so a crash or full disk never leaves a truncated
/// file: write `<file>.tmp`, flush it to disk, then rename it over `path`.
/// On failure the old file is untouched and the temp file is removed.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = sibling(path, ".tmp");
    if tmp.exists() {
        fs::remove_file(&tmp)?;
    }
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        io::Write::write_all(&mut f, bytes)?;
        f.sync_all()?;
        drop(f);
        rename_retry(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION: what
/// Windows returns while OneDrive, antivirus or Explorer briefly holds a file.
fn is_lock(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

/// Reads a text file, waiting up to about 2 s for a program that briefly holds
/// it. After that the error names the program.
pub fn read_retry(path: &Path) -> io::Result<String> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match fs::read_to_string(path) {
            Err(e) if is_lock(&e) && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(200));
            }
            result => return result.map_err(|e| explain(e, path.parent().unwrap_or(path))),
        }
    }
}

/// Rename used for every swap, so retrying through brief locks lives in one
/// place. Retries for about 2 s, but only on lock errors and only while `to`
/// doesn't exist: access denied onto an existing target is permanent, not a
/// scanner that will let go in a moment.
pub(crate) fn rename_retry(from: &Path, to: &Path) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut wait = Duration::from_millis(100);
    loop {
        match rename(from, to) {
            Err(e) if is_lock(&e) && !to.exists() && Instant::now() + wait <= deadline => {
                thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_millis(400));
            }
            result => return result,
        }
    }
}

#[cfg(not(test))]
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

#[cfg(test)]
thread_local! {
    /// Renames into this path fail, to simulate a put-back that can't happen.
    static FAIL_INTO: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    if FAIL_INTO.with(|f| f.borrow().as_deref() == Some(to)) {
        return Err(io::Error::other("injected rename failure"));
    }
    fs::rename(from, to)
}

/// Swaps a lock error's bare "access denied" for a sentence naming the program
/// holding a file under `dir`.
fn explain(e: io::Error, dir: &Path) -> io::Error {
    if is_lock(&e) {
        io::Error::new(e.kind(), locks::describe(dir))
    } else {
        e
    }
}

fn kept_in(old: &Path) -> io::Error {
    io::Error::other(format!(
        "the previous session couldn't be put back yet, but it is safe in {}. Switcher puts it back on the next start or switch.",
        old.display()
    ))
}

/// Copies a folder, leaving out the entries directly in it that `skip` names.
fn copy_dir_all(from: &Path, to: &Path, skip: &[&str]) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        if skip
            .iter()
            .any(|s| entry.file_name().eq_ignore_ascii_case(s))
        {
            continue;
        }
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &dest, &[])?;
        } else {
            fs::copy(entry.path(), &dest)?;
            // Flush the data before `replace_dir` renames it into place and
            // deletes the previous copy, so a power loss can't leave it empty.
            // A read-only file (attributes are copied) can't be opened to flush.
            if let Ok(f) = fs::OpenOptions::new().write(true).open(&dest) {
                f.sync_all()?;
            }
        }
    }
    Ok(())
}

/// Replaces `to` with a copy of `from` (or an empty folder when `from` is None):
///   0. finish any earlier interrupted swap, so a stranded `.swap-old` is put back
///      rather than deleted
///   1. copy into `<to>.swap-new`, without the top-level entries in `skip`, and
///      check `must_contain` arrived
///   2. rename `to` -> `<to>.swap-old`, then `<to>.swap-new` -> `to`
///   3. delete `<to>.swap-old`
///
/// Renames on one volume are atomic, and renaming a folder fails while another
/// process holds a file in it, so on any error `to` is left (or put back) as it
/// was. If even the put-back fails, `.swap-old` is kept and the error says so.
pub fn replace_dir(
    from: Option<&Path>,
    to: &Path,
    must_contain: Option<&str>,
    skip: &[&str],
) -> io::Result<()> {
    let tmp = sibling(to, ".swap-new");
    let old = sibling(to, ".swap-old");
    repair_interrupted(to);
    if old.exists() {
        if !to.exists() {
            return Err(kept_in(&old));
        }
        fs::remove_dir_all(&old)?;
    }
    if tmp.exists() {
        fs::remove_dir_all(&tmp)?;
    }

    fs::create_dir_all(&tmp)?;
    if let Some(from) = from.filter(|f| f.exists())
        && let Err(e) = copy_dir_all(from, &tmp, skip)
    {
        let _ = fs::remove_dir_all(&tmp);
        return Err(explain(e, from));
    }
    if let Some(file) = must_contain
        && !tmp.join(file).exists()
    {
        let _ = fs::remove_dir_all(&tmp);
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("copy check failed: {file} missing, nothing was changed"),
        ));
    }

    let had_old = to.exists();
    if had_old && let Err(e) = rename_retry(to, &old) {
        let _ = fs::remove_dir_all(&tmp);
        return Err(explain(e, to));
    }
    if let Err(e) = rename_retry(&tmp, to) {
        let e = explain(e, &tmp);
        let _ = fs::remove_dir_all(&tmp);
        if had_old && rename_retry(&old, to).is_err() {
            log::error!("put-back after a failed swap failed; kept .swap-old");
            return Err(kept_in(&old));
        }
        return Err(e);
    }
    if had_old {
        let _ = fs::remove_dir_all(&old);
    }
    Ok(())
}

/// If the app died between the two renames, put the old folder back.
/// `.swap-old` is only deleted once `to` exists: when `to` is missing it is the
/// only copy of the session, so a failed put-back keeps it for next time. When
/// both exist, `to` is the finished swap and wins.
pub fn repair_interrupted(to: &Path) {
    let tmp = sibling(to, ".swap-new");
    let old = sibling(to, ".swap-old");
    if !to.exists() && old.exists() {
        match rename_retry(&old, to) {
            Ok(()) => log::info!("put back a folder from an interrupted swap"),
            Err(e) => log::warn!("couldn't put back an interrupted swap yet: {}", e.kind()),
        }
    }
    if tmp.exists() {
        let _ = fs::remove_dir_all(&tmp);
    }
    if to.exists() && old.exists() {
        let _ = fs::remove_dir_all(&old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::windows::fs::OpenOptionsExt, path::PathBuf};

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

    fn lock(file: &Path) -> fs::File {
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(file)
            .unwrap()
    }

    #[test]
    fn swaps_contents_including_subfolders() {
        let (root, src, dst) = setup("swap");
        replace_dir(Some(&src), &dst, Some("s.yaml"), &[]).unwrap();
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "new");
        assert_eq!(
            fs::read_to_string(dst.join("Sessions").join("x")).unwrap(),
            "nested"
        );
        assert!(!sibling(&dst, ".swap-new").exists() && !sibling(&dst, ".swap-old").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn leaves_skipped_entries_out_at_the_top_only() {
        let (root, src, dst) = setup("skip");
        fs::create_dir_all(src.join("Cache").join("sessions")).unwrap();
        fs::write(src.join("Cache").join("sessions").join("y"), "deep").unwrap();
        // Skipped entries aren't even read, so a program using them is no problem.
        let held = lock(&src.join("Sessions").join("x"));
        replace_dir(Some(&src), &dst, Some("s.yaml"), &["sessions"]).unwrap();
        drop(held);
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "new");
        assert!(!dst.join("Sessions").exists());
        assert!(dst.join("Cache").join("sessions").join("y").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_file_in_use_at_the_source_is_explained() {
        let (root, src, dst) = setup("source-locked");
        let held = lock(&src.join("s.yaml"));
        let err = replace_dir(Some(&src), &dst, Some("s.yaml"), &[]).unwrap_err();
        drop(held);
        assert!(err.to_string().contains("session folder"), "{err}");
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "old");
        fs::remove_dir_all(root).unwrap();
    }

    /// Flushing opens each copy for writing; a read-only file must still copy.
    #[test]
    fn copies_read_only_files() {
        let (root, src, dst) = setup("read-only");
        let file = src.join("s.yaml");
        let mut perm = fs::metadata(&file).unwrap().permissions();
        perm.set_readonly(true);
        fs::set_permissions(&file, perm).unwrap();
        replace_dir(Some(&src), &dst, Some("s.yaml"), &[]).unwrap();
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "new");
        for f in [file, dst.join("s.yaml")] {
            let mut perm = fs::metadata(&f).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            fs::set_permissions(&f, perm).unwrap();
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_required_file_changes_nothing() {
        let (root, _, dst) = setup("missing");
        let empty = root.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(replace_dir(Some(&empty), &dst, Some("s.yaml"), &[]).is_err());
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "old");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn locked_file_changes_nothing() {
        let (root, src, dst) = setup("locked");
        let lock = lock(&dst.join("s.yaml"));
        let err = replace_dir(Some(&src), &dst, Some("s.yaml"), &[]).unwrap_err();
        drop(lock);
        assert!(err.to_string().contains("session folder"), "{err}");
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "old");
        assert!(!sibling(&dst, ".swap-new").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn swap_waits_out_a_brief_lock() {
        let (root, src, dst) = setup("brief-lock");
        let lock = lock(&dst.join("s.yaml"));
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(lock);
        });
        replace_dir(Some(&src), &dst, Some("s.yaml"), &[]).unwrap();
        release.join().unwrap();
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "new");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_retry_onto_an_existing_target() {
        let root = sandbox("no-retry");
        let (a, b) = (root.join("a"), root.join("b"));
        fs::write(&a, "a").unwrap();
        fs::create_dir_all(&b).unwrap();
        let started = Instant::now();
        assert!(rename_retry(&a, &b).is_err());
        assert!(started.elapsed() < Duration::from_millis(100));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_put_back_keeps_old_and_next_swap_restores_it() {
        let (root, src, dst) = setup("put-back");
        let old = sibling(&dst, ".swap-old");
        FAIL_INTO.with(|f| *f.borrow_mut() = Some(dst.clone()));
        let err = replace_dir(Some(&src), &dst, Some("s.yaml"), &[]).unwrap_err();
        FAIL_INTO.with(|f| *f.borrow_mut() = None);
        assert!(err.to_string().contains("safe in"), "{err}");
        assert!(!dst.exists());
        assert_eq!(fs::read_to_string(old.join("s.yaml")).unwrap(), "old");

        // A swap that then fails its copy check still restores the old folder first.
        let empty = root.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(replace_dir(Some(&empty), &dst, Some("s.yaml"), &[]).is_err());
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "old");
        assert!(!old.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repair_keeps_old_while_it_cannot_be_put_back() {
        let (root, _, dst) = setup("repair-keep");
        let old = sibling(&dst, ".swap-old");
        fs::rename(&dst, &old).unwrap();
        FAIL_INTO.with(|f| *f.borrow_mut() = Some(dst.clone()));
        repair_interrupted(&dst);
        FAIL_INTO.with(|f| *f.borrow_mut() = None);
        assert!(!dst.exists());
        assert_eq!(fs::read_to_string(old.join("s.yaml")).unwrap(), "old");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repair_prefers_the_finished_swap() {
        let (root, src, dst) = setup("repair-both");
        let old = sibling(&dst, ".swap-old");
        fs::rename(&src, &old).unwrap();
        repair_interrupted(&dst);
        assert_eq!(fs::read_to_string(dst.join("s.yaml")).unwrap(), "old");
        assert!(!old.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn empty_source_clears_folder() {
        let (root, _, dst) = setup("clear");
        replace_dir(None, &dst, None, &[]).unwrap();
        assert!(dst.exists() && fs::read_dir(&dst).unwrap().next().is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn write_atomic_replaces_file_and_cleans_up() {
        let root = sandbox("atomic");
        let file = root.join("meta.json");
        fs::write(&file, "old").unwrap();
        fs::write(sibling(&file, ".tmp"), "stale").unwrap();
        write_atomic(&file, b"new").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert!(!sibling(&file, ".tmp").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn write_atomic_failure_keeps_old_file() {
        let root = sandbox("atomic-fail");
        // A folder in the way of the rename makes the final step fail.
        let target = root.join("meta.json");
        fs::create_dir_all(target.join("blocker")).unwrap();
        assert!(write_atomic(&target, b"new").is_err());
        assert!(target.join("blocker").exists());
        assert!(!sibling(&target, ".tmp").exists());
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
