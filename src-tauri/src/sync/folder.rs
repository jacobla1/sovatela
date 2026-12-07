//! Reading and writing the sync folder: setting up a group, joining one,
//! writing this device's files, reading every device's, and stopping. The
//! names and contents are decided in `group` and `model`; this carries them
//! out on disk.
//!
//! It is given the folder's path and never looks for it. Whether that is a
//! folder the person picked or the app's own iCloud container (the fallback if
//! the iCloud folder test fails) is decided by the caller, so this code is the
//! same either way. It touches only the file system: asking iCloud to download
//! a file, storing the key and writing after each save belong to the caller.
//!
//! # A shared folder is not trusted
//!
//! Anything that can write to the folder can put anything in it. So:
//!
//! - **Only what `group::classify` names is read**, and only a regular file:
//!   a symlink, a FIFO or a device file is skipped, never opened, and the open
//!   itself refuses a symlink and doesn't wait on a FIFO.
//! - **The size is checked before the file is read**, and the read stops at
//!   the limit whatever the size said.
//! - **A file iCloud hasn't downloaded is not read.** Reading one waits for
//!   macOS to fetch it, and when the fetch never comes it never returns (see
//!   `crate::is_cloud_placeholder`). It is reported as waiting instead, in
//!   either form: iCloud's `.<name>.icloud` stand-in, or a file with its real
//!   name whose contents are not on this Mac.
//! - **A sealed file must agree with where it is.** The seal already binds the
//!   group, the device folder and the file name. On top of that, the envelope
//!   inside must name the device whose folder it is in, and its object id must
//!   give the file's name; otherwise it is refused. A device holding the key
//!   can still write what it likes in its own folder: the key is the trust.
//! - **One bad file is counted, not fatal.** It is skipped and the rest of the
//!   folder is read, so a damaged file from one device doesn't stop sync.
//!
//! # Writing
//!
//! A device writes only in its own folder, and `group.json` when it sets the
//! group up or makes a new key (removing a device). Every file in a device
//! folder goes to a temporary file beside it (`.part-<random>`, which
//! `classify` ignores), is flushed to disk, and is then renamed over it, so no
//! device ever reads half of one. A temporary file a write left behind is
//! removed by the device that wrote it, an hour on (`sweep_parts`).
//!
//! A device folder whose record doesn't open with the key is a stranger's: a
//! device left out of a new key. Its files are skipped quietly, not counted as
//! refused, until it pairs again or is removed.
//!
//! Setting a group up creates `group.json` only if absent, written in place:
//! if one appeared in the meantime, setting up fails rather than replacing
//! another group's. That rules out a rename, which replaces, and a hard link,
//! which iCloud Drive's File Provider may not support. It is about 150 bytes;
//! a device that catches it half written reads it as damaged and tries again
//! at its next scan. A new key, by contrast, is meant to replace it, and goes
//! by a rename as any other file does (`replace_key`).

use super::crypto::{GroupKey, Place, MAX_SEALED_BYTES};
use super::group::{
    self, check_join, classify, device_place, stop_plan, DeviceError, DeviceRecord, Entry,
    GroupFile, GroupFileError, JoinError, Pairing, StopPlan, DEVICE_FILE, GROUP_FILE,
    MAX_GROUP_FILE_BYTES,
};
use super::model::{merge_object, replaces_own_copy, Envelope, Merged, FORMAT};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// The most paths a listing collects before giving up. Thousands of chats make
/// thousands of files per device; a folder with far more than this was not
/// filled by Sovatela, and walking it all would stall the app.
pub const MAX_LISTED: usize = 200_000;

/// A sealed `device.sv`: a name of at most 256 bytes and three short fields.
const MAX_DEVICE_FILE_BYTES: usize = 16 * 1024;

/// A device's place in a group, as this device holds it. The key comes from
/// the credential store; nothing here writes it anywhere.
pub struct Member {
    pub group_id: String,
    pub device_id: String,
    pub key: GroupKey,
}

/// Without the key, so a log or a failed test never prints it.
impl std::fmt::Debug for Member {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Member")
            .field("group_id", &self.group_id)
            .field("device_id", &self.device_id)
            .finish_non_exhaustive()
    }
}

impl Member {
    fn object_place<'a>(&'a self, device_id: &'a str, name: &'a str) -> Place<'a> {
        Place {
            group_id: &self.group_id,
            device_id,
            file_name: name,
        }
    }
}

/// One path in the folder, relative and `/`-separated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub path: String,
    /// The file has its real name but its contents are not on this Mac.
    pub dataless: bool,
}

/// Every path in the folder that could matter to sync: the files at the top,
/// each device folder (an id), its files, and the files in its `o` and `a`.
/// Nothing else is descended into, and no symlink is followed. A name that
/// isn't valid text is skipped: Sovatela never writes one.
pub fn list(root: &Path) -> Result<Vec<Listed>, String> {
    if !fs::metadata(root).map(|m| m.is_dir()).unwrap_or(false) {
        return Err("The sync folder can't be found. Choose it again in Settings → Sync.".into());
    }
    let mut out = Vec::new();
    walk(root, "", 0, &mut out)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn walk(dir: &Path, prefix: &str, depth: usize, out: &mut Vec<Listed>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("The sync folder can't be read: {e}"))?;
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if out.len() >= MAX_LISTED {
            return Err(
                "The sync folder holds far more files than Sovatela writes. Choose a folder \
                 used only for sync."
                    .into(),
            );
        }
        let path = format!("{prefix}{name}");
        // Device folders at the top, `o` and `a` inside them; nothing deeper.
        let descend = kind.is_dir()
            && match depth {
                0 => group::is_id(&name),
                1 => name == "o" || name == "a",
                _ => false,
            };
        if descend {
            out.push(Listed {
                path: path.clone(),
                dataless: false,
            });
            walk(&entry.path(), &format!("{path}/"), depth + 1, out)?;
        } else if !kind.is_dir() {
            out.push(Listed {
                dataless: kind.is_file() && crate::is_cloud_placeholder(&entry.path()),
                path,
            });
        }
    }
    Ok(())
}

// ---- Reading one file ----

#[derive(Debug, PartialEq, Eq)]
enum ReadError {
    /// Not a regular file: a symlink, a FIFO, a folder, gone.
    NotAFile,
    /// Its contents are in iCloud, not on this Mac.
    NotDownloaded,
    TooLarge,
    Io,
}

