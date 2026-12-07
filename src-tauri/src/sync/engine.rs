//! One round of sync: what changed here goes into this device's folder, and
//! what the folder holds comes back here. The app runs it after a save and
//! now and then; it can also run with nothing changed, and then does nothing.
//!
//! It reaches the app's data only through [`Store`], so it is tested against
//! a store in memory and the app supplies one over its own files. Its own
//! memory between rounds is [`State`], which the app keeps beside its
//! settings.
//!
//! # Outgoing
//!
//! - **A chat or a project that changed here** is sealed and written as this
//!   device's version. "Changed" is decided from a token the store gives for
//!   each object (its size and modification time), so a chat that didn't
//!   change is not read at all. A changed token whose content is the same
//!   writes nothing.
//! - **One that was deleted here** is written as a tombstone. If many vanish at
//!   once (more than half, and more than ten), nothing is written and the
//!   round reports it: that is a history folder that moved or can't be read,
//!   not someone deleting their chats, and tombstones would delete them on
//!   every other device.
//! - **Images** a chat refers to (`asset://<chat>-<hash>`) are sealed as
//!   assets of their own, once each, and removed from the folder when no
//!   version this device wrote refers to them any more.
//!
//! # Incoming
//!
//! For every object, the versions in the folder are merged (`model`):
//!
//! - **The current version** is applied here, if it isn't already: written,
//!   or for a deletion, removed. A chat's images are fetched first; one that
//!   iCloud hasn't downloaded yet holds the chat back until a later round,
//!   rather than showing it with a broken image.
//! - **A version kept because it was made at the same time** is saved as a
//!   copy, "… (from Studio Mac)", by the device that made it, and only by
//!   that device. It still has that version's images, and only one device
//!   writing the copy means one copy. That device then writes a version that
//!   has seen every other, so the copy is made once.
//! - **A deletion that reached this device's own copy** is written over it
//!   (`model::replaces_own_copy`), so the deleted chat doesn't live on in this
//!   device's folder.
//!
//! # What the folder lost
//!
//! A version this device holds can vanish from the folder: the device that
//! wrote it stopped syncing (its folder goes with it), it was left out of a
//! new key (its files no longer open), or this device's own folder was
//! emptied for a new key. The folder then holds an older version, or none.
//!
//! - **An older version is not applied over a newer one** this device already
//!   holds: only a version the one here hasn't seen is news.
//! - **What the folder lost is written again** as this device's version, one
//!   that has seen the lost one, so it stays the newest and a device that
//!   joins later gets it. Not while a file of that object is still in iCloud,
//!   or a device writes a format newer than this one: then the folder may
//!   still have it.
//!
//! # The personal context
//!
//! About you, the custom instructions and the memories are one object, merged
//! by part (`model::merge_personal_context`). The engine keeps the last merged
//! context with its stamps; a field or memory that differs here from that is a
//! change made here, and gets a new stamp.
//!
//! # Ids
//!
//! An id from another device is used only if it is letters, digits, `-` and
//! `_`, as every id the app makes is. The Mac stores an object under its id,
//! and drops any other character from a file name, so two ids differing only
//! there would share one file.

use super::folder::{self, Asset, GroupState, Member};
use super::group::DeviceRecord;
use super::model::{
    copy_id, merge_personal_context, stamp_change, Envelope, Hlc, Kind, Memory, MergedContext,
    PersonalContext, Stamp, TextField, FORMAT,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The personal context's object id: one per group.
pub const PERSONAL_ID: &str = "personal_context";
/// How often this device's record is rewritten to say it is still here.
pub const DEVICE_REFRESH_MS: u64 = 60 * 60 * 1000;
/// The longest id taken from another device.
const MAX_ID_LEN: usize = 200;

/// The app's data, as the engine sees it. Bodies are JSON as the app stores
/// them; a chat's images are `asset://` references, with the data apart.
pub trait Store {
    /// Every stored chat or project: its id, and a token that changes when it
    /// does. A chat whose contents are in iCloud and not here is listed too.
    fn list(&self, kind: Kind) -> Result<Vec<(String, String)>, String>;
    /// `None` when it isn't here or can't be read now (not downloaded).
    fn get(&self, kind: Kind, id: &str) -> Result<Option<Value>, String>;
    /// Stores a chat or project from another device, checked as the app
    /// checks its own. Returns the token it now has.
    fn put(&self, kind: Kind, id: &str, body: &Value) -> Result<String, String>;
    fn remove(&self, kind: Kind, id: &str) -> Result<(), String>;
    fn has_asset(&self, name: &str) -> bool;
    fn asset(&self, name: &str) -> Option<Vec<u8>>;
    fn put_asset(&self, name: &str, data: &[u8]) -> Result<(), String>;
    fn personal(&self) -> Result<LocalPersonal, String>;
    fn put_personal(&self, personal: &LocalPersonal) -> Result<(), String>;
    /// Whether the window holds this object in memory: the chat on screen, or
    /// one still answering in the background. Its next save would write
    /// what the window holds over anything applied now, so nothing is applied
    /// to it until it is closed; an edit made meanwhile is then a version made
    /// at the same time as the newer one, and both are kept.
    fn is_open(&self, _kind: Kind, _id: &str) -> bool {
        false
    }
}

/// The personal context as the app stores it, without stamps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalPersonal {
    pub about_you: String,
    pub custom_instructions: String,
    pub memories: Vec<LocalMemory>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalMemory {
    pub id: String,
    pub text: String,
    pub created_at: String,
}

/// What this device last knew of one object.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Known {
    /// The version it holds: one it wrote, or one it applied.
    pub stamp: Stamp,
    /// The store's token when it was last written or read.
    #[serde(default)]
    pub token: String,
    /// SHA-256 of the body as last written or applied.
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub deleted: bool,
    /// The images this device's own version refers to.
    #[serde(default)]
    pub assets: Vec<String>,
}

/// The engine's memory between rounds. Kept by the app, beside its settings;
/// the key is not in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub group_id: String,
    pub device_id: String,
    pub device_name: String,
    pub device_kind: String,
    #[serde(default)]
    pub clock: Hlc,
    #[serde(default)]
    pub device_written_ms: u64,
    /// By `kind/id`.
    #[serde(default)]
    pub objects: BTreeMap<String, Known>,
    /// The personal context as last merged, with its stamps.
    #[serde(default)]
    pub personal: Option<PersonalContext>,
    #[serde(default)]
    pub personal_stamp: Option<Stamp>,
    /// Assets in this device's folder.
    #[serde(default)]
    pub assets: BTreeSet<String>,
}

/// What one round did and found.
#[derive(Debug, Default)]
pub struct Report {
    pub devices: BTreeMap<String, DeviceRecord>,
    /// Files iCloud hasn't downloaded yet (relative paths in the folder).
    pub waiting: Vec<String>,
    pub refused: usize,
    pub newer: usize,
    /// Objects changed here by this round, so the interface can refresh.
    pub applied: Vec<(Kind, String)>,
    pub written: usize,
    /// Objects with a newer version waiting until the window closes them.
    pub held: usize,
    /// Things the person should know; the round went on regardless.
    pub problems: Vec<String>,
    /// Device folders whose record doesn't open with this key
    /// (`folder::Scan::strangers`).
    pub strangers: BTreeSet<String>,
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Conversation => "conversation",
        Kind::Project => "project",
        Kind::PersonalContext => "personal_context",
    }
}

fn key(kind: Kind, id: &str) -> String {
    format!("{}/{id}", kind_name(kind))
}

fn parse_key(k: &str) -> Option<(Kind, &str)> {
    let (kind, id) = k.split_once('/')?;
    let kind = match kind {
        "conversation" => Kind::Conversation,
        "project" => Kind::Project,
        _ => return None,
    };
    Some((kind, id))
}

