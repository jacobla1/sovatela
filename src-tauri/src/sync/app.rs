//! Sync in the Mac app: the store over the app's own files, the key in the
//! credential store, the commands Settings → Sync calls, and the round that
//! runs in the background.
//!
//! - **The key** is one more field in the app's single credential item
//!   (`Secrets::sync_group_key`), never in a file and never in the folder.
//! - **The engine's memory** (`engine::State`) and the folder's path are in
//!   `sync.json` beside `settings.json`. It holds the last merged personal
//!   context, which `settings.json` and `memories.json` hold anyway.
//! - **A round** runs a few seconds after a save, and every minute while sync
//!   is on. Rounds never overlap. Recording off pauses sync: nothing is
//!   written to the folder or read from it.
//! - **Every confirmation is a native dialog** in Rust, as for "Delete all
//!   data".
//! - **Removing another device** makes a new key (owner, 2026-11-20): this
//!   Mac replaces `group.json`, removes that device's folder and its own, and
//!   the next round seals everything again with the new key. Any other device
//!   is then left out until it pairs again with the Mac's new code; Settings
//!   names it. The change survives being cut short: the old key is kept
//!   beside the new one until it is done, and the next round finishes it.
//!   A device already left out doesn't hold the key in use, so removing it
//!   only removes its folder.

use super::crypto::{GroupKey, GROUP_KEY_LEN};
use super::engine::{self, LocalMemory, LocalPersonal, Store};
use super::folder::{self, Member};
use super::model::Kind;
use super::{group, pairing, DeviceView, Status};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};
use zeroize::Zeroizing;

const STATE_FILE: &str = "sync.json";
/// How long a round waits after a save, so a reply streaming in saves once
/// per round rather than once per save.
const AFTER_SAVE: Duration = Duration::from_secs(3);
const EVERY: Duration = Duration::from_secs(60);

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    folder: PathBuf,
    state: engine::State,
    /// Devices left out of a new key, until they pair again or are removed.
    /// Named here because their records no longer open.
    #[serde(default)]
    left_out: BTreeMap<String, LeftOut>,
    /// Devices removed: a folder one of them writes again is removed too.
    #[serde(default)]
    removed: BTreeSet<String>,
    /// A new key under way, for removing this device (`finish_new_key`).
    #[serde(default)]
    new_key_for: Option<String>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct LeftOut {
    name: String,
    kind: String,
    last_seen_ms: u64,
}

/// What the last round found, for Settings.
#[derive(Clone, Default)]
struct Last {
    devices: Vec<(String, group::DeviceRecord)>,
    problem: Option<String>,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);
/// Chats the window holds in memory (`engine::Store::is_open`).
static OPEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Held for a whole round, and by every command that changes sync, so they
/// never overlap.
static ROUND: Mutex<()> = Mutex::new(());
static WAKE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// Whether Settings → Sync shows in this build.
pub fn available() -> bool {
    cfg!(target_os = "macos") && (super::ENGINE_READY || preview())
}

/// A development build started with `SOVATELA_SYNC_PREVIEW=1` shows sync
/// before the engine is switched on for everyone, so it can be tried. A
/// release build ignores the variable.
fn preview() -> bool {
    cfg!(debug_assertions) && std::env::var("SOVATELA_SYNC_PREVIEW").as_deref() == Ok("1")
}

// ---- Saved state and the key ----

fn state_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join(STATE_FILE))
}

fn load_saved(app: &tauri::AppHandle) -> Result<Option<Saved>, String> {
    match std::fs::read_to_string(state_path(app)?) {
        Ok(s) => serde_json::from_str(&s)
            .map(Some)
            .map_err(|e| format!("Sync's own record could not be read: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Sync's own record could not be read: {e}")),
    }
}

fn save_saved(app: &tauri::AppHandle, saved: &Saved) -> Result<(), String> {
    let json = serde_json::to_string(saved).map_err(|e| e.to_string())?;
    crate::write_atomic(&state_path(app)?, &json)
}

fn load_key() -> Result<Option<GroupKey>, String> {
    decode_key(&crate::load_secrets()?.sync_group_key)
}

fn load_previous_key() -> Result<Option<GroupKey>, String> {
    decode_key(&crate::load_secrets()?.sync_previous_key)
}