/// Reads a regular file of at most `max` bytes, without following a symlink,
/// without waiting on a FIFO, and without reading a file iCloud hasn't
/// downloaded.
fn read_file(path: &Path, max: usize) -> Result<Vec<u8>, ReadError> {
    let meta = fs::symlink_metadata(path).map_err(|_| ReadError::NotAFile)?;
    if !meta.file_type().is_file() {
        return Err(ReadError::NotAFile);
    }
    if crate::is_cloud_placeholder(path) {
        return Err(ReadError::NotDownloaded);
    }
    if meta.len() > max as u64 {
        return Err(ReadError::TooLarge);
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Between the check above and this open, the file could have been
        // swapped for a symlink or a FIFO. These make the open refuse the one
        // and not wait on the other.
        opts.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = opts.open(path).map_err(|_| ReadError::NotAFile)?;
    if !file.metadata().map(|m| m.is_file()).unwrap_or(false) {
        return Err(ReadError::NotAFile);
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ReadError::Io)?;
    if bytes.len() > max {
        return Err(ReadError::TooLarge);
    }
    Ok(bytes)
}

// ---- Writing one file ----

fn write_failed(e: std::io::Error) -> String {
    format!("Writing to the sync folder failed: {e}")
}

/// Writes `bytes` to `dir/name` whole or not at all: a temporary file beside
/// it, flushed, then renamed over it.
fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut suffix = [0u8; 8];
    getrandom::fill(&mut suffix)
        .map_err(|e| format!("The system's random generator failed: {e}"))?;
    let suffix: String = suffix.iter().map(|b| format!("{b:02x}")).collect();
    let temp = dir.join(format!(".part-{suffix}"));
    let written = (|| {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&temp, dir.join(name))
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written.map_err(write_failed)
}

/// Creates `group.json`, failing if it exists (see the module documentation).
fn create_group_file(root: &Path, bytes: &[u8]) -> Result<(), String> {
    let path = root.join(GROUP_FILE);
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                ALREADY_A_GROUP.to_string()
            } else {
                write_failed(e)
            }
        })?;
    let written = f.write_all(bytes).and_then(|_| f.sync_all());
    if written.is_err() {
        let _ = fs::remove_file(&path);
    }
    written.map_err(write_failed)
}

const ALREADY_A_GROUP: &str = "This folder already has a sync group in it. Pair with a device \
                               in that group instead, or choose another folder.";

/// This device's folder, and its `o` or `a` inside it, made if missing.
fn own_dir(root: &Path, member: &Member, space: Option<&str>) -> Result<PathBuf, String> {
    let mut dir = root.join(&member.device_id);
    if let Some(space) = space {
        dir.push(space);
    }
    fs::create_dir_all(&dir).map_err(write_failed)?;
    Ok(dir)
}

/// The device record, checked by the same rules a reader applies, so this
/// device never writes one the others would refuse.
fn checked_record(name: &str, kind: &str, now_ms: u64) -> Result<DeviceRecord, String> {
    let record = DeviceRecord {
        format: FORMAT,
        name: name.trim().to_string(),
        kind: kind.to_string(),
        last_seen_ms: now_ms,
    };
    DeviceRecord::read(&record.to_bytes()).map_err(|e| match e {
        DeviceError::BadName => "This device's name can't be used for sync: it is empty, \
                                 too long, or has control characters."
            .to_string(),
        _ => "This device's record for sync is not valid.".to_string(),
    })
}

/// Writes this device's `device.sv`: its name and kind, seen now.
pub fn write_device(
    root: &Path,
    member: &Member,
    name: &str,
    kind: &str,
    now_ms: u64,
) -> Result<(), String> {
    let record = checked_record(name, kind, now_ms)?;
    let sealed = member.key.seal(
        device_place(&member.group_id, &member.device_id),
        &record.to_bytes(),
    )?;
    write_file(&own_dir(root, member, None)?, DEVICE_FILE, &sealed)
}

/// Writes this device's version of one object, replacing the one it wrote
/// before. Only this device's own versions: the envelope's device must be
/// this one.
pub fn write_object(root: &Path, member: &Member, envelope: &Envelope) -> Result<(), String> {
    if envelope.stamp.device != member.device_id {
        return Err("A synced object can only be written by the device that made it.".into());
    }
    let plaintext = serde_json::to_vec(envelope)
        .map_err(|e| format!("A synced object could not be written: {e}"))?;
    let name = member.key.object_file_name(&envelope.id);
    let sealed = member
        .key
        .seal(member.object_place(&member.device_id, &name), &plaintext)?;
    write_file(&own_dir(root, member, Some("o"))?, &name, &sealed)
}

/// Writes one asset (an image a conversation refers to by name) to this
/// device's folder, sealed under a name derived from `name`.
pub fn write_asset(root: &Path, member: &Member, name: &str, data: &[u8]) -> Result<(), String> {
    let file = member.key.asset_file_name(name);
    let sealed = member
        .key
        .seal(member.object_place(&member.device_id, &file), data)?;
    write_file(&own_dir(root, member, Some("a"))?, &file, &sealed)
}

/// Removes one of this device's assets, if it is there.
pub fn remove_asset(root: &Path, member: &Member, name: &str) -> Result<(), String> {
    let path = root
        .join(&member.device_id)
        .join("a")
        .join(member.key.asset_file_name(name));
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Removing a file from the sync folder failed: {e}"))
        }
        _ => Ok(()),
    }
}

/// An asset as another device wrote it.
#[derive(Debug, PartialEq, Eq)]
pub enum Asset {
    Found(Vec<u8>),
    /// A device has it, but iCloud hasn't downloaded it to this Mac yet.
    Waiting(String),
    /// No device's folder has a readable copy.
    Missing,
}

/// Looks for asset `name` in the folders of `devices`, in order.
pub fn read_asset(root: &Path, member: &Member, devices: &[&str], name: &str) -> Asset {
    let file = member.key.asset_file_name(name);
    let mut waiting = None;
    for device in devices {
        if !group::is_id(device) {
            continue;
        }
        let dir = root.join(device).join("a");
        match read_file(&dir.join(&file), MAX_SEALED_BYTES) {
            Ok(sealed) => {
                if let Ok(data) = member.key.open(member.object_place(device, &file), &sealed) {
                    return Asset::Found(data);
                }
            }
            Err(ReadError::NotDownloaded) => {
                waiting.get_or_insert(group::asset_path(device, &file));
            }
            Err(_) => {
                if fs::symlink_metadata(dir.join(format!(".{file}.icloud"))).is_ok() {
                    waiting.get_or_insert(group::asset_path(device, &file));
                }
            }
        }
    }
    waiting.map_or(Asset::Missing, Asset::Waiting)
}

