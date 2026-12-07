//! What goes inside each sealed file, and how versions from different devices
//! become one. Pure functions, no I/O: the folder code (next) reads every
//! device's latest version of an object and hands them here.
//!
//! The phone's `SyncModel.swift` implements the same rules, and both are held
//! to `tests/sync-merge-vectors.json`, whose expected outcomes are written by
//! hand in `cases()` below rather than taken from this code's output.
//!
//! # The envelope
//!
//! Inside each sealed file is one JSON object:
//! `{ format, kind, id, hlc, device, seen, deleted, body }`.
//! `kind` is `conversation`, `project` or `personal_context`; `body` is the
//! object as the app stores it (a `Conversation`, a `Project`) or, for the
//! personal context, [`PersonalContext`].
//!
//! # Clocks
//!
//! `hlc` is a hybrid logical clock `{ms, n}`: wall-clock milliseconds plus a
//! counter. A device moves its clock past every stamp it reads (`observe`), so
//! its next change is ordered after everything it has seen, whatever the wall
//! clocks say. A Mac whose clock runs a year fast wins only until another
//! device has read its stamp.
//!
//! # Who saw what
//!
//! `seen` is a version vector: for each device, the newest stamp of that
//! device's versions of this object that this version was made from. Version
//! A *knew* version B when `A.seen[B.device] >= B.hlc`. That is exact where a
//! single "based on" stamp is not: a Mac can have made later edits of its own
//! while a phone edit with an earlier stamp never reached it.
//!
//! # Merging an object
//!
//! - The current version is the newest by `(hlc, device)`; every device gets
//!   the same answer from the same files.
//! - A version that no other version knew, and that is not the current one, was
//!   made at the same time as it, and its changes would be lost. It is *kept*,
//!   to be saved as a separate copy ("… (from iPhone)"), unless it is a
//!   deletion or has the same body as the current version. So a chat edited on
//!   one device while it was deleted on the other comes back as a copy: the
//!   safer of the two mistakes.
//!
//! # Merging the personal context
//!
//! About you and the custom instructions are each merged as an object is, and
//! a concurrent losing text is offered as `previous` rather than dropped.
//! Memories have stable ids and merge one by one, newest wins, with a deleted
//! memory kept as a tombstone so the deletion reaches every device.
//!
//! # A deletion carries no content
//!
//! A deleted object's `body` is `null`, and a deleted memory's `text` is
//! empty: whatever was deleted must not live on, sealed, in the folder. This is
//! enforced where the JSON is read and written, not left to each caller, so it
//! holds whichever code builds the value. A tombstone from another device that
//! does carry content is read as empty, so that content is never shown or
//! written again.
//!
//! A device whose own copy of an object is not deleted, when the merge says the
//! object is, writes a tombstone over its copy ([`replaces_own_copy`]): its
//! folder would otherwise keep what was deleted.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const FORMAT: u32 = 1;

/// A hybrid logical clock stamp. Ordered by `ms`, then `n`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Hlc {
    pub ms: u64,
    pub n: u32,
}

impl Hlc {
    fn bump(ms: u64, n: u32) -> Hlc {
        match n.checked_add(1) {
            Some(n) => Hlc { ms, n },
            None => Hlc {
                ms: ms.saturating_add(1),
                n: 0,
            },
        }
    }

    /// The stamp for a change made on this device at `now_ms`.
    pub fn tick(self, now_ms: u64) -> Hlc {
        if now_ms > self.ms {
            Hlc { ms: now_ms, n: 0 }
        } else {
            Hlc::bump(self.ms, self.n)
        }
    }

    /// This device's clock after reading another device's stamp `seen`.
    pub fn observe(self, seen: Hlc, now_ms: u64) -> Hlc {
        let ms = self.ms.max(seen.ms).max(now_ms);
        match (ms == self.ms, ms == seen.ms) {
            (true, true) => Hlc::bump(ms, self.n.max(seen.n)),
            (true, false) => Hlc::bump(ms, self.n),
            (false, true) => Hlc::bump(ms, seen.n),
            (false, false) => Hlc { ms, n: 0 },
        }
    }
}

/// When a version was made, by which device, and which versions it was made
/// from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub hlc: Hlc,
    pub device: String,
    #[serde(default)]
    pub seen: BTreeMap<String, Hlc>,
}