fn decode_key(encoded: &str) -> Result<Option<GroupKey>, String> {
    let encoded = Zeroizing::new(encoded.to_string());
    if encoded.is_empty() {
        return Ok(None);
    }
    let bytes = Zeroizing::new(
        STANDARD
            .decode(encoded.as_bytes())
            .map_err(|_| "The sync key in the credential store is damaged.".to_string())?,
    );
    let bytes: [u8; GROUP_KEY_LEN] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| "The sync key in the credential store is damaged.".to_string())?;
    Ok(Some(GroupKey::from_bytes(bytes)))
}

/// Stores the key, and clears any previous one.
fn store_key(key: Option<&GroupKey>) -> Result<(), String> {
    store_keys(key, None)
}

fn store_keys(key: Option<&GroupKey>, previous: Option<&GroupKey>) -> Result<(), String> {
    let encode =
        |k: Option<&GroupKey>| k.map(|k| STANDARD.encode(k.as_bytes())).unwrap_or_default();
    let (key, previous) = (encode(key), encode(previous));
    crate::update_secrets(|s| {
        s.sync_group_key = key;
        s.sync_previous_key = previous;
    })
}

fn member(saved: &Saved) -> Result<Member, String> {
    let key = load_key()?.ok_or_else(|| {
        "This Mac's sync key is missing from the credential store. Stop syncing, then turn \
         it on again."
            .to_string()
    })?;
    Ok(Member {
        group_id: saved.state.group_id.clone(),
        device_id: saved.state.device_id.clone(),
        key,
    })
}

/// This Mac's name as the person set it (System Settings → General → About).
fn device_name() -> String {
    std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().chars().take(64).collect::<String>())
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .unwrap_or_else(|| "Mac".to_string())
}

// ---- The store ----

/// The app's own files, as the engine sees them.
pub struct AppStore {
    app: tauri::AppHandle,
}

fn token(path: &Path) -> Option<String> {
    let m = std::fs::symlink_metadata(path).ok()?;
    let modified = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some(format!("{}-{modified}", m.len()))
}

fn listed_json(dir: &Path, skip: &[&str]) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if skip.contains(&stem) || !engine::is_store_id(stem) {
            continue;
        }
        if let Some(t) = token(&path) {
            out.push((stem.to_string(), t));
        }
    }
    Ok(out)
}

/// An incoming chat, checked as the app checks its own: its shape, its id and
/// its format. Large inline images move out to assets, as on a save.
fn checked_conversation(id: &str, body: &Value) -> Result<crate::Conversation, String> {
    let mut c: crate::Conversation = serde_json::from_value(body.clone())
        .map_err(|e| format!("A synced chat is not one Sovatela can read: {e}"))?;
    if c.id != id {
        return Err("A synced chat's id doesn't match its name.".into());
    }
    if c.schema > crate::CONV_SCHEMA_VERSION {
        return Err(
            "A synced chat was saved by a newer version of Sovatela. Update this \
                    app to see it."
                .into(),
        );
    }
    c.app = crate::APP_FORMAT_TAG.to_string();
    c.schema = crate::CONV_SCHEMA_VERSION;
    Ok(c)
}

fn checked_project(id: &str, body: &Value) -> Result<crate::Project, String> {
    let p: crate::Project = serde_json::from_value(body.clone())
        .map_err(|e| format!("A synced project is not one Sovatela can read: {e}"))?;
    if p.id != id {
        return Err("A synced project's id doesn't match its name.".into());
    }
    if let Some(why) = crate::project_refusal(&p) {
        return Err(format!("A synced project was not stored: {why}"));
    }
    Ok(p)
}

