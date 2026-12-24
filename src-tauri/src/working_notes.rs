//! Working notes: files the model writes to the workspace folder only to help
//! itself with a task (a plan, a spec), which the user did not ask for.
//!
//! The user is told which files a reply wrote, and can remove its working
//! notes in one step once they are happy with the result. Removal goes by a
//! record kept here when the note was written, never by a path from the
//! interface: nothing the window can call names a location on disk. The
//! record holds what was written, so a note the user has changed since is
//! kept, and the workspace folder it was written to, so a note in a folder
//! the app no longer has is never touched.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Records kept at most; the oldest go first. A record is a few hundred bytes.
const MAX_RECORDS: usize = 500;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Note {
    /// The workspace folder, resolved, when the note was written.
    pub root: String,
    /// The note's path inside it.
    pub path: String,
    /// SHA-256 of what was written.
    pub sha256: String,
    /// When, in seconds since 1970, to drop the oldest first.
    pub written: u64,
}

/// What can be done with a recorded note now.
#[derive(Debug, PartialEq)]
pub enum State {
    /// Still exactly as written, at this location.
    Ready(PathBuf),
    /// Not there any more: nothing to do.
    Gone,
    /// Changed since it was written, or not a plain file: kept.
    Changed,
    /// Written to a workspace folder the app no longer uses: kept.
    Elsewhere,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn registry_file<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<PathBuf, String> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("working-notes.json"))
}

/// The records, or none if the file is missing or unreadable: a lost record
/// only means a note stays where it is, which is the safe way to fail.
pub fn load(file: &Path) -> BTreeMap<String, Note> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(file: &Path, notes: &BTreeMap<String, Note>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(notes).map_err(|e| e.to_string())?;
    crate::write_atomic(file, &text)
}

/// Keep a record of a working note just written, and return its id.
pub fn record_in(file: &Path, root: &Path, rel: &str, bytes: &[u8]) -> Result<String, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let written = now();
    let sha256 = digest(bytes);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let id = hex(&Sha256::digest(format!("{}\n{rel}\n{sha256}\n{nanos}", root.display()))[..16]);
    let mut notes = load(file);
    // The same file written again replaces its record rather than adding one.
    let root_text = root.to_string_lossy().into_owned();
    notes.retain(|_, n| !(n.root == root_text && n.path == rel));
    notes.insert(
        id.clone(),
        Note {
            root: root_text,
            path: rel.to_string(),
            sha256,
            written,
        },
    );
    while notes.len() > MAX_RECORDS {
        let oldest = notes
            .iter()
            .min_by_key(|(_, n)| n.written)
            .map(|(k, _)| k.clone());
        match oldest {
            Some(k) => notes.remove(&k),
            None => break,
        };
    }
    save(file, &notes)?;
    Ok(id)
}

pub fn record<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    root: &Path,
    rel: &str,
    bytes: &[u8],
) -> Result<String, String> {
    record_in(&registry_file(app)?, root, rel, bytes)
}

/// Where a note stands, against the workspace folder the app uses now.
pub fn check(note: &Note, workspace: Option<&Path>) -> State {
    let Some(current) = workspace.and_then(|w| w.canonicalize().ok()) else {
        return State::Elsewhere;
    };
    if current.to_string_lossy() != note.root {
        return State::Elsewhere;
    }
    let Ok(path) = crate::workspace::safe_join(&current, &note.path) else {
        return State::Elsewhere;
    };
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => State::Gone,
        Err(_) => State::Changed,
        Ok(meta) if !meta.is_file() => State::Changed,
        Ok(_) => match std::fs::read(&path) {
            Ok(bytes) if digest(&bytes) == note.sha256 => State::Ready(path),
            _ => State::Changed,
        },
    }
}

/// Whether removing goes to the Trash here, for the confirmation's wording.
pub const TO_TRASH: bool = cfg!(target_os = "macos");

/// Remove one note: to the Trash on a Mac, deleted elsewhere.
pub fn remove(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, None)
            .map_err(|e| e.localizedDescription().to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sovatela-notes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("work")).unwrap();
        dir
    }

    #[test]
    fn a_note_is_found_again_only_as_it_was_written() {
        let dir = scratch("as-written");
        let work = dir.join("work");
        let file = dir.join("notes.json");
        std::fs::write(work.join("spec.md"), "plan").unwrap();
        let id = record_in(&file, &work, "spec.md", b"plan").unwrap();
        let note = load(&file)[&id].clone();
        assert_eq!(
            check(&note, Some(&work)),
            State::Ready(work.canonicalize().unwrap().join("spec.md"))
        );

        // Changed by the user since: kept.
        std::fs::write(work.join("spec.md"), "plan, with my edits").unwrap();
        assert_eq!(check(&note, Some(&work)), State::Changed);

        // Already gone: nothing to do.
        std::fs::remove_file(work.join("spec.md")).unwrap();
        assert_eq!(check(&note, Some(&work)), State::Gone);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_note_in_another_workspace_folder_is_never_touched() {
        let dir = scratch("elsewhere");
        let work = dir.join("work");
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        let file = dir.join("notes.json");
        std::fs::write(work.join("spec.md"), "plan").unwrap();
        std::fs::write(other.join("spec.md"), "plan").unwrap();
        let id = record_in(&file, &work, "spec.md", b"plan").unwrap();
        let note = load(&file)[&id].clone();
        assert_eq!(check(&note, Some(&other)), State::Elsewhere);
        assert_eq!(check(&note, None), State::Elsewhere);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_record_cannot_be_bent_to_point_outside_the_folder() {
        // The record file is the app's own, but one edited by hand, or by
        // anything else, must not turn removal into a way out of the folder.
        let dir = scratch("outside");
        let work = dir.join("work");
        std::fs::write(dir.join("precious.txt"), "keep").unwrap();
        let note = Note {
            root: work.canonicalize().unwrap().to_string_lossy().into_owned(),
            path: "../precious.txt".into(),
            sha256: digest(b"keep"),
            written: 0,
        };
        assert_eq!(check(&note, Some(&work)), State::Elsewhere);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writing_the_same_note_again_keeps_one_record() {
        let dir = scratch("again");
        let work = dir.join("work");
        let file = dir.join("notes.json");
        let first = record_in(&file, &work, "spec.md", b"one").unwrap();
        let second = record_in(&file, &work, "spec.md", b"two").unwrap();
        let notes = load(&file);
        assert_eq!(notes.len(), 1);
        assert!(!notes.contains_key(&first));
        assert_eq!(notes[&second].sha256, digest(b"two"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
