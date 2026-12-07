//! A sync group as it appears in the folder: the names found there, the public
//! `group.json`, each device's sealed record, and the pairing code that brings
//! a new device in. Pure functions, no I/O, like `model`. The folder code reads
//! and writes the files; this decides what their names and contents mean.
//!
//! The phone's `SyncGroup.swift` implements the same rules, and both are held
//! to `tests/sync-group-vectors.json`, whose expected outcomes are written by
//! hand in `cases` below rather than taken from this code's output.
//!
//! # The folder
//!
//! ```text
//! group.json                     public: format, group id, key check value
//! <device id>/device.sv          sealed: the device's name, kind, last seen
//! <device id>/o/<64 hex>.sv      sealed: one object (crypto::object_file_name)
//! <device id>/a/<64 hex>.sv      sealed: one asset (crypto::asset_file_name)
//! ```
//!
//! Everything else is ignored, never opened. That covers an iCloud conflict copy
//! ("… 2.sv"), Finder's `.DS_Store`, an id in capitals, and a path with another
//! level in it. A file iCloud has not downloaded yet appears as
//! `.<name>.icloud` beside where it will be; it is recognised as that file, not
//! downloaded, so the scanner can ask for it and wait.
//!
//! The layout is the same whether the folder is one the person picked or the
//! app's own iCloud container (the fallback if the folder test fails), so this
//! doesn't wait for that test.
//!
//! # Ids
//!
//! A group id and a device id are lowercase UUIDs, 8-4-4-4-12. A device id is a
//! folder name, so this is also what keeps `..`, a slash or an empty name out of
//! every path built from one.
//!
//! # Stopping
//!
//! Stopping sync on a device (Settings → Sync → Stop syncing, or Delete all
//! data) removes **that device's own folder**, whole, conflict copies and
//! stray files in it included, and leaves every other device's files alone.
//! The last device to stop also removes `group.json`. "Last" means no other
//! device has a record, object or asset in the folder, counting files iCloud
//! hasn't downloaded yet; an empty folder or one that isn't a device's is not a
//! device. The folder itself is the person's, and stays. [`stop_plan`] decides
//! this from a listing; the folder code carries it out, own folder first, so a
//! stop cut short never leaves the other devices without `group.json`.
//!
//! # The pairing code
//!
//! `sovatela-sync:1:<group id>:<key>`, the key being the 32-byte group key in
//! base64url without padding (43 characters). Read strictly: no spaces, no
//! padding, no characters outside the alphabet, and no unused bits set in the
//! last character, so each key has exactly one code. A version above 1 is
//! named as such, so an older app can say "update" instead of "damaged".

use super::crypto::{GroupKey, Place, GROUP_KEY_LEN};
use super::model::FORMAT;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::Zeroizing;

pub const GROUP_FILE: &str = "group.json";
pub const DEVICE_FILE: &str = "device.sv";
/// `group.json` is three short fields. Anything much larger wasn't written by
/// Sovatela, and is refused before it is parsed.
pub const MAX_GROUP_FILE_BYTES: usize = 4096;
/// A device name, in UTF-8 bytes: bytes, not characters, so the Mac and the
/// phone draw the line in the same place.
pub const MAX_DEVICE_NAME_BYTES: usize = 256;
pub const MAX_DEVICE_KIND_BYTES: usize = 16;
const PAIRING_PREFIX: &str = "sovatela-sync:";
const KEY_CHARS: usize = 43;

// ---- Ids ----

/// Whether `id` is a lowercase UUID: the only form a group or device id takes.
pub fn is_id(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, &c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
        })
}

/// A new random id (a version 4 UUID, lowercase).
pub fn new_id() -> Result<String, String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| format!("The system's random generator failed: {e}"))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    ))
}

// ---- The folder ----

/// What a path in the sync folder is. `placeholder` is true for iCloud's
/// stand-in for a file it hasn't downloaded yet; `name` is then the real
/// file's name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "entry", rename_all = "snake_case")]
pub enum Entry {
    Group {
        placeholder: bool,
    },
    Device {
        device: String,
        placeholder: bool,
    },
    Object {
        device: String,
        name: String,
        placeholder: bool,
    },
    Asset {
        device: String,
        name: String,
        placeholder: bool,
    },
    Ignored,
}

/// What `relative` (a path inside the sync folder, `/`-separated, as the
/// scanner builds it) is.
pub fn classify(relative: &str) -> Entry {
    let parts: Vec<&str> = relative.split('/').collect();
    match parts.as_slice() {
        [file] => match real_name(file) {
            (GROUP_FILE, placeholder) => Entry::Group { placeholder },
            _ => Entry::Ignored,
        },
        [device, file] if is_id(device) => match real_name(file) {
            (DEVICE_FILE, placeholder) => Entry::Device {
                device: device.to_string(),
                placeholder,
            },
            _ => Entry::Ignored,
        },
        [device, space, file] if is_id(device) => {
            let (name, placeholder) = real_name(file);
            if !is_sealed_name(name) {
                return Entry::Ignored;
            }
            let (device, name) = (device.to_string(), name.to_string());
            match *space {
                "o" => Entry::Object {
                    device,
                    name,
                    placeholder,
                },
                "a" => Entry::Asset {
                    device,
                    name,
                    placeholder,
                },
                _ => Entry::Ignored,
            }
        }
        _ => Entry::Ignored,
    }
}