// ---- Setting up and joining ----

/// Sets up a new group in `root`: a new key, a new group id, this device's id,
/// `group.json` and this device's record. Refuses a folder that already has a
/// group.
pub fn start(root: &Path, name: &str, kind: &str, now_ms: u64) -> Result<Member, String> {
    // Checked first, so a bad name fails before anything is written.
    checked_record(name, kind, now_ms)?;
    let listing = list(root)?;
    if listing
        .iter()
        .any(|l| matches!(classify(&l.path), Entry::Group { .. }))
    {
        return Err(ALREADY_A_GROUP.into());
    }
    let member = Member {
        group_id: group::new_id()?,
        device_id: group::new_id()?,
        key: GroupKey::generate()?,
    };
    let file = GroupFile::new(&member.group_id, &member.key);
    create_group_file(root, &file.to_bytes())?;
    write_device(root, &member, name, kind, now_ms)?;
    Ok(member)
}

/// Why a device can't join, or a member can't go on.
#[derive(Debug, PartialEq, Eq)]
pub enum GroupState {
    Ok,
    /// No `group.json`: no group was set up here, or every other device has
    /// stopped.
    Missing,
    /// `group.json` is in iCloud and not on this Mac yet.
    Waiting,
    /// Set up by a newer Sovatela.
    Newer,
    /// Not a `group.json` Sovatela wrote.
    Damaged,
    /// Another group's folder.
    OtherGroup,
    /// This group, set up with a key this device doesn't hold.
    WrongKey,
}

impl GroupState {
    pub fn message(&self) -> Option<&'static str> {
        match self {
            GroupState::Ok => None,
            GroupState::Missing => Some(
                "The sync folder has no group in it. Check that this is the folder the other \
                 device syncs with.",
            ),
            GroupState::Waiting => Some(
                "The sync folder's group.json is still in iCloud and hasn't reached this \
                 Mac yet.",
            ),
            GroupState::Newer => Some(
                "This sync folder was set up by a newer version of Sovatela. Update this app, \
                 then try again.",
            ),
            GroupState::Damaged => Some("The sync folder's group.json is not one Sovatela wrote."),
            GroupState::OtherGroup => Some(
                "This pairing code belongs to another sync folder. Choose the folder the \
                 other device syncs with.",
            ),
            GroupState::WrongKey => Some(
                "The sync folder was set up with a different key. Show a new pairing code on \
                 the other device and scan that.",
            ),
        }
    }
}

/// Whether the group in `root` is the one `group_id` and `key` belong to.
pub fn group_state(root: &Path, group_id: &str, key: &GroupKey) -> GroupState {
    let path = root.join(GROUP_FILE);
    let bytes = match read_file(&path, MAX_GROUP_FILE_BYTES) {
        Ok(b) => b,
        Err(ReadError::NotDownloaded) => return GroupState::Waiting,
        Err(ReadError::TooLarge) => return GroupState::Damaged,
        Err(_) => {
            let placeholder = root.join(format!(".{GROUP_FILE}.icloud"));
            return if fs::symlink_metadata(placeholder).is_ok() {
                GroupState::Waiting
            } else if fs::symlink_metadata(&path).is_ok() {
                GroupState::Damaged
            } else {
                GroupState::Missing
            };
        }
    };
    let file = match GroupFile::read(&bytes) {
        Ok(f) => f,
        Err(GroupFileError::Newer) => return GroupState::Newer,
        Err(_) => return GroupState::Damaged,
    };
    match check_join(&file, group_id, key) {
        Ok(()) => GroupState::Ok,
        Err(JoinError::OtherGroup) => GroupState::OtherGroup,
        Err(JoinError::WrongKey) => GroupState::WrongKey,
    }
}

/// Joins the group a pairing code is for, in `root`: checks the code against
/// `group.json`, then writes this device's record under a new device id.
pub fn join(
    root: &Path,
    pairing: Pairing,
    name: &str,
    kind: &str,
    now_ms: u64,
) -> Result<Member, String> {
    checked_record(name, kind, now_ms)?;
    match group_state(root, &pairing.group_id, &pairing.key) {
        GroupState::Ok => {}
        state => return Err(state.message().unwrap_or_default().to_string()),
    }
    let member = Member {
        group_id: pairing.group_id,
        device_id: group::new_id()?,
        key: pairing.key,
    };
    write_device(root, &member, name, kind, now_ms)?;
    Ok(member)
}

// ---- Reading the folder ----

/// What one scan of the folder found.
#[derive(Debug, Default)]
pub struct Scan {
    /// Every device with a readable record, this one included.
    pub devices: BTreeMap<String, DeviceRecord>,
    /// Every readable version of every object, by object id: one per device
    /// that has one, in device order.
    pub objects: BTreeMap<String, Vec<Envelope>>,
    /// Paths (relative) of files iCloud hasn't downloaded yet. The caller can
    /// ask for them and scan again.
    pub waiting: Vec<String>,
    /// Files that were skipped: not openable with this key where they are,
    /// not agreeing with where they are, or not readable at all. Files in a
    /// stranger's folder are not counted.
    pub refused: usize,
    /// Device folders whose record doesn't open with this key: a device left
    /// out of a new key, which pairs again or is removed. Their files are
    /// skipped without being counted as refused.
    pub strangers: BTreeSet<String>,
    /// Files written by a newer Sovatela.
    pub newer: usize,
}

impl Scan {
    /// This device's own version of `id`, if it has one in the folder.
    pub fn own<'a>(&'a self, member: &Member, id: &str) -> Option<&'a Envelope> {
        self.objects
            .get(id)?
            .iter()
            .find(|e| e.stamp.device == member.device_id)
    }

    /// Every object merged, with whether this device must replace its own copy
    /// with a tombstone (`model::replaces_own_copy`).
    pub fn merged(&self, member: &Member) -> BTreeMap<String, (Merged, bool)> {
        self.objects
            .iter()
            .filter_map(|(id, versions)| {
                let merged = merge_object(versions)?;
                let replace = replaces_own_copy(&merged, self.own(member, id));
                Some((id.clone(), (merged, replace)))
            })
            .collect()
    }
}

enum Opened {
    Envelope(Envelope),
    Refused,
    Newer,
    Waiting,
}