/// Forgets what this device had written to the folder, once its own folder
/// was emptied: for a new key (removing a device), or pairing again after
/// one. What it knows of every object stays; the next round writes again
/// whatever the folder then lacks (see "What the folder lost").
pub fn forget_own_files(state: &mut State) {
    state.assets.clear();
    for known in state.objects.values_mut() {
        known.assets.clear();
    }
    state.device_written_ms = 0;
}

fn flatten(m: MergedContext) -> PersonalContext {
    PersonalContext {
        about_you: m.about_you.map(|t| t.current),
        custom_instructions: m.custom_instructions.map(|t| t.current),
        memories: m.memories,
    }
}

/// Whether `id` can be stored under its own name (see the module docs).
pub fn is_store_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn hash(body: &Value) -> String {
    let bytes = serde_json::to_vec(body).unwrap_or_default();
    Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Whether `name` is one of chat `id`'s images: `<id>-<16 hex>`, the only
/// shape the app writes.
fn is_asset_of(name: &str, id: &str) -> bool {
    name.strip_prefix(id)
        .and_then(|r| r.strip_prefix('-'))
        .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The images a chat refers to that are its own.
fn asset_refs(body: &Value, id: &str) -> Vec<String> {
    fn walk(v: &Value, id: &str, out: &mut BTreeSet<String>) {
        match v {
            Value::String(s) => {
                if let Some(name) = s.strip_prefix("asset://") {
                    if is_asset_of(name, id) {
                        out.insert(name.to_string());
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|i| walk(i, id, out)),
            Value::Object(map) => map.values().for_each(|i| walk(i, id, out)),
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    walk(body, id, &mut out);
    out.into_iter().collect()
}

/// Points a copy's image references at names of its own.
fn rename_asset_refs(body: &mut Value, from: &str, to: &str) {
    match body {
        Value::String(s) => {
            if let Some(name) = s.strip_prefix("asset://") {
                if is_asset_of(name, from) {
                    *s = format!("asset://{to}{}", &name[from.len()..]);
                }
            }
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|i| rename_asset_refs(i, from, to)),
        Value::Object(map) => map
            .values_mut()
            .for_each(|i| rename_asset_refs(i, from, to)),
        _ => {}
    }
}

struct Round<'a> {
    root: &'a Path,
    member: &'a Member,
    state: &'a mut State,
    store: &'a dyn Store,
    now: u64,
    scan: folder::Scan,
    report: Report,
}

/// One round. An error means nothing more could be done this round (the
/// folder or the app's own data can't be read); what it wrote before that
/// stays, and `state` says so.
pub fn run(
    root: &Path,
    member: &Member,
    state: &mut State,
    store: &dyn Store,
    now_ms: u64,
) -> Result<Report, String> {
    match folder::group_state(root, &member.group_id, &member.key) {
        GroupState::Ok => {}
        GroupState::Missing => {
            return Err(
                "The sync folder's group.json is gone: another device stopped \
                        syncing, and found no other device in the folder. Stop syncing \
                        here, then turn it on again."
                    .into(),
            )
        }
        GroupState::WrongKey => {
            return Err(
                "The sync folder has a new key that this device doesn't hold. If a device \
                 was removed on your Mac, pair this one again with the code the Mac shows; \
                 otherwise stop syncing here."
                    .into(),
            )
        }
        other => return Err(other.message().unwrap_or_default().to_string()),
    }
    folder::sweep_parts(root, &member.device_id);
    let scan = folder::scan(root, member)?;
    let mut round = Round {
        root,
        member,
        state,
        store,
        now: now_ms,
        report: Report {
            devices: scan.devices.clone(),
            waiting: scan.waiting.clone(),
            refused: scan.refused,
            newer: scan.newer,
            strangers: scan.strangers.clone(),
            ..Report::default()
        },
        scan,
    };
    round.observe();
    round.device()?;
    round.restore()?;
    round.outgoing(Kind::Conversation)?;
    round.outgoing(Kind::Project)?;
    if round.incoming()? {
        // Copies made this round are written now, not a round later.
        round.outgoing(Kind::Conversation)?;
        round.outgoing(Kind::Project)?;
    }
    round.personal()?;
    round.collect_assets()?;
    round.report.waiting.sort();
    round.report.waiting.dedup();
    Ok(round.report)
}

impl Round<'_> {
    fn me(&self) -> &str {
        &self.member.device_id
    }

    /// Moves the clock past every stamp in the folder.
    fn observe(&mut self) {
        let newest = self
            .scan
            .objects
            .values()
            .flatten()
            .map(|e| e.stamp.hlc)
            .max();
        if let Some(h) = newest {
            self.state.clock = self.state.clock.observe(h, self.now);
        }
    }

    fn device(&mut self) -> Result<(), String> {
        let stale = self.now.saturating_sub(self.state.device_written_ms) >= DEVICE_REFRESH_MS;
        if stale || !self.scan.devices.contains_key(self.me()) {
            folder::write_device(
                self.root,
                self.member,
                &self.state.device_name,
                &self.state.device_kind,
                self.now,
            )?;
            self.state.device_written_ms = self.now;
            self.report.devices.insert(
                self.me().to_string(),
                DeviceRecord {
                    format: FORMAT,
                    name: self.state.device_name.clone(),
                    kind: self.state.device_kind.clone(),
                    last_seen_ms: self.now,
                },
            );
        }
        Ok(())
    }

    /// Whether a file of object `id` is in the folder but not downloaded.
    fn waiting_for(&self, id: &str) -> bool {
        let tail = format!("/o/{}", self.member.key.object_file_name(id));
        self.scan.waiting.iter().any(|p| p.ends_with(&tail))
    }

    /// Writes again what the folder lost (see the module documentation): a
    /// deletion now, a chat or project by `outgoing`, which reads it afresh.
    fn restore(&mut self) -> Result<(), String> {
        if self.scan.newer > 0 {
            return Ok(());
        }
        let lost: Vec<(Kind, String, Known)> = self
            .state
            .objects
            .iter()
            .filter_map(|(k, known)| {
                let (kind, id) = parse_key(k)?;
                let held = self
                    .scan
                    .objects
                    .get(id)
                    .is_some_and(|vs| vs.iter().any(|e| e.stamp.knew(&known.stamp)));
                (!held && !self.waiting_for(id)).then(|| (kind, id.to_string(), known.clone()))
            })
            .collect();
        for (kind, id, known) in lost {
            if known.deleted {
                self.write_tombstone(kind, &id, &[&known.stamp])?;
            } else if let Some(k) = self.state.objects.get_mut(&key(kind, &id)) {
                k.token.clear();
                k.hash.clear();
            }
        }
        Ok(())
    }

    fn stamp(&mut self, from: &[&Stamp]) -> Stamp {
        let (stamp, clock) = stamp_change(self.me(), self.state.clock, self.now, from);
        self.state.clock = clock;
        stamp
    }

    /// Puts `envelope` in place of this device's version in the scan, so the
    /// merge that follows sees what was just written.
    fn replace_own(&mut self, envelope: Envelope) {
        let me = self.member.device_id.clone();
        let versions = self.scan.objects.entry(envelope.id.clone()).or_default();
        versions.retain(|e| e.stamp.device != me);
        versions.push(envelope);
    }

    /// Writes this device's version of a chat or project.
    fn write_version(
        &mut self,
        kind: Kind,
        id: &str,
        body: Value,
        from: &[&Stamp],
        token: String,
    ) -> Result<Stamp, String> {
        let stamp = self.stamp(from);
        let assets = if kind == Kind::Conversation {
            asset_refs(&body, id)
        } else {
            Vec::new()
        };
        for name in &assets {
            if !self.state.assets.contains(name) {
                if let Some(data) = self.store.asset(name) {
                    folder::write_asset(self.root, self.member, name, &data)?;
                    self.state.assets.insert(name.clone());
                }
            }
        }
        let hash = hash(&body);
        let envelope = Envelope {
            format: FORMAT,
            kind,
            id: id.to_string(),
            stamp: stamp.clone(),
            deleted: false,
            body,
        };
        folder::write_object(self.root, self.member, &envelope)?;
        self.replace_own(envelope);
        self.state.objects.insert(
            key(kind, id),
            Known {
                stamp: stamp.clone(),
                token,
                hash,
                deleted: false,
                assets,
            },
        );
        self.report.written += 1;
        Ok(stamp)
    }

    fn write_tombstone(&mut self, kind: Kind, id: &str, from: &[&Stamp]) -> Result<(), String> {
        let stamp = self.stamp(from);
        let envelope = Envelope::tombstone(kind, id, stamp.clone());
        folder::write_object(self.root, self.member, &envelope)?;
        self.replace_own(envelope);
        self.state.objects.insert(
            key(kind, id),
            Known {
                stamp,
                deleted: true,
                ..Known::default()
            },
        );
        self.report.written += 1;
        Ok(())
    }

    fn outgoing(&mut self, kind: Kind) -> Result<(), String> {
        let listed = self.store.list(kind)?;
        let present: BTreeSet<&str> = listed.iter().map(|(id, _)| id.as_str()).collect();
        for (id, token) in &listed {
            if !is_store_id(id) {
                continue;
            }
            let known = self.state.objects.get(&key(kind, id)).cloned();
            if known
                .as_ref()
                .is_some_and(|k| !k.deleted && k.token == *token)
            {
                continue;
            }
            let Some(body) = self.store.get(kind, id)? else {
                continue;
            };
            if let Some(k) = known
                .as_ref()
                .filter(|k| !k.deleted && k.hash == hash(&body))
            {
                let mut k = k.clone();
                k.token = token.clone();
                self.state.objects.insert(key(kind, id), k);
                continue;
            }
            let from: Vec<Stamp> = known.iter().map(|k| k.stamp.clone()).collect();
            let from: Vec<&Stamp> = from.iter().collect();
            self.write_version(kind, id, body, &from, token.clone())?;
        }

        let prefix = format!("{}/", kind_name(kind));
        let gone: Vec<(String, Stamp)> = self
            .state
            .objects
            .iter()
            .filter_map(|(k, known)| {
                let id = k.strip_prefix(&prefix)?;
                (!known.deleted && !present.contains(id))
                    .then(|| (id.to_string(), known.stamp.clone()))
            })
            .collect();
        let held = self
            .state
            .objects
            .iter()
            .filter(|(k, known)| k.starts_with(&prefix) && !known.deleted)
            .count();
        if gone.len() > 10 && gone.len() * 2 > held {
            self.report.problems.push(format!(
                "{} {}s that were synced are no longer here. Sync has not deleted them on \
                 your other devices, in case the folder they are kept in moved or can't be \
                 read. If you did delete them, delete them on the other devices too.",
                gone.len(),
                kind_name(kind).replace('_', " ")
            ));
            return Ok(());
        }
        for (id, stamp) in gone {
            self.write_tombstone(kind, &id, &[&stamp])?;
        }
        Ok(())
    }

    /// Fetches the images an incoming chat refers to. False while one is
    /// still in iCloud.
    fn fetch_assets(&mut self, id: &str, body: &Value, first: &str) -> Result<bool, String> {
        let mut devices: Vec<&str> = vec![first];
        devices.extend(
            self.scan
                .devices
                .keys()
                .map(String::as_str)
                .filter(|d| *d != first),
        );
        let mut ready = true;
        for name in asset_refs(body, id) {
            if self.store.has_asset(&name) {
                continue;
            }
            match folder::read_asset(self.root, self.member, &devices, &name) {
                Asset::Found(data) => self.store.put_asset(&name, &data)?,
                Asset::Waiting(path) => {
                    self.report.waiting.push(path);
                    ready = false;
                }
                // Not in any folder: shown as a missing image, as a missing
                // asset file already is.
                Asset::Missing => {}
            }
        }
        Ok(ready)
    }

    /// Applies what the folder holds. Returns whether it made a copy.
    fn incoming(&mut self) -> Result<bool, String> {
        let mut copied = false;
        let merged = self.scan.merged(self.member);
        for (id, (m, replace_own_copy)) in merged {
            let kind = m.current.kind;
            if kind == Kind::PersonalContext || id == PERSONAL_ID {
                continue;
            }
            if !is_store_id(&id) {
                self.report.refused += 1;
                continue;
            }
            let k = key(kind, &id);
            let known = self.state.objects.get(&k).cloned();
            // News only if the version here hasn't seen it: an older one,
            // left after a newer one's device stopped, is not applied.
            let pending = known
                .as_ref()
                .is_none_or(|kn| !kn.stamp.knew(&m.current.stamp));
            if pending && self.store.is_open(kind, &id) {
                self.report.held += 1;
                continue;
            }
            if pending {
                if m.current.deleted {
                    self.store.remove(kind, &id)?;
                    self.state.objects.insert(
                        k.clone(),
                        Known {
                            stamp: m.current.stamp.clone(),
                            deleted: true,
                            ..Known::default()
                        },
                    );
                    self.report.applied.push((kind, id.clone()));
                } else {
                    let mut body = m.current.body.clone();
                    if let Some(obj) = body.as_object_mut() {
                        obj.insert("id".into(), Value::String(id.clone()));
                    }
                    if kind == Kind::Conversation
                        && !self.fetch_assets(&id, &body, &m.current.stamp.device)?
                    {
                        continue;
                    }
                    match self.store.put(kind, &id, &body) {
                        Ok(token) => {
                            self.state.objects.insert(
                                k.clone(),
                                Known {
                                    stamp: m.current.stamp.clone(),
                                    token,
                                    hash: hash(&body),
                                    deleted: false,
                                    assets: known.map(|kn| kn.assets).unwrap_or_default(),
                                },
                            );
                            self.report.applied.push((kind, id.clone()));
                        }
                        Err(e) => {
                            self.report.problems.push(e);
                            continue;
                        }
                    }
                }
            }

            let mine: Vec<&Envelope> = m
                .kept
                .iter()
                .filter(|e| e.stamp.device == self.member.device_id)
                .collect();
            for kept in &mine {
                copied |= self.make_copy(kind, &id, kept)?;
            }
            if !mine.is_empty() || replace_own_copy {
                let from: Vec<Stamp> = self
                    .scan
                    .objects
                    .get(&id)
                    .into_iter()
                    .flatten()
                    .map(|e| e.stamp.clone())
                    .collect();
                let from: Vec<&Stamp> = from.iter().collect();
                if m.current.deleted {
                    self.write_tombstone(kind, &id, &from)?;
                } else {
                    let token = self
                        .state
                        .objects
                        .get(&k)
                        .map(|kn| kn.token.clone())
                        .unwrap_or_default();
                    self.write_version(kind, &id, m.current.body.clone(), &from, token)?;
                }
            }
        }
        Ok(copied)
    }

    /// Saves a version of this device's that another replaced without seeing
    /// it, as a separate chat or project. Returns whether it made one.
    fn make_copy(&mut self, kind: Kind, id: &str, kept: &Envelope) -> Result<bool, String> {
        let cid = copy_id(id, kept);
        if !is_store_id(&cid)
            || self.state.objects.contains_key(&key(kind, &cid))
            || self.store.get(kind, &cid)?.is_some()
        {
            return Ok(false);
        }
        let from = self
            .scan
            .devices
            .get(&kept.stamp.device)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| self.state.device_name.clone());
        let mut body = kept.body.clone();
        let label = match kind {
            Kind::Project => "name",
            _ => "title",
        };
        if let Some(obj) = body.as_object_mut() {
            let was = obj
                .get(label)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            obj.insert(label.into(), Value::String(format!("{was} (from {from})")));
            obj.insert("id".into(), Value::String(cid.clone()));
            if kind == Kind::Conversation {
                obj.insert("title_custom".into(), Value::Bool(true));
            }
        }
        if kind == Kind::Conversation {
            let devices: Vec<String> = self.scan.devices.keys().cloned().collect();
            let devices: Vec<&str> = devices.iter().map(String::as_str).collect();
            for name in asset_refs(&body, id) {
                let new = format!("{cid}{}", &name[id.len()..]);
                let data = match self.store.asset(&name) {
                    Some(d) => Some(d),
                    None => match folder::read_asset(self.root, self.member, &devices, &name) {
                        Asset::Found(d) => Some(d),
                        _ => None,
                    },
                };
                if let Some(data) = data {
                    self.store.put_asset(&new, &data)?;
                }
            }
            rename_asset_refs(&mut body, id, &cid);
        }
        match self.store.put(kind, &cid, &body) {
            Ok(_) => {
                self.report.applied.push((kind, cid));
                Ok(true)
            }
            Err(e) => {
                self.report.problems.push(e);
                Ok(false)
            }
        }
    }

    fn personal(&mut self) -> Result<(), String> {
        let local = self.store.personal()?;
        let mut mine = self.state.personal.clone().unwrap_or_default();
        let mut changed = false;

        for (field, text) in [
            (&mut mine.about_you, &local.about_you),
            (&mut mine.custom_instructions, &local.custom_instructions),
        ] {
            let current = field.as_ref().map(|f| f.text.as_str()).unwrap_or("");
            if current != text.as_str() {
                let from: Vec<Stamp> = field.iter().map(|f| f.stamp.clone()).collect();
                let from: Vec<&Stamp> = from.iter().collect();
                let (stamp, clock) =
                    stamp_change(&self.member.device_id, self.state.clock, self.now, &from);
                self.state.clock = clock;
                *field = Some(TextField {
                    text: text.clone(),
                    stamp,
                });
                changed = true;
            }
        }

        let here: BTreeMap<&str, &LocalMemory> =
            local.memories.iter().map(|m| (m.id.as_str(), m)).collect();
        for lm in &local.memories {
            if !is_store_id(&lm.id) {
                continue;
            }
            let same = mine
                .memories
                .iter()
                .any(|m| m.id == lm.id && !m.deleted && m.text == lm.text);
            if !same {
                self.state.clock = self.state.clock.tick(self.now);
                mine.memories.retain(|m| m.id != lm.id);
                mine.memories.push(Memory {
                    id: lm.id.clone(),
                    text: lm.text.clone(),
                    created_at: lm.created_at.clone(),
                    hlc: self.state.clock,
                    device: self.member.device_id.clone(),
                    deleted: false,
                });
                changed = true;
            }
        }
        for m in mine.memories.iter_mut() {
            if !m.deleted && !here.contains_key(m.id.as_str()) {
                self.state.clock = self.state.clock.tick(self.now);
                m.hlc = self.state.clock;
                m.device = self.member.device_id.clone();
                m.deleted = true;
                m.text.clear();
                changed = true;
            }
        }

        // The folder lost part of what was merged here: write it again.
        if !changed && self.scan.newer == 0 && !self.waiting_for(PERSONAL_ID) {
            if let Some(before) = &self.state.personal {
                let there = self.personal_bodies();
                let mut with = there.clone();
                with.push(before.clone());
                changed = flatten(merge_personal_context(&with))
                    != flatten(merge_personal_context(&there));
            }
        }

        if changed {
            let from: Vec<Stamp> = self.state.personal_stamp.iter().cloned().collect();
            let from: Vec<&Stamp> = from.iter().collect();
            let stamp = self.stamp(&from);
            let envelope = Envelope {
                format: FORMAT,
                kind: Kind::PersonalContext,
                id: PERSONAL_ID.into(),
                stamp: stamp.clone(),
                deleted: false,
                body: serde_json::to_value(&mine).map_err(|e| e.to_string())?,
            };
            folder::write_object(self.root, self.member, &envelope)?;
            self.replace_own(envelope);
            self.state.personal_stamp = Some(stamp);
            self.report.written += 1;
        }

        // What was merged here goes in too, so a part the folder doesn't
        // have (yet) is not undone here.
        let mut bodies = self.personal_bodies();
        bodies.push(mine);
        let merged = merge_personal_context(&bodies);
        let mut memories: Vec<LocalMemory> = merged
            .memories
            .iter()
            .filter(|m| !m.deleted && is_store_id(&m.id))
            .map(|m| LocalMemory {
                id: m.id.clone(),
                text: m.text.clone(),
                created_at: m.created_at.clone(),
            })
            .collect();
        memories.sort();
        let wanted = LocalPersonal {
            about_you: merged
                .about_you
                .as_ref()
                .map(|t| t.current.text.clone())
                .unwrap_or_default(),
            custom_instructions: merged
                .custom_instructions
                .as_ref()
                .map(|t| t.current.text.clone())
                .unwrap_or_default(),
            memories,
        };
        let mut have = local.clone();
        have.memories.sort();
        if have != wanted {
            self.store.put_personal(&wanted)?;
            self.report
                .applied
                .push((Kind::PersonalContext, PERSONAL_ID.into()));
        }
        self.state.personal = Some(PersonalContext {
            about_you: merged.about_you.map(|t| t.current),
            custom_instructions: merged.custom_instructions.map(|t| t.current),
            memories: merged.memories,
        });
        Ok(())
    }

    /// Every readable personal context in the folder.
    fn personal_bodies(&self) -> Vec<PersonalContext> {
        self.scan
            .objects
            .get(PERSONAL_ID)
            .into_iter()
            .flatten()
            .filter(|e| e.kind == Kind::PersonalContext && !e.deleted)
            .filter_map(|e| serde_json::from_value(e.body.clone()).ok())
            .collect()
    }

    /// Removes this device's assets that none of its versions refers to.
    fn collect_assets(&mut self) -> Result<(), String> {
        let used: BTreeSet<&String> = self
            .state
            .objects
            .values()
            .filter(|k| !k.deleted)
            .flat_map(|k| &k.assets)
            .collect();
        let unused: Vec<String> = self
            .state
            .assets
            .iter()
            .filter(|a| !used.contains(a))
            .cloned()
            .collect();
        for name in unused {
            folder::remove_asset(self.root, self.member, &name)?;
            self.state.assets.remove(&name);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::crypto::GroupKey;
    use super::super::group::{self, pairing_code, parse_pairing_code};
    use super::*;
    use base64::Engine as _;
    use serde_json::json;
    use std::cell::RefCell;
    use std::path::PathBuf;

    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(label: &str) -> TempFolder {
            let id = group::new_id().unwrap();
            let dir = std::env::temp_dir().join(format!("sovatela-engine-{label}-{id}"));
            std::fs::create_dir_all(&dir).unwrap();
            TempFolder(dir)
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The app's data, in memory. A token is a counter bumped on every write.
    #[derive(Default)]
    struct MemStore {
        objects: RefCell<BTreeMap<(String, String), (Value, u64)>>,
        assets: RefCell<BTreeMap<String, Vec<u8>>>,
        personal: RefCell<LocalPersonal>,
        writes: RefCell<u64>,
        hidden: RefCell<BTreeSet<String>>,
        open: RefCell<BTreeSet<String>>,
    }

    impl MemStore {
        fn save(&self, kind: Kind, id: &str, body: Value) {
            *self.writes.borrow_mut() += 1;
            let n = *self.writes.borrow();
            self.objects
                .borrow_mut()
                .insert((kind_name(kind).into(), id.into()), (body, n));
        }
        fn body(&self, kind: Kind, id: &str) -> Option<Value> {
            self.objects
                .borrow()
                .get(&(kind_name(kind).into(), id.into()))
                .map(|(v, _)| v.clone())
        }
        fn delete(&self, kind: Kind, id: &str) {
            self.objects
                .borrow_mut()
                .remove(&(kind_name(kind).into(), id.into()));
        }
        fn ids(&self, kind: Kind) -> Vec<String> {
            self.objects
                .borrow()
                .keys()
                .filter(|(k, _)| k == kind_name(kind))
                .map(|(_, id)| id.clone())
                .collect()
        }
    }

    impl Store for MemStore {
        fn list(&self, kind: Kind) -> Result<Vec<(String, String)>, String> {
            Ok(self
                .objects
                .borrow()
                .iter()
                .filter(|((k, _), _)| k == kind_name(kind))
                .map(|((_, id), (_, n))| (id.clone(), n.to_string()))
                .collect())
        }
        fn get(&self, kind: Kind, id: &str) -> Result<Option<Value>, String> {
            if self.hidden.borrow().contains(id) {
                return Ok(None);
            }
            Ok(self.body(kind, id))
        }
        fn put(&self, kind: Kind, id: &str, body: &Value) -> Result<String, String> {
            self.save(kind, id, body.clone());
            Ok(self.writes.borrow().to_string())
        }
        fn remove(&self, kind: Kind, id: &str) -> Result<(), String> {
            self.delete(kind, id);
            Ok(())
        }
        fn has_asset(&self, name: &str) -> bool {
            self.assets.borrow().contains_key(name)
        }
        fn asset(&self, name: &str) -> Option<Vec<u8>> {
            self.assets.borrow().get(name).cloned()
        }
        fn put_asset(&self, name: &str, data: &[u8]) -> Result<(), String> {
            self.assets.borrow_mut().insert(name.into(), data.to_vec());
            Ok(())
        }
        fn personal(&self) -> Result<LocalPersonal, String> {
            Ok(self.personal.borrow().clone())
        }
        fn put_personal(&self, p: &LocalPersonal) -> Result<(), String> {
            *self.personal.borrow_mut() = p.clone();
            Ok(())
        }
        fn is_open(&self, _kind: Kind, id: &str) -> bool {
            self.open.borrow().contains(id)
        }
    }

    struct Device {
        member: Member,
        state: State,
        store: MemStore,
    }

    impl Device {
        fn new(member: Member, name: &str, kind: &str) -> Device {
            let state = State {
                group_id: member.group_id.clone(),
                device_id: member.device_id.clone(),
                device_name: name.into(),
                device_kind: kind.into(),
                ..State::default()
            };
            Device {
                member,
                state,
                store: MemStore::default(),
            }
        }
        fn sync(&mut self, root: &Path, now: u64) -> Report {
            run(root, &self.member, &mut self.state, &self.store, now).unwrap()
        }
    }

    fn pair(label: &str) -> (TempFolder, Device, Device) {
        let f = TempFolder::new(label);
        let mac = folder::start(&f.0, "Studio Mac", "mac", 1).unwrap();
        let code = pairing_code(&mac.group_id, &mac.key);
        let phone = folder::join(
            &f.0,
            parse_pairing_code(&code).unwrap(),
            "iPhone",
            "iphone",
            2,
        )
        .unwrap();
        (
            f,
            Device::new(mac, "Studio Mac", "mac"),
            Device::new(phone, "iPhone", "iphone"),
        )
    }

    fn chat(id: &str, title: &str) -> Value {
        json!({"id": id, "title": title, "messages": [{"role": "user", "text": title}]})
    }

    #[test]
    fn a_chat_made_on_one_device_arrives_on_the_other() {
        let (f, mut mac, mut phone) = pair("arrive");
        mac.store.save(Kind::Conversation, "c1", chat("c1", "Rome"));
        let r = mac.sync(&f.0, 1_000);
        assert_eq!(r.written, 1);
        let r = phone.sync(&f.0, 2_000);
        assert_eq!(r.applied, vec![(Kind::Conversation, "c1".to_string())]);
        assert_eq!(
            phone.store.body(Kind::Conversation, "c1"),
            Some(chat("c1", "Rome"))
        );
        // A second round on either side has nothing to do.
        assert_eq!(phone.sync(&f.0, 3_000).written, 0);
        let r = mac.sync(&f.0, 4_000);
        assert_eq!((r.written, r.applied.len()), (0, 0));
        assert_eq!(r.devices.len(), 2);
    }

    #[test]
    fn an_unchanged_chat_is_not_read_again() {
        let (f, mut mac, _phone) = pair("unchanged");
        mac.store.save(Kind::Conversation, "c1", chat("c1", "Rome"));
        mac.sync(&f.0, 1_000);
        // Unreadable now, but its token hasn't changed: not read, not deleted.
        mac.store.hidden.borrow_mut().insert("c1".into());
        let r = mac.sync(&f.0, 2_000);
        assert_eq!((r.written, r.problems.len()), (0, 0));
    }

    #[test]
    fn an_edit_and_a_deletion_travel() {
        let (f, mut mac, mut phone) = pair("edit");
        mac.store.save(Kind::Conversation, "c1", chat("c1", "Rome"));
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        phone
            .store
            .save(Kind::Conversation, "c1", chat("c1", "Rome, day 2"));
        phone.sync(&f.0, 3_000);
        mac.sync(&f.0, 4_000);
        assert_eq!(
            mac.store.body(Kind::Conversation, "c1"),
            Some(chat("c1", "Rome, day 2"))
        );

        mac.store.delete(Kind::Conversation, "c1");
        mac.sync(&f.0, 5_000);
        let r = phone.sync(&f.0, 6_000);
        assert_eq!(phone.store.body(Kind::Conversation, "c1"), None);
        assert_eq!(r.applied, vec![(Kind::Conversation, "c1".to_string())]);
        // The phone's own copy in the folder became a tombstone too.
        let s = folder::scan(&f.0, &phone.member).unwrap();
        assert!(s.objects["c1"]
            .iter()
            .all(|e| e.deleted && e.body.is_null()));
        // Settled: nothing more to do on either.
        assert_eq!(mac.sync(&f.0, 7_000).written, 0);
        assert_eq!(phone.sync(&f.0, 8_000).written, 0);
    }

    #[test]
    fn edits_made_at_once_on_both_keep_a_copy_made_once() {
        let (f, mut mac, mut phone) = pair("concurrent");
        mac.store.save(Kind::Conversation, "c1", chat("c1", "Rome"));
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        // Both edit before either syncs.
        mac.store
            .save(Kind::Conversation, "c1", chat("c1", "Mac edit"));
        phone
            .store
            .save(Kind::Conversation, "c1", chat("c1", "Phone edit"));
        mac.sync(&f.0, 3_000);
        phone.sync(&f.0, 4_000); // newer: the phone's version wins
        mac.sync(&f.0, 5_000); // the Mac's edit lost: it makes the copy
        phone.sync(&f.0, 6_000);
        mac.sync(&f.0, 7_000);
        phone.sync(&f.0, 8_000);

        for d in [&mac, &phone] {
            let mut ids = d.store.ids(Kind::Conversation);
            ids.sort();
            assert_eq!(ids.len(), 2, "{ids:?}");
            assert_eq!(
                d.store.body(Kind::Conversation, "c1").unwrap()["title"],
                "Phone edit"
            );
            let copy = ids.iter().find(|i| *i != "c1").unwrap();
            assert!(is_store_id(copy));
            let body = d.store.body(Kind::Conversation, copy).unwrap();
            assert_eq!(body["title"], "Mac edit (from Studio Mac)");
            assert_eq!(body["id"], json!(copy));
        }
        // Settled.
        assert_eq!(mac.sync(&f.0, 9_000).written, 0);
        assert_eq!(phone.sync(&f.0, 10_000).written, 0);
    }

    #[test]
    fn a_chat_edited_while_deleted_elsewhere_comes_back_as_a_copy() {
        let (f, mut mac, mut phone) = pair("edit-delete");
        mac.store.save(Kind::Conversation, "c1", chat("c1", "Rome"));
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        phone
            .store
            .save(Kind::Conversation, "c1", chat("c1", "Kept going"));
        mac.store.delete(Kind::Conversation, "c1");
        phone.sync(&f.0, 3_000);
        mac.sync(&f.0, 4_000); // newer: the deletion wins
        phone.sync(&f.0, 5_000);
        mac.sync(&f.0, 6_000);
        for d in [&mac, &phone] {
            let ids = d.store.ids(Kind::Conversation);
            assert_eq!(ids.len(), 1, "{ids:?}");
            assert_ne!(ids[0], "c1");
            let body = d.store.body(Kind::Conversation, &ids[0]).unwrap();
            assert_eq!(body["title"], "Kept going (from iPhone)");
        }
    }

    #[test]
    fn a_chat_open_in_the_window_is_not_changed_under_it() {
        let (f, mut mac, mut phone) = pair("open");
        mac.store.save(Kind::Conversation, "c1", chat("c1", "Rome"));
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        phone
            .store
            .save(Kind::Conversation, "c1", chat("c1", "Phone edit"));
        phone.sync(&f.0, 3_000);

        // Open on the Mac: the phone's edit waits.
        mac.store.open.borrow_mut().insert("c1".into());
        let r = mac.sync(&f.0, 4_000);
        assert_eq!((r.held, r.applied.len()), (1, 0));
        assert_eq!(
            mac.store.body(Kind::Conversation, "c1"),
            Some(chat("c1", "Rome"))
        );

        // The window saves what it holds, with a new message: that edit didn't
        // see the phone's, so both are kept.
        mac.store
            .save(Kind::Conversation, "c1", chat("c1", "Mac edit"));
        mac.sync(&f.0, 5_000);
        mac.store.open.borrow_mut().clear();
        mac.sync(&f.0, 6_000);
        phone.sync(&f.0, 7_000);
        mac.sync(&f.0, 8_000);
        for d in [&mac, &phone] {
            let mut titles: Vec<String> = d
                .store
                .ids(Kind::Conversation)
                .iter()
                .map(|id| d.store.body(Kind::Conversation, id).unwrap()["title"].to_string())
                .collect();
            titles.sort();
            assert_eq!(titles.len(), 2, "{titles:?}");
            assert!(titles.iter().any(|t| t.contains("Mac edit")), "{titles:?}");
            assert!(
                titles.iter().any(|t| t.contains("Phone edit")),
                "{titles:?}"
            );
        }
    }

    #[test]
    fn images_travel_and_are_removed_when_no_longer_used() {
        let (f, mut mac, mut phone) = pair("images");
        let name = "c1-0123456789abcdef";
        mac.store
            .put_asset(name, b"data:image/png;base64,AAAA")
            .unwrap();
        let mut body = chat("c1", "Picture");
        body["messages"][0]["image"] = json!(format!("asset://{name}"));
        // Another chat's image is not this chat's to send.
        body["messages"][0]["other"] = json!("asset://c2-0123456789abcdef");
        mac.store.save(Kind::Conversation, "c1", body.clone());
        mac.sync(&f.0, 1_000);
        assert_eq!(mac.state.assets, BTreeSet::from([name.to_string()]));
        phone.sync(&f.0, 2_000);
        assert_eq!(
            phone.store.asset(name),
            Some(b"data:image/png;base64,AAAA".to_vec())
        );
        assert!(!phone.store.has_asset("c2-0123456789abcdef"));

        mac.store.delete(Kind::Conversation, "c1");
        mac.sync(&f.0, 3_000);
        assert!(mac.state.assets.is_empty());
        let both = [mac.member.device_id.as_str()];
        assert_eq!(
            folder::read_asset(&f.0, &phone.member, &both, name),
            Asset::Missing
        );
    }

    #[test]
    fn a_chat_waits_for_its_images_to_download() {
        let (f, mut mac, mut phone) = pair("image-wait");
        let name = "c1-0123456789abcdef";
        mac.store
            .put_asset(name, b"data:image/png;base64,AAAA")
            .unwrap();
        let mut body = chat("c1", "Picture");
        body["image"] = json!(format!("asset://{name}"));
        mac.store.save(Kind::Conversation, "c1", body);
        mac.sync(&f.0, 1_000);
        // Make the Mac's asset look like iCloud's stand-in.
        let file = mac.member.key.asset_file_name(name);
        let dir = f.0.join(&mac.member.device_id).join("a");
        std::fs::rename(dir.join(&file), dir.join(format!(".{file}.icloud"))).unwrap();
        let r = phone.sync(&f.0, 2_000);
        assert!(r.applied.is_empty());
        assert_eq!(phone.store.body(Kind::Conversation, "c1"), None);
        assert!(!r.waiting.is_empty());
        std::fs::rename(dir.join(format!(".{file}.icloud")), dir.join(&file)).unwrap();
        let r = phone.sync(&f.0, 3_000);
        assert_eq!(r.applied.len(), 1);
        assert!(phone.store.has_asset(name));
    }

    #[test]
    fn many_chats_vanishing_at_once_are_not_deleted_elsewhere() {
        let (f, mut mac, mut phone) = pair("mass");
        for i in 0..12 {
            let id = format!("c{i}");
            mac.store.save(Kind::Conversation, &id, chat(&id, "x"));
        }
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        mac.store.objects.borrow_mut().clear();
        let r = mac.sync(&f.0, 3_000);
        assert_eq!(r.written, 0);
        assert_eq!(r.problems.len(), 1, "{:?}", r.problems);
        phone.sync(&f.0, 4_000);
        assert_eq!(phone.store.ids(Kind::Conversation).len(), 12);
    }

    #[test]
    fn projects_sync_as_chats_do() {
        let (f, mut mac, mut phone) = pair("projects");
        let p = json!({"id": "p1", "name": "Thesis", "instructions": "Be brief", "files": []});
        mac.store.save(Kind::Project, "p1", p.clone());
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        assert_eq!(phone.store.body(Kind::Project, "p1"), Some(p));
        assert!(phone.store.ids(Kind::Conversation).is_empty());
    }

    #[test]
    fn the_personal_context_merges_by_part() {
        let (f, mut mac, mut phone) = pair("personal");
        *mac.store.personal.borrow_mut() = LocalPersonal {
            about_you: "I teach maths".into(),
            custom_instructions: String::new(),
            memories: vec![LocalMemory {
                id: "m1".into(),
                text: "Has a cat".into(),
                created_at: "1".into(),
            }],
        };
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        assert_eq!(*phone.store.personal.borrow(), *mac.store.personal.borrow());

        // The phone changes the instructions and adds a memory; the Mac, at
        // the same time, deletes the cat.
        {
            let mut p = phone.store.personal.borrow_mut();
            p.custom_instructions = "Answer in Danish".into();
            p.memories.push(LocalMemory {
                id: "m2".into(),
                text: "Lives in Aarhus".into(),
                created_at: "2".into(),
            });
        }
        mac.store.personal.borrow_mut().memories.clear();
        phone.sync(&f.0, 3_000);
        mac.sync(&f.0, 4_000);
        phone.sync(&f.0, 5_000);

        let want = LocalPersonal {
            about_you: "I teach maths".into(),
            custom_instructions: "Answer in Danish".into(),
            memories: vec![LocalMemory {
                id: "m2".into(),
                text: "Lives in Aarhus".into(),
                created_at: "2".into(),
            }],
        };
        assert_eq!(*mac.store.personal.borrow(), want);
        assert_eq!(*phone.store.personal.borrow(), want);
        assert_eq!(mac.sync(&f.0, 6_000).written, 0);
        assert_eq!(phone.sync(&f.0, 7_000).written, 0);
    }

    #[test]
    fn an_id_that_cannot_be_a_file_name_is_refused() {
        let (f, mac, mut phone) = pair("bad-id");
        let (stamp, _) = stamp_change(&mac.member.device_id, Hlc::default(), 10, &[]);
        let bad = Envelope {
            format: FORMAT,
            kind: Kind::Conversation,
            id: "a/../b".into(),
            stamp,
            deleted: false,
            body: chat("a/../b", "x"),
        };
        folder::write_object(&f.0, &mac.member, &bad).unwrap();
        let r = phone.sync(&f.0, 20);
        assert!(r.applied.is_empty());
        assert_eq!(r.refused, 1);
    }

    #[test]
    fn a_folder_whose_group_is_gone_is_reported_and_nothing_is_written() {
        let (f, mut mac, _phone) = pair("gone");
        std::fs::remove_file(f.0.join(group::GROUP_FILE)).unwrap();
        mac.store.save(Kind::Conversation, "c1", chat("c1", "Rome"));
        let err = run(&f.0, &mac.member, &mut mac.state, &mac.store, 1).unwrap_err();
        assert!(err.contains("group.json is gone"), "{err}");
        assert!(folder::scan(&f.0, &mac.member).unwrap().objects.is_empty());
    }

    // ---- The folder fixture the phone reads (tests/sync-folder-fixture.json) ----
    //
    // A small sync folder as the Mac writes it: group.json, the Mac's record,
    // a chat with an image, a deleted chat, and the personal context. The
    // phone's tests open it and apply it, which proves the two engines agree
    // on the folder, not only on the sealing (tests/sync-vectors.json). The
    // expected values here and in SyncEngineTests.swift are written by hand.

    const FIXTURE_KEY: [u8; 32] = [
        0x5a, 0x0e, 0x10, 0x01, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc,
        0xdd, 0xee, 0xff, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c,
        0x0d, 0x0e,
    ];
    const FIXTURE_GROUP: &str = "6f1d2c3b-4a59-4e68-8a7b-9c0d1e2f3a4b";
    const FIXTURE_MAC: &str = "0a1b2c3d-4e5f-4a6b-8c7d-8e9fa0b1c2d3";
    const FIXTURE_ASSET: &str = "c1-0123456789abcdef";
    const FIXTURE_IMAGE: &[u8] = b"data:image/png;base64,iVBORw0KGgo=";

    #[test]
    fn a_device_that_stops_doesnt_undo_its_changes_on_the_others() {
        let (f, mut mac, mut phone) = pair("stops");
        mac.store.save(Kind::Conversation, "c1", chat("c1", "Rome"));
        mac.store.personal.borrow_mut().about_you = "Teacher".into();
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        phone
            .store
            .save(Kind::Conversation, "c1", chat("c1", "Rome, day 2"));
        phone.store.personal.borrow_mut().about_you = "Teacher in Lyon".into();
        phone.sync(&f.0, 3_000);
        mac.sync(&f.0, 4_000);

        // The phone stops: its folder, with the newest versions, goes.
        folder::stop(&f.0, &phone.member.device_id).unwrap();
        let r = mac.sync(&f.0, 5_000);
        assert!(r.applied.is_empty(), "{:?}", r.applied);
        assert_eq!(
            mac.store.body(Kind::Conversation, "c1"),
            Some(chat("c1", "Rome, day 2"))
        );
        assert_eq!(mac.store.personal.borrow().about_you, "Teacher in Lyon");
        // And the Mac's folder holds them now, for a device that joins later.
        let s = folder::scan(&f.0, &mac.member).unwrap();
        assert_eq!(s.objects["c1"].len(), 1);
        assert_eq!(s.objects["c1"][0].body, chat("c1", "Rome, day 2"));
        let p: PersonalContext =
            serde_json::from_value(s.objects[PERSONAL_ID][0].body.clone()).unwrap();
        assert_eq!(p.about_you.unwrap().text, "Teacher in Lyon");
        // Once written again, nothing more to do.
        assert_eq!(mac.sync(&f.0, 6_000).written, 0);
    }

    #[test]
    fn a_file_still_in_icloud_is_not_taken_for_lost() {
        let (f, mut mac, mut phone) = pair("not-lost");
        phone
            .store
            .save(Kind::Conversation, "c1", chat("c1", "Rome"));
        phone.sync(&f.0, 1_000);
        mac.sync(&f.0, 2_000);
        // The phone's file is in iCloud, not downloaded to the Mac.
        let name = mac.member.key.object_file_name("c1");
        let o = f.0.join(&phone.member.device_id).join("o");
        std::fs::rename(o.join(&name), o.join(format!(".{name}.icloud"))).unwrap();
        let r = mac.sync(&f.0, 3_000);
        assert_eq!(r.written, 0);
        assert!(r.waiting.iter().any(|p| p.ends_with(&name)));
    }

    /// The Mac removes a third device with a new key, as `app` does it: the
    /// key in group.json, the removed device's folder and its own go.
    fn new_key(f: &TempFolder, mac: &mut Device, removing: &str) {
        let new = GroupKey::generate().unwrap();
        folder::replace_key(&f.0, &mac.member, &new).unwrap();
        folder::remove_device(&f.0, removing).unwrap();
        folder::remove_device(&f.0, &mac.member.device_id).unwrap();
        forget_own_files(&mut mac.state);
        mac.member.key = new;
    }

    #[test]
    fn a_new_key_reseals_everything_and_a_device_left_out_pairs_again() {
        let (f, mut mac, mut phone) = pair("new-key");
        let old_key = GroupKey::from_bytes(*mac.member.key.as_bytes());
        let ipad = folder::join(
            &f.0,
            parse_pairing_code(&pairing_code(&mac.member.group_id, &mac.member.key)).unwrap(),
            "iPad",
            "iphone",
            3,
        )
        .unwrap();
        let mut ipad = Device::new(ipad, "iPad", "iphone");
        mac.store.save(Kind::Conversation, "a", chat("a", "Rome"));
        mac.store
            .save(Kind::Conversation, "gone", chat("gone", "Old"));
        mac.store
            .assets
            .borrow_mut()
            .insert("a-0123456789abcdef".into(), b"data:x".to_vec());
        mac.store.save(
            Kind::Conversation,
            "a",
            json!({"id": "a", "title": "Rome", "image": "asset://a-0123456789abcdef"}),
        );
        mac.store.personal.borrow_mut().about_you = "Teacher".into();
        mac.sync(&f.0, 1_000);
        phone.sync(&f.0, 2_000);
        phone.store.save(Kind::Conversation, "b", chat("b", "Lyon"));
        phone.store.delete(Kind::Conversation, "gone");
        phone.sync(&f.0, 3_000);
        ipad.sync(&f.0, 3_500);
        mac.sync(&f.0, 4_000);
        // The phone edits b, and the Mac makes the new key before seeing it.
        phone
            .store
            .save(Kind::Conversation, "b", chat("b", "Lyon, day 2"));
        phone.sync(&f.0, 4_500);

        let removed = ipad.member.device_id.clone();
        new_key(&f, &mut mac, &removed);
        let r = mac.sync(&f.0, 5_000);
        // Everything is sealed again with the new key: the chats, the
        // deletion, the image and the personal context.
        assert!(r.strangers.contains(&phone.member.device_id));
        assert_eq!(r.refused, 0);
        let s = folder::scan(&f.0, &mac.member).unwrap();
        assert_eq!(
            s.objects.keys().cloned().collect::<Vec<_>>(),
            ["a", "b", "gone", PERSONAL_ID]
        );
        assert!(s.objects["gone"][0].deleted);
        assert!(
            f.0.join(&mac.member.device_id)
                .join("a")
                .read_dir()
                .unwrap()
                .count()
                == 1
        );
        assert!(!f.0.join(&removed).exists());
        // The old key opens none of it: only the phone's own old files.
        let old = Member {
            group_id: mac.member.group_id.clone(),
            device_id: phone.member.device_id.clone(),
            key: old_key,
        };
        let s = folder::scan(&f.0, &old).unwrap();
        assert!(s.strangers.contains(&mac.member.device_id));
        assert!(s
            .objects
            .values()
            .flatten()
            .all(|e| e.stamp.device == phone.member.device_id));
        // The removed device, and the one left out, write nothing.
        let err = run(&f.0, &ipad.member, &mut ipad.state, &ipad.store, 5_500).unwrap_err();
        assert!(err.contains("pair this one again"), "{err}");
        assert!(!f.0.join(&removed).exists());

        // The phone pairs again with the new key: its own folder goes, it
        // keeps what it knows.
        folder::remove_device(&f.0, &phone.member.device_id).unwrap();
        forget_own_files(&mut phone.state);
        phone.member.key = GroupKey::from_bytes(*mac.member.key.as_bytes());
        phone.sync(&f.0, 6_000);
        mac.sync(&f.0, 7_000);
        phone.sync(&f.0, 8_000);
        // Nothing lost: the edit the Mac never saw before the new key wins.
        assert_eq!(
            mac.store.body(Kind::Conversation, "b"),
            Some(chat("b", "Lyon, day 2"))
        );
        assert_eq!(
            phone.store.body(Kind::Conversation, "b"),
            Some(chat("b", "Lyon, day 2"))
        );
        assert_eq!(phone.store.body(Kind::Conversation, "gone"), None);
        assert_eq!(phone.store.personal.borrow().about_you, "Teacher");
        assert!(phone.store.has_asset("a-0123456789abcdef"));
        // No copies of what both already had. The edit the Mac hadn't seen
        // meets the Mac's version sealed again without it, which looks like
        // an edit made at the same time: the older text is kept once, as a
        // copy, as for any two edits at once. Nothing is lost.
        for d in [&mac, &phone] {
            let ids = d.store.ids(Kind::Conversation);
            assert_eq!(ids.len(), 3, "{ids:?}");
            assert!(ids[..2] == ["a".to_string(), "b".to_string()] && ids[2].starts_with("b_"));
            assert_eq!(
                d.store.body(Kind::Conversation, &ids[2]).unwrap()["title"],
                "Lyon (from Studio Mac)"
            );
        }
        let r = mac.sync(&f.0, 9_000);
        assert!(r.strangers.is_empty());
        assert!(r.devices.contains_key(&phone.member.device_id));
        assert_eq!(phone.sync(&f.0, 10_000).written, 0);
    }

    fn fixture_member() -> Member {
        Member {
            group_id: FIXTURE_GROUP.into(),
            device_id: FIXTURE_MAC.into(),
            key: GroupKey::from_bytes(FIXTURE_KEY),
        }
    }

    fn fixture_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/sync-folder-fixture.json")
    }

    /// Writes the fixture's files into `root` and lists them.
    fn fixture_files(root: &Path) -> Vec<(String, Vec<u8>)> {
        let m = fixture_member();
        let group = group::GroupFile::new(FIXTURE_GROUP, &m.key);
        std::fs::write(root.join(group::GROUP_FILE), group.to_bytes()).unwrap();
        folder::write_device(root, &m, "Studio Mac", "mac", 1_700_000_000_000).unwrap();
        let mut state = State {
            group_id: FIXTURE_GROUP.into(),
            device_id: FIXTURE_MAC.into(),
            device_name: "Studio Mac".into(),
            device_kind: "mac".into(),
            device_written_ms: 1_700_000_000_000,
            ..State::default()
        };
        let store = MemStore::default();
        store.put_asset(FIXTURE_ASSET, FIXTURE_IMAGE).unwrap();
        store.save(
            Kind::Conversation,
            "c1",
            json!({"id": "c1", "title": "Rome", "updated_at": "2026-11-19T10:00:00.000Z",
                   "messages": [{"role": "user", "text": "Plan three days in Rome", "at": 1700000000000u64},
                                {"role": "assistant", "text": "Day 1: ...", "image": format!("asset://{FIXTURE_ASSET}")}],
                   "project_id": null, "app": "sovatela", "schema": 1, "title_custom": false}),
        );
        store.save(Kind::Conversation, "c2", chat("c2", "Gone"));
        *store.personal.borrow_mut() = LocalPersonal {
            about_you: "I teach maths".into(),
            custom_instructions: "Answer briefly".into(),
            memories: vec![LocalMemory {
                id: "m1".into(),
                text: "Has a cat".into(),
                created_at: "1700000000000".into(),
            }],
        };
        run(root, &m, &mut state, &store, 1_700_000_001_000).unwrap();
        store.delete(Kind::Conversation, "c2");
        run(root, &m, &mut state, &store, 1_700_000_002_000).unwrap();
        let mut files: Vec<(String, Vec<u8>)> = folder::list(root)
            .unwrap()
            .into_iter()
            .filter(|l| root.join(&l.path).is_file())
            .map(|l| (l.path.clone(), std::fs::read(root.join(&l.path)).unwrap()))
            .collect();
        files.sort();
        files
    }

    /// Run on purpose, when the folder format changes:
    /// `cargo test write_folder_fixture -- --ignored`.
    #[test]
    #[ignore]
    fn write_folder_fixture() {
        let f = TempFolder::new("fixture-write");
        let files: serde_json::Map<String, Value> = fixture_files(&f.0)
            .into_iter()
            .map(|(p, b)| {
                (
                    p,
                    Value::String(base64::engine::general_purpose::STANDARD.encode(b)),
                )
            })
            .collect();
        let out = json!({
            "comment": "Written by write_folder_fixture in src-tauri/src/sync/engine.rs; read by \
                        the_folder_fixture_opens there and by SyncEngineTests.swift.",
            "key": base64::engine::general_purpose::STANDARD.encode(FIXTURE_KEY),
            "group": FIXTURE_GROUP,
            "mac": FIXTURE_MAC,
            "files": files,
        });
        let mut text = serde_json::to_string_pretty(&out).unwrap();
        text.push('\n');
        std::fs::write(fixture_path(), text).unwrap();
    }

    #[test]
    fn the_folder_fixture_opens() {
        let fixture: Value =
            serde_json::from_str(&std::fs::read_to_string(fixture_path()).unwrap()).unwrap();
        let f = TempFolder::new("fixture-read");
        for (path, b64) in fixture["files"].as_object().unwrap() {
            let full = f.0.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64.as_str().unwrap())
                .unwrap();
            std::fs::write(full, bytes).unwrap();
        }
        let m = fixture_member();
        assert_eq!(
            folder::group_state(&f.0, FIXTURE_GROUP, &m.key),
            GroupState::Ok
        );
        let scan = folder::scan(&f.0, &m).unwrap();
        assert_eq!((scan.refused, scan.newer), (0, 0));
        assert_eq!(scan.devices[FIXTURE_MAC].name, "Studio Mac");
        assert_eq!(scan.objects["c1"][0].body["title"], "Rome");
        assert!(scan.objects["c2"][0].deleted);
        let personal: PersonalContext =
            serde_json::from_value(scan.objects[PERSONAL_ID][0].body.clone()).unwrap();
        assert_eq!(personal.about_you.unwrap().text, "I teach maths");
        assert_eq!(personal.memories[0].text, "Has a cat");
        assert_eq!(
            folder::read_asset(&f.0, &m, &[FIXTURE_MAC], FIXTURE_ASSET),
            Asset::Found(FIXTURE_IMAGE.to_vec())
        );
    }

    #[test]
    fn copy_asset_names_follow_the_copy() {
        let mut body =
            json!({"a": "asset://c1-0123456789abcdef", "b": ["asset://c2-0123456789abcdef"]});
        rename_asset_refs(&mut body, "c1", "c1_x_5-0");
        assert_eq!(body["a"], "asset://c1_x_5-0-0123456789abcdef");
        assert_eq!(body["b"][0], "asset://c2-0123456789abcdef");
        assert_eq!(
            asset_refs(&body, "c1_x_5-0"),
            vec!["c1_x_5-0-0123456789abcdef"]
        );
    }
}