/// `.x.icloud` is iCloud's placeholder for `x`.
fn real_name(file: &str) -> (&str, bool) {
    match file
        .strip_prefix('.')
        .and_then(|f| f.strip_suffix(".icloud"))
    {
        Some(name) if !name.is_empty() => (name, true),
        _ => (file, false),
    }
}

/// 64 lowercase hex characters and `.sv`, as `crypto` names an object or asset.
fn is_sealed_name(name: &str) -> bool {
    name.strip_suffix(".sv").is_some_and(|h| {
        h.len() == 64
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

pub fn device_path(device: &str) -> String {
    format!("{device}/{DEVICE_FILE}")
}

pub fn object_path(device: &str, name: &str) -> String {
    format!("{device}/o/{name}")
}

pub fn asset_path(device: &str, name: &str) -> String {
    format!("{device}/a/{name}")
}

/// What stopping sync on this device removes from the folder (see the module
/// documentation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopPlan {
    /// Paths relative to the sync folder, in the order to remove them: this
    /// device's folder (only if the listing has it), then `group.json` and
    /// its placeholder if this is the last device.
    pub remove: Vec<String>,
    /// No other device's files are left.
    pub last: bool,
}

/// What stopping sync removes, given this device's id and every path in the
/// folder (`/`-separated, as the scanner lists them). `None` when `own` is not
/// a device id, in which case nothing may be removed.
pub fn stop_plan(own: &str, listing: &[&str]) -> Option<StopPlan> {
    if !is_id(own) {
        return None;
    }
    let own_folder = format!("{own}/");
    let has_own = listing
        .iter()
        .any(|p| *p == own || p.starts_with(&own_folder));
    let other = listing.iter().any(|p| match classify(p) {
        Entry::Device { device, .. }
        | Entry::Object { device, .. }
        | Entry::Asset { device, .. } => device != own,
        Entry::Group { .. } | Entry::Ignored => false,
    });
    let mut remove = Vec::new();
    if has_own {
        remove.push(own.to_string());
    }
    if !other {
        let mut group: Vec<String> = listing
            .iter()
            .filter(|p| matches!(classify(p), Entry::Group { .. }))
            .map(|p| p.to_string())
            .collect();
        group.sort();
        group.dedup();
        remove.extend(group);
    }
    Some(StopPlan {
        remove,
        last: !other,
    })
}

/// Where a device's record is sealed, for `GroupKey::seal` and `open`.
pub fn device_place<'a>(group_id: &'a str, device_id: &'a str) -> Place<'a> {
    Place {
        group_id,
        device_id,
        file_name: DEVICE_FILE,
    }
}

// ---- group.json ----

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupFile {
    pub format: u32,
    pub group: String,
    pub check: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum GroupFileError {
    TooLarge,
    Malformed,
    Newer,
    BadGroup,
    BadCheck,
}

impl std::fmt::Display for GroupFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GroupFileError::Newer => {
                "This sync folder was set up by a newer version of Sovatela. Update this app, \
                 then try again."
            }
            _ => "The sync folder's group.json is not one Sovatela wrote.",
        })
    }
}