fn open_object(root: &Path, member: &Member, device: &str, name: &str) -> Opened {
    let path = root.join(device).join("o").join(name);
    let sealed = match read_file(&path, MAX_SEALED_BYTES) {
        Ok(b) => b,
        Err(ReadError::NotDownloaded) => return Opened::Waiting,
        Err(_) => return Opened::Refused,
    };
    // Every way of failing to open (`crypto::OpenError`) means the same here.
    let Ok(plaintext) = member.key.open(member.object_place(device, name), &sealed) else {
        return Opened::Refused;
    };
    let value: serde_json::Value = match serde_json::from_slice(&plaintext) {
        Ok(v) => v,
        Err(_) => return Opened::Refused,
    };
    if value
        .get("format")
        .and_then(serde_json::Value::as_u64)
        .is_some_and(|f| f > u64::from(FORMAT))
    {
        return Opened::Newer;
    }
    let Ok(envelope) = serde_json::from_value::<Envelope>(value) else {
        return Opened::Refused;
    };
    // The seal binds the folder and the name; the envelope must say the same.
    if envelope.format != FORMAT
        || envelope.stamp.device != device
        || member.key.object_file_name(&envelope.id) != name
    {
        return Opened::Refused;
    }
    Opened::Envelope(envelope)
}

/// Reads every device's record and objects. Call it only for a group whose
/// `group_state` is `Ok` (or `Missing`, whose files the key still opens).
pub fn scan(root: &Path, member: &Member) -> Result<Scan, String> {
    let mut scan = Scan::default();
    let mut refused_in: BTreeMap<String, usize> = BTreeMap::new();
    for listed in list(root)? {
        match classify(&listed.path) {
            Entry::Device {
                device,
                placeholder,
            } => {
                if placeholder || listed.dataless {
                    scan.waiting.push(group::device_path(&device));
                    continue;
                }
                let path = root.join(&device).join(DEVICE_FILE);
                let record = read_file(&path, MAX_DEVICE_FILE_BYTES)
                    .ok()
                    .and_then(|sealed| {
                        member
                            .key
                            .open(device_place(&member.group_id, &device), &sealed)
                            .ok()
                    })
                    .map(|plaintext| DeviceRecord::read(&plaintext));
                match record {
                    Some(Ok(r)) => {
                        scan.devices.insert(device, r);
                    }
                    Some(Err(DeviceError::Newer)) => scan.newer += 1,
                    _ => {
                        scan.strangers.insert(device);
                    }
                }
            }
            Entry::Object {
                device,
                name,
                placeholder,
            } => {
                if placeholder || listed.dataless {
                    scan.waiting.push(group::object_path(&device, &name));
                    continue;
                }
                match open_object(root, member, &device, &name) {
                    Opened::Envelope(e) => scan.objects.entry(e.id.clone()).or_default().push(e),
                    Opened::Refused => *refused_in.entry(device).or_insert(0) += 1,
                    Opened::Newer => scan.newer += 1,
                    Opened::Waiting => scan.waiting.push(group::object_path(&device, &name)),
                }
            }
            // Assets come with images, later; group.json is checked by
            // group_state.
            Entry::Asset { .. } | Entry::Group { .. } | Entry::Ignored => {}
        }
    }
    scan.waiting.sort();
    scan.waiting.dedup();
    scan.refused = refused_in
        .iter()
        .filter(|(device, _)| !scan.strangers.contains(*device))
        .map(|(_, n)| n)
        .sum();
    Ok(scan)
}

// ---- A new key, and tidying ----

/// Replaces `group.json` with one for `key`, in place of the key the group
/// had: removing a device makes a new key, so what is written afterwards is
/// sealed with a key the removed device doesn't hold. Only a member holding
/// the current key replaces it, and it checks that its own file is the one
/// there afterwards (two devices changing the key at once).
pub fn replace_key(root: &Path, member: &Member, key: &GroupKey) -> Result<(), String> {
    match group_state(root, &member.group_id, key) {
        GroupState::Ok => return Ok(()),
        _ => match group_state(root, &member.group_id, &member.key) {
            GroupState::Ok => {}
            state => return Err(state.message().unwrap_or_default().to_string()),
        },
    }
    let file = GroupFile::new(&member.group_id, key);
    write_file(root, GROUP_FILE, &file.to_bytes())?;
    match group_state(root, &member.group_id, key) {
        GroupState::Ok => Ok(()),
        _ => Err("Another device changed the sync folder at the same moment. Try again.".into()),
    }
}

/// Removes one device's folder, whole. Used for a removed device, and for
/// this device's own folder when its files were sealed with a key it no
/// longer uses. A symlink is removed, never followed.
pub fn remove_device(root: &Path, device_id: &str) -> Result<(), String> {
    if !group::is_id(device_id) {
        return Err("This device's sync id is not valid.".into());
    }
    let path = root.join(device_id);
    let removed = match fs::symlink_metadata(&path) {
        Ok(m) if m.is_dir() => fs::remove_dir_all(&path),
        Ok(_) => fs::remove_file(&path),
        Err(_) => Ok(()),
    };
    removed.map_err(|e| format!("Removing a device's files from the sync folder failed: {e}"))
}

