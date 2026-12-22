// Pure settings helpers extracted from KeyPage.svelte for unit testing
// (see tests/settings.test.js). No Tauri or DOM dependencies.

export const LOCAL_SEARX_URL = "http://localhost:8888";

// True for a localhost / 127.0.0.1 SearXNG address.
export function isLocalUrl(u) {
  return /^https?:\/\/(localhost|127\.0\.0\.1)/i.test((u || "").trim());
}

// True when an endpoint address names this computer: localhost, *.localhost,
// 127.x.x.x or [::1], over http or https. The same rule as the backend's
// `endpoint_is_this_machine` (src-tauri/src/lib.rs), which is what decides; the
// page uses this only to show the picture-size choice while the address is
// typed. Stricter than isLocalUrl above, which "http://localhost.example.com"
// also satisfies.
export function isThisMachineUrl(u) {
  let url;
  try {
    url = new URL((u || "").trim());
  } catch {
    return false;
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") return false;
  const host = url.hostname.toLowerCase().replace(/^\[|\]$/g, "");
  if (host === "localhost" || host.endsWith(".localhost")) return true;
  if (host === "::1") return true;
  return /^127\.\d{1,3}\.\d{1,3}\.\d{1,3}$/.test(host);
}

// The picture sizes offered for an image engine on this computer, smallest
// first. Matches LOCAL_IMAGE_SIZES in src-tauri/src/lib.rs.
export const LOCAL_IMAGE_SIZES = [512, 768, 1024];

// The size a custom endpoint on this computer is asked for: the saved choice,
// or the size the backend suggests for this computer.
export function localImageSize(saved, suggested) {
  const n = Number(saved);
  return LOCAL_IMAGE_SIZES.includes(n) ? n : suggested || 512;
}

// The URL to persist for the current search choice. Staan ignores the URL, so
// the shared address is kept on file rather than wiped.
export function urlToSave(searchChoice, localUrl, sharedUrl) {
  if (searchChoice === "local") return (localUrl || "").trim() || LOCAL_SEARX_URL;
  return (sharedUrl || "").trim();
}

// Map saved search settings (provider + url) back to the radio choice. Falls
// back to "linkup" — the default — when nothing matches, matching the initial
// component state.
export function resolveSearchChoice(provider, url) {
  const p = provider || (url && url.trim() ? "searxng" : "");
  if (p === "linkup") return "linkup";
  if (p === "staan") return "staan";
  if (p === "searxng") return isLocalUrl(url) ? "local" : "shared";
  return "linkup";
}

/** The OS family, from a user-agent string. */
export function platformFamily(ua = "") {
  if (/Mac/i.test(ua)) return "macos";
  if (/Windows/i.test(ua)) return "windows";
  return "linux";
}

// The OS credential-store name, from a user-agent string.
export function credentialStore(ua = "") {
  if (/Mac/i.test(ua)) return "macOS Keychain";
  if (/Windows/i.test(ua)) return "Windows Credential Manager";
  return "your system's secure keyring";
}
