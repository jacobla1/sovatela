# QA record — Sovatela 1.10.9

Prepared 2026-12-07. Two European picture providers before OVHcloud retires
SDXL, keys that can do only what Sovatela needs, replies that are easier to
read, and "GLM-5.3" written out again. The plan was §7 of
[REVIEW-1.10.6.md](REVIEW-1.10.6.md); the picture providers came later.

**Set the date when tagging.** `CHANGELOG.md` and `RELEASE-NOTES.md` carry the
day this was prepared. The site's release feed reads the date from the notes,
so change both if the tag falls on another day.

## What this release changes

For the desktop app, since 1.10.8:

- **Pictures:**
  - #125, Regolo, listed first. Tried with a real key through the custom
    endpoint before it was built in.
  - #121 and #124, IONOS, marked *businesses only*.
  - #123, the pictures-only IONOS token. Tested against a fake IONOS,
    **not yet against a real account** (below).
- **#96 and #117, the models-only Scaleway key.** The pasted key is used for
  one command, sent only to `api.scaleway.com`, and never stored. Each change
  is confirmed in a native dialog, and the key made expires after a year.
  Tested against a fake Scaleway, **not yet against a real account** (below).
- **#122, replies are easier to read.**
- **#94, "GLM-5.3" written out**, from one constant tied by a test to the
  model requested.