/// How old a temporary file must be before it is taken for one left by a
/// write that never finished. No write takes anywhere near this long.
pub const STALE_PART: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// Removes temporary files (`.part-…`) that a write cut short left in this
/// device's own folder, once they are older than `STALE_PART`. Only this
/// device's folder: another device's are its own to tidy. Returns how many
/// went.
pub fn sweep_parts(root: &Path, device_id: &str) -> usize {
    if !group::is_id(device_id) {
        return 0;
    }
    let own = root.join(device_id);
    let now = std::time::SystemTime::now();
    let mut removed = 0;
    for dir in [own.clone(), own.join("o"), own.join("a")] {
        // Not a symlink to somewhere else.
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !name.starts_with(".part-") || name.len() > 64 {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            let old = meta
                .modified()
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .is_some_and(|age| age >= STALE_PART);
            if meta.is_file() && old && fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

// ---- Stopping ----

/// Stops sync for this device: removes its own folder and, if no other device
/// has files here, `group.json` (`group::stop_plan`). The folder itself, and
/// anything else in it, stays. Returns the plan it carried out.
pub fn stop(root: &Path, device_id: &str) -> Result<StopPlan, String> {
    let listing = list(root)?;
    let paths: Vec<&str> = listing.iter().map(|l| l.path.as_str()).collect();
    let plan = stop_plan(device_id, &paths)
        .ok_or_else(|| "This device's sync id is not valid.".to_string())?;
    for relative in &plan.remove {
        // Each is a device id or group.json's name (or its placeholder's):
        // one component, never a path out of the folder.
        if relative.contains('/') || relative.contains("..") {
            return Err("Stopping sync found an unexpected path and removed nothing more.".into());
        }
        let path = root.join(relative);
        let removed = match fs::symlink_metadata(&path) {
            // remove_dir_all removes a symlink itself, not what it points to.
            Ok(m) if m.is_dir() => fs::remove_dir_all(&path),
            Ok(_) => fs::remove_file(&path),
            Err(_) => Ok(()),
        };
        removed.map_err(|e| format!("Stopping sync couldn't remove a file it wrote: {e}"))?;
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::super::group::{pairing_code, parse_pairing_code};
    use super::super::model::{stamp_change, Hlc, Kind};
    use super::*;
    use serde_json::json;

    /// A fresh folder under the system's temporary directory, removed when
    /// dropped.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(label: &str) -> TempFolder {
            let id = group::new_id().unwrap();
            let dir = std::env::temp_dir().join(format!("sovatela-sync-{label}-{id}"));
            fs::create_dir_all(&dir).unwrap();
            TempFolder(dir)
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn pairing(m: &Member) -> Pairing {
        parse_pairing_code(&pairing_code(&m.group_id, &m.key)).unwrap()
    }

    fn envelope(member: &Member, id: &str, body: serde_json::Value, ms: u64) -> Envelope {
        let (stamp, _) = stamp_change(&member.device_id, Hlc::default(), ms, &[]);
        Envelope {
            format: FORMAT,
            kind: Kind::Conversation,
            id: id.into(),
            stamp,
            deleted: false,
            body,
        }
    }

    fn files(root: &Path) -> Vec<String> {
        list(root).unwrap().into_iter().map(|l| l.path).collect()
    }

    #[test]
    fn starting_writes_group_json_and_this_devices_record() {
        let f = TempFolder::new("start");
        let mac = start(&f.0, "Studio Mac", "mac", 1_000).unwrap();
        let mut expected = vec![
            GROUP_FILE.to_string(),
            mac.device_id.clone(),
            group::device_path(&mac.device_id),
        ];
        expected.sort();
        assert_eq!(files(&f.0), expected);
        assert_eq!(group_state(&f.0, &mac.group_id, &mac.key), GroupState::Ok);
        let scan = scan(&f.0, &mac).unwrap();
        assert_eq!(scan.devices.len(), 1);
        assert_eq!(scan.devices[&mac.device_id].name, "Studio Mac");
        assert_eq!(scan.devices[&mac.device_id].last_seen_ms, 1_000);
    }

    #[test]
    fn a_folder_with_a_group_cannot_be_started_again() {
        let f = TempFolder::new("twice");
        start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let again = start(&f.0, "Other Mac", "mac", 2).unwrap_err();
        assert!(again.contains("already has a sync group"), "{again}");
        // iCloud's stand-in counts too: the group is there, just not here yet.
        let g = TempFolder::new("twice-placeholder");
        fs::write(g.0.join(".group.json.icloud"), b"").unwrap();
        assert!(start(&g.0, "Studio Mac", "mac", 1).is_err());
    }

    #[test]
    fn group_json_is_never_replaced() {
        // Two devices setting up the same folder at once: the second write
        // must fail, not replace the first group.
        let f = TempFolder::new("race");
        fs::write(f.0.join(GROUP_FILE), b"first").unwrap();
        let err = create_group_file(&f.0, b"second").unwrap_err();
        assert!(err.contains("already has a sync group"), "{err}");
        assert_eq!(fs::read(f.0.join(GROUP_FILE)).unwrap(), b"first");
        assert_eq!(
            files(&f.0),
            vec![GROUP_FILE.to_string()],
            "no temp file left"
        );
    }

    #[test]
    fn a_bad_device_name_fails_before_anything_is_written() {
        let f = TempFolder::new("badname");
        assert!(start(&f.0, "   ", "mac", 1).is_err());
        assert!(start(&f.0, "a\u{7}b", "mac", 1).is_err());
        assert!(files(&f.0).is_empty());
    }

    #[test]
    fn a_paired_device_joins_and_both_see_each_other() {
        let f = TempFolder::new("join");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        assert_eq!(phone.group_id, mac.group_id);
        assert_ne!(phone.device_id, mac.device_id);
        for m in [&mac, &phone] {
            let s = scan(&f.0, m).unwrap();
            assert_eq!(s.devices.len(), 2);
            assert_eq!(s.devices[&phone.device_id].kind, "iphone");
            assert_eq!(s.refused, 0);
        }
    }

    #[test]
    fn joining_the_wrong_folder_or_with_the_wrong_key_is_refused() {
        let f = TempFolder::new("wrong");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let other = TempFolder::new("wrong-other");
        let elsewhere = start(&other.0, "Other Mac", "mac", 1).unwrap();

        // The other group's code, in this group's folder.
        let err = join(&f.0, pairing(&elsewhere), "iPhone", "iphone", 2).err();
        assert_eq!(err.as_deref(), GroupState::OtherGroup.message());

        // This group's id with another key.
        let forged = Pairing {
            group_id: mac.group_id.clone(),
            key: GroupKey::from_bytes([7; 32]),
        };
        let err = join(&f.0, forged, "iPhone", "iphone", 2).err();
        assert_eq!(err.as_deref(), GroupState::WrongKey.message());

        // An empty folder.
        let empty = TempFolder::new("wrong-empty");
        let err = join(&empty.0, pairing(&mac), "iPhone", "iphone", 2).err();
        assert_eq!(err.as_deref(), GroupState::Missing.message());

        // Nothing was written by the refused joins.
        assert_eq!(scan(&f.0, &mac).unwrap().devices.len(), 1);
        assert!(files(&empty.0).is_empty());
    }

    #[test]
    fn group_json_that_is_not_sovatelas_is_damaged_or_newer() {
        let f = TempFolder::new("damaged");
        let key = GroupKey::from_bytes([1; 32]);
        let id = group::new_id().unwrap();
        fs::write(f.0.join(GROUP_FILE), b"not json").unwrap();
        assert_eq!(group_state(&f.0, &id, &key), GroupState::Damaged);
        fs::write(f.0.join(GROUP_FILE), vec![b' '; MAX_GROUP_FILE_BYTES + 1]).unwrap();
        assert_eq!(group_state(&f.0, &id, &key), GroupState::Damaged);
        let newer = json!({"format": FORMAT + 1, "group": id, "check": "00"});
        fs::write(f.0.join(GROUP_FILE), newer.to_string()).unwrap();
        assert_eq!(group_state(&f.0, &id, &key), GroupState::Newer);
        fs::remove_file(f.0.join(GROUP_FILE)).unwrap();
        fs::write(f.0.join(".group.json.icloud"), b"").unwrap();
        assert_eq!(group_state(&f.0, &id, &key), GroupState::Waiting);
    }

    #[test]
    fn an_object_written_on_one_device_is_read_on_the_other() {
        let f = TempFolder::new("object");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        let chat = envelope(&mac, "chat-1", json!({"title": "Rome", "messages": []}), 10);
        write_object(&f.0, &mac, &chat).unwrap();

        let name = mac.key.object_file_name("chat-1");
        assert!(files(&f.0).contains(&group::object_path(&mac.device_id, &name)));
        // Sealed: the title is not in the file.
        let raw = fs::read(f.0.join(group::object_path(&mac.device_id, &name))).unwrap();
        assert!(!raw.windows(4).any(|w| w == b"Rome"));

        let s = scan(&f.0, &phone).unwrap();
        assert_eq!(s.objects["chat-1"], vec![chat.clone()]);
        assert_eq!(s.own(&mac, "chat-1"), Some(&chat));
        assert_eq!(s.own(&phone, "chat-1"), None);
        let merged = s.merged(&phone);
        assert_eq!(merged["chat-1"].0.current, chat);
        assert!(!merged["chat-1"].1);
    }

    #[test]
    fn rewriting_an_object_replaces_it_and_leaves_no_temp_files() {
        let f = TempFolder::new("rewrite");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        write_object(&f.0, &mac, &envelope(&mac, "c", json!({"v": 1}), 10)).unwrap();
        let second = envelope(&mac, "c", json!({"v": 2}), 20);
        write_object(&f.0, &mac, &second).unwrap();
        let s = scan(&f.0, &mac).unwrap();
        assert_eq!(s.objects["c"], vec![second]);
        assert!(
            files(&f.0).iter().all(|p| !p.contains(".part-")),
            "{:?}",
            files(&f.0)
        );
    }

    #[test]
    fn a_device_writes_only_its_own_versions() {
        let f = TempFolder::new("own");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        let phones = envelope(&phone, "c", json!({}), 10);
        assert!(write_object(&f.0, &mac, &phones).is_err());
        assert!(!f.0.join(&mac.device_id).join("o").exists());
    }

    #[test]
    fn concurrent_edits_on_two_devices_keep_both() {
        let f = TempFolder::new("concurrent");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        let on_mac = envelope(&mac, "c", json!({"title": "Mac edit"}), 10);
        let on_phone = envelope(&phone, "c", json!({"title": "Phone edit"}), 20);
        write_object(&f.0, &mac, &on_mac).unwrap();
        write_object(&f.0, &phone, &on_phone).unwrap();
        let merged = scan(&f.0, &mac).unwrap().merged(&mac);
        let (m, replace) = &merged["c"];
        assert_eq!(m.current, on_phone);
        assert_eq!(m.kept, vec![on_mac]);
        assert!(!replace);
    }

    #[test]
    fn a_deletion_elsewhere_makes_this_device_replace_its_copy() {
        let f = TempFolder::new("deleted");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        let on_mac = envelope(&mac, "c", json!({"title": "Rome"}), 10);
        write_object(&f.0, &mac, &on_mac).unwrap();
        // The phone read the Mac's version, then deleted the chat.
        let (stamp, _) = stamp_change(&phone.device_id, Hlc::default(), 20, &[&on_mac.stamp]);
        write_object(
            &f.0,
            &phone,
            &Envelope::tombstone(Kind::Conversation, "c", stamp),
        )
        .unwrap();
        let merged = scan(&f.0, &mac).unwrap().merged(&mac);
        let (m, replace) = &merged["c"];
        assert!(m.current.deleted);
        assert!(m.kept.is_empty());
        assert!(*replace, "the Mac's folder still holds the deleted chat");
    }

    /// Seals `plaintext` as if `writer` had put it at `device/o/name`.
    fn plant(root: &Path, writer: &Member, device: &str, name: &str, plaintext: &[u8]) {
        let sealed = writer
            .key
            .seal(writer.object_place(device, name), plaintext)
            .unwrap();
        let dir = root.join(device).join("o");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), sealed).unwrap();
    }

    #[test]
    fn a_file_that_disagrees_with_where_it_is_is_refused() {
        let f = TempFolder::new("disagree");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();

        // Sealed for the phone's folder, but claiming to be the Mac's version.
        let as_mac = envelope(&mac, "c", json!({}), 10);
        let name = mac.key.object_file_name("c");
        plant(
            &f.0,
            &mac,
            &phone.device_id,
            &name,
            &serde_json::to_vec(&as_mac).unwrap(),
        );
        // An object whose id doesn't give its file name.
        let other = envelope(&mac, "d", json!({}), 10);
        let wrong_name = mac.key.object_file_name("e");
        plant(
            &f.0,
            &mac,
            &mac.device_id,
            &wrong_name,
            &serde_json::to_vec(&other).unwrap(),
        );
        // A file copied from the Mac's folder into the phone's: the seal binds
        // the folder.
        let real = envelope(&mac, "f", json!({}), 10);
        write_object(&f.0, &mac, &real).unwrap();
        let real_name = mac.key.object_file_name("f");
        fs::copy(
            f.0.join(group::object_path(&mac.device_id, &real_name)),
            f.0.join(group::object_path(&phone.device_id, &real_name)),
        )
        .unwrap();
        // Not JSON at all, sealed properly.
        let junk_name = mac.key.object_file_name("g");
        plant(&f.0, &mac, &mac.device_id, &junk_name, b"not json");

        let s = scan(&f.0, &phone).unwrap();
        assert_eq!(s.objects.keys().collect::<Vec<_>>(), vec!["f"]);
        assert_eq!(s.objects["f"], vec![real]);
        assert_eq!(s.refused, 4);
    }

    #[test]
    fn a_newer_format_is_counted_not_read() {
        let f = TempFolder::new("newer");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let mut v = serde_json::to_value(envelope(&mac, "c", json!({}), 10)).unwrap();
        v["format"] = json!(FORMAT + 1);
        let name = mac.key.object_file_name("c");
        plant(
            &f.0,
            &mac,
            &mac.device_id,
            &name,
            &serde_json::to_vec(&v).unwrap(),
        );
        let s = scan(&f.0, &mac).unwrap();
        assert!(s.objects.is_empty());
        assert_eq!((s.newer, s.refused), (1, 0));
    }

    #[test]
    fn a_file_over_the_limit_is_refused_without_being_read() {
        let f = TempFolder::new("large");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let name = mac.key.object_file_name("c");
        let dir = f.0.join(&mac.device_id).join("o");
        fs::create_dir_all(&dir).unwrap();
        // Sparse: no 48 MB is written or read.
        let big = fs::File::create(dir.join(&name)).unwrap();
        big.set_len(MAX_SEALED_BYTES as u64 + 1).unwrap();
        assert_eq!(
            read_file(&dir.join(&name), MAX_SEALED_BYTES),
            Err(ReadError::TooLarge)
        );
        assert_eq!(scan(&f.0, &mac).unwrap().refused, 1);
    }

    #[test]
    fn placeholders_are_waiting_not_read() {
        let f = TempFolder::new("placeholder");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let name = mac.key.object_file_name("c");
        let dir = f.0.join(&mac.device_id).join("o");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(format!(".{name}.icloud")), b"plist").unwrap();
        let other = group::new_id().unwrap();
        fs::create_dir_all(f.0.join(&other)).unwrap();
        fs::write(f.0.join(&other).join(".device.sv.icloud"), b"plist").unwrap();
        let s = scan(&f.0, &mac).unwrap();
        let mut expected = vec![
            group::object_path(&mac.device_id, &name),
            group::device_path(&other),
        ];
        expected.sort();
        assert_eq!(s.waiting, expected);
        assert_eq!((s.refused, s.objects.len()), (0, 0));
    }

    #[test]
    fn conflict_copies_and_strays_are_ignored() {
        let f = TempFolder::new("strays");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        write_object(&f.0, &mac, &envelope(&mac, "c", json!({}), 10)).unwrap();
        let name = mac.key.object_file_name("c");
        let o = f.0.join(&mac.device_id).join("o");
        fs::copy(o.join(&name), o.join(name.replace(".sv", " 2.sv"))).unwrap();
        fs::write(f.0.join(".DS_Store"), b"x").unwrap();
        fs::write(f.0.join("group 2.json"), b"x").unwrap();
        fs::create_dir_all(f.0.join("Notes").join("o")).unwrap();
        fs::write(f.0.join("Notes").join("o").join(&name), b"x").unwrap();
        let s = scan(&f.0, &mac).unwrap();
        assert_eq!(s.objects.len(), 1);
        assert_eq!(s.refused, 0);
        // A folder that isn't a device's is not descended into.
        assert!(!files(&f.0).iter().any(|p| p.starts_with("Notes/")));
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_and_fifos_are_never_opened() {
        let f = TempFolder::new("special");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let o = f.0.join(&mac.device_id).join("o");
        fs::create_dir_all(&o).unwrap();
        // A symlink to a real file outside the folder.
        let outside = TempFolder::new("special-outside");
        fs::write(outside.0.join("secret"), b"not for sync").unwrap();
        let link = o.join(mac.key.object_file_name("a"));
        std::os::unix::fs::symlink(outside.0.join("secret"), &link).unwrap();
        // A FIFO: opening it for reading would wait for a writer forever.
        let fifo = o.join(mac.key.object_file_name("b"));
        let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        // A symlinked device folder is not descended into.
        let other = group::new_id().unwrap();
        std::os::unix::fs::symlink(&outside.0, f.0.join(&other)).unwrap();

        assert_eq!(read_file(&link, 1024), Err(ReadError::NotAFile));
        assert_eq!(read_file(&fifo, 1024), Err(ReadError::NotAFile));
        let s = scan(&f.0, &mac).unwrap();
        assert_eq!((s.refused, s.objects.len()), (2, 0));
        assert!(!files(&f.0)
            .iter()
            .any(|p| p.starts_with(&format!("{other}/"))));
    }

    #[test]
    fn stopping_removes_only_this_devices_folder_while_others_remain() {
        let f = TempFolder::new("stop");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        write_object(&f.0, &phone, &envelope(&phone, "c", json!({}), 10)).unwrap();
        fs::write(f.0.join("notes.txt"), b"the person's own file").unwrap();

        let plan = stop(&f.0, &phone.device_id).unwrap();
        assert!(!plan.last);
        assert_eq!(plan.remove, vec![phone.device_id.clone()]);
        assert!(!f.0.join(&phone.device_id).exists());
        assert!(f.0.join(GROUP_FILE).exists());
        assert!(f.0.join(&mac.device_id).join(DEVICE_FILE).exists());

        // The last device out also removes group.json; the folder and the
        // person's own file stay.
        let plan = stop(&f.0, &mac.device_id).unwrap();
        assert!(plan.last);
        assert_eq!(files(&f.0), vec!["notes.txt".to_string()]);
    }

    #[test]
    fn stopping_counts_devices_whose_files_are_not_downloaded() {
        let f = TempFolder::new("stop-waiting");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let other = group::new_id().unwrap();
        fs::create_dir_all(f.0.join(&other)).unwrap();
        fs::write(f.0.join(&other).join(".device.sv.icloud"), b"").unwrap();
        let plan = stop(&f.0, &mac.device_id).unwrap();
        assert!(!plan.last);
        assert!(f.0.join(GROUP_FILE).exists());
    }

    #[cfg(unix)]
    #[test]
    fn stopping_removes_a_symlinked_own_folder_not_its_target() {
        let f = TempFolder::new("stop-link");
        let target = TempFolder::new("stop-link-target");
        fs::write(target.0.join("keep"), b"keep").unwrap();
        let own = group::new_id().unwrap();
        std::os::unix::fs::symlink(&target.0, f.0.join(&own)).unwrap();
        stop(&f.0, &own).unwrap();
        assert!(fs::symlink_metadata(f.0.join(&own)).is_err());
        assert!(target.0.join("keep").exists());
    }

    #[test]
    fn an_asset_is_read_from_whichever_device_has_it() {
        let f = TempFolder::new("asset");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        write_asset(
            &f.0,
            &mac,
            "c-0123456789abcdef",
            b"data:image/png;base64,AAAA",
        )
        .unwrap();
        let both = [phone.device_id.as_str(), mac.device_id.as_str()];
        assert_eq!(
            read_asset(&f.0, &phone, &both, "c-0123456789abcdef"),
            Asset::Found(b"data:image/png;base64,AAAA".to_vec())
        );
        assert_eq!(
            read_asset(&f.0, &phone, &both, "c-ffffffffffffffff"),
            Asset::Missing
        );
        // Sealed for the Mac's folder: copied to the phone's, it doesn't open.
        let file = mac.key.asset_file_name("c-0123456789abcdef");
        fs::create_dir_all(f.0.join(&phone.device_id).join("a")).unwrap();
        fs::copy(
            f.0.join(group::asset_path(&mac.device_id, &file)),
            f.0.join(group::asset_path(&phone.device_id, &file)),
        )
        .unwrap();
        assert_eq!(
            read_asset(
                &f.0,
                &phone,
                &[phone.device_id.as_str()],
                "c-0123456789abcdef"
            ),
            Asset::Missing
        );
        remove_asset(&f.0, &mac, "c-0123456789abcdef").unwrap();
        remove_asset(&f.0, &mac, "c-0123456789abcdef").unwrap();
        assert_eq!(
            read_asset(
                &f.0,
                &phone,
                &[mac.device_id.as_str()],
                "c-0123456789abcdef"
            ),
            Asset::Missing
        );
        // Not downloaded yet: waiting, not missing.
        fs::write(
            f.0.join(&mac.device_id)
                .join("a")
                .join(format!(".{file}.icloud")),
            b"",
        )
        .unwrap();
        assert_eq!(
            read_asset(
                &f.0,
                &phone,
                &[mac.device_id.as_str()],
                "c-0123456789abcdef"
            ),
            Asset::Waiting(group::asset_path(&mac.device_id, &file))
        );
    }

    #[test]
    fn a_missing_folder_is_named_not_listed_as_empty() {
        let f = TempFolder::new("missing");
        let gone = f.0.join("gone");
        assert!(list(&gone).unwrap_err().contains("can't be found"));
        assert!(stop(&gone, &group::new_id().unwrap()).is_err());
    }

    #[test]
    fn a_new_key_replaces_the_old_and_leaves_the_others_out_quietly() {
        let f = TempFolder::new("new-key");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        write_object(&f.0, &phone, &envelope(&phone, "c1", json!({"t": 1}), 3)).unwrap();
        let new = GroupKey::generate().unwrap();

        // Only a member holding the key in use can replace it.
        let outsider = Member {
            group_id: mac.group_id.clone(),
            device_id: group::new_id().unwrap(),
            key: GroupKey::generate().unwrap(),
        };
        assert!(replace_key(&f.0, &outsider, &new).is_err());
        assert_eq!(group_state(&f.0, &mac.group_id, &mac.key), GroupState::Ok);

        replace_key(&f.0, &mac, &new).unwrap();
        assert_eq!(group_state(&f.0, &mac.group_id, &new), GroupState::Ok);
        assert_eq!(
            group_state(&f.0, &mac.group_id, &mac.key),
            GroupState::WrongKey
        );
        // Again, as a change cut short is finished: nothing more to do.
        replace_key(&f.0, &mac, &new).unwrap();
        assert!(files(&f.0).iter().all(|p| !p.contains(".part-")));

        // The phone, left out, is a stranger: its files aren't counted.
        let now = Member {
            group_id: mac.group_id.clone(),
            device_id: mac.device_id.clone(),
            key: new,
        };
        write_device(&f.0, &now, "Studio Mac", "mac", 4).unwrap();
        let s = scan(&f.0, &now).unwrap();
        assert_eq!(s.strangers.iter().collect::<Vec<_>>(), [&phone.device_id]);
        assert_eq!((s.refused, s.objects.len()), (0, 0));
        assert!(s.devices.contains_key(&mac.device_id));
    }

    #[test]
    fn removing_a_device_removes_its_folder_only() {
        let f = TempFolder::new("remove");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        assert!(remove_device(&f.0, "../x").is_err());
        assert!(remove_device(&f.0, "").is_err());
        remove_device(&f.0, &phone.device_id).unwrap();
        assert!(!f.0.join(&phone.device_id).exists());
        assert!(f.0.join(&mac.device_id).join(DEVICE_FILE).exists());
        assert!(f.0.join(GROUP_FILE).exists());
        // Already gone is fine.
        remove_device(&f.0, &phone.device_id).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn removing_a_symlinked_device_folder_leaves_its_target() {
        let f = TempFolder::new("remove-link");
        let target = TempFolder::new("remove-link-target");
        fs::write(target.0.join("keep"), b"keep").unwrap();
        let other = group::new_id().unwrap();
        std::os::unix::fs::symlink(&target.0, f.0.join(&other)).unwrap();
        remove_device(&f.0, &other).unwrap();
        assert!(fs::symlink_metadata(f.0.join(&other)).is_err());
        assert!(target.0.join("keep").exists());
    }

    #[test]
    fn only_this_devices_old_temporary_files_are_swept() {
        let f = TempFolder::new("sweep");
        let mac = start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let phone = join(&f.0, pairing(&mac), "iPhone", "iphone", 2).unwrap();
        write_object(&f.0, &mac, &envelope(&mac, "c1", json!({"t": 1}), 3)).unwrap();
        write_asset(&f.0, &mac, "c1-0123456789abcdef", b"data:x").unwrap();
        let old = std::time::SystemTime::now() - STALE_PART - std::time::Duration::from_secs(5);
        let make = |dir: PathBuf, name: &str, aged: bool| {
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join(name);
            let file = fs::File::create(&path).unwrap();
            if aged {
                file.set_modified(old).unwrap();
            }
            path
        };
        let own = f.0.join(&mac.device_id);
        let stale = [
            make(own.clone(), ".part-0011223344556677", true),
            make(own.join("o"), ".part-8899aabbccddeeff", true),
            make(own.join("a"), ".part-0123456789abcdef", true),
        ];
        let fresh = make(own.join("o"), ".part-fedcba9876543210", false);
        let others = make(f.0.join(&phone.device_id), ".part-0011223344556677", true);
        let not_part = make(own.join("o"), "notes.txt", true);
        assert_eq!(sweep_parts(&f.0, &mac.device_id), 3);
        assert!(stale.iter().all(|p| !p.exists()));
        assert!(fresh.exists() && others.exists() && not_part.exists());
        // What sync wrote is untouched.
        let s = scan(&f.0, &mac).unwrap();
        assert_eq!(s.objects.len(), 1);
        assert_eq!(sweep_parts(&f.0, "../x"), 0);
    }
}