impl Stamp {
    fn order(&self) -> (Hlc, &str) {
        (self.hlc, &self.device)
    }

    /// Whether the version stamped `self` was made knowing `other`.
    pub fn knew(&self, other: &Stamp) -> bool {
        (self.device == other.device && self.hlc >= other.hlc)
            || self
                .seen
                .get(&other.device)
                .is_some_and(|h| *h >= other.hlc)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Conversation,
    Project,
    PersonalContext,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "EnvelopeJson", into = "EnvelopeJson")]
pub struct Envelope {
    pub format: u32,
    pub kind: Kind,
    pub id: String,
    pub stamp: Stamp,
    pub deleted: bool,
    pub body: Value,
}

impl Envelope {
    /// The record that an object was deleted: no body.
    pub fn tombstone(kind: Kind, id: &str, stamp: Stamp) -> Envelope {
        Envelope {
            format: FORMAT,
            kind,
            id: id.to_string(),
            stamp,
            deleted: true,
            body: Value::Null,
        }
    }
}

/// The envelope as JSON. Reading and writing both go through here, so a
/// deletion's body is dropped either way.
#[derive(Clone, Serialize, Deserialize)]
struct EnvelopeJson {
    format: u32,
    kind: Kind,
    id: String,
    #[serde(flatten)]
    stamp: Stamp,
    #[serde(default)]
    deleted: bool,
    #[serde(default)]
    body: Value,
}

impl From<EnvelopeJson> for Envelope {
    fn from(j: EnvelopeJson) -> Envelope {
        Envelope {
            format: j.format,
            kind: j.kind,
            id: j.id,
            stamp: j.stamp,
            deleted: j.deleted,
            body: if j.deleted { Value::Null } else { j.body },
        }
    }
}

impl From<Envelope> for EnvelopeJson {
    fn from(e: Envelope) -> EnvelopeJson {
        EnvelopeJson {
            format: e.format,
            kind: e.kind,
            id: e.id,
            stamp: e.stamp,
            deleted: e.deleted,
            body: if e.deleted { Value::Null } else { e.body },
        }
    }
}

/// The newest of `items`, and the others that no item knew: changes made at
/// the same time as the newest, which it does not contain.
fn newest_and_unseen<T>(items: &[T], stamp: impl Fn(&T) -> &Stamp) -> Option<(&T, Vec<&T>)> {
    let newest = items
        .iter()
        .max_by(|a, b| stamp(a).order().cmp(&stamp(b).order()))?;
    let unseen = items
        .iter()
        .filter(|l| !std::ptr::eq(*l, newest))
        .filter(|l| {
            !items
                .iter()
                .any(|v| !std::ptr::eq(v, *l) && stamp(v).knew(stamp(l)))
        })
        .collect();
    Some((newest, unseen))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Merged {
    pub current: Envelope,
    /// Versions to save as copies, newest first.
    pub kept: Vec<Envelope>,
}

/// One object's latest version from each device that has one. `None` when
/// there are none.
pub fn merge_object(versions: &[Envelope]) -> Option<Merged> {
    let (current, unseen) = newest_and_unseen(versions, |v| &v.stamp)?;
    let mut kept: Vec<Envelope> = unseen
        .into_iter()
        .filter(|l| !l.deleted && (current.deleted || l.body != current.body))
        .cloned()
        .collect();
    kept.sort_by(|a, b| b.stamp.order().cmp(&a.stamp.order()));
    Some(Merged {
        current: current.clone(),
        kept,
    })
}

/// Whether this device must write a tombstone over its own copy after a merge:
/// the object is deleted, and this device's copy in the folder still holds it.
pub fn replaces_own_copy(merged: &Merged, own: Option<&Envelope>) -> bool {
    merged.current.deleted && own.is_some_and(|o| !o.deleted)
}

/// Everything the given versions had seen, plus the versions themselves: the
/// `seen` of a change made after merging them.
pub fn seen_after<'a>(stamps: impl IntoIterator<Item = &'a Stamp>) -> BTreeMap<String, Hlc> {
    let mut seen: BTreeMap<String, Hlc> = BTreeMap::new();
    let mut note = |device: &str, hlc: Hlc| {
        let e = seen.entry(device.to_string()).or_default();
        *e = (*e).max(hlc);
    };
    for s in stamps {
        note(&s.device, s.hlc);
        for (d, h) in &s.seen {
            note(d, *h);
        }
    }
    seen
}