impl GroupFile {
    pub fn new(group_id: &str, key: &GroupKey) -> Self {
        GroupFile {
            format: FORMAT,
            group: group_id.to_string(),
            check: key.check_value(),
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = serde_json::to_vec_pretty(self).unwrap_or_default();
        out.push(b'\n');
        out
    }

    /// Reads `group.json`. Fields beyond these three are ignored; a format
    /// above this one is refused as `Newer` before anything else is checked,
    /// because a newer format may mean the rest differently.
    pub fn read(bytes: &[u8]) -> Result<Self, GroupFileError> {
        if bytes.len() > MAX_GROUP_FILE_BYTES {
            return Err(GroupFileError::TooLarge);
        }
        let value: Value = serde_json::from_slice(bytes).map_err(|_| GroupFileError::Malformed)?;
        let format = value
            .get("format")
            .and_then(Value::as_u64)
            .ok_or(GroupFileError::Malformed)?;
        if format > u64::from(FORMAT) {
            return Err(GroupFileError::Newer);
        }
        if format != u64::from(FORMAT) {
            return Err(GroupFileError::Malformed);
        }
        let group = value
            .get("group")
            .and_then(Value::as_str)
            .filter(|g| is_id(g))
            .ok_or(GroupFileError::BadGroup)?;
        let check = value
            .get("check")
            .and_then(Value::as_str)
            .filter(|c| {
                c.len() == 64
                    && c.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
            .ok_or(GroupFileError::BadCheck)?;
        Ok(GroupFile {
            format: FORMAT,
            group: group.to_string(),
            check: check.to_string(),
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum JoinError {
    /// The code is for another group than the folder holds.
    OtherGroup,
    /// The folder's check value isn't this key's.
    WrongKey,
}

impl std::fmt::Display for JoinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            JoinError::OtherGroup => {
                "This pairing code belongs to another sync folder. Choose the folder the other \
                 device syncs with."
            }
            JoinError::WrongKey => {
                "The sync folder was set up with a different key. Show a new pairing code on the \
                 other device and scan that."
            }
        })
    }
}

/// Whether a device holding `key` for `group_id` belongs in the folder whose
/// `group.json` is `file`.
pub fn check_join(file: &GroupFile, group_id: &str, key: &GroupKey) -> Result<(), JoinError> {
    if file.group != group_id {
        return Err(JoinError::OtherGroup);
    }
    if !key.check_matches(&file.check) {
        return Err(JoinError::WrongKey);
    }
    Ok(())
}

// ---- device.sv ----

/// What a device says about itself, sealed in its own folder. `kind` is
/// `mac`, `windows`, `linux` or `iphone`; a kind this version doesn't know is
/// kept as written, so a newer device still shows up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub format: u32,
    pub name: String,
    pub kind: String,
    pub last_seen_ms: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeviceError {
    Malformed,
    Newer,
    BadName,
    BadKind,
}

impl DeviceRecord {
    pub fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// Reads an opened `device.sv`. Its seal already proves it was written by a
    /// device holding the key, for this group and this device folder; this
    /// checks only that it is well formed.
    pub fn read(plaintext: &[u8]) -> Result<Self, DeviceError> {
        let value: Value = serde_json::from_slice(plaintext).map_err(|_| DeviceError::Malformed)?;
        let format = value
            .get("format")
            .and_then(Value::as_u64)
            .ok_or(DeviceError::Malformed)?;
        if format > u64::from(FORMAT) {
            return Err(DeviceError::Newer);
        }
        if format != u64::from(FORMAT) {
            return Err(DeviceError::Malformed);
        }
        let name = value
            .get("name")
            .and_then(Value::as_str)
            .ok_or(DeviceError::Malformed)?;
        if name.len() > MAX_DEVICE_NAME_BYTES
            || name.chars().all(char::is_whitespace)
            || name.chars().any(char::is_control)
        {
            return Err(DeviceError::BadName);
        }
        let kind = value
            .get("kind")
            .and_then(Value::as_str)
            .ok_or(DeviceError::Malformed)?;
        if kind.is_empty()
            || kind.len() > MAX_DEVICE_KIND_BYTES
            || !kind.bytes().all(|b| b.is_ascii_lowercase())
        {
            return Err(DeviceError::BadKind);
        }
        let last_seen_ms = value
            .get("last_seen_ms")
            .and_then(Value::as_u64)
            .ok_or(DeviceError::Malformed)?;
        Ok(DeviceRecord {
            format: FORMAT,
            name: name.to_string(),
            kind: kind.to_string(),
            last_seen_ms,
        })
    }
}

// ---- The pairing code ----

pub struct Pairing {
    pub group_id: String,
    pub key: GroupKey,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PairingError {
    /// Not a Sovatela pairing code at all.
    NotPairing,
    /// A pairing code of a format this version doesn't know.
    Newer,
    BadGroup,
    BadKey,
}

impl std::fmt::Display for PairingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PairingError::NotPairing => "This is not a Sovatela pairing code.",
            PairingError::Newer => {
                "This pairing code was made by a newer version of Sovatela. Update this app, then \
                 scan it again."
            }
            PairingError::BadGroup | PairingError::BadKey => {
                "This pairing code is damaged. Show a new one on the other device and scan that."
            }
        })
    }
}

/// The text of the QR code. It holds the group key, so it is wiped when dropped.
pub fn pairing_code(group_id: &str, key: &GroupKey) -> Zeroizing<String> {
    let encoded = Zeroizing::new(URL_SAFE_NO_PAD.encode(key.as_bytes()));
    Zeroizing::new(format!(
        "{PAIRING_PREFIX}{FORMAT}:{group_id}:{}",
        encoded.as_str()
    ))
}

