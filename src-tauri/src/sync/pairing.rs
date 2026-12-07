//! The pairing code as the picture Settings → Sync shows (`docs/PLAN-IOS-AND-SYNC.md`
//! § 4.4): a QR code the phone scans with its own camera, inside Sovatela.
//!
//! The code *is* the sync key (`group::pairing_code`), so the picture is too.
//! It is made only when the person presses *Add an iPhone*, handed to the page
//! once as a `data:` URL the page accepts only in this shape
//! (`src/lib/SyncSection.svelte`), and the window is kept out of screenshots
//! and screen recording while it is shown (Tauri's `set_content_protected`,
//! which is `NSWindow.sharingType = .none` on macOS), by the command the engine
//! adds.
//!
//! The SVG is drawn here from the QR matrix, not by a renderer, so its shape is
//! known exactly: a white square, and one black path of whole-module runs. The
//! tests read that path back, find the code in it the way a camera would, and
//! decode it to the pairing code it was drawn from. The strings this builds are
//! wiped when dropped; the QR encoder's own working buffers are not, and are
//! freed as usual.

use super::crypto::GroupKey;
use super::group::{is_id, pairing_code};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use qrcode::{Color, EcLevel, QrCode};
use std::fmt::Write as _;
use zeroize::Zeroizing;

/// White modules around the code on every side: the four the QR standard asks
/// for, so a camera can find its edges against any background.
pub const QUIET_ZONE: usize = 4;

/// The prefix the page checks before showing the picture.
pub const DATA_URL_PREFIX: &str = "data:image/svg+xml;base64,";

/// The pairing code for `group_id` and `key`, drawn as a QR code: an SVG
/// `data:` URL. Error correction M (15 %) is enough for a code read off a
/// screen at arm's length, and keeps the modules large. `None` when `group_id`
/// is not a group id.
pub fn pairing_image(group_id: &str, key: &GroupKey) -> Option<Zeroizing<String>> {
    if !is_id(group_id) {
        return None;
    }
    let code = pairing_code(group_id, key);
    let qr = QrCode::with_error_correction_level(code.as_bytes(), EcLevel::M).ok()?;
    let svg = svg(qr.width(), &Zeroizing::new(dark_modules(&qr)));
    let mut url = Zeroizing::new(String::with_capacity(
        DATA_URL_PREFIX.len() + svg.len() * 4 / 3 + 4,
    ));
    url.push_str(DATA_URL_PREFIX);
    STANDARD.encode_string(svg.as_bytes(), &mut url);
    Some(url)
}

/// Whether each module is dark, row by row.
fn dark_modules(qr: &QrCode) -> Vec<bool> {
    qr.to_colors()
        .into_iter()
        .map(|c| c == Color::Dark)
        .collect()
}