/// The stamp for a change this device makes now, after merging `from`.
/// Returns it with the device's clock moved on.
pub fn stamp_change(device: &str, clock: Hlc, now_ms: u64, from: &[&Stamp]) -> (Stamp, Hlc) {
    let clock = from.iter().fold(clock, |c, s| c.observe(s.hlc, now_ms));
    let hlc = clock.tick(now_ms);
    let mut seen = seen_after(from.iter().copied());
    seen.insert(device.to_string(), hlc);
    (
        Stamp {
            hlc,
            device: device.to_string(),
            seen,
        },
        hlc,
    )
}

/// The id of the copy a kept version is saved as. The same on every device,
/// so two devices saving the same copy write one object, not two. Letters,
/// digits, `-` and `_` only, as every id the app stores under its own name
/// must be: the Mac drops any other character from a file name, and two ids
/// differing only there would share one file.
pub fn copy_id(original_id: &str, kept: &Envelope) -> String {
    format!(
        "{original_id}_{}_{}-{}",
        kept.stamp.device, kept.stamp.hlc.ms, kept.stamp.hlc.n
    )
}

// ---- The personal context ----

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TextField {
    pub text: String,
    #[serde(flatten)]
    pub stamp: Stamp,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "MemoryJson", into = "MemoryJson")]
pub struct Memory {
    pub id: String,
    pub text: String,
    pub created_at: String,
    pub hlc: Hlc,
    pub device: String,
    pub deleted: bool,
}

/// A memory as JSON; a deleted one's text is dropped on the way in and out.
#[derive(Clone, Serialize, Deserialize)]
struct MemoryJson {
    id: String,
    text: String,
    #[serde(default)]
    created_at: String,
    hlc: Hlc,
    device: String,
    #[serde(default)]
    deleted: bool,
}

impl From<MemoryJson> for Memory {
    fn from(j: MemoryJson) -> Memory {
        Memory {
            text: if j.deleted { String::new() } else { j.text },
            id: j.id,
            created_at: j.created_at,
            hlc: j.hlc,
            device: j.device,
            deleted: j.deleted,
        }
    }
}

impl From<Memory> for MemoryJson {
    fn from(m: Memory) -> MemoryJson {
        MemoryJson {
            text: if m.deleted { String::new() } else { m.text },
            id: m.id,
            created_at: m.created_at,
            hlc: m.hlc,
            device: m.device,
            deleted: m.deleted,
        }
    }
}