/// An asset name the app writes: `<id>-<16 hex>`.
fn is_asset_name(name: &str) -> bool {
    name.rsplit_once('-').is_some_and(|(id, h)| {
        engine::is_store_id(id)
            && h.len() == 16
            && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

impl AppStore {
    fn conversations(&self) -> Result<PathBuf, String> {
        crate::conversations_dir(&self.app)
    }

    fn path(&self, kind: Kind, id: &str) -> Result<PathBuf, String> {
        if !engine::is_store_id(id) {
            return Err("invalid id".into());
        }
        match kind {
            Kind::Conversation => Ok(self.conversations()?.join(format!("{id}.json"))),
            Kind::Project => crate::project_path(&self.app, id),
            Kind::PersonalContext => Err("not stored as a file".into()),
        }
    }

    fn asset_path(&self, name: &str) -> Option<PathBuf> {
        is_asset_name(name).then(|| {
            self.conversations()
                .ok()
                .map(|d| d.join("assets").join(name))
        })?
    }
}

impl Store for AppStore {
    fn list(&self, kind: Kind) -> Result<Vec<(String, String)>, String> {
        match kind {
            Kind::Conversation => listed_json(&self.conversations()?, &["index"]),
            Kind::Project => listed_json(&crate::projects_dir(&self.app)?, &[]),
            Kind::PersonalContext => Ok(Vec::new()),
        }
    }

    fn get(&self, kind: Kind, id: &str) -> Result<Option<Value>, String> {
        let path = self.path(kind, id)?;
        if crate::is_cloud_placeholder(&path) || !path.is_file() {
            return Ok(None);
        }
        let max = match kind {
            Kind::Project => crate::MAX_PROJECT_FILE_BYTES as usize,
            _ => crate::MAX_CONVERSATION_BYTES,
        };
        let Ok(text) = crate::read_to_string_capped(&path, max, "A chat") else {
            return Ok(None);
        };
        Ok(serde_json::from_str(&text).ok())
    }

    fn put(&self, kind: Kind, id: &str, body: &Value) -> Result<String, String> {
        let path = self.path(kind, id)?;
        match kind {
            Kind::Conversation => {
                let mut c = checked_conversation(id, body)?;
                // The same claim `save_conversation` makes before it writes:
                // never into a history folder holding files this app didn't
                // write.
                let settings = crate::load_settings(&self.app)?;
                let chosen = crate::history_dir_for(&self.app, &settings)?;
                if !crate::claim_history_dir(&settings.history_dir, &chosen) {
                    return Err("the history folder holds files this app did not write".into());
                }
                let dir = self.conversations()?;
                crate::externalize_assets(&mut c.messages, &dir, id)?;
                let json = serde_json::to_string(&c).map_err(|e| e.to_string())?;
                if json.len() > crate::MAX_CONVERSATION_BYTES {
                    return Err("A synced chat is larger than this app opens.".into());
                }
                crate::write_atomic(&path, &json)?;
                crate::upsert_conv_index(
                    &dir,
                    crate::ConversationMeta {
                        id: c.id,
                        title: c.title,
                        updated_at: c.updated_at,
                        project_id: c.project_id,
                        title_custom: c.title_custom,
                    },
                );
            }
            Kind::Project => {
                let p = checked_project(id, body)?;
                let json = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
                crate::write_atomic(&path, &json)?;
            }
            Kind::PersonalContext => return Err("not stored as a file".into()),
        }
        token(&path).ok_or_else(|| "A synced file vanished as it was written.".into())
    }

    fn remove(&self, kind: Kind, id: &str) -> Result<(), String> {
        let path = self.path(kind, id)?;
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
        if kind == Kind::Conversation {
            if let Ok(p) = crate::compaction_path(&self.app, id) {
                let _ = std::fs::remove_file(p);
            }
            let dir = self.conversations()?;
            crate::delete_assets_of(&dir, id);
            crate::remove_from_conv_index(&dir, id);
        }
        Ok(())
    }

    fn has_asset(&self, name: &str) -> bool {
        self.asset_path(name)
            .and_then(|p| std::fs::symlink_metadata(p).ok())
            .is_some_and(|m| m.is_file())
    }

    fn asset(&self, name: &str) -> Option<Vec<u8>> {
        let path = self.asset_path(name)?;
        if crate::is_cloud_placeholder(&path) {
            return None;
        }
        crate::read_to_string_capped(&path, crate::MAX_CONVERSATION_BYTES, "An image")
            .ok()
            .map(String::into_bytes)
    }

    fn put_asset(&self, name: &str, data: &[u8]) -> Result<(), String> {
        let path = self
            .asset_path(name)
            .ok_or_else(|| "A synced image has a name Sovatela doesn't write.".to_string())?;
        let text = std::str::from_utf8(data)
            .ok()
            .filter(|t| t.starts_with("data:"))
            .ok_or_else(|| "A synced image is not one Sovatela wrote.".to_string())?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        crate::write_atomic(&path, text)
    }

    fn personal(&self) -> Result<LocalPersonal, String> {
        let s = crate::load_settings(&self.app)?;
        let memories = crate::load_memories(&self.app)?
            .into_iter()
            .map(|m| LocalMemory {
                id: m.id,
                text: m.text,
                created_at: m.created_at,
            })
            .collect();
        Ok(LocalPersonal {
            about_you: s.about_you,
            custom_instructions: s.custom_instructions,
            memories,
        })
    }

    fn put_personal(&self, p: &LocalPersonal) -> Result<(), String> {
        let mut s = crate::load_settings(&self.app)?;
        s.about_you = p.about_you.trim().to_string();
        s.custom_instructions = p.custom_instructions.trim().to_string();
        crate::save_settings(&self.app, &s)?;
        let mut memories = p.memories.clone();
        memories.sort_by(|a, b| (&a.created_at, &a.id).cmp(&(&b.created_at, &b.id)));
        let items: Vec<crate::MemoryItem> = memories
            .into_iter()
            .map(|m| crate::MemoryItem {
                id: m.id,
                text: m.text,
                created_at: m.created_at,
            })
            .collect();
        crate::save_memories(&self.app, &items)
    }

    fn is_open(&self, kind: Kind, id: &str) -> bool {
        kind == Kind::Conversation && OPEN.lock().is_ok_and(|o| o.iter().any(|x| x == id))
    }
}

// ---- Rounds ----

/// Asks for a round soon: after a save, or when the window's open chats
/// change.
pub fn poke() {
    let (flag, wake) = &WAKE;
    if let Ok(mut f) = flag.lock() {
        *f = true;
        wake.notify_one();
    }
}

/// Starts the background rounds. Called once, at launch.
pub fn start(app: tauri::AppHandle) {
    if !available() {
        return;
    }
    std::thread::spawn(move || loop {
        let (flag, wake) = &WAKE;
        let poked = match flag.lock() {
            Ok(f) => match wake.wait_timeout_while(f, EVERY, |p| !*p) {
                Ok((mut f, _)) => std::mem::take(&mut *f),
                Err(_) => false,
            },
            Err(_) => false,
        };
        if poked {
            std::thread::sleep(AFTER_SAVE);
        }
        round(&app);
    });
}

fn set_last(last: Option<Last>) {
    if let Ok(mut l) = LAST.lock() {
        *l = last;
    }
}

/// What the last round said was wrong, if anything.
fn current_problem() -> Option<String> {
    LAST.lock()
        .ok()
        .and_then(|l| l.as_ref().and_then(|last| last.problem.clone()))
}

/// One round, and the window told when its problem changes.
///
/// A problem used to reach only Settings → Sync, so sync could stop for an
/// hour with nothing on screen: a rebuilt app waiting for Keychain consent
/// failed every round, silently, until someone happened to open Settings.
/// The window now shows it above the chat (`sync-problem`), and the same
/// event clears it when a round succeeds.
fn round(app: &tauri::AppHandle) {
    let before = current_problem();
    round_inner(app);
    let after = current_problem();
    if before != after {
        let _ = app.emit("sync-problem", after);
    }
}

fn round_inner(app: &tauri::AppHandle) {
    let Ok(_guard) = ROUND.lock() else {
        return;
    };
    let saved = match load_saved(app) {
        Ok(Some(s)) => s,
        Ok(None) => return,
        Err(e) => {
            set_last(Some(Last {
                problem: Some(e),
                ..Last::default()
            }));
            return;
        }
    };
    match crate::load_settings(app) {
        Ok(s) if s.save_history => {}
        _ => {
            set_last(Some(Last {
                problem: Some(
                    "Recording is off, so sync is paused: nothing is sent to the folder or \
                     taken from it until it's on again."
                        .into(),
                ),
                ..Last::default()
            }));
            return;
        }
    }
    let mut saved = saved;
    if let Err(e) = finish_new_key(app, &mut saved) {
        set_last(Some(Last {
            problem: Some(e),
            ..Last::default()
        }));
        return;
    }
    let outcome = member(&saved).and_then(|m| {
        let store = AppStore { app: app.clone() };
        let report = engine::run(&saved.folder, &m, &mut saved.state, &store, now_ms())?;
        tidy_devices(&mut saved, &report);
        Ok(report)
    });
    // Saved either way: a round cut short still wrote what it wrote.
    let kept = save_saved(app, &saved);
    match outcome {
        Ok(report) => {
            for relative in &report.waiting {
                let _ = crate::cloud::start_download(&saved.folder.join(relative));
            }
            let mut problems = report.problems.clone();
            if let Err(e) = kept {
                problems.push(e);
            }
            if report.newer > 0 {
                problems.push(
                    "Another device syncs with a newer version of Sovatela, and some of what \
                     it wrote can't be read here. Update this app."
                        .into(),
                );
            }
            set_last(Some(Last {
                devices: report.devices.into_iter().collect(),
                problem: (!problems.is_empty()).then(|| problems.join("\n\n")),
            }));
            if !report.applied.is_empty() {
                let ids: Vec<String> = report.applied.into_iter().map(|(_, id)| id).collect();
                let _ = app.emit("sync-applied", ids);
            }
        }
        Err(e) => set_last(Some(Last {
            problem: Some(e),
            ..Last::default()
        })),
    }
}

// ---- A new key ----

/// Starts removing `device` with a new key: names the devices that stay
/// (their records won't open once the key changes), records the change, then
/// carries it out.
fn begin_new_key(app: &tauri::AppHandle, saved: &mut Saved, device: &str) -> Result<(), String> {
    let old = member(saved)?;
    let scan = folder::scan(&saved.folder, &old)?;
    for (id, d) in scan.devices {
        if id != old.device_id && id != device {
            saved.left_out.insert(
                id,
                LeftOut {
                    name: d.name,
                    kind: d.kind,
                    last_seen_ms: d.last_seen_ms,
                },
            );
        }
    }
    saved.left_out.remove(device);
    saved.removed.insert(device.to_string());
    saved.new_key_for = Some(device.to_string());
    save_saved(app, saved)?;
    finish_new_key(app, saved)
}

/// Carries out a new key recorded in `saved`, from wherever it was cut short.
/// Each step can run again: the keys are switched once (the old one kept),
/// `group.json` is replaced if it still has the old key, and then the
/// removed device's folder and this Mac's own go. The next round writes
/// everything again under the new key.
fn finish_new_key(app: &tauri::AppHandle, saved: &mut Saved) -> Result<(), String> {
    let Some(removing) = saved.new_key_for.clone() else {
        // A change finished, but cut short before the old key was cleared.
        if load_previous_key()?.is_some() {
            store_keys(load_key()?.as_ref(), None)?;
        }
        return Ok(());
    };
    let old = match load_previous_key()? {
        Some(previous) => previous,
        None => {
            let current = member(saved)?.key;
            let new = GroupKey::generate()?;
            store_keys(Some(&new), Some(&current))?;
            current
        }
    };
    let new = load_key()?
        .ok_or_else(|| "This Mac's sync key is missing from the credential store.".to_string())?;
    let old_member = Member {
        group_id: saved.state.group_id.clone(),
        device_id: saved.state.device_id.clone(),
        key: old,
    };
    folder::replace_key(&saved.folder, &old_member, &new)?;
    folder::remove_device(&saved.folder, &removing)?;
    folder::remove_device(&saved.folder, &saved.state.device_id)?;
    engine::forget_own_files(&mut saved.state);
    saved.new_key_for = None;
    save_saved(app, saved)?;
    store_keys(Some(&new), None)
}

/// After a round: a device left out that pairs again is in the group again;
/// a removed device's folder written again with the old key is removed.
fn tidy_devices(saved: &mut Saved, report: &engine::Report) {
    saved
        .left_out
        .retain(|id, _| !report.devices.contains_key(id));
    saved.removed.retain(|id| !report.devices.contains_key(id));
    for id in report.strangers.intersection(&saved.removed) {
        let _ = folder::remove_device(&saved.folder, id);
    }
}

// ---- What Settings shows ----

pub fn status(app: &tauri::AppHandle) -> Status {
    let mut status = Status {
        available: available(),
        ..Status::default()
    };
    if !status.available {
        return status;
    }
    let saved = match load_saved(app) {
        Ok(Some(s)) => s,
        Ok(None) => return status,
        Err(e) => {
            status.problem = Some(e);
            return status;
        }
    };
    status.on = true;
    status.folder = saved
        .folder
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string);
    let last = LAST.lock().ok().and_then(|l| l.clone()).unwrap_or_default();
    let me = &saved.state.device_id;
    let mut devices: Vec<DeviceView> = last
        .devices
        .iter()
        .map(|(id, d)| DeviceView {
            id: id.clone(),
            name: d.name.clone(),
            kind: d.kind.clone(),
            last_seen_ms: d.last_seen_ms,
            this_device: id == me,
            needs_pairing: false,
        })
        .collect();
    for (id, d) in &saved.left_out {
        if !devices.iter().any(|v| &v.id == id) {
            devices.push(DeviceView {
                id: id.clone(),
                name: d.name.clone(),
                kind: d.kind.clone(),
                last_seen_ms: d.last_seen_ms,
                this_device: false,
                needs_pairing: true,
            });
        }
    }
    if !devices.iter().any(|d| d.this_device) {
        devices.push(DeviceView {
            id: me.clone(),
            name: saved.state.device_name.clone(),
            kind: saved.state.device_kind.clone(),
            last_seen_ms: saved.state.device_written_ms,
            this_device: true,
            needs_pairing: false,
        });
    }
    devices.sort_by_key(|d| (!d.this_device, d.name.to_lowercase()));
    status.devices = devices;
    status.problem = last.problem;
    status
}

// ---- Commands ----

#[tauri::command]
pub async fn sync_turn_on(app: tauri::AppHandle) -> Result<(), String> {
    if !available() {
        return Err("Sync is not available in this version.".into());
    }
    let settings = crate::load_settings(&app)?;
    if !settings.save_history {
        return Err("Turn on recording first: sync sends the chats this Mac records.".into());
    }
    if load_saved(&app)?.is_some() {
        return Err("Sync is already on.".into());
    }
    let history = crate::history_dir_for(&app, &settings)?;
    let config = app.path().app_config_dir().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let ask = crate::confirm_destructive(
            &app,
            "Turn on sync?",
            "Choose a folder in your iCloud Drive next, one used only for sync. All your \
             chats and projects, About you, custom instructions and remembered facts are \
             sealed on this Mac and written there; with a long history, the first sync takes \
             a while. On your iPhone, pair with the code this Mac shows. Your API keys and \
             switches never leave this Mac.",
            "Choose a folder…",
        );
        if !ask {
            return Err(crate::CANCELLED.to_string());
        }
        use tauri_plugin_dialog::DialogExt;
        let picked = app
            .dialog()
            .file()
            .set_title("Choose a folder in iCloud Drive for sync")
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
            .ok_or_else(|| crate::CANCELLED.to_string())?;
        let within = |a: &Path, b: &Path| {
            let (Ok(a), Ok(b)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) else {
                return false;
            };
            a.starts_with(&b) || b.starts_with(&a)
        };
        if within(&picked, &history) || within(&picked, &config) {
            return Err(
                "Choose a folder of its own for sync, not your history folder or one \
                        inside it."
                    .into(),
            );
        }
        let _guard = ROUND.lock().map_err(|_| "Sync is busy.".to_string())?;
        let name = device_name();
        let m = folder::start(&picked, &name, "mac", now_ms())?;
        store_key(Some(&m.key))?;
        let saved = Saved {
            folder: picked,
            state: engine::State {
                group_id: m.group_id.clone(),
                device_id: m.device_id.clone(),
                device_name: name,
                device_kind: "mac".into(),
                device_written_ms: now_ms(),
                ..engine::State::default()
            },
            left_out: BTreeMap::new(),
            removed: BTreeSet::new(),
            new_key_for: None,
        };
        if let Err(e) = save_saved(&app, &saved) {
            let _ = folder::stop(&saved.folder, &m.device_id);
            let _ = store_key(None);
            return Err(e);
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())??;
    poke();
    Ok(())
}

#[derive(serde::Serialize)]
pub struct ShownCode {
    image: String,
}

/// The pairing code, drawn. While it is up, the window can't be captured by
/// screenshots or screen sharing.
#[tauri::command]
pub fn sync_show_code(app: tauri::AppHandle) -> Result<ShownCode, String> {
    let saved = load_saved(&app)?.ok_or_else(|| "Sync is off.".to_string())?;
    let m = member(&saved)?;
    let image = pairing::pairing_image(&m.group_id, &m.key)
        .ok_or_else(|| "The pairing code could not be drawn.".to_string())?;
    if let Some(w) = app.get_webview_window("main") {
        w.set_content_protected(true).map_err(|e| e.to_string())?;
    }
    Ok(ShownCode {
        image: image.to_string(),
    })
}

#[tauri::command]
pub fn sync_hide_code(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("main") {
        w.set_content_protected(false).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Removes another device from sync, after a native confirmation. One that
/// holds the key in use is removed with a new key; one already left out of a
/// new key only has its folder removed.
#[tauri::command]
pub async fn sync_remove_device(app: tauri::AppHandle, device: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let saved = load_saved(&app)?.ok_or_else(|| "Sync is off.".to_string())?;
        if !group::is_id(&device) || device == saved.state.device_id {
            return Err("That is not another device in this sync group.".into());
        }
        let left_out = saved.left_out.get(&device).cloned();
        let name = left_out
            .as_ref()
            .map(|d| d.name.clone())
            .or_else(|| {
                LAST.lock().ok().and_then(|l| {
                    l.as_ref()?
                        .devices
                        .iter()
                        .find(|(id, _)| *id == device)
                        .map(|(_, d)| d.name.clone())
                })
            })
            .ok_or_else(|| "That device is no longer in this sync group.".to_string())?;
        let message = if left_out.is_some() {
            format!(
                "{name} was left out when sync last changed its key, so it can't read anything \
                 written since. Its old sealed files are removed from the sync folder."
            )
        } else {
            format!(
                "This Mac makes a new sync key, removes {name}'s sealed files from the sync \
                 folder, and seals everything again with the new key, so {name} can't read \
                 what is written from now on. What it already has stays on it. Any other \
                 iPhone that syncs asks to pair again: scan this Mac's new code on it."
            )
        };
        let ask = crate::confirm_destructive(
            &app,
            &format!("Remove {name} from sync?"),
            &message,
            "Remove",
        );
        if !ask {
            return Err(crate::CANCELLED.to_string());
        }
        let _guard = ROUND.lock().map_err(|_| "Sync is busy.".to_string())?;
        let mut saved = load_saved(&app)?.ok_or_else(|| "Sync is off.".to_string())?;
        if saved.left_out.contains_key(&device) {
            folder::remove_device(&saved.folder, &device)?;
            saved.left_out.remove(&device);
            saved.removed.insert(device);
            save_saved(&app, &saved)
        } else {
            begin_new_key(&app, &mut saved, &device)
        }
    })
    .await
    .map_err(|e| e.to_string())??;
    poke();
    Ok(())
}

/// Stops sync on this Mac without asking: for "Delete all data", which asked.
pub fn stop_quietly(app: &tauri::AppHandle) -> Result<(), String> {
    let _guard = ROUND.lock().map_err(|_| "Sync is busy.".to_string())?;
    let Some(saved) = load_saved(app)? else {
        return Ok(());
    };
    // The folder may be gone or unreachable; the key and record go anyway.
    let removed = folder::stop(&saved.folder, &saved.state.device_id);
    store_key(None)?;
    match std::fs::remove_file(state_path(app)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    set_last(None);
    removed.map(|_| ()).map_err(|e| {
        format!(
            "Sync is off on this Mac, but its files in the sync folder could not all be \
             removed: {e}"
        )
    })
}

pub fn is_on(app: &tauri::AppHandle) -> bool {
    matches!(load_saved(app), Ok(Some(_)))
}

#[tauri::command]
pub async fn sync_stop(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ask = crate::confirm_destructive(
            &app,
            "Stop syncing on this Mac?",
            "This Mac's sealed files are removed from the sync folder, and its sync key is \
             deleted. Your chats, projects and personal context on this Mac stay as they are. \
             Your other devices keep what they have.",
            "Stop syncing",
        );
        if !ask {
            return Err(crate::CANCELLED.to_string());
        }
        stop_quietly(&app)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The chats the window holds in memory: the one on screen and any still
/// answering in the background.
#[tauri::command]
pub fn sync_viewing(ids: Vec<String>) {
    if let Ok(mut o) = OPEN.lock() {
        *o = ids.into_iter().take(64).collect();
    }
    poke();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_incoming_chat_is_checked_as_the_apps_own_are() {
        let ok = json!({"id": "c1", "title": "Rome", "updated_at": "1", "messages": []});
        let c = checked_conversation("c1", &ok).unwrap();
        assert_eq!(c.app, crate::APP_FORMAT_TAG);
        assert!(checked_conversation("c2", &ok).is_err(), "id must match");
        let newer = json!({"id": "c1", "title": "x", "updated_at": "1", "messages": [],
                           "schema": crate::CONV_SCHEMA_VERSION + 1});
        assert!(checked_conversation("c1", &newer)
            .err()
            .unwrap()
            .contains("newer"));
        assert!(checked_conversation("c1", &json!({"id": "c1"})).is_err());
    }

    #[test]
    fn an_incoming_project_is_held_to_the_apps_limits() {
        let ok = json!({"id": "p1", "name": "Thesis", "instructions": "", "files": []});
        assert!(checked_project("p1", &ok).is_ok());
        assert!(checked_project("p2", &ok).is_err());
        let big = json!({"id": "p1", "name": "x", "instructions": "a".repeat(20_001), "files": []});
        assert!(checked_project("p1", &big).is_err());
    }

    #[test]
    fn only_asset_names_the_app_writes_are_used() {
        assert!(is_asset_name("c1-0123456789abcdef"));
        assert!(is_asset_name("8e0c-uuid-0123456789abcdef"));
        assert!(!is_asset_name("../x-0123456789abcdef"));
        assert!(!is_asset_name("C:secret-0123456789abcdef"));
        assert!(!is_asset_name("c1-0123"));
        assert!(!is_asset_name("c1"));
    }

    #[test]
    fn the_preview_needs_a_development_build() {
        // In a release build the variable does nothing.
        if !cfg!(debug_assertions) {
            assert!(!preview());
        }
    }

    #[test]
    fn a_record_from_before_new_keys_still_reads() {
        let saved: Saved = serde_json::from_value(json!({
            "folder": "/tmp/x",
            "state": {"group_id": "g", "device_id": "d", "device_name": "Mac", "device_kind": "mac"},
        }))
        .unwrap();
        assert!(saved.left_out.is_empty() && saved.removed.is_empty());
        assert!(saved.new_key_for.is_none());
    }

    #[test]
    fn a_device_that_pairs_again_is_no_longer_left_out() {
        let f = std::env::temp_dir().join(format!("sovatela-tidy-{}", group::new_id().unwrap()));
        let (back, waiting, removed) = (
            group::new_id().unwrap(),
            group::new_id().unwrap(),
            group::new_id().unwrap(),
        );
        std::fs::create_dir_all(f.join(&removed)).unwrap();
        let left = |name: &str| LeftOut {
            name: name.into(),
            kind: "iphone".into(),
            last_seen_ms: 1,
        };
        let mut saved = Saved {
            folder: f.clone(),
            state: engine::State::default(),
            left_out: BTreeMap::from([
                (back.clone(), left("iPhone")),
                (waiting.clone(), left("iPad")),
            ]),
            removed: BTreeSet::from([removed.clone()]),
            new_key_for: None,
        };
        let report = engine::Report {
            devices: BTreeMap::from([(
                back.clone(),
                group::DeviceRecord {
                    format: 1,
                    name: "iPhone".into(),
                    kind: "iphone".into(),
                    last_seen_ms: 2,
                },
            )]),
            strangers: BTreeSet::from([waiting.clone(), removed.clone()]),
            ..engine::Report::default()
        };
        tidy_devices(&mut saved, &report);
        assert_eq!(saved.left_out.keys().collect::<Vec<_>>(), [&waiting]);
        // A removed device that wrote again with the old key: its folder goes.
        assert!(!f.join(&removed).exists());
        let _ = std::fs::remove_dir_all(&f);
    }
}