/// A white square `width + 2 × QUIET_ZONE` modules across, and one black path
/// made of each row's runs of dark modules, as `M x y h n v 1 h -n z`.
fn svg(width: usize, dark: &[bool]) -> Zeroizing<String> {
    let n = width + 2 * QUIET_ZONE;
    let mut out = Zeroizing::new(String::new());
    let _ = write!(
        out,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" shape-rendering="crispEdges"><rect width="{n}" height="{n}" fill="#fff"/><path fill="#000" d=""##
    );
    for y in 0..width {
        let mut x = 0;
        while x < width {
            if !dark[y * width + x] {
                x += 1;
                continue;
            }
            let start = x;
            while x < width && dark[y * width + x] {
                x += 1;
            }
            let run = x - start;
            let _ = write!(
                out,
                "M{} {}h{run}v1h-{run}z",
                start + QUIET_ZONE,
                y + QUIET_ZONE
            );
        }
    }
    out.push_str(r#""/></svg>"#);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::group::parse_pairing_code;

    const G: &str = "4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a20";

    fn key(seed: u8) -> GroupKey {
        GroupKey::from_bytes(std::array::from_fn(|i| seed.wrapping_add(i as u8)))
    }

    /// The SVG inside a data URL.
    fn svg_of(url: &str) -> String {
        let b64 = url
            .strip_prefix(DATA_URL_PREFIX)
            .expect("not an SVG data URL");
        String::from_utf8(STANDARD.decode(b64).unwrap()).unwrap()
    }

    /// The picture as a grid of modules, read from the SVG's own text: the
    /// square's size from the viewBox, and each `M x y h n v1 h-n z` run.
    fn modules(svg: &str) -> (usize, Vec<bool>) {
        let n: usize = svg
            .split("viewBox=\"0 0 ")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .and_then(|s| s.parse().ok())
            .expect("no viewBox");
        let d = svg
            .split(" d=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .expect("no path");
        let mut grid = vec![false; n * n];
        for run in d.split('M').filter(|r| !r.is_empty()) {
            let (pos, rest) = run.split_once('h').expect("a run without h");
            let (x, y) = pos.split_once(' ').expect("a run without x y");
            let (x, y): (usize, usize) = (x.parse().unwrap(), y.parse().unwrap());
            let len: usize = rest.split('v').next().unwrap().parse().unwrap();
            assert_eq!(rest, format!("{len}v1h-{len}z"), "an unexpected run shape");
            for i in 0..len {
                grid[y * n + x + i] = true;
            }
        }
        (n, grid)
    }

    /// Finds and decodes the QR code in the picture the way a camera image is
    /// read: drawn at 6 pixels a module, then searched for finder patterns.
    fn scan(svg: &str) -> String {
        let (n, grid) = modules(svg);
        let scale = 6;
        let mut img = rqrr::PreparedImage::prepare_from_greyscale(n * scale, n * scale, |x, y| {
            if grid[(y / scale) * n + x / scale] {
                0
            } else {
                255
            }
        });
        let grids = img.detect_grids();
        assert_eq!(grids.len(), 1, "expected one QR code in the picture");
        grids[0].decode().expect("the QR code did not decode").1
    }

    #[test]
    fn the_picture_scans_to_the_pairing_code() {
        for seed in [0u8, 0x5a, 0xff] {
            let url = pairing_image(G, &key(seed)).unwrap();
            let read = scan(&svg_of(&url));
            assert_eq!(read, pairing_code(G, &key(seed)).as_str());
            // And the phone's reading of it gives back this group and key.
            let p = parse_pairing_code(&read).unwrap();
            assert_eq!(p.group_id, G);
            assert_eq!(p.key.as_bytes(), key(seed).as_bytes());
        }
    }

    #[test]
    fn the_picture_has_a_quiet_zone_on_every_side() {
        let (n, grid) = modules(&svg_of(&pairing_image(G, &key(1)).unwrap()));
        for i in 0..n {
            for q in 0..QUIET_ZONE {
                for (x, y) in [(i, q), (i, n - 1 - q), (q, i), (n - 1 - q, i)] {
                    assert!(!grid[y * n + x], "dark module at {x},{y} in the quiet zone");
                }
            }
        }
    }

    #[test]
    fn it_is_the_one_shape_the_page_accepts() {
        let url = pairing_image(G, &key(2)).unwrap();
        // The page's check: data:image/svg+xml;base64, then base64 only.
        let b64 = url.strip_prefix(DATA_URL_PREFIX).unwrap();
        assert!(b64
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/' || c == b'='));
        let svg = svg_of(&url);
        assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 "#));
        // Nothing that runs or fetches: no script, event handler, link, style
        // or embedded image. The only elements are the svg, a rect and a path.
        for banned in ["<script", " on", "href", "<style", "<image", "url("] {
            assert!(!svg.contains(banned), "{banned}");
        }
        assert_eq!(svg.matches('<').count(), 4, "svg, rect, path and </svg>");
        // The key itself is not in the picture as text.
        let code = pairing_code(G, &key(2));
        let key_text = code.rsplit(':').next().unwrap();
        assert!(!svg.contains(key_text) && !url.contains(key_text));
    }

    #[test]
    fn a_group_id_that_is_not_one_draws_nothing() {
        assert!(pairing_image("../escape", &key(3)).is_none());
        assert!(pairing_image(&G.to_uppercase(), &key(3)).is_none());
        assert!(pairing_image("", &key(3)).is_none());
    }
}