/// The body of the `personal_context` object.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PersonalContext {
    #[serde(default)]
    pub about_you: Option<TextField>,
    #[serde(default)]
    pub custom_instructions: Option<TextField>,
    #[serde(default)]
    pub memories: Vec<Memory>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MergedText {
    pub current: TextField,
    /// A text written at the same time on another device, which `current`
    /// replaced without its writer seeing it. Offered for restoring.
    pub previous: Option<TextField>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct MergedContext {
    pub about_you: Option<MergedText>,
    pub custom_instructions: Option<MergedText>,
    /// Every memory, deleted ones included; sorted by `created_at`, then id.
    pub memories: Vec<Memory>,
}

fn merge_text(fields: Vec<TextField>) -> Option<MergedText> {
    let (current, unseen) = newest_and_unseen(&fields, |f| &f.stamp)?;
    let previous = unseen
        .into_iter()
        .filter(|f| f.text != current.text)
        .max_by(|a, b| a.stamp.order().cmp(&b.stamp.order()))
        .cloned();
    Some(MergedText {
        current: current.clone(),
        previous,
    })
}

pub fn merge_personal_context(bodies: &[PersonalContext]) -> MergedContext {
    let about_you = merge_text(bodies.iter().filter_map(|b| b.about_you.clone()).collect());
    let custom_instructions = merge_text(
        bodies
            .iter()
            .filter_map(|b| b.custom_instructions.clone())
            .collect(),
    );
    let mut by_id: BTreeMap<&str, &Memory> = BTreeMap::new();
    for m in bodies.iter().flat_map(|b| &b.memories) {
        let newer = by_id
            .get(m.id.as_str())
            .is_none_or(|old| (m.hlc, m.device.as_str()) > (old.hlc, old.device.as_str()));
        if newer {
            by_id.insert(&m.id, m);
        }
    }
    let mut memories: Vec<Memory> = by_id.into_values().cloned().collect();
    memories.sort_by(|a, b| (&a.created_at, &a.id).cmp(&(&b.created_at, &b.id)));
    MergedContext {
        about_you,
        custom_instructions,
        memories,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MAC: &str = "7d1f2c4a-0b5e-4c8e-9a1d-3f6b2e8c9d01";
    const PHONE: &str = "c2a9e6b4-5d3f-4a7c-8e1b-9f0d2c6a4b17";
    const IPAD: &str = "e5b8d3a1-7c4f-4b2e-a6d9-1f0e3c5b7a29";

    fn h(ms: u64) -> Hlc {
        Hlc { ms, n: 0 }
    }

    fn stamp(device: &str, ms: u64, seen: &[(&str, u64)]) -> Stamp {
        let mut s: BTreeMap<String, Hlc> =
            seen.iter().map(|(d, m)| (d.to_string(), h(*m))).collect();
        s.insert(device.to_string(), h(ms));
        Stamp {
            hlc: h(ms),
            device: device.to_string(),
            seen: s,
        }
    }

    fn chat(device: &str, ms: u64, seen: &[(&str, u64)], title: &str) -> Envelope {
        Envelope {
            format: FORMAT,
            kind: Kind::Conversation,
            id: "0f8e2d6c-1b3a-4e5f-9a7b-6c5d4e3f2a10".into(),
            stamp: stamp(device, ms, seen),
            deleted: false,
            body: json!({"title": title, "messages": []}),
        }
    }

    fn deleted(mut e: Envelope) -> Envelope {
        e.deleted = true;
        e.body = Value::Null;
        e
    }

    fn text(device: &str, ms: u64, seen: &[(&str, u64)], t: &str) -> TextField {
        TextField {
            text: t.into(),
            stamp: stamp(device, ms, seen),
        }
    }

    fn memory(id: &str, device: &str, ms: u64, t: &str, deleted: bool) -> Memory {
        Memory {
            id: id.into(),
            text: t.into(),
            created_at: format!("2026-11-{}", id.trim_start_matches('m')),
            hlc: h(ms),
            device: device.into(),
            deleted,
        }
    }

    /// Each object case: the versions on the devices, the device whose version
    /// is current, and the devices whose versions are kept as copies. The
    /// expectations are the rules in the module documentation, written out by
    /// hand; the code is checked against them, not the other way round.
    fn object_cases() -> Vec<(&'static str, Vec<Envelope>, &'static str, Vec<&'static str>)> {
        vec![
            (
                "one device, one version",
                vec![chat(MAC, 100, &[], "A")],
                MAC,
                vec![],
            ),
            (
                "the phone edited after reading the Mac's version",
                vec![
                    chat(MAC, 100, &[], "A"),
                    chat(PHONE, 200, &[(MAC, 100)], "B"),
                ],
                PHONE,
                vec![],
            ),
            (
                "both edited the same version at once: the older edit is kept",
                vec![
                    chat(MAC, 300, &[], "Mac's edit"),
                    chat(PHONE, 250, &[(MAC, 100)], "Phone's edit"),
                ],
                MAC,
                vec![PHONE],
            ),
            (
                "the Mac's own later edits do not hide a phone edit it never saw",
                vec![
                    chat(MAC, 900, &[], "Mac, third edit"),
                    chat(PHONE, 400, &[], "Phone's edit"),
                ],
                MAC,
                vec![PHONE],
            ),
            (
                "same text on both: nothing to keep",
                vec![chat(MAC, 300, &[], "Same"), chat(PHONE, 250, &[], "Same")],
                MAC,
                vec![],
            ),
            (
                "deleted on the phone while edited on the Mac: the edit comes back as a copy",
                vec![
                    chat(MAC, 350, &[], "Mac's edit"),
                    deleted(chat(PHONE, 400, &[(MAC, 300)], "")),
                ],
                PHONE,
                vec![MAC],
            ),
            (
                "edited on the Mac after the deletion arrived: the edit wins",
                vec![
                    chat(MAC, 500, &[(PHONE, 400)], "Brought back"),
                    deleted(chat(PHONE, 400, &[(MAC, 300)], "")),
                ],
                MAC,
                vec![],
            ),
            (
                "a deletion that knew the edit removes it",
                vec![
                    chat(MAC, 350, &[], "Old"),
                    deleted(chat(PHONE, 400, &[(MAC, 350)], "")),
                ],
                PHONE,
                vec![],
            ),
            (
                "same moment on both clocks: the device id decides, the other is kept",
                vec![chat(MAC, 600, &[], "Mac"), chat(PHONE, 600, &[], "Phone")],
                PHONE,
                vec![MAC],
            ),
            (
                "three devices: a version another device built on is not kept twice",
                vec![
                    chat(PHONE, 200, &[], "Phone"),
                    chat(IPAD, 260, &[(PHONE, 200)], "iPad, after the phone"),
                    chat(MAC, 300, &[], "Mac"),
                ],
                MAC,
                vec![IPAD],
            ),
        ]
    }

    /// Own-copy cases: the versions, this device, and whether it must write a
    /// tombstone over its own copy.
    fn own_copy_cases() -> Vec<(&'static str, Vec<Envelope>, &'static str, bool)> {
        vec![
            (
                "deleted on the phone after it read the Mac's copy: the Mac replaces its copy",
                vec![
                    chat(MAC, 350, &[], "Old"),
                    deleted(chat(PHONE, 400, &[(MAC, 350)], "")),
                ],
                MAC,
                true,
            ),
            (
                "the device that deleted it has nothing left to replace",
                vec![
                    chat(MAC, 350, &[], "Old"),
                    deleted(chat(PHONE, 400, &[(MAC, 350)], "")),
                ],
                PHONE,
                false,
            ),
            (
                "deleted while the Mac edited it: the edit is saved as a copy, and the Mac still replaces the original",
                vec![
                    chat(MAC, 350, &[], "Mac's edit"),
                    deleted(chat(PHONE, 400, &[(MAC, 300)], "")),
                ],
                MAC,
                true,
            ),
            (
                "edited on the Mac after the deletion arrived: it is not deleted, nothing to replace",
                vec![
                    chat(MAC, 500, &[(PHONE, 400)], "Brought back"),
                    deleted(chat(PHONE, 400, &[(MAC, 300)], "")),
                ],
                MAC,
                false,
            ),
            (
                "a device that never had a copy writes nothing",
                vec![
                    chat(MAC, 350, &[], "Old"),
                    deleted(chat(PHONE, 400, &[(MAC, 350)], "")),
                ],
                IPAD,
                false,
            ),
        ]
    }

    /// Content cases: JSON as found in a sealed file, and the same value after
    /// being read and written again. Written by hand.
    fn content_cases() -> Vec<(&'static str, &'static str, Value, Value)> {
        let stamp = json!({"hlc": {"ms": 400, "n": 0}, "device": PHONE, "seen": {}});
        let envelope = |deleted: bool, body: Value| {
            let mut v = json!({"format": 1, "kind": "conversation", "id": "0f8e2d6c-1b3a-4e5f-9a7b-6c5d4e3f2a10", "deleted": deleted, "body": body});
            for (k, x) in stamp.as_object().unwrap() {
                v[k] = x.clone();
            }
            v
        };
        let memory = |deleted: bool, text: &str| json!({"id": "m01", "text": text, "created_at": "2026-11-01", "hlc": {"ms": 200, "n": 0}, "device": PHONE, "deleted": deleted});
        let secret =
            json!({"title": "Medical results", "messages": [{"role": "user", "content": "…"}]});
        vec![
            (
                "a deletion that still carries its body is read without it",
                "envelope",
                envelope(true, secret.clone()),
                envelope(true, Value::Null),
            ),
            (
                "a conversation that is not deleted keeps its body",
                "envelope",
                envelope(false, secret.clone()),
                envelope(false, secret),
            ),
            (
                "a deleted memory that still carries its text is read without it",
                "memory",
                memory(true, "Has a heart condition"),
                memory(true, ""),
            ),
            (
                "a memory that is not deleted keeps its text",
                "memory",
                memory(false, "Prefers metric units"),
                memory(false, "Prefers metric units"),
            ),
        ]
    }

    /// Clock cases: (operation, clock, other stamp or none, now, expected).
    fn clock_cases() -> Vec<(&'static str, Hlc, Option<Hlc>, u64, Hlc)> {
        let m = |ms, n| Hlc { ms, n };
        vec![
            ("tick", m(100, 0), None, 200, m(200, 0)),
            ("tick", m(200, 5), None, 150, m(200, 6)),
            ("tick", m(200, u32::MAX), None, 100, m(201, 0)),
            ("observe", m(100, 0), Some(m(500, 3)), 200, m(500, 4)),
            ("observe", m(500, 2), Some(m(500, 7)), 100, m(500, 8)),
            ("observe", m(300, 1), Some(m(200, 9)), 100, m(300, 2)),
            ("observe", m(100, 0), Some(m(50, 0)), 1000, m(1000, 0)),
        ]
    }

    struct ContextCase {
        why: &'static str,
        bodies: Vec<PersonalContext>,
        about_you: Option<(&'static str, Option<&'static str>)>,
        memories: Vec<(&'static str, &'static str, bool)>,
    }

    fn context_cases() -> Vec<ContextCase> {
        vec![
            ContextCase {
                why:
                    "About you changed on both at once: the newer text, and the other offered back",
                bodies: vec![
                    PersonalContext {
                        about_you: Some(text(MAC, 100, &[], "Lives in Copenhagen")),
                        ..Default::default()
                    },
                    PersonalContext {
                        about_you: Some(text(PHONE, 150, &[], "Lives in Aarhus")),
                        ..Default::default()
                    },
                ],
                about_you: Some(("Lives in Aarhus", Some("Lives in Copenhagen"))),
                memories: vec![],
            },
            ContextCase {
                why:
                    "About you changed on the phone after reading the Mac's: nothing to offer back",
                bodies: vec![
                    PersonalContext {
                        about_you: Some(text(MAC, 100, &[], "Lives in Copenhagen")),
                        ..Default::default()
                    },
                    PersonalContext {
                        about_you: Some(text(PHONE, 150, &[(MAC, 100)], "Lives in Aarhus")),
                        ..Default::default()
                    },
                ],
                about_you: Some(("Lives in Aarhus", None)),
                memories: vec![],
            },
            ContextCase {
                why: "memories merge one by one; a deletion travels as a tombstone",
                bodies: vec![
                    PersonalContext {
                        memories: vec![
                            memory("m01", MAC, 100, "Prefers metric units", false),
                            memory("m02", MAC, 110, "Has two children", false),
                        ],
                        ..Default::default()
                    },
                    PersonalContext {
                        memories: vec![
                            memory("m01", PHONE, 200, "", true),
                            memory("m03", PHONE, 120, "Drinks red wine", false),
                        ],
                        ..Default::default()
                    },
                ],
                about_you: None,
                memories: vec![
                    ("m01", "", true),
                    ("m02", "Has two children", false),
                    ("m03", "Drinks red wine", false),
                ],
            },
            ContextCase {
                why: "the same memory edited on both: the newer edit",
                bodies: vec![
                    PersonalContext {
                        memories: vec![memory("m04", MAC, 300, "Mac's wording", false)],
                        ..Default::default()
                    },
                    PersonalContext {
                        memories: vec![memory("m04", PHONE, 250, "Phone's wording", false)],
                        ..Default::default()
                    },
                ],
                about_you: None,
                memories: vec![("m04", "Mac's wording", false)],
            },
        ]
    }

    fn check_object_case(
        versions: &[Envelope],
        current: &str,
        kept: &[&str],
    ) -> Result<(), String> {
        let m = merge_object(versions).ok_or("no result")?;
        let got_kept: Vec<&str> = m.kept.iter().map(|k| k.stamp.device.as_str()).collect();
        if m.current.stamp.device != current || got_kept != kept {
            return Err(format!(
                "current {}, kept {got_kept:?}",
                m.current.stamp.device
            ));
        }
        Ok(())
    }

    #[test]
    fn the_object_rules_hold() {
        for (why, versions, current, kept) in object_cases() {
            check_object_case(&versions, current, &kept).unwrap_or_else(|e| panic!("{why}: {e}"));
        }
    }

    fn check_own_copy_case(versions: &[Envelope], own: &str, replaces: bool) -> Result<(), String> {
        let m = merge_object(versions).ok_or("no result")?;
        let mine = versions.iter().find(|v| v.stamp.device == own);
        let got = replaces_own_copy(&m, mine);
        if got != replaces {
            return Err(format!("replaces_own_copy said {got}"));
        }
        Ok(())
    }

    fn reread(kind: &str, input: &Value) -> Value {
        match kind {
            "envelope" => {
                serde_json::to_value(serde_json::from_value::<Envelope>(input.clone()).unwrap())
                    .unwrap()
            }
            "memory" => {
                serde_json::to_value(serde_json::from_value::<Memory>(input.clone()).unwrap())
                    .unwrap()
            }
            other => panic!("unknown kind {other}"),
        }
    }

    #[test]
    fn a_device_replaces_its_own_copy_of_what_was_deleted() {
        for (why, versions, own, replaces) in own_copy_cases() {
            check_own_copy_case(&versions, own, replaces).unwrap_or_else(|e| panic!("{why}: {e}"));
        }
    }

    #[test]
    fn a_deletion_carries_no_content_in_or_out() {
        for (why, kind, input, expected) in content_cases() {
            assert_eq!(reread(kind, &input), expected, "{why}");
        }
        // Built in code with content left in, it is still written without it.
        let mut e = chat(MAC, 100, &[], "Medical results");
        e.deleted = true;
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["body"], Value::Null);
        assert!(!v.to_string().contains("Medical"));
        let mut m = memory("m09", MAC, 100, "Has a heart condition", false);
        m.deleted = true;
        assert!(!serde_json::to_string(&m).unwrap().contains("heart"));
        // And the constructor makes one with no body to begin with.
        let t = Envelope::tombstone(Kind::Project, "p1", stamp(MAC, 5, &[]));
        assert!(t.deleted && t.body.is_null() && t.format == FORMAT);
    }

    #[test]
    fn the_clock_rules_hold() {
        for (op, clock, other, now, expected) in clock_cases() {
            let got = match other {
                None => clock.tick(now),
                Some(o) => clock.observe(o, now),
            };
            assert_eq!(got, expected, "{op} {clock:?} {other:?} at {now}");
        }
    }

    #[test]
    fn the_personal_context_rules_hold() {
        for c in context_cases() {
            let m = merge_personal_context(&c.bodies);
            let about = m.about_you.as_ref().map(|t| {
                (
                    t.current.text.as_str(),
                    t.previous.as_ref().map(|p| p.text.as_str()),
                )
            });
            assert_eq!(about, c.about_you, "{}", c.why);
            let mems: Vec<_> = m
                .memories
                .iter()
                .map(|x| (x.id.as_str(), x.text.as_str(), x.deleted))
                .collect();
            assert_eq!(mems, c.memories, "{}", c.why);
        }
    }

    #[test]
    fn a_change_after_merging_has_seen_everything_merged() {
        let a = stamp(MAC, 300, &[]);
        let b = stamp(PHONE, 250, &[(IPAD, 90)]);
        let (s, clock) = stamp_change(PHONE, h(250), 280, &[&a, &b]);
        // The phone's clock read the Mac's 300, so the change is after it even
        // though the phone's wall clock says 280: reading the Mac's stamp gives
        // {300, 1}, reading its own earlier one {300, 2}, and the change itself
        // ticks to {300, 3}.
        assert_eq!(s.hlc, Hlc { ms: 300, n: 3 });
        assert!(s.hlc > a.hlc && s.hlc > b.hlc);
        assert_eq!(clock, s.hlc);
        assert!(s.knew(&a) && s.knew(&b));
        assert_eq!(s.seen.get(IPAD), Some(&h(90)));
        // So merging it with what it replaced keeps nothing.
        let mut c = chat(PHONE, 0, &[], "Merged");
        c.stamp = s;
        let m = merge_object(&[chat(MAC, 300, &[], "A"), c]).unwrap();
        assert_eq!(m.current.stamp.device, PHONE);
        assert!(m.kept.is_empty());
    }

    #[test]
    fn a_copy_has_the_same_id_on_every_device() {
        let v = chat(PHONE, 250, &[], "x");
        assert_eq!(copy_id(&v.id, &v), format!("{}_{PHONE}_250-0", v.id));
    }

    #[test]
    fn the_envelope_reads_and_writes_the_documented_shape() {
        let e = chat(MAC, 100, &[], "A");
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["kind"], "conversation");
        assert_eq!(v["hlc"], json!({"ms": 100, "n": 0}));
        assert_eq!(v["device"], MAC);
        assert!(v["seen"].is_object());
        assert_eq!(serde_json::from_value::<Envelope>(v).unwrap(), e);
    }

    // ---- The shared vectors ----

    const VECTORS: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tests/sync-merge-vectors.json"
    );

    fn vectors() -> Value {
        json!({
            "about": "Sync merge rules, format 1, shared by src-tauri/src/sync/model.rs and the phone's SyncModel.swift. The expected outcomes are written by hand in model.rs's tests, not taken from either implementation's output. Regenerate with: cargo test --manifest-path src-tauri/Cargo.toml write_merge_vectors -- --ignored",
            "format": FORMAT,
            "clocks": clock_cases().into_iter().map(|(op, clock, other, now, expected)| json!({
                "op": op, "clock": clock, "other": other, "now": now, "expected": expected,
            })).collect::<Vec<_>>(),
            "objects": object_cases().into_iter().map(|(why, versions, current, kept)| json!({
                "why": why, "versions": versions, "current": current, "kept": kept,
            })).collect::<Vec<_>>(),
            "own_copy": own_copy_cases().into_iter().map(|(why, versions, own, replaces)| json!({
                "why": why, "versions": versions, "own": own, "replaces": replaces,
            })).collect::<Vec<_>>(),
            "content": content_cases().into_iter().map(|(why, kind, input, read)| json!({
                "why": why, "kind": kind, "input": input, "read": read,
            })).collect::<Vec<_>>(),
            "personal_context": context_cases().into_iter().map(|c| json!({
                "why": c.why,
                "bodies": c.bodies,
                "about_you": c.about_you.map(|(cur, prev)| json!({"current": cur, "previous": prev})),
                "memories": c.memories.iter().map(|(id, t, d)| json!({"id": id, "text": t, "deleted": d})).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }

    #[test]
    #[ignore = "writes tests/sync-merge-vectors.json; run on purpose when the rules change"]
    fn write_merge_vectors() {
        std::fs::write(
            VECTORS,
            serde_json::to_string_pretty(&vectors()).unwrap() + "\n",
        )
        .unwrap();
    }

    #[test]
    fn the_merge_vectors_match_the_rules() {
        let file: Value = serde_json::from_str(
            &std::fs::read_to_string(VECTORS).expect("tests/sync-merge-vectors.json is missing"),
        )
        .unwrap();
        assert_eq!(file, vectors(), "the cases in model.rs and tests/sync-merge-vectors.json differ; regenerate on purpose and update the phone");
        // And the code meets the file, read back as the phone reads it.
        for c in file["objects"].as_array().unwrap() {
            let versions: Vec<Envelope> = serde_json::from_value(c["versions"].clone()).unwrap();
            let kept: Vec<&str> = c["kept"]
                .as_array()
                .unwrap()
                .iter()
                .map(|k| k.as_str().unwrap())
                .collect();
            check_object_case(&versions, c["current"].as_str().unwrap(), &kept)
                .unwrap_or_else(|e| panic!("{}: {e}", c["why"]));
        }
        for c in file["own_copy"].as_array().unwrap() {
            let versions: Vec<Envelope> = serde_json::from_value(c["versions"].clone()).unwrap();
            check_own_copy_case(
                &versions,
                c["own"].as_str().unwrap(),
                c["replaces"].as_bool().unwrap(),
            )
            .unwrap_or_else(|e| panic!("{}: {e}", c["why"]));
        }
        for c in file["content"].as_array().unwrap() {
            assert_eq!(
                reread(c["kind"].as_str().unwrap(), &c["input"]),
                c["read"],
                "{}",
                c["why"]
            );
        }
    }
}