- **#116, an artifact cut off with its reply** says it is unfinished, and why.
- **#112, three document fixes.**
- **#87, a refused key** (401 or 403) gets one message.
- **#119, prices checked on 2026-12-06.**
- **Dependencies:** `zip` 9.2.2 and `rustls-webpki` 0.103.16 (#90),
  `async-executor` 1.14.1 (#103, Linux only), Vite 6.4.5 and Vitest 4.1.12
  (#89, build tools), and the updates under *This preparation*.
- **Sync, inactive** (#91, #92, #95, #97–#99, #102, #105–#107). The engine is
  in the source, but `ENGINE_READY` is false, a test holds it there, and
  Settings does not show *Sync*.
- **This preparation:**
  - the version, and the "Applies to" lines;
  - Settings and the site say GLM-5.2 *was* retired on 16 November, and the
    site's tagline and description say GLM-5.3;
  - `serde_json` 1.0.157, `url` 2.5.9, `cookie` 0.18.3, DOMPurify 3.5.1, and
    `ws` 8.23.1 (tests only), each for a published advisory.

**One of those advisories applied to earlier releases.** RUSTSEC-2026-0650:
crafted JSON gets round `serde_json`'s nesting limit when its `raw_value`
feature is on, and Tauri turns it on. Measured on 2026-12-07 outside the app,
on a thread with a 2 MiB stack: version 1.0.150, which 1.10.8 ships,
overflowed on 85 KB of JSON; 1.0.157 refused every size tried, up to 1.7 MB.
Sovatela accepts a chat to import of up to 32 MB. The effect is a crash.
The others do not apply: nothing in Sovatela calls `Url::origin`, `cookie`'s
private cookies are not compiled in, and DOMPurify's `SAFE_FOR_TEMPLATES` is
not used.

Not in this release: the iPhone and iPad app, which the release workflow does
not build, and the provider watch (#120), a maintainer's tool.

**CI has not run on most of this.** By the owner's decision of 2026-11-18, to
save GitHub runs, merges since #96 were made without it and tested on the Mac
only. CI must pass at the release commit before tagging (below).

## Verification before tagging

Local, on macOS (Apple silicon), with this preparation's changes:

- Rust: **731 unit tests passed, 26 ignored**; the integration suites pass, including the document
  helper's decompression-bomb test. Formatting and clippy with warnings
  denied are clean.
- Frontend: **883 tests in 48 files**. `svelte-check`: no errors or warnings.
- `deploy/claude-glm/verify-launcher.sh`: all checks pass.
- `npm audit`: no vulnerability, build tools included.
- `cargo audit`: **no vulnerability**, nothing ignored; **18 allowed
  warnings**, 14 at 1.10.8. The four new ones are against versions that were
  already in 1.10.8:
  - `tokio` 1.52.3, unsound, RUSTSEC-2026-0386: `AsyncFd` constructors, which
    Sovatela never calls.
  - `rustix` 1.1.4, unsound, RUSTSEC-2026-0486: `xattr` functions with a
    zero-length buffer. Sovatela never reads extended attributes through it.
  - `chrono` 0.4.45, unmaintained, RUSTSEC-2026-0543.
  - `pin-project-lite` 0.2.17, withdrawn from crates.io, with no advisory.
    The replacement, 0.2.19, was published on 2026-12-02 and is left to
    settle.
- [ ] **CI at the release commit**, on macOS, Linux and Windows, run once on
      purpose, with `audit.yml`. The first run, `47928797591` at `e1f0dea`,
      passed on macOS and Linux and **failed on Windows**: the app built, but
      two test files did not compile there (a fake-server library that is not
      used on Windows, and a Unix-only symlink call). The app's code did not
      change; the tests were split, and everything type-checked for Windows on
      the Mac. `audit.yml` passed (`47928802885`). The run must be repeated at
      the new release commit.

## Installed-build checks

A condition of publishing. Against the draft release's installers.

- [ ] **macOS**, the draft's notarized `.dmg`, installed as
      `/Applications/Sovatela.app`; the app reports 1.10.9:
  - [ ] **The models-only key, on a real Scaleway account, with a throwaway
        key.** Decisive: the notes describe it.
        - The look-up finds the key's owner and names the Organization.
        - The dialog names the application, the policy and the key(s); the
          new key answers within the wait (note how long the policy took).
        - Deleting the pasted key: the dialog shows its description, date and
          owner; afterwards the app says Scaleway no longer accepts it.
          **Note whether the refusal was 401 or 403.**
        - In Scaleway's console: the application, the policy
          (`GenerativeApisModelAccess`, all Projects) and the key, expiring in
          a year, exist, and the pasted key is gone.
  - [ ] **The pictures-only IONOS token, on a real account.** If no business
        account is available, leave this unticked and keep the CHANGELOG's
        "not yet run against a real account".
  - [ ] **Regolo:** follow the steps to a key limited to Qwen-Image; a picture
        is made, and *Usage* counts it.
  - [ ] **An OVHcloud choice made in 1.10.8** is kept after updating.
  - [ ] **GLM-5.3:** the window title, header, composer, Guide and welcome
        screen say "GLM-5.3"; a chat reply streams.
  - [ ] **Reading:** a reply with headings, a list and a table is easy to
        read in light and dark, and at the largest text size.
  - [ ] **A cut-off artifact:** stop a reply inside an artifact; the chip says
        it is unfinished and opens the code as text.
  - [ ] **A refused key:** paste the Access Key ID as the key; the message
        names that first.
  - [ ] **Sync is not visible** in Settings.
  - [ ] **Terminal access:** `claude-glm` answers with no Keychain prompt.
  - [ ] **A1, unchanged:** the P1–P4 probe still shows no connection.
- [ ] **Windows**, installed release build. Outstanding since 1.10.1, by
      decision.

## Release verification

Run after the tag, against the draft, before publishing it.

- [ ] Release run at `v1.10.9`: all jobs succeed, with the
      `release`-environment approvals.
- [ ] `scripts/verify-release.sh v1.10.9 <private checkout>`.
- [ ] **This record replaces the one attached to the draft, before
      publishing.**

## After publishing

- [ ] The private repository is tagged `v1.10.9` at the commit the public
      provenance names.
- [ ] The site is built from the published assets and checked live: the
      tagline says GLM-5.3, the terminal notice is in the past tense,
      `/privacy` covers Regolo and IONOS, and `/security` covers the
      models-only key.

## Limits

- **Neither key-making feature has run against a real account** until the
  checks above. What the providers answer is taken from their documentation.
- Unchanged from 1.10.8: A1 is closed on macOS only; T1's residual; Windows
  and Linux unsigned and experimental.
