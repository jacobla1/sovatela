//! Sealing for sync with the iPhone: everything Sovatela writes to the shared
//! iCloud folder passes through here, and nothing leaves in the clear.
//!
//! The plan is `docs/PLAN-IOS-AND-SYNC.md` § 4.3. This module is the format;
//! the phone's `SyncCrypto.swift` implements the same one with CryptoKit, and
//! both are held to `tests/sync-vectors.json`, which this file generates and
//! checks (`write_vectors`, `the_vectors_match_this_code`). A change here that
//! changes a byte of output fails that test until the vectors are regenerated
//! on purpose, and then fails the phone's tests until it follows.
//!
//! # The format, version 1
//!
//! - **Group key `K`**: 32 random bytes, made once per sync group, kept in each
//!   device's credential store and never written to the folder.
//! - **Subkeys**, HKDF-SHA256 with no salt, 32 bytes each:
//!   `k_seal = HKDF(K, "sovatela-sync/1/seal")`,
//!   `k_name = HKDF(K, "sovatela-sync/1/name")`, and per device
//!   `k_device = HKDF(k_seal, "sovatela-sync/1/device/" ‖ device id)`.
//!   One key per device keeps every device's random nonces under its own key.
//! - **File names**: `hex(HMAC-SHA256(k_name, "o/" ‖ object id)) ‖ ".sv"` for an
//!   object (a chat, a project, the personal context), with `"a/"` for an
//!   asset. The folder shows neither chat ids nor image hashes.
//! - **Check value**: `hex(HMAC-SHA256(K, "sovatela-sync/1/check"))`, written
//!   to `group.json` so a device holding the wrong key says so instead of
//!   showing an empty history.
//! - **A sealed file**: `"SVS1" ‖ nonce (12, random) ‖ ChaCha20-Poly1305
//!   ciphertext ‖ tag (16)` under `k_device`, with associated data
//!   `"SVS1" ‖ len ‖ group id ‖ len ‖ device id ‖ len ‖ file name`, each
//!   length a big-endian u32. A file therefore opens only under the name,
//!   in the device folder and in the group it was written for: moved, renamed
//!   or altered, it is refused.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use zeroize::{Zeroize, Zeroizing};

pub const GROUP_KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 12;
pub const TAG_LEN: usize = 16;
pub const MAGIC: &[u8; 4] = b"SVS1";
/// Magic, nonce and tag: what sealing adds to the plaintext.
pub const OVERHEAD: usize = MAGIC.len() + NONCE_LEN + TAG_LEN;
/// The largest sealed file this writes or opens. A conversation is capped at
/// 32 MB and a project at 8 MB on disk; an image asset is far smaller. A file
/// in a shared folder is not bounded by anything this app did, so the size is
/// checked before anything is allocated for it.
pub const MAX_SEALED_BYTES: usize = 48 * 1024 * 1024;

const INFO_SEAL: &[u8] = b"sovatela-sync/1/seal";
const INFO_NAME: &[u8] = b"sovatela-sync/1/name";
const INFO_DEVICE: &[u8] = b"sovatela-sync/1/device/";
const CHECK: &[u8] = b"sovatela-sync/1/check";

/// The group key. Its bytes are wiped when it is dropped.
pub struct GroupKey {
    bytes: [u8; GROUP_KEY_LEN],
}

impl Drop for GroupKey {
    fn drop(&mut self) {
        self.bytes.zeroize();
    }
}

/// Where a sealed file lives. All three are bound into the associated data.
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    pub group_id: &'a str,
    pub device_id: &'a str,
    pub file_name: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Shorter than the magic, nonce and tag alone.
    TooShort,
    /// Larger than `MAX_SEALED_BYTES`; refused before it is read further.
    TooLarge,
    /// Does not start with `SVS1`: not a sealed file of this format.
    NotSealed,
    /// The tag does not verify: another group's key, a file moved to another
    /// name or device folder, or altered contents. Deliberately one case,
    /// because the reader can do nothing different for any of them.
    Refused,
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            OpenError::TooShort => "A synced file is too short to be one Sovatela wrote.",
            OpenError::TooLarge => "A synced file is larger than Sovatela will open.",
            OpenError::NotSealed => "A file in the sync folder is not one Sovatela wrote.",
            OpenError::Refused => {
                "A synced file could not be opened with this device's sync key: it was \
                 written with another key, moved, or changed."
            }
        })
    }
}

