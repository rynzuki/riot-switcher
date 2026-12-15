//! A small record of the switch in progress, so a crash mid-switch can be
//! recognised and settled on the next start.

use crate::{fsx, riot::Game};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Journal {
    pub from: Option<String>,
    pub from_label: Option<String>,
    pub to: String,
    pub to_label: String,
    pub game: Option<Game>,
    pub step: u8,
    pub started_at: u64,
}

impl Journal {
    /// After a crash: nothing to decide when the live session is either the
    /// one the switch started from or the one it was going to. Only a missing
    /// or third account needs the user to choose.
    pub fn settled(&self, current: Option<&str>) -> bool {
        current == Some(self.to.as_str()) || current == self.from.as_deref()
    }
}

fn write(path: &Path, j: &Journal) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(j).map_err(io::Error::other)?;
    fsx::write_atomic(path, &json)
}

/// Records that a switch is starting. Replaces any earlier record.
pub fn begin(path: &Path, j: &Journal) -> io::Result<()> {
    write(path, j)
}

/// Moves the record to `step`. Best effort: a missed step only makes the
/// startup decision a little less informed, it never blocks the switch.
pub fn step(path: &Path, step: u8) {
    let Some(mut j) = load(path) else { return };
    j.step = step;
    if let Err(e) = write(path, &j) {
        log::warn!("Couldn't update the switch journal: {e}");
    }
}

/// Clears the record. Already gone is fine.
pub fn finish(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("Couldn't clear the switch journal: {e}"),
    }
}

/// The record left by a switch that didn't finish, if any. A damaged record
/// counts as none.
pub fn load(path: &Path) -> Option<Journal> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sandbox(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!(
            "riot-switcher-journal-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn journal() -> Journal {
        Journal {
            from: Some("a".into()),
            from_label: Some("Main".into()),
            to: "b".into(),
            to_label: "Alt".into(),
            game: Some(Game::Valorant),
            step: 0,
            started_at: 42,
        }
    }

    #[test]
    fn round_trip_steps_and_finish() {
        let dir = sandbox("round-trip");
        let path = dir.0.join("journal.json");
        assert_eq!(load(&path), None);

        begin(&path, &journal()).unwrap();
        assert_eq!(load(&path), Some(journal()));

        step(&path, 2);
        assert_eq!(load(&path).map(|j| j.step), Some(2));
        assert!(!dir.0.join("journal.json.tmp").exists());

        finish(&path);
        assert!(!path.exists());
        assert_eq!(load(&path), None);
        // Finishing twice, or stepping a finished journal, is harmless.
        finish(&path);
        step(&path, 3);
        assert!(!path.exists());
    }

    #[test]
    fn begin_replaces_and_damage_reads_as_none() {
        let dir = sandbox("damage");
        let path = dir.0.join("journal.json");
        begin(&path, &journal()).unwrap();
        let next = Journal {
            to: "c".into(),
            ..journal()
        };
        begin(&path, &next).unwrap();
        assert_eq!(load(&path), Some(next));

        fs::write(&path, "{\"to\":").unwrap();
        assert_eq!(load(&path), None);
    }

    #[test]
    fn settles_only_on_either_end_of_the_switch() {
        let j = journal();
        assert!(j.settled(Some("b")));
        assert!(j.settled(Some("a")));
        assert!(!j.settled(Some("c")));
        assert!(!j.settled(None));

        // From nobody: being back at nobody is the starting point.
        let fresh = Journal {
            from: None,
            from_label: None,
            ..journal()
        };
        assert!(fresh.settled(None));
        assert!(fresh.settled(Some("b")));
        assert!(!fresh.settled(Some("a")));
    }
}
