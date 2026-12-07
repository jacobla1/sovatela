//! Sync with the iPhone through a folder in iCloud Drive
//! (`docs/PLAN-IOS-AND-SYNC.md` § 4): the sealing format (`crypto`), what
//! goes inside a sealed file and how versions merge (`model`), what the
//! folder's names, `group.json`, each device's record and the pairing code
//! mean (`group`), the pairing code drawn as a QR code (`pairing`), and
//! reading and writing the folder (`folder`). The folder code is given a path
//! and never looks for one, so it is the same whichever way the iCloud folder
//! test (`ios/SYNC-FOLDER-TEST.md`) settles where the folder lives. One
//! round of sync is `engine`, over the app's files through `engine::Store`;
//! `app` is the Mac app's side: the key in the credential store, the
//! commands, and the rounds in the background.
//!
//! Settings → Sync stays hidden until [`ENGINE_READY`] is set, which waits for
//! the iPhone's half and a test of both together. Until then a development
//! build started with `SOVATELA_SYNC_PREVIEW=1` shows it (`app::available`);
//! a release build never does. [`Status`] is the one answer to whether it
//! shows, as `claude_glm_status` is for terminal access.
pub mod app;
pub mod crypto;
pub mod engine;
pub mod folder;
pub mod group;
pub mod model;
pub mod pairing;

use serde::Serialize;

/// Whether this build has the engine that reads and writes the sync folder.
/// Until it does, Settings → Sync stays hidden.
pub const ENGINE_READY: bool = false;

/// What Settings → Sync shows. Sync is for the Mac and the iPhone (owner,
/// 2026-11-18), so it is never available on Windows or Linux.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Status {
    /// Whether the section is shown at all.
    pub available: bool,
    /// Whether this device is in a sync group.
    pub on: bool,
    /// The sync folder's name, for display only; never a path.
    pub folder: Option<String>,
    /// Every device in the group, this one included.
    pub devices: Vec<DeviceView>,
    /// Something the person should know: a wrong key, a newer format, a
    /// folder that can't be reached. Shown as it is.
    pub problem: Option<String>,
}

/// One device, as the device list shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    /// `mac` or `iphone`.
    pub kind: String,
    pub last_seen_ms: u64,
    pub this_device: bool,
    /// Left out of a new key: it syncs again once it scans this Mac's code.
    pub needs_pairing: bool,
}

impl Status {
    /// The state as this build sees it. Without the engine, there is nothing
    /// more to say than that the section isn't available.
    pub fn now() -> Status {
        Status {
            available: cfg!(target_os = "macos") && ENGINE_READY,
            ..Status::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_stays_hidden_until_the_engine_is_in() {
        // Fails on the Mac once the engine sets ENGINE_READY, so the engine's
        // pull request updates this on purpose.
        assert!(!Status::now().available);
        assert!(!Status::now().on);
    }

    #[test]
    fn the_status_has_the_shape_the_section_reads() {
        let s = Status {
            available: true,
            on: true,
            folder: Some("Sovatela Sync".into()),
            devices: vec![DeviceView {
                id: "7d1f2c4a-0b5e-4c8e-9a1d-3f6b2e8c9d01".into(),
                name: "Studio Mac".into(),
                kind: "mac".into(),
                last_seen_ms: 1,
                this_device: true,
                needs_pairing: false,
            }],
            problem: None,
        };
        let v = serde_json::to_value(&s).unwrap();
        // The same keys `src/lib/SyncSection.svelte` reads, and
        // tests/syncSection.test.js renders it from.
        assert_eq!(
            v,
            serde_json::json!({
                "available": true, "on": true, "folder": "Sovatela Sync", "problem": null,
                "devices": [{"id": "7d1f2c4a-0b5e-4c8e-9a1d-3f6b2e8c9d01", "name": "Studio Mac",
                             "kind": "mac", "last_seen_ms": 1, "this_device": true,
                             "needs_pairing": false}],
            })
        );
    }
}