impl GroupKey {
    /// A new key from the operating system's random generator.
    pub fn generate() -> Result<Self, String> {
        let mut bytes = [0u8; GROUP_KEY_LEN];
        getrandom::fill(&mut bytes)
            .map_err(|e| format!("The system's random generator failed: {e}"))?;
        Ok(Self { bytes })
    }

    pub fn from_bytes(bytes: [u8; GROUP_KEY_LEN]) -> Self {
        Self { bytes }
    }

    /// For the credential store and the pairing QR code, nothing else.
    pub fn as_bytes(&self) -> &[u8; GROUP_KEY_LEN] {
        &self.bytes
    }

    pub fn check_value(&self) -> String {
        hex(&hmac(&self.bytes, CHECK))
    }

    /// Whether `check` (as `group.json` holds it) is this key's check value.
    /// Compared in constant time: the file is written by whoever can write
    /// to the folder, and the comparison shouldn't tell them how much of
    /// this key's value they guessed.
    pub fn check_matches(&self, check: &str) -> bool {
        let Some(tag) = unhex(check) else {
            return false;
        };
        let Ok(mut mac) = <Hmac<Sha256> as Mac>::new_from_slice(&self.bytes) else {
            return false;
        };
        mac.update(CHECK);
        mac.verify_slice(&tag).is_ok()
    }

    fn seal_key(&self) -> Zeroizing<[u8; 32]> {
        hkdf(&self.bytes, INFO_SEAL)
    }

    fn name_key(&self) -> Zeroizing<[u8; 32]> {
        hkdf(&self.bytes, INFO_NAME)
    }

    fn device_key(&self, device_id: &str) -> Zeroizing<[u8; 32]> {
        let info = [INFO_DEVICE, device_id.as_bytes()].concat();
        hkdf(&self.seal_key()[..], &info)
    }

    pub fn object_file_name(&self, object_id: &str) -> String {
        self.file_name(b"o/", object_id)
    }

    pub fn asset_file_name(&self, asset_hash: &str) -> String {
        self.file_name(b"a/", asset_hash)
    }

    fn file_name(&self, space: &[u8], id: &str) -> String {
        let message = [space, id.as_bytes()].concat();
        format!("{}.sv", hex(&hmac(&self.name_key()[..], &message)))
    }

    /// Seals with a fresh random nonce.
    pub fn seal(&self, place: Place<'_>, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::fill(&mut nonce)
            .map_err(|e| format!("The system's random generator failed: {e}"))?;
        self.seal_with_nonce(place, &nonce, plaintext)
    }

    /// Only `seal` and the test vectors choose the nonce. A fixed nonce under
    /// one key twice would expose both plaintexts.
    pub(crate) fn seal_with_nonce(
        &self,
        place: Place<'_>,
        nonce: &[u8; NONCE_LEN],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, String> {
        if plaintext.len() > MAX_SEALED_BYTES - OVERHEAD {
            return Err("This is larger than Sovatela will write to the sync folder.".into());
        }
        let cipher = ChaCha20Poly1305::new_from_slice(&self.device_key(place.device_id)[..])
            .map_err(|_| "The sync key has the wrong length.".to_string())?;
        let aad = associated_data(place);
        let body = cipher
            .encrypt(
                &Nonce::from(*nonce),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| "Sealing a file for sync failed.".to_string())?;
        let mut out = Vec::with_capacity(OVERHEAD + plaintext.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(nonce);
        out.extend_from_slice(&body);
        Ok(out)
    }

    pub fn open(&self, place: Place<'_>, sealed: &[u8]) -> Result<Vec<u8>, OpenError> {
        if sealed.len() > MAX_SEALED_BYTES {
            return Err(OpenError::TooLarge);
        }
        if sealed.len() < OVERHEAD {
            return Err(OpenError::TooShort);
        }
        let (magic, rest) = sealed.split_at(MAGIC.len());
        if magic != MAGIC {
            return Err(OpenError::NotSealed);
        }
        let (nonce, body) = rest.split_at(NONCE_LEN);
        let nonce: [u8; NONCE_LEN] = nonce.try_into().map_err(|_| OpenError::TooShort)?;
        let cipher = ChaCha20Poly1305::new_from_slice(&self.device_key(place.device_id)[..])
            .map_err(|_| OpenError::Refused)?;
        let aad = associated_data(place);
        cipher
            .decrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: body,
                    aad: &aad,
                },
            )
            .map_err(|_| OpenError::Refused)
    }
}