pub fn parse_pairing_code(code: &str) -> Result<Pairing, PairingError> {
    let rest = code
        .strip_prefix(PAIRING_PREFIX)
        .ok_or(PairingError::NotPairing)?;
    let (version, rest) = rest.split_once(':').ok_or(PairingError::NotPairing)?;
    // Digits only, without a leading zero: "01" is not another way to write 1.
    let canonical = !version.is_empty()
        && version.len() <= 9
        && version.bytes().all(|b| b.is_ascii_digit())
        && (version == "0" || !version.starts_with('0'));
    let version: u32 = match version.parse() {
        Ok(v) if canonical => v,
        _ => return Err(PairingError::NotPairing),
    };
    if version > FORMAT {
        return Err(PairingError::Newer);
    }
    if version != FORMAT {
        return Err(PairingError::NotPairing);
    }
    let (group_id, key) = rest.split_once(':').ok_or(PairingError::NotPairing)?;
    if !is_id(group_id) {
        return Err(PairingError::BadGroup);
    }
    if key.len() != KEY_CHARS {
        return Err(PairingError::BadKey);
    }
    // The engine refuses padding, characters outside the URL-safe alphabet,
    // and unused bits set in the last character.
    let bytes = Zeroizing::new(
        URL_SAFE_NO_PAD
            .decode(key)
            .map_err(|_| PairingError::BadKey)?,
    );
    let bytes: [u8; GROUP_KEY_LEN] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| PairingError::BadKey)?;
    Ok(Pairing {
        group_id: group_id.to_string(),
        key: GroupKey::from_bytes(bytes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const G: &str = "4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a20";
    const OTHER_G: &str = "9e3c1a7b-2f4d-4b6e-8c0a-5d7f9b1e3c62";
    const MAC: &str = "7d1f2c4a-0b5e-4c8e-9a1d-3f6b2e8c9d01";
    const PHONE: &str = "c2a9e6b4-5d3f-4a7c-8e1b-9f0d2c6a4b17";
    /// SHA-256 of "test": any 64 lowercase hex characters would do.
    const H: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
    /// `key(0)`'s check value, from `tests/sync-vectors.json` (step 1).
    const CHECK0: &str = "2c4219962e47330623ff8af1dab4262a1a3faf01a2dc6cf7b81366db89a2219a";
    /// Bytes 0..31 in base64url, worked out separately from this code.
    const KEY0: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    /// 32 bytes of 0xff. Its last character carries two unused bits, both zero.
    const KEY_FF: &str = "__________________________________________8";

    fn key(start: u8) -> GroupKey {
        GroupKey::from_bytes(std::array::from_fn(|i| start.wrapping_add(i as u8)))
    }

    fn ok(v: Value) -> Value {
        json!({ "ok": v })
    }

    fn err(e: &str) -> Value {
        json!({ "error": e })
    }

    fn id_cases() -> Vec<(&'static str, bool)> {
        vec![
            (G, true),
            (MAC, true),
            ("4B0E5F3A-9C2D-4E71-8A6B-1D3F5C7E9A20", false),
            ("4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a2", false),
            ("4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a200", false),
            ("4b0e5f3a9c2d-4e71-8a6b-1d3f5c7e9a20-", false),
            ("4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a2g", false),
            ("4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a2\n", false),
            ("../../../../../../../../../etc/passw", false),
            ("", false),
        ]
    }

    fn classify_cases() -> Vec<(String, Value)> {
        let group = |p: bool| json!({"entry": "group", "placeholder": p});
        let device = |d: &str, p: bool| json!({"entry": "device", "device": d, "placeholder": p});
        let object = |d: &str, p: bool| json!({"entry": "object", "device": d, "name": format!("{H}.sv"), "placeholder": p});
        let asset = |d: &str, p: bool| json!({"entry": "asset", "device": d, "name": format!("{H}.sv"), "placeholder": p});
        let ignored = || json!({"entry": "ignored"});
        vec![
            ("group.json".into(), group(false)),
            (".group.json.icloud".into(), group(true)),
            (format!("{MAC}/device.sv"), device(MAC, false)),
            (format!("{PHONE}/.device.sv.icloud"), device(PHONE, true)),
            (format!("{MAC}/o/{H}.sv"), object(MAC, false)),
            (format!("{MAC}/o/.{H}.sv.icloud"), object(MAC, true)),
            (format!("{PHONE}/a/{H}.sv"), asset(PHONE, false)),
            (format!("{PHONE}/a/.{H}.sv.icloud"), asset(PHONE, true)),
            // iCloud's conflict copy: one writer per file means it shouldn't
            // happen, and if it does, the copy is not read.
            (format!("{MAC}/o/{H} 2.sv"), ignored()),
            (format!("{MAC}/o/{}.sv", H.to_uppercase()), ignored()),
            (format!("{MAC}/o/{}.sv", &H[..63]), ignored()),
            (format!("{MAC}/o/{H}.SV"), ignored()),
            (format!("{MAC}/o/{H}.sv.icloud"), ignored()),
            (format!("{MAC}/o/.{H}.sv"), ignored()),
            (format!("{MAC}/o/..icloud"), ignored()),
            (format!("{}/o/{H}.sv", MAC.to_uppercase()), ignored()),
            (format!("{MAC}/x/{H}.sv"), ignored()),
            (format!("{MAC}/o/sub/{H}.sv"), ignored()),
            (format!("../{MAC}/o/{H}.sv"), ignored()),
            (format!("{MAC}/o/"), ignored()),
            (format!("{MAC}/device.sv/"), ignored()),
            (format!("{MAC}/group.json"), ignored()),
            (format!("{MAC}/o/device.sv"), ignored()),
            ("/group.json".into(), ignored()),
            ("group.json/".into(), ignored()),
            (".DS_Store".into(), ignored()),
            (format!("{MAC}/.DS_Store"), ignored()),
            ("".into(), ignored()),
        ]
    }

    fn pairing_cases() -> Vec<(String, Value)> {
        let code = |k: &str| format!("sovatela-sync:1:{G}:{k}");
        let ok0 = ok(json!({"group": G, "key": hex32(|i| i as u8)}));
        let mut plus = KEY0.to_string();
        plus.replace_range(0..1, "+");
        let mut slash = KEY0.to_string();
        slash.replace_range(0..1, "/");
        vec![
            (code(KEY0), ok0),
            (
                code(KEY_FF),
                ok(json!({"group": G, "key": hex32(|_| 0xff)})),
            ),
            // The same bytes, with an unused bit set: a second spelling of one
            // key, which is refused so there is only one.
            (code(&KEY_FF.replace('8', "9")), err("bad_key")),
            (code(&format!("{KEY0}=")), err("bad_key")),
            (code(&KEY0[..42]), err("bad_key")),
            (code(&format!("{KEY0}A")), err("bad_key")),
            (code(&plus), err("bad_key")),
            (code(&slash), err("bad_key")),
            (code(&format!("{KEY0}\n")), err("bad_key")),
            (code(&format!("{KEY0}:more")), err("bad_key")),
            (code(""), err("bad_key")),
            (
                format!("sovatela-sync:1:{}:{KEY0}", G.to_uppercase()),
                err("bad_group"),
            ),
            (
                format!("sovatela-sync:1:{}:{KEY0}", &G[..35]),
                err("bad_group"),
            ),
            (format!("sovatela-sync:2:{G}:{KEY0}"), err("newer")),
            (format!("sovatela-sync:10:{G}:{KEY0}"), err("newer")),
            (format!("sovatela-sync:01:{G}:{KEY0}"), err("not_pairing")),
            (format!("sovatela-sync:0:{G}:{KEY0}"), err("not_pairing")),
            (format!("sovatela-sync:+1:{G}:{KEY0}"), err("not_pairing")),
            (format!("sovatela-sync::{G}:{KEY0}"), err("not_pairing")),
            (format!("sovatela-sync:1:{G}"), err("not_pairing")),
            (format!(" sovatela-sync:1:{G}:{KEY0}"), err("not_pairing")),
            (format!("SOVATELA-SYNC:1:{G}:{KEY0}"), err("not_pairing")),
            (format!("sovatela:1:{G}:{KEY0}"), err("not_pairing")),
            ("https://sovatela.eu/".into(), err("not_pairing")),
            ("".into(), err("not_pairing")),
        ]
    }

    fn hex32(byte: impl Fn(usize) -> u8) -> String {
        (0..32).map(|i| format!("{:02x}", byte(i))).collect()
    }

    fn group_file_cases() -> Vec<(String, Value)> {
        let good = ok(json!({"group": G, "check": CHECK0}));
        vec![
            (
                format!(
                    "{{\n  \"format\": 1,\n  \"group\": \"{G}\",\n  \"check\": \"{CHECK0}\"\n}}\n"
                ),
                good.clone(),
            ),
            (
                format!(r#"{{"check":"{CHECK0}","group":"{G}","format":1,"note":"ignored"}}"#),
                good,
            ),
            (
                r#"{"format":2,"group":"not an id"}"#.to_string(),
                err("newer"),
            ),
            (
                format!(r#"{{"format":0,"group":"{G}","check":"{CHECK0}"}}"#),
                err("malformed"),
            ),
            (
                format!(r#"{{"format":"1","group":"{G}","check":"{CHECK0}"}}"#),
                err("malformed"),
            ),
            (
                format!(r#"{{"format":-1,"group":"{G}","check":"{CHECK0}"}}"#),
                err("malformed"),
            ),
            (
                format!(r#"{{"group":"{G}","check":"{CHECK0}"}}"#),
                err("malformed"),
            ),
            (
                format!(
                    r#"{{"format":1,"group":"{}","check":"{CHECK0}"}}"#,
                    G.to_uppercase()
                ),
                err("bad_group"),
            ),
            (
                format!(r#"{{"format":1,"check":"{CHECK0}"}}"#),
                err("bad_group"),
            ),
            (
                format!(r#"{{"format":1,"group":7,"check":"{CHECK0}"}}"#),
                err("bad_group"),
            ),
            (
                format!(
                    r#"{{"format":1,"group":"{G}","check":"{}"}}"#,
                    CHECK0.to_uppercase()
                ),
                err("bad_check"),
            ),
            (
                format!(
                    r#"{{"format":1,"group":"{G}","check":"{}"}}"#,
                    &CHECK0[..63]
                ),
                err("bad_check"),
            ),
            (format!(r#"{{"format":1,"group":"{G}"}}"#), err("bad_check")),
            ("[1]".into(), err("malformed")),
            ("group.json".into(), err("malformed")),
            ("".into(), err("malformed")),
            (
                format!(
                    r#"{{"format":1,"group":"{G}","check":"{CHECK0}"}}{}"#,
                    " ".repeat(MAX_GROUP_FILE_BYTES)
                ),
                err("too_large"),
            ),
        ]
    }

    /// (why, the folder's group, the folder's check key, the code's group,
    /// the code's key, expected)
    fn join_cases() -> Vec<(
        &'static str,
        &'static str,
        u8,
        &'static str,
        u8,
        &'static str,
    )> {
        vec![
            ("the code and the folder agree", G, 0, G, 0, "ok"),
            (
                "the code is for another group",
                G,
                0,
                OTHER_G,
                0,
                "other_group",
            ),
            (
                "the folder was set up with another key",
                G,
                0,
                G,
                0xa0,
                "wrong_key",
            ),
            (
                "both differ: the group is named first",
                G,
                0,
                OTHER_G,
                0xa0,
                "other_group",
            ),
        ]
    }

    fn device_cases() -> Vec<(String, Value)> {
        let rec = |name: &str, kind: &str| {
            ok(json!({"name": name, "kind": kind, "last_seen_ms": 1763452800000u64}))
        };
        let text = |name: &str, kind: &str| {
            json!({"format": 1, "name": name, "kind": kind, "last_seen_ms": 1763452800000u64})
                .to_string()
        };
        let e_acute_128 = "é".repeat(128);
        vec![
            (text("MacBook Air", "mac"), rec("MacBook Air", "mac")),
            (
                text("Køkkenets iPhone 🍷", "iphone"),
                rec("Køkkenets iPhone 🍷", "iphone"),
            ),
            // A kind from a newer version is kept, so that device still shows.
            (text("Tablet", "ipad"), rec("Tablet", "ipad")),
            (text(&e_acute_128, "linux"), rec(&e_acute_128, "linux")),
            // Not White_Space, so not blank, on either side.
            (text("\u{200B}", "windows"), rec("\u{200B}", "windows")),
            (text(&format!("{e_acute_128}a"), "mac"), err("bad_name")),
            (text("", "mac"), err("bad_name")),
            (text("   ", "mac"), err("bad_name")),
            (text("\u{3000}", "mac"), err("bad_name")),
            (text("Mac\nmini", "mac"), err("bad_name")),
            (text("Mac\u{7f}", "mac"), err("bad_name")),
            (text("Mac\u{85}", "mac"), err("bad_name")),
            (text("Mac", "Mac"), err("bad_kind")),
            (text("Mac", ""), err("bad_kind")),
            (text("Mac", "mac1"), err("bad_kind")),
            (text("Mac", "abcdefghijklmnopq"), err("bad_kind")),
            (r#"{"format":2,"name":""}"#.into(), err("newer")),
            (
                r#"{"format":0,"name":"Mac","kind":"mac","last_seen_ms":1}"#.into(),
                err("malformed"),
            ),
            (
                r#"{"format":1,"kind":"mac","last_seen_ms":1}"#.into(),
                err("malformed"),
            ),
            (
                r#"{"format":1,"name":7,"kind":"mac","last_seen_ms":1}"#.into(),
                err("malformed"),
            ),
            (
                r#"{"format":1,"name":"Mac","last_seen_ms":1}"#.into(),
                err("malformed"),
            ),
            (
                r#"{"format":1,"name":"Mac","kind":"mac"}"#.into(),
                err("malformed"),
            ),
            (
                r#"{"format":1,"name":"Mac","kind":"mac","last_seen_ms":-1}"#.into(),
                err("malformed"),
            ),
            ("not json".into(), err("malformed")),
        ]
    }

    // ---- What the code says about each case ----

    fn pairing_outcome(code: &str) -> Value {
        match parse_pairing_code(code) {
            Ok(p) => ok(json!({"group": p.group_id, "key": hex32(|i| p.key.as_bytes()[i])})),
            Err(e) => err(match e {
                PairingError::NotPairing => "not_pairing",
                PairingError::Newer => "newer",
                PairingError::BadGroup => "bad_group",
                PairingError::BadKey => "bad_key",
            }),
        }
    }

    fn group_file_outcome(text: &str) -> Value {
        match GroupFile::read(text.as_bytes()) {
            Ok(f) => ok(json!({"group": f.group, "check": f.check})),
            Err(e) => err(match e {
                GroupFileError::TooLarge => "too_large",
                GroupFileError::Malformed => "malformed",
                GroupFileError::Newer => "newer",
                GroupFileError::BadGroup => "bad_group",
                GroupFileError::BadCheck => "bad_check",
            }),
        }
    }

    fn device_outcome(text: &str) -> Value {
        match DeviceRecord::read(text.as_bytes()) {
            Ok(d) => ok(json!({"name": d.name, "kind": d.kind, "last_seen_ms": d.last_seen_ms})),
            Err(e) => err(match e {
                DeviceError::Malformed => "malformed",
                DeviceError::Newer => "newer",
                DeviceError::BadName => "bad_name",
                DeviceError::BadKind => "bad_kind",
            }),
        }
    }

    fn join_outcome(file_group: &str, file_key: u8, group: &str, k: u8) -> &'static str {
        match check_join(&GroupFile::new(file_group, &key(file_key)), group, &key(k)) {
            Ok(()) => "ok",
            Err(JoinError::OtherGroup) => "other_group",
            Err(JoinError::WrongKey) => "wrong_key",
        }
    }

    #[test]
    fn ids_are_lowercase_uuids_only() {
        for (id, expected) in id_cases() {
            assert_eq!(is_id(id), expected, "{id:?}");
        }
        let a = new_id().unwrap();
        assert!(is_id(&a), "{a}");
        assert_eq!(&a[14..15], "4");
        assert!("89ab".contains(&a[19..20]));
        assert_ne!(a, new_id().unwrap());
    }

    #[test]
    fn the_folder_is_read_by_its_names() {
        for (path, expected) in classify_cases() {
            assert_eq!(
                serde_json::to_value(classify(&path)).unwrap(),
                expected,
                "{path:?}"
            );
        }
        assert_eq!(device_path(MAC), format!("{MAC}/device.sv"));
        assert_eq!(object_path(MAC, "n.sv"), format!("{MAC}/o/n.sv"));
        assert_eq!(asset_path(MAC, "n.sv"), format!("{MAC}/a/n.sv"));
    }

    #[test]
    fn a_pairing_code_is_read_strictly() {
        assert_eq!(
            pairing_code(G, &key(0)).as_str(),
            format!("sovatela-sync:1:{G}:{KEY0}")
        );
        for (code, expected) in pairing_cases() {
            assert_eq!(pairing_outcome(&code), expected, "{code:?}");
        }
        let k = GroupKey::generate().unwrap();
        let back = parse_pairing_code(&pairing_code(G, &k)).unwrap();
        assert_eq!(back.key.as_bytes(), k.as_bytes());
        assert_eq!(back.group_id, G);
    }

    #[test]
    fn the_group_file_is_read_strictly() {
        let written = GroupFile::new(G, &key(0));
        assert_eq!(written.check, CHECK0);
        assert_eq!(GroupFile::read(&written.to_bytes()), Ok(written));
        for (text, expected) in group_file_cases() {
            assert_eq!(group_file_outcome(&text), expected, "{text:?}");
        }
        for (why, fg, fk, g, k, expected) in join_cases() {
            assert_eq!(join_outcome(fg, fk, g, k), expected, "{why}");
        }
    }

    #[test]
    fn a_device_record_is_read_strictly() {
        let r = DeviceRecord {
            format: FORMAT,
            name: "MacBook Air".into(),
            kind: "mac".into(),
            last_seen_ms: 1763452800000,
        };
        assert_eq!(DeviceRecord::read(&r.to_bytes()), Ok(r));
        for (text, expected) in device_cases() {
            assert_eq!(device_outcome(&text), expected, "{text:?}");
        }
    }

    #[test]
    fn the_errors_say_what_to_do() {
        assert!(PairingError::Newer.to_string().contains("Update this app"));
        assert!(GroupFileError::Newer
            .to_string()
            .contains("Update this app"));
        assert!(JoinError::WrongKey.to_string().contains("new pairing code"));
        assert!(PairingError::BadKey.to_string().contains("damaged"));
    }

    // ---- The shared vectors ----

    const VECTORS: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tests/sync-group-vectors.json"
    );

    /// The Mac's `device.sv`, sealed with a fixed nonce so the phone can open
    /// exactly these bytes.
    fn sealed_device() -> Value {
        let record = DeviceRecord {
            format: FORMAT,
            name: "MacBook Air".into(),
            kind: "mac".into(),
            last_seen_ms: 1763452800000,
        };
        let sealed = key(0)
            .seal_with_nonce(device_place(G, MAC), &[0x04; 12], &record.to_bytes())
            .unwrap();
        json!({
            "group_id": G,
            "device_id": MAC,
            "file_name": DEVICE_FILE,
            "sealed": sealed.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "record": {"name": record.name, "kind": record.kind, "last_seen_ms": record.last_seen_ms},
        })
    }

    /// Stop cases: why, this device, the folder's listing, and what is removed
    /// and whether it was the last device (`None`: refused). Written by hand.
    #[allow(clippy::type_complexity)]
    fn stop_cases() -> Vec<(
        &'static str,
        String,
        Vec<String>,
        Option<(Vec<String>, bool)>,
    )> {
        const IPAD: &str = "e5b8d3a1-7c4f-4b2e-a6d9-1f0e3c5b7a29";
        let s = |x: &str| x.to_string();
        let l = |xs: &[String]| xs.to_vec();
        vec![
            (
                "the only device: its folder and group.json go",
                s(MAC),
                l(&[
                    s("group.json"),
                    format!("{MAC}/device.sv"),
                    format!("{MAC}/o/{H}.sv"),
                ]),
                Some((vec![s(MAC), s("group.json")], true)),
            ),
            (
                "another device still syncs: only this device's folder goes",
                s(MAC),
                l(&[
                    s("group.json"),
                    format!("{MAC}/device.sv"),
                    format!("{PHONE}/device.sv"),
                ]),
                Some((vec![s(MAC)], false)),
            ),
            (
                "another device iCloud hasn't downloaded yet still counts",
                s(MAC),
                l(&[
                    s("group.json"),
                    format!("{MAC}/device.sv"),
                    format!("{PHONE}/.device.sv.icloud"),
                ]),
                Some((vec![s(MAC)], false)),
            ),
            (
                "another device's objects alone still count; this device never wrote anything",
                s(MAC),
                l(&[s("group.json"), format!("{PHONE}/o/{H}.sv")]),
                Some((vec![], false)),
            ),
            (
                "this device's conflict copies and stray files go with its folder",
                s(MAC),
                l(&[
                    s("group.json"),
                    format!("{MAC}/o/{H} 2.sv"),
                    format!("{MAC}/.DS_Store"),
                    format!("{PHONE}/a/{H}.sv"),
                ]),
                Some((vec![s(MAC)], false)),
            ),
            (
                "group.json not downloaded yet goes as its placeholder",
                s(MAC),
                l(&[s(".group.json.icloud"), format!("{MAC}/device.sv")]),
                Some((vec![s(MAC), s(".group.json.icloud")], true)),
            ),
            (
                "both group.json and its placeholder listed: both go, in byte order",
                s(MAC),
                l(&[
                    s("group.json"),
                    s(".group.json.icloud"),
                    format!("{MAC}/device.sv"),
                ]),
                Some((vec![s(MAC), s(".group.json.icloud"), s("group.json")], true)),
            ),
            (
                "an empty folder, a stray file and a folder that isn't an id are not devices",
                s(MAC),
                l(&[
                    s("group.json"),
                    format!("{MAC}/device.sv"),
                    s(IPAD),
                    format!("{IPAD}/.DS_Store"),
                    s("Not a device/device.sv"),
                    format!("{}/device.sv", PHONE.to_uppercase()),
                ]),
                Some((vec![s(MAC), s("group.json")], true)),
            ),
            (
                "a name that only begins with this device's id is not its folder",
                s(MAC),
                l(&[
                    s("group.json"),
                    format!("{MAC}/device.sv"),
                    format!("{MAC}x/device.sv"),
                ]),
                Some((vec![s(MAC), s("group.json")], true)),
            ),
            (
                "the phone stops; the Mac's files stay",
                s(PHONE),
                l(&[
                    s("group.json"),
                    format!("{MAC}/device.sv"),
                    format!("{PHONE}/device.sv"),
                    format!("{PHONE}/o/.{H}.sv.icloud"),
                ]),
                Some((vec![s(PHONE)], false)),
            ),
            ("an empty folder", s(MAC), vec![], Some((vec![], true))),
            (
                "not a device id: nothing is removed",
                s("../escape"),
                l(&[s("group.json"), s("../escape/device.sv")]),
                None,
            ),
            (
                "a device id in capitals is not one",
                MAC.to_uppercase(),
                l(&[s("group.json")]),
                None,
            ),
        ]
    }

    fn stop_outcome(own: &str, listing: &[String]) -> Value {
        let listing: Vec<&str> = listing.iter().map(String::as_str).collect();
        match stop_plan(own, &listing) {
            Some(p) => json!({"remove": p.remove, "last": p.last}),
            None => Value::Null,
        }
    }

    #[test]
    fn stopping_removes_this_devices_folder_and_the_last_removes_group_json() {
        for (why, own, listing, expected) in stop_cases() {
            let expected = match expected {
                Some((remove, last)) => json!({"remove": remove, "last": last}),
                None => Value::Null,
            };
            assert_eq!(stop_outcome(&own, &listing), expected, "{why}");
        }
    }

    fn vectors() -> Value {
        json!({
            "about": "Sync group format 1: the folder's names, group.json, device.sv and the pairing code, shared by src-tauri/src/sync/group.rs and the phone's SyncGroup.swift. Test keys only. The expected outcomes are written by hand in group.rs's tests, not taken from either implementation's output. Regenerate with: cargo test --manifest-path src-tauri/Cargo.toml write_group_vectors -- --ignored",
            "format": FORMAT,
            "key": hex32(|i| i as u8),
            "other_key": hex32(|i| 0xa0u8.wrapping_add(i as u8)),
            "ids": id_cases().into_iter().map(|(id, valid)| json!({"id": id, "valid": valid})).collect::<Vec<_>>(),
            "paths": classify_cases().into_iter().map(|(path, entry)| json!({"path": path, "expected": entry})).collect::<Vec<_>>(),
            "pairing_code": {"group": G, "code": format!("sovatela-sync:1:{G}:{KEY0}")},
            "pairing": pairing_cases().into_iter().map(|(code, expected)| json!({"code": code, "expected": expected})).collect::<Vec<_>>(),
            "group_files": group_file_cases().into_iter().map(|(text, expected)| json!({"text": text, "expected": expected})).collect::<Vec<_>>(),
            "join": join_cases().into_iter().map(|(why, fg, fk, g, k, expected)| json!({
                "why": why, "file_group": fg, "file_key": if fk == 0 { "key" } else { "other_key" },
                "group": g, "key": if k == 0 { "key" } else { "other_key" }, "expected": expected,
            })).collect::<Vec<_>>(),
            "devices": device_cases().into_iter().map(|(text, expected)| json!({"text": text, "expected": expected})).collect::<Vec<_>>(),
            "sealed_device": sealed_device(),
            "stop": stop_cases().into_iter().map(|(why, own, listing, expected)| json!({
                "why": why, "own": own, "listing": listing,
                "expected": expected.map(|(remove, last)| json!({"remove": remove, "last": last})),
            })).collect::<Vec<_>>(),
        })
    }

    #[test]
    #[ignore = "writes tests/sync-group-vectors.json; run on purpose when the rules change"]
    fn write_group_vectors() {
        std::fs::write(
            VECTORS,
            serde_json::to_string_pretty(&vectors()).unwrap() + "\n",
        )
        .unwrap();
    }

    #[test]
    fn the_group_vectors_match_the_rules() {
        let file: Value = serde_json::from_str(
            &std::fs::read_to_string(VECTORS).expect("tests/sync-group-vectors.json is missing"),
        )
        .unwrap();
        assert_eq!(file, vectors(), "the cases in group.rs and tests/sync-group-vectors.json differ; regenerate on purpose and update the phone");
        // And the code meets the file, read back as the phone reads it.
        for c in file["pairing"].as_array().unwrap() {
            assert_eq!(
                pairing_outcome(c["code"].as_str().unwrap()),
                c["expected"],
                "{}",
                c["code"]
            );
        }
        for c in file["group_files"].as_array().unwrap() {
            assert_eq!(
                group_file_outcome(c["text"].as_str().unwrap()),
                c["expected"],
                "{}",
                c["text"]
            );
        }
        for c in file["devices"].as_array().unwrap() {
            assert_eq!(
                device_outcome(c["text"].as_str().unwrap()),
                c["expected"],
                "{}",
                c["text"]
            );
        }
        for c in file["paths"].as_array().unwrap() {
            let path = c["path"].as_str().unwrap();
            assert_eq!(
                serde_json::to_value(classify(path)).unwrap(),
                c["expected"],
                "{path}"
            );
        }
        for c in file["stop"].as_array().unwrap() {
            let listing: Vec<String> = serde_json::from_value(c["listing"].clone()).unwrap();
            assert_eq!(
                stop_outcome(c["own"].as_str().unwrap(), &listing),
                c["expected"],
                "{}",
                c["why"]
            );
        }
        let d = &file["sealed_device"];
        let sealed: Vec<u8> = (0..d["sealed"].as_str().unwrap().len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&d["sealed"].as_str().unwrap()[i..i + 2], 16).unwrap())
            .collect();
        let opened = key(0).open(device_place(G, MAC), &sealed).unwrap();
        assert_eq!(
            device_outcome(std::str::from_utf8(&opened).unwrap()),
            ok(d["record"].clone())
        );
        assert!(key(0).open(device_place(G, PHONE), &sealed).is_err());
    }
}
