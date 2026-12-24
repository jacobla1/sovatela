# QA record — Sovatela 1.11.0

Prepared 2026-12-24. Everything 1.10.9 was to bring (two European picture
providers, keys that can do only what Sovatela needs, easier reading,
"GLM-5.3" written out), plus chat with a model on your own computer,
workspace search, asking before the web, and replies that say why they
stopped and how to get the rest.

1.10.9 was tagged, built and checked on an installed Mac build, then held:
on 2026-12-24 the owner chose to release everything as 1.11.0. Its record,
[QA-1.10.9.md](QA-1.10.9.md), is kept as it stood; the checks below say which
of its results carry over.

**Set the date when tagging.** `CHANGELOG.md`, `RELEASE-NOTES.md` and the
privacy policy's *Last updated* carry the day this was prepared. The site's
release feed reads the date from the notes, so change all three if the tag
falls on another day.

## What this release changes

For the desktop app, since 1.10.8:

- **Everything listed in [QA-1.10.9.md](QA-1.10.9.md)**: Regolo, IONOS and
  its pictures-only token (#121, #123–#125), the models-only Scaleway key
  (#96, #117), easier reading (#122), "GLM-5.3" (#94), the cut-off artifact
  (#116), three document fixes (#112), the refused key (#87), prices (#119),
  the dependency updates and RUSTSEC-2026-0650, and Sync, inactive.
- **Chat on your own computer:**
  - #129, an engine you run yourself, at an address on this computer;
  - #130, a model Sovatela runs itself in a sandbox (Macs with Apple
    silicon), *Find an engine on this computer*, and *Ask before each search
    and page read*;
  - #131, Ministral 3 3B and Qwen3-VL 4B, and *Read pictures on this
    computer*;
  - #137, the model Sovatela runs on Linux, confined by Landlock and a
    system-call filter;
  - #128, a picture engine on this computer: a longer wait, *Stop*, and a
    picture size suited to the computer.
- **Workspace search:** #132 (Spotlight on a Mac), #134, #139 (Windows
  Search, Baloo or Tracker).
- **#135, artifacts kept off the network on Windows and Linux,** and the block
  checked at every start on every platform.
- **Linux document reading:** #136, the reader confined by Landlock and a
  system-call filter; #140, scanned PDFs through the system's Tesseract.
- **#141, replies that stop short** say why and what to do; 24,576 output
  tokens for GLM-5.3; automatic continuation; artifacts written in parts; a
  heartbeat and *Answer now*; working notes and *Remove working notes…*; an
  artifact's script error with *Ask to fix it*.
- **#133, the privacy policy** covers chat, pictures and search on the
  computer.
- **#138, a Windows engine spike,** a workflow run only by hand. Nothing in
  the app uses it.
- **This preparation:**
  - the version, and the "Applies to" lines; "from the release after 1.10.9"
    becomes "from 1.11.0" throughout;
  - `pin-project-lite` 0.2.19, replacing the withdrawn 0.2.17;
  - Vite 6.4.6 (a build tool), for GHSA-p4f5-76q4-ffq7, which concerns a dev
    server exposed to the network. Sovatela's listens on localhost only and is
    not part of the app;
  - `jsdom` 27.0.1 (used only by the tests), for GHSA-wp8c-jm64-5g84 in
    `parse5`, now 8.1.1. The first CI run of this branch failed on it:
    `audit.yml` fails on a high finding in the build and test tools too.
    `jsdom` 27 needs Node 20.19 or later, which CI has; locally the tests
    were run with Node 22.19;
  - THIRD-PARTY-LICENSES names what Sovatela downloads on request (llama.cpp
    and the models) and Linux's system Tesseract, none of which it ships.

Not in this release: the iPhone and iPad app, which the release workflow does
not build, and the provider watch (#120), a maintainer's tool.

**CI has not run on most of this.** Since #96, by the owner's decision of
2026-11-18, merges were made without it and tested on the Mac only. The
1.10.9 release commit passed CI; nothing merged after it (#128–#141) has been
compiled on Linux or Windows. That includes all of #135–#137, #139, #140, and
the Windows and Linux branches of #141 (removing working notes). CI at the
release commit is the first compile there, and must pass before tagging.

## Verification before tagging

Local, on macOS (Apple silicon), with this preparation's changes:

- Rust: **809 unit tests passed, 30 ignored**; the integration suites pass
  (3, 9 and 1). Formatting and clippy with warnings denied are clean.
- Frontend: **948 tests in 51 files**, run with Node 22.19. `svelte-check`: no errors or
  warnings. `vite build` succeeds.
- `deploy/claude-glm/verify-launcher.sh`: all checks pass.
- `npm audit`: **no vulnerability**, build and test tools included.
- `cargo audit`: **no vulnerability**, nothing ignored, nothing withdrawn;
  **18 allowed warnings**, as at 1.10.9. `pin-project-lite` left (0.2.19);
  one is new:
  - `tao` 0.35.3, unsound, RUSTSEC-2026-0717: on Linux, a crash where no X
    display can be opened, which is also where Sovatela cannot show a window.
    Fixed in `tao` 0.37.2, which needs a newer Tauri; left for after the
    release.
- [ ] **CI at the release commit**, on macOS, Linux and Windows, run once on
      purpose, with `audit.yml`. The Linux-only and Windows-only tests named in
      #135–#137, #139 and #140 run there for the first time.
      **First run, at `6869e62` (2026-12-24):** macOS passed. Linux and
      Windows compiled, and failed:
  - **A real bug, found by #137's Linux probe:** the model Sovatela runs
    would not have started on Linux at all. The `pre_exec` closure named only
    `ruleset.0`, so since the 2021 edition it captured a copy of the number
    rather than the descriptor's owner, which closed the ruleset when
    `command()` returned. The child then handed Landlock a reused descriptor
    (EBADFD). The closure now owns the ruleset. The confinement itself was
    never weakened: the start failed.
  - #136's probe: the confined child printed the right result
    (`read=false list=false write=false udp=false tcp=false`), but on the same
    line as the test harness's own text, where the test looked only at line
    starts. All three probes now find it anywhere in a line.
  - Windows: a workspace-search test compared paths with `/`; the names the
    app gives are built from path components and were right. Two warnings
    where the engine is not offered.
  - Linux clippy: an architecture constant unused on the other processor,
    and `drop` of the Linux confinement, which holds nothing.
  - `audit.yml`: `parse5` through `jsdom` (above).
  - On the Mac, `chat_on_this_computer_stays_on_this_computer` failed once in
    four runs: it compared the whole usage ledger, which tests running beside
    it book into. It now checks what was booked from its own thread, and still
    fails if a local reply is booked (tried).

      **Second run, at `5abd0b0`:** macOS, Windows, `cargo` and `npm` passed.
      Linux passed all 810 Rust tests, among them the three confinement probes
      (the engine reaches its own port and nothing else; the document reader
      reaches no file and no socket). It failed one step: the scanned-PDF
      check still looked for the refusal's wording from before #140. The
      helper's answer was right (exit 33, saying how to install Tesseract, on a
      runner without it); the step now looks for that.

## Installed-build checks

A condition of publishing. Against the draft release's installers.

- [ ] **macOS**, the draft's notarized `.dmg`, installed over 1.10.9 as
      `/Applications/Sovatela.app`; the app reports 1.11.0.

  **Carried over from 1.10.9** (the code each one exercises has not changed
  since the `v1.10.9` tag): the models-only key on a real account (`iam.rs`),
  the OVHcloud choice kept, the refused key, Sync not visible (`sync/`), and
  terminal access (`deploy/claude-glm`). IONOS and Regolo stay not run, by the
  owner's decision of 2026-12-23. Their results are in
  [QA-1.10.9.md](QA-1.10.9.md).

  **To run on 1.11.0:**
  - [ ] **Upgrade:** settings, chats, memory, projects and the key are all
        there after installing over 1.10.9; the welcome screen and header say
        GLM-5.3.
  - [ ] **A1, decisive** (`artifact_net.rs` changed in #135, and #141 adds an
        error reporter to every artifact): P1–P4 draw; **no connection**
        reaches the listeners on 8735–8738 (on `127.0.0.1` and `::1`). Before
        that, artifacts run at all, so the check at start passed.
  - [ ] **GLM chat:** a reply streams, with the heartbeat under it while it
        comes.
  - [ ] **Terminal access:** `claude-glm` still answers with no Keychain
        prompt (the launcher is unchanged; the app around it is not).
  - [ ] **A model Sovatela runs, decisive for that feature:** in *Settings →
        Chat model*, download a model to a folder on the external drive (the
        Mac's disk is nearly full), and chat. The engine must start inside
        its sandbox **from the signed, notarized app**, which no build so far
        has tried. If it does not start, the feature is hidden or the release
        held. Note the model, its size, the time to the first reply, and
        whether a picture is read.
  - [ ] **Workspace search:** with a workspace folder set, ask for something in
        a PDF or Word file there; the answer names the file and says it searched
        with Spotlight.
  - [ ] **Ask before each search and page read:** with it on, a search shows a
        dialog; *Don't send* keeps it from leaving, and the reply says so.
  - [ ] **A reply that stops short:** while the model is thinking, *Answer
        now* gives a Quick answer (tried in a dev build on 2026-12-23; this is
        the installed one).
  - Not required: working notes (the model has not yet written one in a
    test), an engine you run yourself, and *Read pictures on this computer*.
- [ ] **Windows**, installed release build. Outstanding since 1.10.1, by
      decision. The release notes say the Windows and Linux parts of this
      release have not yet been run on those systems.

## Release verification

Run after the tag, against the draft, before publishing it.

- [ ] Release run at `v1.11.0`: all jobs succeed, with the
      `release`-environment approvals.
- [ ] `scripts/verify-release.sh v1.11.0 <private checkout>`.
- [ ] **This record replaces the one attached to the draft, before
      publishing.**
- [ ] The 1.10.9 draft release: deleted, or kept unpublished, by the owner's
      decision. Its tag stays either way.

## After publishing

- [ ] The private repository is tagged `v1.11.0` at the commit the public
      provenance names.
- [ ] The site is built from the published assets and checked live: the
      release feed shows 1.11.0 and no 1.10.9; the tagline says GLM-5.3, the
      terminal notice is in the past tense; `/privacy` covers chat, pictures
      and search on the computer, Regolo and IONOS; `/security` covers the
      models-only key and the artifact block on Windows and Linux.

## Limits

- **The IONOS token and Regolo's built-in setup have not run against the real
  services.** What they answer is taken from their documentation, and Regolo
  was tried with a real key through the custom endpoint.
- **Nothing new for Windows or Linux has run on those systems**, only been
  built and tested by CI. That covers the model Sovatela runs on Linux, the
  Linux document reader's confinement and Tesseract, workspace search through
  Windows Search, Baloo or Tracker, and the artifact block on Windows and
  Linux. The release notes say so, and to run artifacts there only from chats
  you trust until the block has been checked.
- Unchanged from 1.10.8: A1 closed on macOS only (now with blocks on Windows
  and Linux, unchecked); T1's residual; Windows and Linux unsigned and
  experimental.