fn associated_data(place: Place<'_>) -> Vec<u8> {
    let mut aad = MAGIC.to_vec();
    for part in [place.group_id, place.device_id, place.file_name] {
        // A part is an id or a file name; u32 is far beyond either.
        let len = u32::try_from(part.len()).unwrap_or(u32::MAX);
        aad.extend_from_slice(&len.to_be_bytes());
        aad.extend_from_slice(part.as_bytes());
    }
    aad
}

fn hkdf(input: &[u8], info: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut out = Zeroizing::new([0u8; 32]);
    // 32 bytes is far inside HKDF-SHA256's limit of 255 × 32, so this cannot
    // fail; a failure would mean the hkdf crate itself broke.
    if Hkdf::<Sha256>::new(None, input)
        .expand(info, &mut out[..])
        .is_err()
    {
        unreachable!("HKDF-SHA256 refused a 32-byte output");
    }
    out
}

fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    // HMAC accepts a key of any length, so this cannot fail.
    let Ok(mut mac) = <Hmac<Sha256> as Mac>::new_from_slice(key) else {
        unreachable!("HMAC-SHA256 refused a key");
    };
    mac.update(message);
    mac.finalize().into_bytes().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Lowercase hex only, as `hex` writes it.
fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    bytes
        .chunks(2)
        .map(|p| Some((digit(p[0])? << 4) | digit(p[1])?))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(start: u8) -> GroupKey {
        GroupKey::from_bytes(std::array::from_fn(|i| start.wrapping_add(i as u8)))
    }

    const PLACE: Place<'static> = Place {
        group_id: "group-a",
        device_id: "device-a",
        file_name: "x.sv",
    };

    #[test]
    fn a_sealed_file_opens_where_it_was_written() {
        let k = key(0);
        let sealed = k.seal(PLACE, "æøå — a chat".as_bytes()).unwrap();
        assert_eq!(sealed.len(), "æøå — a chat".len() + OVERHEAD);
        assert_eq!(k.open(PLACE, &sealed).unwrap(), "æøå — a chat".as_bytes());
    }

    #[test]
    fn the_same_text_sealed_twice_differs() {
        let k = key(0);
        assert_ne!(
            k.seal(PLACE, b"same").unwrap(),
            k.seal(PLACE, b"same").unwrap()
        );
    }

    #[test]
    fn a_file_moved_or_altered_is_refused() {
        let k = key(0);
        let sealed = k.seal(PLACE, b"text").unwrap();
        for moved in [
            Place {
                file_name: "y.sv",
                ..PLACE
            },
            Place {
                device_id: "device-b",
                ..PLACE
            },
            Place {
                group_id: "group-b",
                ..PLACE
            },
        ] {
            assert_eq!(k.open(moved, &sealed), Err(OpenError::Refused));
        }
        let mut altered = sealed.clone();
        *altered.last_mut().unwrap() ^= 1;
        assert_eq!(k.open(PLACE, &altered), Err(OpenError::Refused));
        assert_eq!(key(1).open(PLACE, &sealed), Err(OpenError::Refused));
    }

    #[test]
    fn what_is_not_a_sealed_file_is_named_as_such() {
        let k = key(0);
        assert_eq!(k.open(PLACE, b"SVS1short"), Err(OpenError::TooShort));
        assert_eq!(k.open(PLACE, &[b'X'; OVERHEAD]), Err(OpenError::NotSealed));
        assert_eq!(
            k.open(PLACE, &vec![0; MAX_SEALED_BYTES + 1]),
            Err(OpenError::TooLarge)
        );
    }

    #[test]
    fn the_associated_data_cannot_be_shifted_between_parts() {
        // Without the lengths, ("ab", "c") and ("a", "bc") would bind the same
        // bytes, and a file could be claimed for another device.
        let a = associated_data(Place {
            group_id: "g",
            device_id: "ab",
            file_name: "c",
        });
        let b = associated_data(Place {
            group_id: "g",
            device_id: "a",
            file_name: "bc",
        });
        assert_ne!(a, b);
    }

    #[test]
    fn keys_names_and_devices_are_separate() {
        let k = key(0);
        assert_ne!(*k.seal_key(), *k.name_key());
        assert_ne!(*k.device_key("a"), *k.device_key("b"));
        assert_ne!(k.object_file_name("x"), k.asset_file_name("x"));
        assert!(k.check_matches(&k.check_value()));
        assert!(!key(1).check_matches(&k.check_value()));
        assert!(!k.check_matches(&k.check_value().to_uppercase()));
        assert!(!k.check_matches(&k.check_value()[..62]));
        assert!(!k.check_matches(""));
        assert_ne!(k.object_file_name("x"), key(1).object_file_name("x"));
        assert_eq!(k.object_file_name("x").len(), 64 + ".sv".len());
        assert_ne!(
            GroupKey::generate().unwrap().as_bytes(),
            GroupKey::generate().unwrap().as_bytes()
        );
    }

    // ---- The shared vectors ----

    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/sync-vectors.json");

    fn vectors() -> serde_json::Value {
        use serde_json::json;
        let k = key(0x00);
        let other = key(0xa0);
        let group = "3f2a9c1e-test-group";
        let mac = "7d1f2c4a-0b5e-4c8e-9a1d-3f6b2e8c9d01";
        let phone = "c2a9e6b4-5d3f-4a7c-8e1b-9f0d2c6a4b17";
        let chat_id = "0f8e2d6c-1b3a-4e5f-9a7b-6c5d4e3f2a10";

        let names = vec![
            json!({"space": "o", "id": chat_id, "name": k.object_file_name(chat_id)}),
            json!({"space": "o", "id": "personal-context", "name": k.object_file_name("personal-context")}),
            json!({"space": "a", "id": "sha256-9b74c9897bac770ffc029102a200c5de", "name": k.asset_file_name("sha256-9b74c9897bac770ffc029102a200c5de")}),
        ];

        let chat_file = k.object_file_name(chat_id);
        let cases = [
            (
                mac,
                chat_file.as_str(),
                [0x01u8; 12],
                r#"{"kind":"conversation","id":"0f8e2d6c-1b3a-4e5f-9a7b-6c5d4e3f2a10","title":"Middag på fredag","messages":[]}"#,
            ),
            (
                phone,
                chat_file.as_str(),
                [0x02u8; 12],
                "Skrevet på iPhone: æøå ÆØÅ — 🍷",
            ),
            (mac, "empty.sv", [0x03u8; 12], ""),
        ];
        let sealed: Vec<_> = cases
            .iter()
            .map(|(device, file_name, nonce, text)| {
                let place = Place {
                    group_id: group,
                    device_id: device,
                    file_name,
                };
                json!({
                    "device_id": device,
                    "file_name": file_name,
                    "nonce": hex(nonce),
                    "plaintext": text,
                    "sealed": hex(&k.seal_with_nonce(place, nonce, text.as_bytes()).unwrap()),
                })
            })
            .collect();

        let first = Place {
            group_id: group,
            device_id: mac,
            file_name: &chat_file,
        };
        let good = k
            .seal_with_nonce(first, &[0x01; 12], cases[0].3.as_bytes())
            .unwrap();
        let flip = |i: usize| {
            let mut b = good.clone();
            b[i] ^= 0x01;
            hex(&b)
        };
        let refuse = |why: &str,
                      group_id: &str,
                      device_id: &str,
                      file_name: &str,
                      bytes: String,
                      error: &str| {
            json!({"why": why, "group_id": group_id, "device_id": device_id, "file_name": file_name, "sealed": bytes, "error": error})
        };
        let must_not_open = vec![
            refuse(
                "one bit of the tag changed",
                group,
                mac,
                &chat_file,
                flip(good.len() - 1),
                "refused",
            ),
            refuse(
                "one bit of the ciphertext changed",
                group,
                mac,
                &chat_file,
                flip(MAGIC.len() + NONCE_LEN),
                "refused",
            ),
            refuse(
                "one bit of the nonce changed",
                group,
                mac,
                &chat_file,
                flip(MAGIC.len()),
                "refused",
            ),
            refuse(
                "moved to another file name",
                group,
                mac,
                &k.object_file_name("personal-context"),
                hex(&good),
                "refused",
            ),
            refuse(
                "moved to another device's folder",
                group,
                phone,
                &chat_file,
                hex(&good),
                "refused",
            ),
            refuse(
                "claimed for another group",
                "another-group",
                mac,
                &chat_file,
                hex(&good),
                "refused",
            ),
            refuse(
                "sealed under another group's key",
                group,
                mac,
                &chat_file,
                hex(&other
                    .seal_with_nonce(first, &[0x01; 12], cases[0].3.as_bytes())
                    .unwrap()),
                "refused",
            ),
            refuse(
                "the magic changed",
                group,
                mac,
                &chat_file,
                flip(0),
                "not_sealed",
            ),
            refuse(
                "cut shorter than magic, nonce and tag",
                group,
                mac,
                &chat_file,
                hex(&good[..OVERHEAD - 1]),
                "too_short",
            ),
        ];

        json!({
            "about": "Sync format 1, shared by src-tauri/src/sync/crypto.rs and ios/Sovatela/Core/SyncCrypto.swift. Test keys only, never used for anything real. Regenerate with: cargo test --manifest-path src-tauri/Cargo.toml write_vectors -- --ignored",
            "format": 1,
            "group_key": hex(k.as_bytes()),
            "group_id": group,
            "check_value": k.check_value(),
            "subkeys": {"seal": hex(&k.seal_key()[..]), "name": hex(&k.name_key()[..])},
            "device_keys": [
                {"device_id": mac, "key": hex(&k.device_key(mac)[..])},
                {"device_id": phone, "key": hex(&k.device_key(phone)[..])},
            ],
            "file_names": names,
            "sealed": sealed,
            "other_group_key": hex(other.as_bytes()),
            "must_not_open": must_not_open,
        })
    }

    #[test]
    #[ignore = "writes tests/sync-vectors.json; run on purpose when the format changes"]
    fn write_vectors() {
        let text = serde_json::to_string_pretty(&vectors()).unwrap() + "\n";
        std::fs::write(VECTORS, text).unwrap();
    }

    #[test]
    fn the_vectors_match_this_code() {
        let file: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(VECTORS).expect("tests/sync-vectors.json is missing"),
        )
        .unwrap();
        assert_eq!(file, vectors(), "the code no longer produces tests/sync-vectors.json; if the format changed on purpose, regenerate it and update the phone");
    }

    #[test]
    fn every_vector_opens_or_is_refused_as_stated() {
        let file: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(VECTORS).unwrap()).unwrap();
        let unhex = |s: &str| -> Vec<u8> {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect()
        };
        let k = GroupKey::from_bytes(
            unhex(file["group_key"].as_str().unwrap())
                .try_into()
                .unwrap(),
        );
        let group = file["group_id"].as_str().unwrap();
        for v in file["sealed"].as_array().unwrap() {
            let place = Place {
                group_id: group,
                device_id: v["device_id"].as_str().unwrap(),
                file_name: v["file_name"].as_str().unwrap(),
            };
            let opened = k
                .open(place, &unhex(v["sealed"].as_str().unwrap()))
                .unwrap();
            assert_eq!(
                String::from_utf8(opened).unwrap(),
                v["plaintext"].as_str().unwrap()
            );
        }
        for v in file["must_not_open"].as_array().unwrap() {
            let place = Place {
                group_id: v["group_id"].as_str().unwrap(),
                device_id: v["device_id"].as_str().unwrap(),
                file_name: v["file_name"].as_str().unwrap(),
            };
            let expected = match v["error"].as_str().unwrap() {
                "refused" => OpenError::Refused,
                "not_sealed" => OpenError::NotSealed,
                "too_short" => OpenError::TooShort,
                other => panic!("unknown error kind {other}"),
            };
            assert_eq!(
                k.open(place, &unhex(v["sealed"].as_str().unwrap())),
                Err(expected),
                "{}",
                v["why"]
            );
        }
    }
}
