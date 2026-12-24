# Release notes — Sovatela 1.11.0

Release date: 2026-12-24 · [All releases](https://github.com/jacobla1/sovatela/releases)

Sovatela can now chat with a model on your own computer, either one it
downloads and runs in a sandbox or an engine you run yourself, and it can
search your workspace folder. A reply that stops short now says why and how
to get the rest, and long answers and large artifacts get past the length
limit. OVHcloud retires SDXL, the picture model Sovatela used to recommend, on
10 February 2027, so this release also adds two European picture providers:
Regolo, open to everyone, and IONOS, for businesses. 1.10.9 was prepared but
never published; everything in it is here.

## What to do

- **If you make pictures with OVHcloud,** switch before 10 February 2027:
  *Settings → Image generation → Regolo*, or IONOS if you have a company.
  After that date OVHcloud pictures stop.
- **If you use terminal access (`claude-glm`) and did not run setup again
  before 16 November,** do it now (*Settings → Terminal access*): Scaleway has
  retired the GLM-5.2 model older setups ask for.

## New

- **Chat with a model on your own computer.** *Settings → Chat model* offers,
  beside GLM-5.3 on Scaleway, a model Sovatela runs itself (Macs with Apple
  silicon, and 64-bit Linux with kernel 6.7 or later) or an engine you run
  yourself, such as llama.cpp, LM Studio, Jan or Ollama, which *Find an engine
  on this computer* looks for. Sovatela downloads llama.cpp and the model you
  pick, keeps each only if its checksum matches, and runs the engine in a
  sandbox that cannot reach the internet, read your files or start programs.
  While such a model is chosen, the conversation stays on the computer, and
  Settings says what still leaves it (searches and page reads, if web search
  is on). These models are far less capable than GLM-5.3, and slower.
- **Pictures read on this computer** (off by default). Ministral 3 3B, now
  offered first, and Qwen3-VL 4B can read pictures. With *Read pictures on
  this computer* on, a picture in a chat with GLM is read on your computer
  and only what was read goes to Scaleway.
- **Search the workspace folder.** The assistant can search the text of every
  file in your workspace folder, PDFs and Office documents included. On a Mac
  it asks Spotlight; on Windows, Windows Search, and on Linux, Baloo or
  Tracker where installed. Nothing leaves the computer.
- **Ask before each search and page read** (off by default, under *Web
  search*): each search, with who receives it, and each page address is shown
  in a dialog before it leaves the computer.
- **While a reply is coming,** a heartbeat under it shows that the model is
  still working and for how long, and says so when nothing has arrived for a
  while. While the model is thinking, **Answer now** has it answer straight
  away.
- **Working notes.** A plan or spec the model writes to the workspace folder
  only to help itself is named under the reply, and **Remove working notes…**
  moves those notes to the Trash (deletes them on Windows and Linux) after
  asking.
- **An artifact that stops with an error says so,** with the error and its
  line, and **Ask to fix it** puts a request for a corrected one in the
  message box, for you to read and send.
- **Regolo, listed first under Image generation.** Regolo, run by the Italian
  hosting company Seeweb, runs Qwen-Image (Alibaba's open model, good at
  lettering) in European data centres, and says it keeps no prompts or
  pictures. It sells to private people, has a free trial, and costs about
  €0.016 a picture. The steps show how to make a key that can only make
  pictures.
- **IONOS, for businesses.** IONOS runs FLUX.2 [klein] on its own hardware in
  Germany, for about €0.013 a picture. IONOS Cloud sells only to companies and
  asks for a company tax number, which the steps say up front. Sovatela can
  swap the token you paste for one that can only make pictures, asking before
  each change to your IONOS account.
- **Sovatela makes the Scaleway key for the AI models only.** Under
  *Settings → Scaleway API key*, it makes an application allowed only to use
  the models, and a key for it that expires after a year, asking before each
  change and before deleting the key you pasted.
- **Pictures made on your own computer:** a picture engine at an address on
  this computer gets up to 10 minutes rather than two, *Stop* ends the wait,
  and the picture size suits the computer's memory.

## Changed

- **A reply that falls short says why and how to get the rest.** Each
  message that ends a reply without the answer, or with part of it, says
  what happened in plain words and what to do, and a button does it where one
  can: **Continue**, or **Write it shorter** for a cut-off artifact. When GLM
  spends a whole reply thinking, Sovatela asks once more with thinking off.
  Provider refusals (a rate limit, an outage, billing) are worded as what to
  do.
- **Long answers and large artifacts get past the length limit.** GLM-5.3 may
  write 24,576 tokens, up from 16,384. An answer cut off at the limit is
  continued by itself, up to twice, and an artifact cut off there is written
  again in parts and joined. A reply that needs this sends the conversation
  again, so it costs more input; one that fits costs what it did.
- **Linux:** the document reader is now confined (Landlock and a system-call
  filter), and scanned PDFs are read with the system's Tesseract where it is
  installed.
- **"GLM-5.3", written out,** in the window title, header, composer and
  Guide, as intended for 1.10.8.
- **Replies are easier to read:** larger text, more space between lines,
  paragraphs and list items, and tables ruled by row.
- **Prices checked on 2026-12-06:** Staan is €0.002 a search with 2,000 free
  a month; OVHcloud SDXL is listed as free until it retires.

## Fixed

- An artifact cut off with its reply no longer says "Building…" for good: it
  says it is unfinished and why, and the code so far can be opened as text.
- A key Scaleway refuses is no longer called valid.
- Three document fixes: parts named from the package root, number formats
  with quoted text, and `&` inside a cell.

## Security

- **Artifacts kept off the network on Windows and Linux too,** as on macOS,
  and on every platform the block is checked each time Sovatela starts: if a
  test connection gets through, artifacts are switched off and the panel says
  why. The Windows and Linux blocks have not yet been checked on an installed
  build, so until they have, run artifacts there only from chats you trust.
- **A crafted JSON file or reply could crash the app,** in 1.10.8 and
  earlier: for example a chat file someone sent you to import. It could not
  read or send anything. `serde_json` 1.0.157 fixes it (RUSTSEC-2026-0650).
- `zip` 9.2.2 fixes four advisories about unpacking archives onto disk, which
  Sovatela never does; the dependency audit now ignores nothing. DOMPurify
  3.5.1, `url` 2.5.9, `cookie` 0.18.3, `async-executor` 1.14.1 (Linux) and
  `rustls-webpki` 0.103.16 are updated too. No release was exposed to what
  these fix.

[QA-1.11.0.md](QA-1.11.0.md) records verification. Windows and Linux
installers remain unsigned and experimental, with no clean-machine lifecycle
test and no measured real-photo OCR accuracy. What is new for Windows and
Linux in this release (the model Sovatela runs on Linux, the Linux document
reader's confinement and Tesseract, workspace search through Windows Search,
Baloo or Tracker, and the artifact block) is built and tested by the release
builds but has not yet been run on those systems. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.10.8

Release date: 2026-10-19 · [All releases](https://github.com/jacobla1/sovatela/releases)

Scaleway is retiring GLM-5.2 on 16 November 2026. This release moves Sovatela
to GLM-5.3, at the same price, and lets you resize the panels beside the chat.

## What to do if you use terminal access (`claude-glm`)

**Run setup again before 16 November** (*Settings → Terminal access*). The
proxy it runs lives outside the app and keeps asking for GLM-5.2 until you do;
Settings says when yours is out of date. If you have not yet done the steps
from 1.10.7 (removing an *Always Allow* grant, giving the terminal a key for
the AI models only), do them too.

## Changed

- **Sovatela now uses GLM-5.3.** Same context, same output limit, same tools,
  same price. Like GLM-5.2 it reads text only, so a chat with an image still
  goes to the vision model.
- **The app says "GLM"** rather than a version number. The guide names the
  exact model.
- **The dividers beside the chat can be moved.** Drag them, or focus one and
  use the arrow keys. Sovatela remembers the widths, and always leaves the chat
  enough room to type.

## Fixed

- Settings no longer suggests that a separate terminal key puts terminal use
  on its own invoice line, and its warnings no longer break lines mid-sentence.

[QA-1.10.8.md](QA-1.10.8.md) records verification. Windows and Linux
installers remain unsigned and experimental, with no clean-machine lifecycle
test and no measured real-photo OCR accuracy; on those, artifacts are not
kept off the network as they are on macOS. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.10.7

Release date: 2026-10-18 · [All releases](https://github.com/jacobla1/sovatela/releases)

An independent review of 1.10.6, made before announcing it, found a way for
other programs to read every key terminal access was set up with, a web page
that could crash the app, and workspace writes that could reach login items.
This release fixes those and the review's smaller findings, and one problem
found since. None was known to have been exploited.

## What to do if you use terminal access (`claude-glm`)

1. **On macOS, if you ever clicked *Always Allow* when `claude-glm` asked to
   read your key:** open **Keychain Access**, find `com.anaubi.sovatela`, open
   *Access Control*, select `security` and click **−**. That grant let any
   program on your Mac read every key Sovatela holds. If anything else there
   is unfamiliar, remove it and replace your keys.
2. **Run setup again** (*Settings → Terminal access*). The new launcher asks
   Sovatela for the terminal key alone; the old one stays until you do, and
   Settings says so.
3. **Give terminal access its own key, for the AI models only** (*Guide → A
   key for the AI models only*). The coding agent runs as you and can obtain
   that key, so it should be able to do nothing but call the models.

## Fixed

- **Terminal access no longer needs a grant that opens every key.** See
  above.
- **A web page can no longer crash the app.** With web search on, a page
  nested deeply enough could stop Sovatela outright, and a page built to be
  slow could keep it working for minutes. Such pages are refused, and Stop
  ends a page read straight away.
- **Workspace writes stay away from what starts at login.** Your home folder
  can no longer be the workspace, and the places that start programs when you
  log in are refused in any workspace. If you had chosen your home folder,
  Settings asks you to pick another.
- **Artifacts are kept off the network on macOS.** An artifact could make the
  app connect to a server it named, which could tell that server it ran and
  carry what it held. On macOS the window now refuses every network address.
  On Windows and Linux the hints that reach out are removed, but a determined
  artifact can get past that; run artifacts there only from chats you trust.
- **A reply that cannot be formatted is shown as plain text**, with a note,
  instead of leaving another chat's reply on screen.
- **A chat with an image no longer fails partway through research.**
- **Searching and deleting chats no longer download ones iCloud has moved
  off the Mac**; the search says how many it could only search by title.
- **Smaller:** a link shows where it really goes, and asks first when its
  text names a different address; a setting that cannot be read says so
  instead of showing a default; importing a file that is not a chat says what
  to choose instead.

## Changed

- **The setup guide says what your Scaleway key can do.** A key made for
  *Myself* can do anything you can on Scaleway. That is still the quickest
  start, but if your Scaleway account holds anything besides Sovatela, or you
  use terminal access, the guide shows how to make a key for the AI models
  only.

## Corrected

- The privacy policy, security page, README and FAQ said artifacts had no
  network access, and the security page and earlier notes said a few things
  1.10.6 did not do: that a page read was bounded to 45 seconds, that a
  history folder in iCloud was never fetched, and that a runnable file is
  refused on every platform. These were corrected on the site on 2026-10-18.
- Earlier notes and Settings said a terminal key from its own Scaleway
  Project puts terminal use on its own invoice line. It does not: both land
  on your default Project's line.

[QA-1.10.7.md](QA-1.10.7.md) records verification. Windows and Linux
installers remain unsigned and experimental, with no clean-machine lifecycle
test and no measured real-photo OCR accuracy; on those, artifacts are not
kept off the network as they are on macOS. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.10.6

Release date: 2026-10-17 · [All releases](https://github.com/jacobla1/sovatela/releases)

An independent review of 1.10.4, made before announcing it, found two faults
and a privacy policy that said less than the app does. This release fixes
them, and one more fault found while checking the fixes. None was known to
have been exploited.

There is no 1.10.5 to download. It was tagged and built, then held when its
installed-build check found the last fault below; its changes are all here.

## Fixed

- **A refusal is shown, not only spoken.** When the app refused to import a
  chat file, nothing appeared on screen: the reason went only to screen
  readers. Opening or deleting a chat that failed looked like a click that
  did nothing. These,
  and failed exports, links, image saves and a few settings, now say what
  went wrong where you are looking.

- **An imported chat could make the window do unbounded work.** A crafted
  chat file of about a hundred bytes could claim a billion research steps, and
  opening it made the window try to draw them all. Importing now refuses such
  a file, and the window only ever draws a real, capped list. It needed you to
  import a file someone sent you; nothing was read or sent.
- **A history folder in iCloud Drive is now covered when saving, moving the
  folder and deleting all data.** 1.10.4 said it was covered, but those still read
  history files without checking whether their contents were on the Mac, so
  an evicted file could leave saving waiting. Moving the folder or deleting
  all data now stops before changing anything and names the files to
  download first.

## Changed

- **The privacy policy names the places data goes**, including the address
  an image provider returns for collecting a picture and your cloud service
  when you agree to a download, and says that reference images go to image
  providers and that every request carries your IP address. It went live on
  the site on 2026-10-17, ahead of this release.
- **The dependency audit makes one exception**, for three advisories in the
  `zip` crate about unpacking archives onto disk, which Sovatela never does.
  The security page explains it.

## Corrected

- The security page said the key check runs once at launch and is the only
  automatic call; it runs whenever the chat view opens, and is the only one
  by default. It said keys are used only inside the app; the optional
  terminal integration uses the Scaleway key too.
- *Corrected 2026-10-18, after the independent review of 1.10.6:* these
  notes said the history folder was "now covered everywhere", and gave a chat
  whose file iCloud has moved off the Mac as one whose delete now explains
  itself. Searching chats and deleting one still read without the check; on
  an evicted chat, delete waits for the download instead. The privacy policy
  also missed two places data goes: a host named by an artifact you run, and
  the terminal-access setup downloads. Both are listed now. See the security
  page for what else that review found.

[QA-1.10.6.md](QA-1.10.6.md) records verification, and
[QA-1.10.5.md](QA-1.10.5.md) the held release. Windows and Linux installers
remain unsigned and experimental, with no clean-machine lifecycle test and no
measured real-photo OCR accuracy. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.10.4

Release date: 2026-10-16 · [All releases](https://github.com/jacobla1/sovatela/releases)

This release fixes the rest of what an independent review of 1.10.2 found,
and stops files that a cloud service has moved off the Mac from leaving the
app waiting. None of it was known to have been exploited.

## Fixed

- **Files in iCloud, or another cloud service, no longer hang the app.**
  Choosing a template, importing a chat or attaching a file whose contents
  macOS had moved to the cloud left the app waiting with no message, since
  1.6.0. Sovatela now asks whether to download it, shows a notice with Cancel
  while macOS fetches it, and gives up after two minutes with a reason. It
  never starts a download you did not agree to. A history or workspace folder
  in iCloud Drive is covered too.
- **Templates.** A template's settings are no longer copied into the
  documents built from it, and a template is refused if it links to something
  outside the file, even without saying so, or names a picture by address.
  A mail-merge field nested right after a quote is accepted again. Four of
  Word's own bundled templates, refused for a fault in reading their page
  setup, now work: all 252 are accepted.
- **A quotation in a generated Word document is a quotation**, not the text
  with a `>` in front of it. It uses your template's quotation style when it
  has one.
- **Replies** are filtered against the list of allowed formatting that the
  security page has long described; a setting had been replacing it with a
  much longer one. A reply could place a box over the conversation. Nothing
  could run and nothing was fetched.
- **Workspace writes** show how the content begins when you are asked, and
  are refused for a name that hides what it is called, a hidden folder such as
  `.git`, or, on macOS and Linux, a file that can be run (*corrected
  2026-10-18:* this did not say the last applies there only).
- **Smaller fixes:** a chat's images are read only by the names the app gives
  them; a link is opened exactly as it was checked; the page reader treats a
  few more network addresses as private and gives fetching a page 45 seconds
  in all (*corrected 2026-10-18:* this said "a page"; turning the page into
  text is not bounded by it).

## Changed

- **The paperclip opens its file picker in Sovatela rather than in the
  window**, as every other picker in the app does. It looks the same; it is
  what lets the app offer the download above.
- **The macOS app is signed in a release job that compiles nothing**, so no
  dependency's build code runs beside the signing certificate.
- **`scripts/verify-release.sh`** checks that each installer was built by the
  release workflow from this release's tag, that every file the signed list
  names is present, and that nothing else is.

## Corrected

- The 1.10.2 notes said fixing the template check turned up eight more hidden
  forms; there were nine. They and the 1.10.3 changelog also said Word's
  templates "pass as before", which read as all of them; four were refused
  before and after.
- The third-party manifest in every installer listed rustls and 121 other
  crates that no release compiles. It now lists what each release builds.

[QA-1.10.4.md](QA-1.10.4.md) records verification. Windows and Linux installers
remain unsigned and experimental, with no clean-machine lifecycle test and no
measured real-photo OCR accuracy. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.10.3

Release date: 2026-10-16 · [All releases](https://github.com/jacobla1/sovatela/releases)

A third independent review, of 1.10.2 and before announcing it, found that
1.10.2's template fix was incomplete. This release finishes it, and makes the
Download button under a generated image work again.

## Fixed

- **A template could still hide a field that fetches a web address.** Word
  treats every character between a field's start and its separator as the
  field's instruction, ordinary text included. 1.10.2's check read only the
  part marked as instruction text, so an `INCLUDEPICTURE "http://…"` written
  as ordinary text in that place passed. The documents built from it kept the
  field, and the review saw Word fetch the address once the recipient agreed
  to update the document's fields. An instruction beginning with `""` was
  skipped rather than judged. Both are now refused: while a field's
  instruction is open, only what Word itself writes there is accepted. Word's
  252 bundled templates get the same answer as on 1.10.2. Present in every
  release from 1.6.0 to 1.10.2;
  [GHSA-xj29-h3wq-6h2w](https://github.com/jacobla1/sovatela/security/advisories/GHSA-xj29-h3wq-6h2w)
  is amended to say so.
- **The Download button under a generated image hung the app**, with no dialog
  and no error, in every release since 1.6.0. It saves again. Download Image in
  the image's right-click menu still does nothing — WebKit offers the item but
  gives the app no way to receive it — so a right-click now shows a line
  saying to use the button. Share and Copy Image in that menu work as before.

## Changed

- **A new key signs the checksum list.** The signature on `SHA256SUMS.txt` is
  what the download page tells you to trust, but the old key could be used by
  any workflow in the public repository without the release approval. It is
  replaced by one only the approved release job can use. Verify 1.10.3 and
  later against `minisign.pub` (also on the download page); 1.7.0 to 1.10.2
  against the earlier key, kept as `minisign-1.7.0-to-1.10.2.pub`.

## Corrected

- 1.10.2's changelog, release notes and security page called rustls "the TLS
  library behind every HTTPS connection". It is not compiled into Sovatela:
  HTTPS goes through the operating system's own TLS (Security.framework on
  macOS, SChannel on Windows, OpenSSL on Linux), and rustls is only an unused
  optional entry in `Cargo.lock`. Its advisories, including the four published
  on 2026-10-14 for which it is now at 0.23.46, never applied to the app.

[QA-1.10.3.md](QA-1.10.3.md) records verification. Windows and Linux installers
remain unsigned and experimental, with no clean-machine lifecycle test and no
measured real-photo OCR accuracy. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.10.2

Release date: 2026-10-08 · [All releases](https://github.com/jacobla1/sovatela/releases)

A second independent review, of 1.10.1 and again before announcing it, found a
way past the template check. This release closes it, and updates rustls.

## Fixed

- **A template could hide a field that fetches a web address.** Templates that
  carry a field such as `INCLUDEPICTURE "http://…"` have been refused since
  templates arrived in 1.6.0, because every document built from one would carry
  the field to whoever received it. The check could be misled: it read the first
  attribute with the right name, whatever vocabulary it came from, so an
  unrelated one placed in front of the real instruction was what it judged. The
  reviewer's template passed, the documents built from it kept the field, and
  Word fetched the address once their fields were updated — telling whoever
  controls it that the document was opened. Fixing it turned up nine more ways
  to make the text the check read differ from the text Word runs. Rather than
  learn to read each of them the way Word would, a template is now refused if a
  field in it is written in any way Word does not write one itself. Templates
  saved by Word are unaffected: none of 288 Word-saved files, Word's own
  bundled templates among them, is newly refused. *Corrected after release:
  this said "eight more ways", and that the 288 files "pass as before", which
  read as all of them; eight, four of Word's own templates among them, were
  refused before and after, for other reasons.* Present in every release from 1.6.0 to
  1.10.1; disclosed as
  [GHSA-xj29-h3wq-6h2w](https://github.com/jacobla1/sovatela/security/advisories/GHSA-xj29-h3wq-6h2w).
  If you have sent documents built from a template someone else gave you, Word
  shows their fields with View ▸ Field Codes.
- **rustls 0.23.45.** 0.23.41 accepted some TLS 1.3 handshake messages it
  should have rejected (RUSTSEC-2026-0285), fixed in this version. These notes
  first called rustls the TLS library every HTTPS connection goes through. It
  is not compiled into Sovatela, whose HTTPS uses the operating system's TLS,
  so no release was exposed.
- **DOMPurify 3.4.16.** The library that cleans every reply before it is shown
  had two advisories against 3.4.14 (GHSA-p98j-92pf-mc4p, GHSA-6688-9rhm-gjv2).
  Both affect only its in-place mode, which Sovatela does not use, so earlier
  versions were not exposed; updated rather than explained.

## Corrected

- The README described installers being drafted in the private repository and
  copied to the public one. They have been built in the public repository, with
  build attestations, since 1.7.0.
- The download page now says macOS was tested on Apple silicon and in a virtual
  machine, not on Intel Macs or a clean machine.
- [QA-1.10.1.md](QA-1.10.1.md) said the application process still read a
  template's numbering definitions. It does not: since 1.10.1 a document is
  built from a template only inside the sandboxed helper.

[QA-1.10.2.md](QA-1.10.2.md) records verification. Windows and Linux installers
remain unsigned and experimental, with no clean-machine lifecycle test and no
measured real-photo OCR accuracy. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.10.1

Release date: 2026-09-27 · [All releases](https://github.com/jacobla1/sovatela/releases)

An independent review of 1.10.0, made before announcing it, found three
problems. This release fixes them.

## Fixed

- **A Black Forest Labs key could follow a redirect to another host.** The key
  is sent to BFL in an `x-key` header, and the app's provider requests followed
  redirects; the library it uses removes standard authorisation headers when a
  redirect changes host, but not that one. It needed BFL's own endpoint to
  answer with a redirect, and none is known — but it was so in every release
  from 1.0.0. Provider requests now follow no redirects. Disclosed as
  [GHSA-h696-pjhx-m886](https://github.com/jacobla1/sovatela/security/advisories/GHSA-h696-pjhx-m886).
  If you used BFL image generation, rotating your BFL key rules out any
  exposure.
- **A configured proxy defeated the private-network check on fetches.** Before
  fetching a web page or an image, the app checks the address is public and
  connects to exactly that address. A proxy is given the name and looks it up
  again itself, so with one configured the check did not bind the connection.
  Those fetches now never use a proxy.
- **Custom document templates were parsed outside the sandbox.** 1.10.0 read
  every attached document inside the sandbox, but a template you chose for
  generated Word and PowerPoint files was opened in the app's own process. It
  is now vetted, and every document built from it, inside the same sandboxed
  helper; the app never opens the template itself.

## Clarified

- On macOS the sandboxed helper may read its own app bundle, which the system's
  frameworks need; it gains nothing else. Its scratch directory is removed when
  it finishes, on a best-effort basis: a crash can leave one behind.
- The download page and security page no longer say scanned pages in mixed
  PDFs are unread — 1.9.0 began reading them — or that a remote plain-http
  image endpoint is accepted; it is refused.

[QA-1.10.1.md](QA-1.10.1.md) records verification. Windows and Linux installers
remain unsigned and experimental, with no clean-machine lifecycle test and no
measured real-photo OCR accuracy. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.10.0

Release date: 2026-09-26 · [All releases](https://github.com/jacobla1/sovatela/releases)

1.9.0 read the scanned pages of a PDF. 1.10.0 reads every document inside a
sandbox, on macOS and on Windows. *(Corrected: custom document templates were
the exception, parsed outside the sandbox until 1.10.1.)*

## Changed

- **Documents are read inside a sandbox on macOS.** The helper process that
  reads PDFs and Word, OpenDocument, PowerPoint and Excel files installs a
  Seatbelt policy before it reads a single byte of the document. It has no
  network access, cannot start other programs, and cannot read your files — it
  may read the system's own frameworks, fonts and language data, and write only
  to a private scratch directory that is removed afterwards.
- **And on Windows.** The same helper runs inside an AppContainer with no
  capabilities, placed in a job so that anything it starts is ended with it.
  In testing it was refused files outside its scratch directory and the
  network, could not run a program it had written, and could not use a handle
  it had not been given.
- **A document is refused rather than read unsandboxed.** If the sandbox cannot
  be entered, the attachment says *the document reader could not start safely*
  and nothing is read. There is no fallback to the old, unconfined reader.
- **What the sandboxes do not do.** They protect the rest of your machine from a
  hostile document; they do not isolate one document from the next. The
  system's text recogniser runs parts of its work in OS services outside the
  sandbox, and a regular Windows AppContainer keeps access to some system files,
  registry keys and COM objects. [`SECURITY.md`](../../SECURITY.md) has the full
  list.

Linux keeps its memory, time and page limits and has no sandbox.

[QA-1.10.0.md](QA-1.10.0.md) records verification, including four rounds of
independent review of the Windows sandbox. Windows and Linux installers remain
unsigned and experimental, with no clean-machine lifecycle test and no measured
real-photo OCR accuracy. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.9.0

Release date: 2026-09-13 · [All releases](https://github.com/jacobla1/sovatela/releases)

1.8.9 could tell you a scanned page had not been read. This one reads it.

## Changed

- **Scanned pages in a mixed PDF are read.** Until now optical recognition ran
  only when digital extraction failed for the *whole* document, so a single
  typed cover sheet in front of a scanned contract was enough to stop the scan
  ever being read — the app named the page as unread and left it there. Pages
  with no digital text are now read from the pictures on them.
- **What was recognised is marked as recognised.** The warning names the pages
  read from a picture, the body labels them, and the attachment badge shows
  them. Recognised text can contain mistakes, and words, figures or whole lines
  can be missing from it without anything marking where — which is why it is
  never presented as though it came from the file itself.
- **Pages whose resources are inherited are no longer invisible.** A PDF may
  put one `/Resources` dictionary on the page tree rather than on each page.
  Image discovery read only the page's own, so such a page looked like a page
  with no pictures. The inherited entry is now copied down first.
- **Still not complete.** Content painted through a tiling pattern, a soft mask
  or a font's glyph program is not an extractable image and is not read.
  Fax-compressed scans — what office copiers commonly produce — still cannot be
  decoded. Both now say which of those happened rather than reporting a page
  that may be blank.

[QA-1.9.0.md](QA-1.9.0.md) records verification. Windows and Linux installers
remain unsigned and experimental, with no clean-machine lifecycle test and no
measured Windows OCR accuracy. Linux has no recogniser, so mixed PDFs there
behave as they did in 1.8.9. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.8.9

Release date: 2026-09-13 · [All releases](https://github.com/jacobla1/sovatela/releases)

Two independent reviews of 1.8.8 built PDFs that hid a scan from the warning
1.8.8 introduced. This release closes the routes they found and reports a page
as unread when what came out of it cannot be read.

## Changed

- **Scanned content reached indirectly is detected.** A page can paint a
  picture without any of it appearing in the page's own operators: through a
  Type 3 glyph program, a font selected in the graphics state rather than with
  `Tf`, a glyph shown inside another glyph, a tiling pattern used to fill
  text, or a soft-mask group. Each of those now produces the **PDF partly
  read** warning. Inspection is bounded and cycle-aware, and anything that
  cannot be inspected warns rather than passing silently.
- **A page counts as read only if something on it means something.** Extraction
  can return characters that no reader can use — control characters, U+FFFD
  where decoding gave up, Private Use codepoints, and format characters such as
  zero-width spaces, soft hyphens, word joiners and variation selectors. Pages
  yielding only those are now numbered as unread instead of counted as text.
  Text that carries meaning, in any script, is unaffected.
- **The warning can be read without a mouse.** The badge is a button that opens
  the full explanation, its label names the pages it knows about, and the
  attachment chip wraps so the explanation is not clipped.
- **This is still detection, not mixed-PDF OCR.** Images and scanned content in
  mixed documents are not read. The check is conservative and warns for logos,
  rules, charts and annotations. No measurement of how often it warns
  unnecessarily has been made.
- **The network-verification instruction was wrong and is corrected.** Capturing
  the app's traffic shows more than the providers you configured — a launch key
  check, optional update and price files, an image delivery address, and any
  public page the model reads with search on. The endpoint table lists them.
- **`docs/ACCESSIBILITY.md` is published**, so the public repository can build
  its own website and the byte-identical site comparison can be reproduced by
  anyone.

[QA-1.8.9.md](QA-1.8.9.md) records verification. Windows and Linux installers
remain unsigned and experimental, with no clean-machine lifecycle test and no
measured Windows OCR accuracy. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.8.8

Release date: 2026-09-11 · [All releases](https://github.com/jacobla1/sovatela/releases)

A PDF with a digital cover could silently lose every scanned page in 1.8.7.
This release detects and warns about partial extraction before it is sent.

## Changed

- **Mixed PDFs show “PDF partly read”.** Readable digital text is kept. Pages
  without readable digital text are numbered in the warning and body. The
  warning appears before sending, in sent messages and after reopening history;
  the model receives it too. Text and images on the same page also warn, as do
  nested PDF forms and inline images. Logos, rules, charts and annotations can
  trigger this conservative check even when the text layer is complete.
- **This is detection, not full mixed-PDF OCR.** Images and scanned content in
  mixed documents are not read. Pure scans retain the existing local OCR path
  on macOS and Windows. Linux has no OCR engine. OCR can still misread or omit
  words and lines within a page, and real-photo Windows accuracy is unmeasured.
- **Search boundaries are explicit.** Chat and image understanding run on
  Scaleway in Paris. With any search provider enabled, fetched public websites
  can be anywhere and receive URLs containing conversation-derived terms.
  Private-IP checks prevent SSRF; they do not enforce geographic limits.
- **Windows signing is a decision.** FAQ and troubleshooting now agree that
  Windows is unsigned by choice and signing is not planned. The wording guard
  scans all tracked Markdown and HTML documentation, with precise exceptions
  for historical quotations of corrected claims.

[QA-1.8.8.md](QA-1.8.8.md) records verification and pending release checks.
Windows and Linux installers remain unsigned and experimental. Existing
[accessibility limitations](https://sovatela.eu/accessibility) remain disclosed.

---

# Release notes — Sovatela 1.8.7

Release date: 2026-09-10 · [All releases](https://github.com/jacobla1/sovatela/releases)

This release finishes the page-reporting and code-fence fixes started after the
interrupted review of 1.8.6.

## Fixed

- **A refused scan says when the page limit was reached.** OCR attempts at most
  20 pages. Previously, if none could be read, a longer scan's refusal listed
  those pages without saying that more existed. It now says, for example,
  *"Only the first 20 of 21 pages were looked at"*. Consecutive identical
  failures are grouped into numbered ranges; different reasons remain separate.
- **Larger missing-page badges retain page numbers.** Four failures show all four
  numbers. Longer lists show the first three and how many others failed, with
  the complete list in the tooltip and accessible label. The same information
  survives sending and reopening saved conversations.
- **Code fences handle more language labels and whitespace consistently.**
  Labels such as `c#`, `f#`, `julia` and `matlab` open the code panel. A tab
  between the language and title works like a space, both during streaming and
  after the fence closes.
- **Streaming a quotation does not duplicate its introduction.** The added
  streaming checks found that prose before a fence briefly appeared twice.
  That is fixed. Prose labels including `markdown`, `md` and `quote`, and
  unrecognised labels, stay in the reply. Recognised code and document formats
  continue to use the artifact panel.

## Verification and limits

[QA-1.8.7.md](QA-1.8.7.md) records the source, native OCR and published-release
checks. The 1.8.6 public CI count was **616 frontend tests**; **604** belongs to
1.8.5. Current counts are recorded against their repository and run.

OCR can still misread or omit words and lines within a page; check the original
for names, dates and amounts. Windows and Linux installers remain unsigned and
experimental. Windows accuracy on real photographed documents has not been
measured. The accessibility limitations remain disclosed on the
[accessibility page](https://sovatela.eu/accessibility).

---

# Release notes — Sovatela 1.8.6

> **Clarification added in 1.8.7.** The page reasons below cover the pages OCR
> attempts, up to 20. In 1.8.6 an all-failed refusal did not disclose that cap,
> and badges replaced more than three failed page numbers with a count. The
> quotation fix applies to prose and unrecognised fence labels; recognised code
> and document formats still open the artifact panel. The public 1.8.6 frontend
> count is 616; references to 604 below concern the previous 1.8.5 tag.

Release date: 2026-09-10 · [All releases](https://github.com/jacobla1/sovatela/releases)

**1.8.5 said more than it did.** It fixed one way a scanned page could vanish and
described the fix as though it covered all of them. An external review, asked
whether the release could be announced, said no and showed why. This release
closes the gaps and corrects the sentences.

Nothing here is a security fix. If you do not open scanned PDFs, the only
difference you are likely to notice is that a quotation the assistant labels as
Markdown now stays in the reply instead of moving to the side panel.

## Fixed in 1.8.6

- **A page the recogniser fails on no longer takes the rest of the document with
  it.** Decoding failures were collected per page and reported; a failure
  *inside* the text recogniser was not. It abandoned the whole extraction and
  discarded every page already read.

  The realistic case is not exotic: a page laid out in two columns is refused,
  and one two-column page in an otherwise ordinary twenty-page report threw away
  the nineteen that had been read. Those pages are kept now, and the page that
  failed is named alongside them like any other.

- **When no page can be read, attempted pages carry their reasons.** The
  refusal used to report the first reason it found and drop the page numbers, so
  a two-page scan that failed twice, differently, reported one of the two and
  accounted for neither page.

- **The attachment chip says which page is missing.** The numbered gap was
  written into the text sent to the model and shown to nobody: you saw a
  filename, a character count and a general OCR badge — identical for a scan read
  whole and one missing a page. The chip now reads *"page 2 unreadable"*, before
  you send, which is while you can still re-scan it or narrow the question.

- **Prose and unrecognised fence labels keep the quotation in the reply.** The
  previous fix listed four labels meaning plain text and treated everything else
  as code, so a passage marked `markdown`, `md` or `quote` still disappeared
  behind a chip offering to "run" it. The rule is the other way round now: a
  fenced block becomes an artifact only if it is something the panel can show or
  a language it recognises as code, and anything else stays visible in the
  message. An unfamiliar label now fails towards being readable.

## Said more accurately

- The 1.8.5 notes claimed **every page** is accounted for, that a document is
  never refused because one page failed, and that the gap is one **you** can see.
  All three were true of one part of the code and not of the paths above. They
  are corrected in place below, and the 1.8.5 release page carries the same note.
- The download page said Windows and Linux builds are **"not signed yet"**. They
  are unsigned by choice and signing is not planned, which is what `SECURITY.md`
  has said throughout. The test written to catch exactly that string did not,
  because the sentence wrapped between "signed" and "yet"; it reads across line
  breaks now.
- The download page said *Check for updates* **"only helps if you press it"**.
  There is also an optional check that runs when the app starts, off until you
  switch it on.
- The accessibility statement said it **"does not currently conform fully"** to
  WCAG 2.1 AA. "Not fully" reads as "mostly", which is the impression that rule
  exists to prevent — on a page that spends a paragraph explaining why. It says
  it does not conform now, without the adverb.
- **The public 1.8.5 frontend suite had 604 tests, not 623.** The larger
  number is what the private repository runs: several suites generate one check
  per document, and it holds documents deliberately withheld from the public
  mirror. 604 is what a checker gets from the public v1.8.5 tag, and it is the number
  that should have been given.

## Still open, and disclosed

- **A poor scan can lose a *line* within a page** without marking it. What these
  two releases fix is a whole page going missing. The warning attached to every
  scan covers both, and it remains the whole mitigation.
- **The conversation list flashes empty** while a refused edit rolls back.
- The **Windows real-scan check** — character accuracy on a photographed page at
  real resolution — still has not been run. CI reads a drawn page on every build;
  a real document needs a Windows machine and has not had one.

---

# Release notes — Sovatela 1.8.5

Release date: 2026-09-10 · [All releases](https://github.com/jacobla1/sovatela/releases)

> **Corrected after publication.** Three claims below were broader than the code,
> and a fourth — the test count — was taken from the private repository. See the
> 1.8.6 notes above; the paragraphs here have been narrowed to what this release
> actually does.

**If you use scanned PDFs, this one matters.** In 1.8.4 a page that could not be
read was dropped from the document without a word — no gap, no warning, nothing
to say it had ever been there. A two-page contract whose second page failed came
back looking like a complete one-page contract. It is fixed here, and 1.8.4's
release notes now carry a notice saying so.

Nothing else in 1.8.4 is withdrawn or changed. It stays installable and its
signatures verify exactly as they did. If you do not open scans, this is a small
release: three interface defects and a set of corrections to things the project
said about itself.

## Fixed in 1.8.5

- **A page that fails to decode is named rather than dropped.** It now says so,
  by number, with the reason, in the place its text would have gone. The old
  behaviour kept the reason only until some *other* page succeeded, and then
  discarded it — so a partly-readable scan produced a shorter document that read
  as though it were whole. That is the worst shape this kind of bug can take: the
  answer is confident, the source looks complete, and nothing points at the gap.

  Found by an external reviewer, and reproduced against the binary inside the
  published 1.8.4 installer before it was accepted as real.

  **These notes originally said "every page is accounted for", that a document is
  never refused because one page failed, and that the gap is one you can see.**
  All three were broader than the code. A failure inside the recogniser still
  abandoned the whole document, an all-failed scan reported one generic reason
  with no page numbers, and the numbered gap was written into the text sent to
  the model but never shown on the attachment chip. A second review found all
  three after this release shipped; 1.8.6 closes them, and the claims above have
  been narrowed to what 1.8.5 actually does.

- **The warning attached to a scan says what actually goes wrong.** It used to
  say the text "may contain mistakes", which points at words you can see. The
  real risk is the sentence you cannot: words, figures, whole lines can be
  missing with nothing marking where. It now says that, and asks the assistant
  not to state names, dates and amounts as certain. That is a change in odds, not
  a guarantee — nothing here can compel a model to do anything.

  The same warning was previously a tooltip on something you could not focus or
  tab to, so it reached a mouse pointer and nobody else. It now has a proper
  accessible name.

- **A time of day no longer breaks document generation.** Asking for a document
  about something that happened at `11:40 pm` could fail to build, because the
  colon was being read as the separator in an XML namespace rather than as part
  of an ordinary English sentence.

- **Text quoted from your own document stays in the reply**, when the model
  labels it as plain text or leaves the fence unlabelled. A passage quoted back
  from an attachment could be mistaken for code and lifted out of the message
  into the artifact panel — leaving an answer that discussed a quotation you
  could not see.

  **Narrowed after publication.** This said "stays in the reply" without
  qualification, and the fix named four labels: `text`, `txt`, `plain` and
  `plaintext`. A quotation the model marked ```markdown, ```md or ```quote still
  went behind the chip. 1.8.6 turns the rule the other way round.

- **A refusal gets to finish its sentence.** When a file was refused, the
  attachment chip cut the message off with an ellipsis, and the part it cut was
  the part that told you what to do about it.

## Said more accurately

An external review checked what this project claims about itself against what it
does. Seven claims did not survive. None is a code defect; all are corrected.

- `SECURITY.md` said the checksum file "is not signed". It has been signed for
  several releases — and the same page explained how to verify that signature a
  few paragraphs further down.
- `TECHNICAL-SPEC.md` said "no keys" reach the interface layer. A key you type is
  typed into a field in the interface. What is true, and what `SECURITY.md`
  already said correctly, is that a *stored* key is never handed back to it and
  no provider request is made from there.
- `PRIVACY.md` said the three non-provider destinations are each reached by a
  button you press — twenty-five lines after correctly describing the optional
  version check that runs at launch if you switch it on.
- `ACCESSIBILITY.md` claimed to be "partially conformant" with WCAG 2.1 AA. That
  phrase is for content outside the author's control, not for the author's own
  known gaps. It now says plainly that it does not yet conform, and lists what is
  met and what is not.
- The 1.8.4 notes said that marking a scan makes the assistant "hedge", and
  described unreadable pages as named. The first overclaims what a prompt can do;
  the second described behaviour the code did not have, which is the defect at
  the top of this page.
- A mailing list would make the publisher a **controller** of that data, not a
  processor. The wrong word was used in three places. The conclusion is unchanged
  and so is the reason: there is no sign-up, because holding a list of
  subscribers to solve a notification problem is the opposite of what this
  application is for.
- The privacy table implied that a folder you chose is where conversations
  normally live. A fresh install uses the app's own.

## Known, and not fixed here

- **The conversation list flashes empty while a refused edit is undone.** If you
  edit a message and the provider refuses it — or your connection drops — the
  edit is committed first and rolled back after, so the chats below appear to
  vanish and then come back. Nothing is lost and your text is returned to the
  message box, but you get no sign that it is returning. Removing the flash means
  holding the edit back until the provider accepts, which is a design change
  rather than a patch.
- **A poor scan can still lose a line within a page.** What is fixed above is a
  whole page going missing. At low resolution the recogniser can drop a figure
  from a line it otherwise reads, and nothing marks the gap. The warning covers
  it, and the warning is the whole mitigation.

Everything below is unchanged from 1.8.4.

---

# Release notes — Sovatela 1.8.4

Release date: 2026-09-09 · [All releases](https://github.com/jacobla1/sovatela/releases)

> **Known issue, found after release and fixed in 1.8.5.** A scanned PDF whose
> pages could not all be read produced a document with the failed pages silently
> omitted, whenever at least one other page succeeded. There was no gap and no
> warning. If you used 1.8.4 to read a scan, update and read it again. This
> section is left as it was published otherwise.

> **Why the version jumps from 1.7.3 to 1.8.4.** Four tags were pushed and then
> withdrawn: `v1.8.0` when the release was held back for more work, `v1.8.1`
> when its build stopped at the test gate before producing anything, `v1.8.2`
> when an independent review of the frozen source found defects in the code
> written to fix the previous round's findings, and `v1.8.3` when a new
> provenance check rejected a release it should have passed. A tag that has been
> public once is not made to point somewhere else, so all four numbers are
> burned. This release is everything they were going to be, and what the extra
> time found.

The chat list stops being a pile of chats you can only scroll. You can search
what was said, name a chat yourself, save one to a file and read it back — and
you can edit a message you have already sent.

Simple scanned PDFs are read on your own machine, on macOS and Windows, and say
so where you can see it. (Which pages *could not* be read was the defect above,
and is 1.8.5.)

## New in 1.8.4

- **Search your saved chats.** A field above the list searches what was said,
  not just the titles: message text, attachment names, and the contents of text
  you attached, with the matching line shown beside each result. It reads the
  files rather than keeping an index — an index is a second copy of the truth
  that can go stale — so it is bounded rather than instant.
- **Name your own chats.** Double-click a chat, or press <kbd>F2</kbd> on it. A
  chat you have named keeps that name; one you have not goes on taking its
  title from its first message, as before.
- **Save a chat to a file, and read one back.** Export writes Markdown to read
  and keep, or the JSON the app itself stores. That JSON can be imported again —
  on another machine, or after a reinstall. An import always arrives as a copy
  under a new name, so it can never replace a chat you already have.
- **Edit a message and ask again.** Editing a message discards the messages
  below it and asks the model again; the box says how many messages that is
  before you send. *Try again* does the same for the last reply on its own.
  Neither can be undone, which is why the count is there.
- **Copy your own message**, beside *Edit*, and not only the reply. It copies
  what you typed, so a code block pasted into a question comes back as code.

## Generated documents

All three writers gained the thing each was most obviously missing.

- **A table in a slide deck is a real table.** It was flattened to one line per
  row joined with dashes — every word survived, and the tabulation did not, so a
  reader could no longer tell which figure belonged to which column. A table now
  gets a slide of its own under the heading it was written beneath, and a long
  one continues onto further slides with its header row repeated. With a
  template, it wears **your template's table style** — its colours and banding,
  resolved against its theme — rather than plain borders.
- **Lists in a Word document are real lists.** They were indented paragraphs
  carrying the bullet or number as text: correct to read, invisible to Word's
  list tools, so nothing renumbered when you added an item. Now Tab demotes and
  the numbers look after themselves. Markdown written `1.` on every line comes
  out 1, 2, 3; a list continuing from earlier text keeps its starting number;
  and two lists separated by a paragraph stay separate. Your template's own list
  definitions are kept alongside rather than replaced.
- **A spreadsheet's headings behave like headings.** The first row is bold and
  frozen, so it stays on screen while you scroll the figures — a sheet whose
  headings scroll away is one where the tenth screen of numbers has no labels. A
  heading that happens to read as a number, like a year, stays bold too.

Still unchanged: a `.xlsx` has one sheet and no formulas, and none of the three
can contain images.

## Attachments

- **Drop files onto the window.** Anywhere on the conversation — not a strip at
  the bottom — because someone holding a file is looking at the chat. Text
  dragged from another application is ignored rather than lighting the window up
  for something that will not happen.
- **You can see what you attached before you send it.** Images show a thumbnail;
  a screenshot and the wrong screenshot look identical written down. Documents
  show how much text came out of them, which is how you notice that a PDF gave
  up three characters rather than three thousand — until now that only became
  apparent when the reply was wrong about it.

## Scanned PDFs

- **A scanned PDF is read instead of refused.** A scan is a picture of a page
  with no text in it; until now that was an honest refusal and nothing more.
  The reading happens entirely on your device — no upload, no service, no
  network call — and only after the ordinary text extraction has come back
  empty, so an ordinary PDF is unaffected.

  It uses the recogniser built into **macOS** or **Windows**. On Linux, and on
  a Windows install with no language pack, there is no system recogniser and the
  file is refused — with a message that says why and names `ocrmypdf` as the way
  round it, rather than the bare "no text found" it used to give.

  Every scan is marked as one, in the text the assistant receives and on the
  attachment you can see. That is the mitigation, and it is not a guarantee:
  nothing here can compel a model to hedge. What it does is make the assistant
  far likelier to say where a figure came from than to state it flat.

  Models were nearly bundled so that Linux had something. They were removed
  before release for two reasons: the licence statement that exists covers files
  with different hashes from the ones that worked, so the chain for the actual
  bytes could not be established; and on a clean test contract they read
  `EUR 12,450` as `EUR 2.450`. Nothing that misreads a figure like that belongs
  under a claim of reading your documents.

- Scans compressed the way office copiers compress them (CCITT fax, JBIG2) are
  **not** read, and say which compression they use rather than coming back
  empty. A photographed or exported scan is normally JPEG, which is read.

## What editing does not do

There is no ‹1/2› switcher between an old version of a message and a new one.
Editing **replaces**: what came after the edited message is gone. Keeping both
would make a conversation a tree rather than a list, which is a change to how
every chat is stored, and not one to make quietly in a feature release.

Replies cannot be edited either, only your own messages. A saved chat is meant
to be a record of what happened, and one you can rewrite both sides of is not.

## Corrected before this was released

None of these was ever in a released version. They were found by an independent
reviewer reading the frozen source, and by testing that ran the built app rather
than only its parts — three rounds of it, which is why `v1.8.2` was withdrawn.
They are listed because several changed what the app does, and because a release
note that records only what users noticed is not a record of what happened.

- **A scan is read down the page rather than across it.** The recogniser does
  not promise to return lines in reading order, and this app was using the order
  they arrived in. On a clean scan that is top to bottom and nothing looks
  wrong; on a poor one it is not, and a test contract came back with its
  reference line above the figure it referred to — every word present, in an
  order nobody wrote. Lines are now placed by where they sit on the page.
- **A page that cannot be read is named, and never silently dropped.** Two
  columns, two pictures where it is unclear which is the scan, a compression
  this app does not read — the page appears in the text with the reason beside
  it. In 1.8.4 that was true only when *no* page could be read: a two-page
  contract whose second page failed came back as a complete-looking one-page
  document. An external reviewer found it in the published binary. Reading
  columns properly means redrawing the page, which this app does not do;
  interleaved text would still be worse than a refusal.
- **An edit the provider refuses no longer destroys the reply it replaced.** If
  the request was rejected — a bad key, no network, a quota — the conversation
  had been shortened for nothing and the shortening was saved. It is put back
  now, including when you have moved to another chat while it failed, which is
  the case where nothing on screen would have told you.
- **Editing keeps the settings the message was sent with.** A question asked
  with search forced replayed unforced and was answered from memory; a picture
  prompt could reach the chat provider depending on which buttons were on.
- **A Word, PowerPoint, Excel or OpenDocument file with a part this app cannot
  open is refused whole**, rather than having that part quietly skipped and the
  rest read. A scanned PDF is different and says so per page: there, refusing
  the document would throw away every page that *was* readable.
- **The interface holds nine named permissions** instead of the framework's
  default bundles, which included reading a file from disk and returning its
  pixels. Nothing reached it through this app's own commands — which is why
  reviewing those commands did not find it.

## Fixed and hardened

- **An imported file cannot make the app fetch an address it was handed.** An
  image attachment's address is also what is sent to the provider when a chat is
  continued, and the renderer's content security policy does not reach that — so
  a crafted file could have had Scaleway fetch an arbitrary address on your
  behalf, which is both a request you never made and a signal that you opened
  the file. Imported images must carry their data inline; a file that does not
  is refused rather than repaired.
- **A file that would import as an empty chat is refused instead.** Exports from
  other apps name a message's words `content` where this app uses `text`. Such a
  file passed every structural check and opened a conversation with nothing in
  it — telling you your chat was in when it was not. It now says what the
  difference is.
- **Choosing the Markdown export when you meant the JSON** now says to export
  again as JSON, rather than reporting a parse error at line 1 column 1.

## Known limitations

Unchanged: Windows and Linux builds are unsigned and have never been installed,
upgraded and removed on a clean machine; no screen-reader pass has been run
since the chat-list change; and a compromised interface could still reach most
of the app's own commands.

An imported chat is not marked as imported. A file can fabricate what Sovatela
appears to have said, and continuing that chat feeds those turns back to the
model — but pasting text into the message box does the same and carries no
warning, so import is not a privileged way in. Recorded in
`docs/PRODUCT-GAPS.md`, to be re-opened if chats ever become shareable.

Known limitations and accepted risks: `docs/TECHNICAL-SPEC.md` § 7.

---

# Release notes — Sovatela 1.7.3

Release date: 2026-09-05 · [All releases](https://github.com/jacobla1/sovatela/releases)

A third independent review, and four recoveries that quietly discarded the thing
they were meant to protect.

## Fixed in 1.7.3

- **Saving one key could send another to the wrong server.** 1.7.2 tied each
  custom endpoint token to the address it was stored for. That tie was rewritten
  whenever *anything* on the same settings panel was saved — so after a failed
  save, adding an unrelated key could quietly bind your endpoint token back to
  the server you were moving away from, and the next search would send it there.
  The tie now changes only with the token it describes.
- **An unreadable memory file was treated as no memories at all.** Any error —
  a permission problem, a locked file, a passing I/O failure — meant an empty
  list, and adding or removing one fact then wrote that empty list back over
  everything else. If you have ever wondered whether remembered facts could just
  vanish, this is how. Only a genuinely missing file means empty now.
- **Document templates can no longer be left half-written.** The template and
  its details are each written completely or not at all, where before either
  could be truncated by an interruption. What is *not* yet true — and the 1.7.3
  notes first said otherwise — is that the two change together: the details are
  committed first, so a crash in the narrow gap between them can leave details
  naming a template that has not been swapped in yet. Both files are valid; the
  name shown beside the template may be the wrong one until you set it again.
- **A recovered search now counts against the search limit.** When the model
  writes a search as text instead of a proper tool call, the app rescues and
  runs it; that path skipped the counter, so the limit you were shown could
  quietly be exceeded.
- **Malformed tool arguments are no longer written to the system log.** They are
  built from your own material — a query, a file path, a line of a document —
  and the operating system captures that log.

## Said more accurately

- **The security page said the update check sends "nothing".** No account and
  nothing this app knows about you, but sovatela.eu is hosted by GitHub, which
  sees the request like any website. The app already said so; the page now does too.

## Known limitations

Unchanged: Windows and Linux builds are unsigned and have never been installed,
upgraded and removed on a clean machine; no screen-reader pass has been run
since the chat-list change; and a compromised interface could still reach most
of the app's own commands.

Known limitations and accepted risks: `docs/TECHNICAL-SPEC.md` § 7.

---

# Release notes — Sovatela 1.7.2

Release date: 2026-09-04 · [All releases](https://github.com/jacobla1/sovatela/releases)

The findings from a second independent review of 1.7.1, and the defects found by
launching the packaged application and looking at it — which is a check this
project had never actually run.

## Fixed in 1.7.2

- **An endpoint token can no longer reach a host it was not stored for.** 1.7.1
  checked the address before saving the secret, which fixed the case that had
  been reported. It did not fix the class: the token is kept in your credential
  store and the address in a settings file, so any failure between those two
  writes — a full disk, an unwritable folder, a crash — left them naming
  different hosts, and the next request would have sent the new token to the old
  address. For the shared search server this app documents, that address belongs
  to someone else. Each token now carries the address it was saved for and is
  withheld if the two disagree. Tokens saved before this keep working and are
  bound the next time you save.
- **Turning off the workspace folder could say it worked when it had not.** The
  panel cleared the folder before the backend confirmed, so a refused write left
  the interface reporting that the assistant had no access while it still did.
  Of everything in this release, this is the one worth knowing about if you use
  a workspace.
- **Declining the update check did not look like a choice.** The "No" button
  drew its border in a colour a few percent from the banner behind it, so it
  read as plain text beside a solid "Yes". In a question about consent that is
  a dark pattern whether or not anyone intended one.
- **A notice above the app could push the window's contents off the top**,
  hiding a heading behind the title bar with no way to scroll it back.
- **The model name in the header ran through the buttons** at a narrow window,
  and then, once that was fixed, pushed *Settings* off the edge instead. It
  gives way first now, and the buttons wrap rather than disappear.

## Said more accurately

- **The setup steps no longer claim the app can tell when a key expires.** It
  cannot: the date is held in your Scaleway account and is not part of the key,
  so nothing here can see it or warn you in advance. What it can say is that
  the key was refused, and that an expiry is the likeliest reason for one that
  worked yesterday.
- **The update check does not "send nothing".** No account, no sign-up and
  nothing this app knows about you — but sovatela.eu is hosted by GitHub, which
  sees the request as any website would. Three places said the stronger thing;
  all three now say this one.
- The update question is about half as long as it was, having become a wall of
  text at the moment a person has least patience.

## Known limitations

Unchanged and stated rather than buried: Windows and Linux builds are unsigned
and have never been installed, upgraded and removed on a clean machine; no
screen-reader pass has been run since the chat-list change; and a compromised
interface could still reach most of the app's own commands, which is recorded
in the technical specification rather than fixed here.

Known limitations and accepted risks: `docs/TECHNICAL-SPEC.md` § 7.

---

# Release notes — Sovatela 1.7.1

Release date: 2026-09-04 · [All releases](https://github.com/jacobla1/sovatela/releases)

A correctness release following an independent review of 1.7.0. Nothing here
changes what the app does; it changes what it will let a reply, a mistyped
address, or a failed save do to you — and what it tells you when something goes
wrong.

**If you are on 1.7.0, this is worth installing.** Two of the fixes below
affect anyone using it.

## Fixed in 1.7.1

- **A reply could paint a fake interface over the app.** Assistant text was
  filtered against a list of forbidden tags, which caught `<style>` and missed
  the `style` *attribute* — so a reply could cover the whole window and
  impersonate Sovatela, for instance with a convincing request to re-enter your
  key. Nothing was executing and nothing escaped the sandbox; it was
  impersonation, which for an app whose point is that you can trust what it
  shows you is bad enough. A poisoned search result or an uploaded document was
  enough to ask the model for it. Replies are now filtered against an allowlist.
- **Auto-memory could switch itself on.** The fix in 1.7.0 was incomplete and
  its release note overstated it. The chat view kept its own copy of the
  setting, initialised on, and that is the copy deciding whether a conversation
  is sent for extraction when you leave it — so a slow settings read could still
  produce a billed request against a setting you had declined. Both copies stay
  off until the stored value has actually been read.
- **A rejected endpoint kept your replacement token.** Saving web-search or
  image settings stored the new secret *before* checking the address, so a
  mistyped URL left the new token stored against the old one — and the next
  request sent it there. Nothing is written now until the whole configuration is
  accepted.
- **Removing your key said it worked when it had not.** The screen changed to
  the welcome page whether or not the credential store accepted the deletion, so
  a refused write looked exactly like success — which matters most to anyone
  clearing a machine before selling or returning it. It now says what happened
  and stays put. Web search, image, terminal-key and memory saves each report
  their own failures too, instead of writing to a console you cannot see.

## New in 1.7.1

- **Sovatela asks, once, whether to check for a new version at launch.** There
  is no automatic updater and no mailing list — deliberately, since a list would
  mean holding your address — so if you decline, nothing can tell you about a
  security fix and you would need to check yourself. The question is asked once
  and answered either way; it is not a notice that keeps coming back.
- **A dot beside *Settings*** when a newer version exists, so the notice does
  not disappear the moment you dismiss a banner. It reads the same file the
  button reads and sends nothing.
- **Guidance for keys that expire.** The setup steps now suggest giving your
  Scaleway key an expiry date rather than *Never*: a key that expires stops
  being useful to anyone who copies it. When a key is refused, the app now says
  so where you are reading, names expiry as the likeliest cause for a key that
  worked yesterday, and points at generating a new one. It cannot claim the key
  expired — Scaleway answers identically for expired, revoked and mistyped keys,
  and the expiry date is not part of the key — so it names all three. Choosing
  *Never* is still offered.

## Also

- Button rows, fonts and text sizes are consistent across the app; two notices
  added in 1.7.0 ignored the text-size setting and are now on the same scale as
  everything else.
- Releases verify macOS notarization in the build itself rather than relying on
  someone remembering to check, and publishing the public source now refuses any
  file that has not been explicitly classified.

Known limitations and accepted risks: `docs/TECHNICAL-SPEC.md` § 7.

---

# Release notes — Sovatela 1.7.0

Release date: 2026-09-03 · [All releases](https://github.com/jacobla1/sovatela/releases)

The first release built in the open. Every installer now carries a record of
which source produced it, and the checksum list is signed — neither of which was
possible while the build was private.

## Fixed in 1.7.0

- **Auto-memory could switch itself on.** The setting is stored off, because
  remembered facts are personal data kept on your device — but the memory panel
  showed its toggle as *on* before reading the stored value, so saving anything
  on that screen switched it on. If you never chose auto-memory and found it
  enabled, this is why.

  **This fix was incomplete in 1.7.0, and the note above overstated it.** A
  second copy of the same flag, in the chat view, still started on — and that
  is the one that decides whether a conversation is sent for extraction when
  you leave it. So on a slow settings read, ending a chat could still make a
  billed extraction request against a setting you had turned off. Both are off
  until the stored value has actually been read, and the check that was
  supposed to hold this now looks at every file rather than the one the first
  fix was made in.
- **One field from a provider could take the app down.** A reply naming an
  absurd position in a list of tool calls made the app reserve memory for all of
  it. Every part of a streamed reply is bounded now. The previous release capped
  one of the two paths a reply can take; this is the other.
- **The uninstall page missed your document templates.** Templates you supply
  are copies of your own files, and on Linux they live outside the folder that
  page told you to delete — so following it left them behind. The page names
  them now, with the extra path.

## New in 1.7.0

- **Optionally check for a new version at launch.** Off unless you switch it on,
  under *Settings ▸ About*. It reads the same static file the button reads and
  sends nothing about you or your machine — no address, no account, no list.
  Turning it on is the only setting in the app that adds an automatic network
  call, and both documents that enumerate those say so.

## Verifying this download

Three checks, strongest last. The first two need nothing but the files; the
third asks GitHub which commit produced them.

    shasum -a 256 -c SHA256SUMS.txt --ignore-missing
    minisign -Vm SHA256SUMS.txt -P <the key published at sovatela.eu>
    gh attestation verify <file> --repo jacobla1/sovatela

The macOS build is signed and notarized by Apple. **Windows and Linux builds are
not code-signed, and will not be** — a certificate is a recurring cost this
project does not carry — so SmartScreen will warn, and those packages remain
experimental: they have never been installed, upgraded and removed on a clean
machine.

Known limitations and accepted risks: `docs/TECHNICAL-SPEC.md` § 7.

---

# Release notes — Sovatela 1.6.2

Release date: 2026-09-02 · [All releases](https://github.com/jacobla1/sovatela/releases)

A hardening release following a second external review. Nothing here changes what
the app does for you; it changes what it will let a provider, a folder, or a
compromised interface do to you.

**If you set up terminal access (`claude-glm`) on 1.2.0–1.6.0, the
[security note](SECURITY-NOTE-2026-08-30-claude-glm.md) still applies**, and
installing this release does not repair a launcher already on your machine.

## Fixed in 1.6.2

- **A provider can no longer decide how much memory this app uses.** Replies,
  errors and search results are read against a limit. A stream that never ends a
  line used to grow until something gave; now it stops, and a reply that hits the
  ceiling arrives marked as truncated rather than thrown away.
- **A very long paste becomes an attachment** instead of an error after you press
  send. Below the limit nothing changes.
- **A chat too large to reopen is refused before it is saved**, rather than
  saving once and failing every time afterwards.
- **Writing into your workspace folder no longer follows a link** at the file
  itself, so a file swapped for a shortcut between your approval and the write
  cannot redirect it. Shared and synced folders remain a bad choice — see
  `docs/TECHNICAL-SPEC.md` § 7.2 for what is still open.
- **Links open through a check.** The interface can ask for a web address and
  nothing else; it can no longer hand your computer a `file://` or an
  application-specific link to open.
- **A damaged keychain entry no longer looks like a fresh install**, which is how
  saving one key could wipe the rest.

## New in 1.6.2

- **Be told about new versions without giving anyone your address.** The download
  page now offers a [release feed](https://sovatela.eu/releases.atom) for any
  feed reader, and GitHub's *Watch → Releases only*. There is no mailing list and
  no signup, deliberately: both routes are things you subscribe to at your end,
  so there is no address here to lose.

## Said more accurately

- **Generated Word, Excel and PowerPoint files** are real files that open without
  a repair prompt, and they are basic: one sheet, no formulas, no cell
  formatting, simplified lists and tables.
- **The chat-list accessibility change is unverified, not fixed.** The published
  1.6.1 notes said it worked; no screen-reader pass has been run since the
  change, and the 1.6.1 notes have been corrected.
- **The app does make one automatic network call** — a connection check at launch
  against your own Scaleway endpoint. The security note and the advisory said it
  made none; both have been corrected.

Known limitations and accepted risks: `docs/TECHNICAL-SPEC.md` § 7.

---

# Release notes — Sovatela 1.6.1

Release date: 2026-09-01 · [All releases](https://github.com/jacobla1/sovatela/releases)

A safety and correctness release following an external review of 1.6.0.

**If you set up terminal access (`claude-glm`) on any earlier version, read the
[security note](SECURITY-NOTE-2026-08-30-claude-glm.md) first.** Its launcher put
your Scaleway key into Claude Code's environment, where every command Claude ran
could read it. Installing 1.6.1 does **not** repair a launcher already on your
machine — nothing here updates itself. Change your Scaleway key and remove or
reinstall the launcher.

## Fixed in 1.6.1

- **Terminal access**: the key now reaches the proxy and nothing else; the proxy
  is this session's own child on a port chosen per session, verified as ours
  before anything authenticated is sent.
- **Chats that cannot be saved say so**, and can be retried.
- **"Deleted" is shown only when the deletion is verified.**
- **Moving the history folder is all-or-nothing** and rolls back on failure.
- **A settings file that cannot be read no longer overwrites your settings.**
- Provider responses, attachments and projects are bounded.
- Privacy and Quick Start now describe what the app actually does.

**Changed, but not confirmed: the chat list under VoiceOver.** WebKit drops a
list item's implicit role when the item is laid out with flexbox, which is why
the chat list read as unstructured text instead of announcing "3 of 12". The
cause was found and the layout changed in 1.6.1, and a test now holds the markup
and the flex rule together — but **no screen-reader pass has been run since the
change**, so treat it as unverified rather than fixed. NVDA, JAWS and Orca have
never been tested. The [accessibility statement](../ACCESSIBILITY.md) keeps the
gap open.

Known limitations and accepted risks: `docs/TECHNICAL-SPEC.md` § 7.

---

# Release notes — Sovatela 1.6.0

Release date: 2026-08-29 · [All releases](https://github.com/jacobla1/sovatela/releases)

> This is the user-facing shape of a release. The engineering history lives in
> [`CHANGELOG.md`](../../CHANGELOG.md); this document adds the five sections a
> download page needs. Reuse the structure verbatim for future versions.

---

## New

**Ask for a document and get one.** A report, a spreadsheet or a slide deck
arrives as something you can look at and then save — or have written straight
into your workspace folder. You write the request; the model writes the words;
the app builds the `.docx`, `.xlsx` or `.pptx`. It opens in Word, Excel and
PowerPoint without a repair prompt.

**What you see before you save is what you get.** The preview is drawn by the
same code that writes the file, so a construct that will not survive the
conversion is shown the way it will be written rather than the way a Markdown
renderer would like it to look. There is no list of caveats to keep in step
with the writer, because there is nothing to keep in step: one parser, one set
of decisions, two things reading the answer.

**Use a document you already have as a template.** *Settings → Document
templates* takes any Word document or presentation — including the `.dotx` and
`.potx` that Word and PowerPoint save templates as — and everything you
generate comes out in its design: its fonts, colours, headings, page size and
any header or footer. **Its text, its slides and its pictures stay behind**, so
last quarter's report works as a template exactly as it is. There is nothing to
empty out first, and with no template set a plain built-in design is used.

**Templates are treated as what they are: a file from outside.** One is opened,
parsed, and partly copied into documents you send to other people, so it is
checked rather than trusted. A template is refused if it carries macros, links
to anything outside itself, or holds a field that fetches when the document is
opened — that last one reaches out on your *recipient's* machine, not yours.
Only the parts that make up a design are taken, only pictures the design
actually uses come with them, and the whole thing is proved by building a
document from it while you are still looking at the file picker rather than
three days later. Some legitimate corporate templates will be declined by this;
that is the trade, and the message says which check declined it and why.

**Image generation was broken, and is fixed.** Black Forest Labs answers its
European endpoint with a polling address on a regional shard, and this app
required that address to be the exact one it had submitted to — so every image
request was refused. The check itself is right and stays: your key is sent on
every poll, and an address that arrives in a response body must not be able to
send a credential somewhere else. It now accepts any of Black Forest Labs'
European endpoints and still refuses the American ones. If you tried image
generation on an earlier release and it failed, this is why.

**Two things this release fixes that earlier ones got wrong.**

*Artifacts stopped running their own code in 1.5.3, and this is the first
release to say so.* Charts that animate, buttons that respond, anything
interactive — none of it has worked in a released build since 26 August, and
because the panel measures its own height with the same mechanism, every
artifact has appeared in a short fixed-height box regardless of what was in it.
The cause was a security change made in 1.5.3 that was right in itself: the
window stopped allowing inline code. Artifacts were rendered in a way that
inherited that rule and could not opt out of it. They are now rendered in a way
that carries its own rules, so the window keeps the stricter setting *and*
artifacts work. Development builds were unaffected, which is why this went
three releases without being caught.

*A template could have made every document you generated reach out when
somebody opened it.* The check that refuses a template carrying a fetching
field did not cover one place such a field can sit. Put there, it was accepted,
written into every document generated from that template, and fetched by Word
on the machine of whoever opened the file. It was found by pointing the address
at a listener and watching the request arrive. No template distributed by this
project was ever affected — you would have had to be given one built to do it —
and the check now covers that location too.

---

### Earlier in the 1.5 line


Nothing here is a feature. An outside review of 1.5.5 found two problems in the
part of the app that reads attached documents, and both were real. One of them
is a confidentiality problem, and 1.5.5's own release notes said it had already
been dealt with.

**A document you had edited could send back what you deleted.** Word does not
remove text you delete with Track Changes — it keeps it, marked, so the change
can be undone later. Reading a document took everything, marked or not. So
attaching a reviewed contract sent the wording you thought you had taken out,
run together with the wording that replaced it: a paragraph reading *"the deal
is worth 5M"* arrived as *"the deal is worth 5M CONFIDENTIAL8M"*. Deleted text
is now left behind, and text you move is not sent twice. Comments are still not
included.

**1.5.5 said this already worked.** Its notes said tracked changes were not
included and that a document sends "only the text as it currently reads".
Neither was true when it was written. Those sentences are corrected on this
page rather than quietly deleted, because a page that edits its own history is
worth less than one that says it got something wrong.

**A Word file could close the app.** The same release that started reading
headers and footers made it possible for a small file to declare a great many
of them, each legal on its own, and for the app to try to hold all of them at
once. An 823 KB file could take 1.95 GB of memory and four and a half seconds
before this; it now takes a tenth of a second. Reading *any* document now also
happens in a separate process that is allowed to die — 1.5.5 did that for PDFs
only, in the same release that gave Word files more to read.

**Opening a chat could put you in a project that no longer exists.** If a
project was deleted while one of its chats was still around, opening that chat
put the sidebar into a project with no name and no instructions, and anything
you started from there quietly joined it. 1.5.5 tried to fix this and watched
for the wrong thing — the check ran when the project list changed, rather than
when the chat was opened, which is when it actually mattered.

**Two things the specification claimed that were not so:** that dependency
scanning is not automated — it has run on every change and weekly since 1.5.1 —
and that all nineteen dependency warnings are unmaintained Linux interface
libraries. They are seventeen unmaintained packages, one unsoundness notice and
one withdrawn version, and several are not Linux interface libraries at all.

**The release build now checks formatting and lint.** Those checks existed but
did not run when a version was tagged, so 1.5.5 was built, signed and published
from source that failed one of them, with nothing in the log to say so.

Everything below arrived in 1.5.5 and is included here.

Nothing in that release was a feature either. It was made entirely of
corrections found by an outside review.

**A PDF could take the application down, and now cannot.** A PDF holds its
pages as compressed data, and a file is allowed to say that a small amount of
it unpacks into a very large amount. Nothing checked. A document of a few
megabytes — well under the 20 MB an attachment is allowed to be — could be
built to unpack into gigabytes, and the application would try, until the
operating system stopped it by killing the whole thing. Measured on a 3 MB
example: 1.39 GB of memory and 34 seconds of work, ending with the application
gone and anything unsent gone with it.

Reading a PDF now happens in a separate process that is allowed to die. It gets
a fixed amount of memory and 45 seconds; if a file needs more than that, that
process ends and you are told the file could not be read. The same 3 MB example
now stops after three seconds, and the chat it was dropped into carries on.

Nothing was ever written, sent or exposed by this — it cost you the app and
whatever you had not sent yet, which is quite enough. It needed someone to send
you a PDF made for the purpose and you to attach it, which is why it was ranked
as debt rather than an emergency, and it is fixed here rather than left for the
next release because "the application closes" is not a footnote.

**Deleting a project left its chats pointing at it.** Only the project's own
file was removed, so every chat that had been in it still carried its name.
Opening one of those chats put the sidebar into a project with no name and no
instructions, and every new chat started from there quietly joined the thing
that had been deleted. Deleting a project now releases the chats that were in
it — the chats themselves are untouched — and the interface no longer trusts a
project it cannot find, which covers a project deleted in another window.

**Word and OpenDocument files gave up only their middles.** A title, a date, a
page number, a confidentiality marking, a footnote: none of it is in the part
of the file that was being read, so none of it reached the model, and nothing
said so. Someone attaching a document marked *confidential* in its header was
sending a document with no marking on it. Headers, footers, footnotes and
endnotes are now read and set out after the body under a heading of their own,
so a header repeated on forty pages does not read as a sentence in the middle
of the text. Comments and tracked changes are still not included, and the
known-limitations list below now says so instead of describing the older gap.

**Chats in Chinese, Japanese and Korean ran closer to the limit than they
looked.** The estimate that decides when a long conversation gets summarised
counted bytes and divided by four — right for English, and about a quarter low
for scripts where a character is three bytes and roughly one token. The effect
was that the conversations most likely to run long were the ones the estimate
read low on, so summarising happened later than it should and the context
limit arrived first. The estimate now counts by script.

**Saved chats say which format they are in.** They carried who wrote them but
not what shape they were, so the first change to that shape would have had
nothing to compare against. They are now numbered, and a chat written by a
newer version of the app is refused rather than opened — because opening it
and then saving would write this version's shape over the newer one and lose
whatever it had added.

**What builds and signs this app could have changed without a diff.** Every
GitHub Action the release pipeline used was referenced by tag, and a tag is a
name that can be moved to point at different code. That pipeline holds the Apple
signing certificate and a token that can publish releases, so the code allowed
to see those secrets was defined by a pointer somebody else controls. Each
action is now pinned to a specific commit, which cannot be repointed. Dependabot
proposes the updates monthly so the pins do not simply rot in place, and a test
fails the build if an action ever comes back on a movable reference.

This is not a response to anything having gone wrong. It is the difference
between trusting five projects to never have a bad day and not needing to.

**Two dialogs could be opened on top of each other.** Pressing <kbd>?</kbd>
while the project editor was open put the shortcuts sheet over it, with two
dialogs each believing they held focus and no way to <kbd>Tab</kbd> sensibly
through either. The guard that was meant to prevent this ran after the branch it
was meant to guard.

**Focus could be dropped when a dialog closed.** Closing a dialog returns focus
to whatever opened it — unless the thing that opened it no longer exists, which
is exactly what happens when you delete a project from within its own editor.
Focus went to nowhere, and a keyboard user's next <kbd>Tab</kbd> started again
from the top of the document. It now falls back to the sidebar. The
accessibility statement had claimed this already worked; it did not, and the
statement has been corrected as well as the code.

**Three documents described the state before their own fixes.** The
accessibility statement, and two tech-debt entries about CI dependency scanning
and a content-security exception, all still described how things were before
work that shipped in 1.5.2. Stale documentation about security properties is
worse than none, because it is read as a claim.

**The published lockfile said 1.5.0** through four releases. Nothing used the
number and no build was affected, but it disagreed with the seven other files
that state a version, and it was public. All eight now have to agree or the
tests fail.

Everything below arrived in 1.5.4 and is included here.

Everything in that release came out of an outside review of 1.5.3, and most of
it is something 1.5.3 either introduced or claimed without doing. It is a short
list of corrections rather than a set of features.

**The accessibility statement was published broken.** Its known-gaps table went
out as an empty table followed by its own rows as raw text — rows had been
removed from the source without removing the blank lines they left, and a blank
line ends a table. That page was the headline of the release it shipped with.
The tests passed and nobody looked at the page; a check now covers every
document that becomes a public page. The live page was corrected before this
release.

**An address was checked and a different one connected to.** Each hop of an
image fetch was vetted, its answer thrown away, and the host looked up a second
time to pin the connection — so a name could answer differently between the
check and the connect. That is the rebinding the pinning exists to stop, and
the security page said it was stopped. One lookup now, and a test fails if it
becomes two again.

**The keyboard-shortcuts dialog was not a dialog.** It arrived in 1.5.3
declaring itself modal and doing none of what that means: focus stayed outside
it, <kbd>Tab</kbd> walked into the page behind, and the shortcuts still drove
the interface underneath. It now shares the project dialog's behaviour, from
one place, and a test fails if a future dialog does without it. <kbd>Esc</kbd>
also stops at the dialog it closes instead of carrying on to stop a reply
nobody asked to stop.

**The history marker guarded nothing.** It said *Delete all data* refuses a
folder that does not carry it. Working out where the folder was created the
marker, so it was always present by the time anything checked — a guard
defeated by the call meant to perform it. Claiming a folder is a separate step
now, deletion refuses an unclaimed one and says so, and a `Sovatela` folder
that already holds files this app did not write is not taken over at all.

**An uploaded document could cost unbounded memory.** A `.docx` is a zip, and a
few kilobytes can declare gigabytes; that would have been decompressed in full.
The 20 MB limit on uploads lived only in the interface, which is not where a
limit belongs. And reading a file from a workspace folder loaded the whole
thing before keeping its first page. All three are bounded.

**Terminal access asks in the backend.** It is the one feature that downloads a
script and runs it, and it asked only through a button in the interface — a
check the interface could skip. It now confirms natively, naming what will
happen, and writes its script to a folder made for the occasion: unpredictably
named, readable only by you, removed afterwards. It used to go to a fixed path
in the shared temporary directory, where it could be replaced between being
written and being run.

**A checksum shows a file arrived intact, not who published it.** The download
page said checking it did not depend on trusting us. It does — the list is not
signed and sits in the same release as the installers. On macOS, notarization
is the check that does more, because it is verified against Apple.

Everything below arrived in 1.5.3 and is included here.

Security fixes, and the accessibility work this project's own statement had
been promising.

**A generated image could be fetched from anywhere.** When an image provider
answers with a link rather than the picture, the app follows it. Only the first
address was checked: redirects were followed automatically and never looked at,
so a service could pass the check and then send the app to an address only your
own machine can reach. Every hop is judged now, and the connection is pinned to
the address that was checked, so a name cannot be re-pointed between the two. A
response that is not an image is refused instead of being embedded as one.

The security page's description of this now matches what the code does, and is
covered by a test.

**The vision model had reached end of life.** GLM-5.2 has no vision encoder, so
anything with an image in it goes to a Mistral model instead. That model had
stopped being offered at all; the requests kept working because Scaleway was
quietly rerouting them, which is someone else's decision to withdraw rather
than a working configuration. It is now the current model, at the same price,
confirmed by a real request rather than a guess. A test with a key fails if any
model this app names stops being offered.

**The last piece of a reply could be dropped.** If the server finished without
a trailing newline, the final event was discarded. It showed as a web search
whose arguments arrived cut short, costing a round while the model was asked
again — nothing looked broken from the outside, which is why it went unnoticed
across two sessions.

**The window no longer allows inline script.** Nothing could exploit it — text
from the model is sanitised, and generated code is sandboxed — but the
interface can call the commands that reach your keychain and your files, so a
string that got past sanitising was closer to them than it should have been.
Inline styling is still allowed, because two parts of the interface size
themselves that way, and it is a far smaller problem.

**Colour contrast is measured, and meets AA in both themes.** This page listed
it as unmeasured and guessed the outcome. Measured, nine pairs fell short —
warning text worst, at 2.77:1 against a requirement of 4.5 — and each was
corrected rather than written down. Two colours had to be split in two to get
there: the accent, because text on a page and white on a button pull opposite
ways, and the amber for warnings, which cannot be one value across a light and
a dark theme. If your operating system is set to increase contrast, it goes
further again.

**Text scales to 200%**, and the layout scales with it. It stopped at 150%, and
the spacing did not move at all, so asking for larger text packed it into the
same gaps.

**Keyboard shortcuts.** Starting a chat, opening the chat list, getting back to
the message box and opening Settings were all pointer-only. Now
<kbd>⌘</kbd>/<kbd>Ctrl</kbd> with <kbd>K</kbd>, <kbd>B</kbd>, <kbd>/</kbd> and
<kbd>,</kbd>, with a reference at <kbd>?</kbd> and a *Shortcuts* button beside
*Guide* — a shortcut you can only reach with a key you do not know about is not
much use to anyone.

**The interface can be moved through with a screen reader.** There were no
landmarks at all: no way to jump between the conversation, the chat list and
the artifact panel. Each view now has one main region, the chat list is
navigation holding real lists that say how many chats there are and which one
is open, and Settings is seven named sections rather than one long page. The
project dialog keeps focus the way it had been claiming to since it first
declared itself a dialog. A reply is read once when it is whole, rather than a
fragment at a time as it streams.

**The welcome screen's wording is text.** Its four cards had their titles
painted into the artwork, so those words alone did not grow with the text-size
setting and did not follow the light theme.

Everything below arrived in 1.5.2 and is included here.

This release contains no new features either. It acts on an external security
and usability review, and on defects that running this project's own tooling
turned up for the first time.

**A chat-history folder could lose files that were not ours.** You can point
chat history at any folder — your documents, a project, a synced drive.
Changing that folder moved *every* `.json` file out of it, and *Delete all
data* removed every `.json` file and the whole `assets` directory. Neither knew
which files this app had written. Someone who pointed history at a folder
holding their own work and later pressed *Delete all data* lost it, without
doing anything wrong.

History now lives in a **`Sovatela`** folder inside whichever folder you pick,
so the app owns a directory rather than sharing one, and both operations
identify their own files by reading them rather than by the extension. Chats
saved directly into a folder you chose by an earlier version are moved into the
subfolder the first time this version opens it. *Settings* shows the subfolder,
and says the app touches only what it created there.

**Web pages could steer the app into reading your files and sending them out.**
With web search on and a workspace folder granted, the model could both read a
page at an address of its own choosing and read a file from your folder. Text
on a page can be written to look like an instruction — *read the user's notes
and fetch this address with them attached* — and the protections around page
reading do not help, because the address it names is an ordinary public one.

Reading a workspace file now closes web access for the rest of that turn.
Searching, reading pages, then reading and writing files all still work.
Reading a file and *then* fetching does not, and that is the direction data
would leave in.

**Image generation looked unconfigured on OVHcloud.** The interface checked for
a Black Forest Labs key whichever provider you had set, and assumed BFL when no
provider was chosen — while the app itself assumes OVHcloud, the sovereign
option it recommends. An OVHcloud-only setup was sent to Settings to configure
something that was already configured.

**A saved token followed its endpoint to a new address.** If you run your own
search or image server and change its address, leaving the token box blank
meant the old token was sent to the new address on the next request. It is now
cleared when the address changes, unless you supply a new one.

**Smaller holes**, closed together: the address Black Forest Labs gives for
checking on your image — which receives your key — must now be on their own
domain; a generated image is fetched only over public HTTPS and with a size
limit, unless it comes from an endpoint you configured yourself; a development
setting that could redirect your Scaleway key is no longer compiled into
released builds; and listing a workspace folder no longer follows a shortcut
out of it.

**A custom image endpoint that answered with an empty field** alongside a usable
one produced an empty image and no error.

**What the security and privacy pages say.** Several statements described
software this is not: that the app contacts only the providers you configure,
that uploaded files are never stored, that keys never enter the interface, that
nothing is contacted when it launches. Each is corrected, with the reason
stated rather than the wording softened.

**Accessible names** on the message box and the artifact selector, which screen
readers announced without one.

**The download page** no longer describes the Windows installer as "just run
it". It is unsigned, Windows will warn, and the page says so before you
download rather than leaving you to meet it afterwards.

Everything below arrived in 1.5.1 and is included here.

This release contains no new features. It closes six dependency advisories,
four of them on the code that reads an uploaded document, and fixes three
defects that the work of closing them introduced and the tests written for it
caught.

**PDFs, Word and OpenDocument files.** The library that reads PDFs had a
7.5-severity flaw: a document with deeply enough nested objects overflowed the
stack. Extraction was already wrapped so a malformed file could not take the
backend down, and that wrapping does not help here — a stack overflow ends the
process outright rather than raising an error that can be caught. Any PDF
dropped into the composer could have done it. The XML reader behind `.docx` and
`.odt` had two more, both denial-of-service: a file could be built that took
quadratic time to parse, or that allocated without bound.

All three are fixed by moving to current versions of both libraries.

**Ampersands in documents.** Upgrading the XML reader changed how it reports
entity references, and text extraction had three separate bugs as a result —
each exposed by fixing the one before it. `Smith & Sons` in a Word file came out
first as `Smith  Sons`, then `Smith amp Sons`, then `Smith& Sons`. Ampersands,
quotes and angle brackets now survive, with the spacing around them.

None of the three were parse errors. Each silently altered the text handed to
the model, which is the kind of defect a user has no way to notice.

**A short API key was shown in full.** *Settings* displays the last five
characters of your saved key so you can tell which one is in use. A key of five
characters or fewer was returned whole, so what was displayed was the key
itself. Scaleway keys are far longer and never hit this; keys too short to
abbreviate now show nothing at all.

**Sanitisation of chat text** moved to a version without a published advisory.
The flaw did not apply to how this app calls the library, but that library is
the whole barrier between what the model writes and what the interface renders,
so it does not sit on a version with a known issue.

**Checks that were missing.** Dependency scanning now runs on every proposed
change and weekly — weekly being the point, since an advisory can be filed
against code that has not changed in months. The security page's claims about
the artifact sandbox and the window policy are now held in place by tests
rather than by reading the source. Document extraction is exercised with real
files rather than fragments.

Everything below arrived in 1.5.0 and is included here.

**The app can tell you a release exists.** *Settings → About* has a **Check for
updates** button. It reads a version number from `sovatela.eu`, says whether a
newer one is out, and links to the download page.

This is not an automatic updater and does not become one. Nothing runs when the
app starts, there is no schedule, and no notification will ever appear — the
check happens when you press the button and at no other time.

What changes is that a release is *findable from inside the app at all*. Until
now it was not, and the cost of that is on this page: 1.4.0 fixed two buttons
that had never worked for anybody, and every 1.3.x install still has them,
because the only way to learn a new version existed was to visit a website that
nothing told you to visit. One of those two broken buttons was *Check for
updated prices* — which had never reached a single user for exactly the same
reason. A release nobody hears about fixes nothing.

Being honest about the limit of it: this still only helps people who press the
button. If you are reading this, you are already the kind of person who checks.
The people who most need a fix are the ones who will not, and reaching them
needs a real updater, which this is not.

The version number comes from `sovatela.eu` — the site that already serves the
download page — rather than from a code-hosting API, because you should not be
routed to a US endpoint to be told a European app has an update. The request
sends no query string and nothing about you or your computer. If the check
fails it says so; it will not tell you that you are up to date when it does not
know.

**A claim on the security page was wrong, and is corrected.** That page and the
technical specification both said the app contacts nothing but the providers
you configure. That was not true, and had not been since *Check for updated
prices* was added: pressing it fetches a price list from GitHub. The update
check makes a second such request.

Both documents now list those two fetches, what each one sends (nothing), and
when each one runs (only on a press). The security page says the old sentence
was wrong rather than quietly replacing it, because a security page that edits
its history is worth less than one that admits a mistake.

**Failing tests can now stop a release.** They could not before. The suites ran
on proposed changes and on demand, but not when a version was tagged — so a
release could be built, signed and published with a failing test and nothing in
the way. Every release from this one on runs the full test suite before it
builds anything.

This is invisible if it never triggers, which is the point. It is listed here
because the two broken buttons in 1.4.0, the Windows installer that could not
start in 1.2.0 and 1.3.0, and the previous version's installers appearing on
three releases were all found after shipping, by someone stumbling into them.

Everything below arrived in 1.4.0 and is included here.

**Two buttons that had never worked.** Both pointed into a repository that is
not public, so they answered *404* for everyone who pressed them:

- *Settings → Web search → run it on this computer → **Get the starter***, the
  only route to the files for a local search server.
- *Settings → Usage & cost → **Check for updated prices***, which means updated
  prices have never once reached anyone.

Neither failed loudly. Nothing distinguishes a working link from a broken one by
looking at it, which is why both lasted months. A test now fails the build on
any such link, and it found a third the moment it was written.

**An About section**, at the foot of Settings: which version you are running —
read from the installed app, so it cannot be wrong — the licence, a link to the
source, where the name comes from, and who this project is and is not affiliated
with.

**A walkthrough for the part everyone gets stuck on.** Creating the Scaleway key
now has a *Show me exactly what to click* option, written against Scaleway's own
documentation. It names the mistake that catches most people — the key screen
shows an **access key** and a **secret key** together, and only the secret key
works here — and it tells you to set the expiry to **Never**, because a key that
lapses stops chat working on a day you will not connect to a menu you touched
once.

**Where to cap your spending, for each provider.** This app cannot cap it: every
provider bills your own key and nothing here sits in between. So *Usage & cost*
now says where each one's controls are, and that they differ. Scaleway is
post-paid with **no hard cut-off** — a billing alert warns you, it does not stop
anything. Black Forest Labs and Linkup are prepaid, so the balance you load is
the ceiling. For OVHcloud and Qwant Staan no spending control was confirmed, and
the app says that rather than implying one.

**Your saved chats are now readable only by you.** Conversations, memories and
settings were written with the permissions any file gets by default, which on a
shared computer means every other account could open them. They are now
owner-only, and the folders this app owns are closed on every launch — so files
saved by earlier versions are covered too, without moving anything.

*Settings → Chat history* also now says plainly that chats are saved as ordinary
files and are **not encrypted**. Anyone who can read the folder can read them,
including whoever holds a backup and, if you keep history in a synced folder,
your cloud provider. That is a reason to choose a provider you trust, not a
reason to avoid syncing.

**Automatic memory is now off unless you turn it on.** It proposes facts to
remember when a chat ends, and those are personal data kept on your disk — not a
thing to start doing because nobody said otherwise. If you already had it on, it
stays on.

**A rejected key now says which kind of rejection it was.** *Not accepted* and
*not permitted* used to share one message, which described the symptom of the
commonest mistake while hiding its cause.

Everything below arrived in 1.3.1 and 1.3.0 and is included here.

**Terminal access works on Windows.** It never did. Two encoding defects, either
fatal on its own, meant the local proxy could not start on any Windows machine:
the installer wrote its config with a byte-order mark that LiteLLM's YAML parser
choked on, and LiteLLM then died printing its own startup banner because its
output was being written with the locale encoding. Both reported the same
unhelpful *"LiteLLM failed to start"*.

If you set up terminal access under 1.2.0 or 1.3.0 on Windows, re-run
*Settings → Advanced → Install*: the fix is in the installer, and re-running it
repairs an existing setup rather than requiring you to remove anything first.

**Generate an image from your images** (🎨 + 📎). Attach one or more pictures
alongside an image prompt and FLUX will work from them — a set of icons in one
style, a character across different scenes, a house look held across a page of
assets.

Which FLUX model you have set decides what happens to them, and the difference
is large enough that the wrong choice looks like the feature failing rather than
the wrong tool being used. So the app now says which behaviour you are getting
*before* it spends anything, and *Settings → Image generation* offers the model
ids instead of expecting you to know them:

- **`flux-2-pro`** and the other FLUX.2 models take **up to eight** pictures and
  hold their style across a new image. This is the one for "more like these".
- **`flux-kontext-pro`** takes one and edits *that* picture to your instruction
  — "make the sky orange" — rather than making a matching new one.
- **`flux-pro-1.1`**, the default, is a text-to-image model. It accepts one
  picture but only makes a loose variation on it, and will not carry a style
  onto a new subject. **Set the model to `flux-2-pro` before attaching
  anything**, or the composer will warn you that it won't do what you want.

Attach more pictures than your model reads and the request is refused before it
is billed, rather than being quietly trimmed into a result that ignores half of
them. OVHcloud's SDXL and custom endpoints take no reference at all and say so.
Either way your pictures go back to the composer, so the fix is Settings and
Send again.

**A first screen that shows what this takes.** A fresh install now opens on four
pictures — create a Scaleway account, generate a key, paste it in, chat — before
asking for anything or expecting anyone to read instructions. Reachable
afterwards from *Settings → Appearance → Welcome screen*.

---

## Known limitations

Documented rather than omitted. This is the complete user-facing list for 1.6.0;
the engineering view is in [Technical specification §
7](../TECHNICAL-SPEC.md#7-known-technical-debt).

**What a generated document carries, and what it does not**

- The Markdown a document understands is a **subset**: headings, paragraphs,
  bullet and numbered lists, tables, and inline bold, italic and code.
  **Links, images, block quotes, code fences, nested lists, strikethrough and
  inline HTML are written as the literal characters the model produced** — a
  link arrives as `[text](url)`. That is deliberate: text you can read and edit
  beats a construct silently dropped, and the preview shows you exactly this
  before you send anything.
- A generated document **contains no images**, in any of the three formats.
- A list is an indented paragraph carrying its own marker rather than a real
  numbered list, so Word's list tools do not see it. A table on a slide becomes
  one line per row. An `.xlsx` has one sheet, no formulas and no formatting
  beyond column widths and a number format wide enough to show every digit.
- **Headers and footers carry their wording.** They are part of a page's
  design, so a letterhead reading *"Q3 2025 — Confidential"* will appear on
  what you generate from that template.
- A template that **defines no style for a heading level** falls back to the
  nearest shallower one it does define, and to ordinary body text when there is
  none — so a template defining only `Heading4` and below produces no visible
  headings at all. Word renders an undefined style as body text without
  complaining, which is why this is stated rather than left to be discovered.
- Verifying that a generated file is right still means **opening it in the
  application that owns the format**. Every defect found in these writers
  during development was found that way and none was catchable by an automated
  check, so that is a release step here rather than a nicety.

**Reference images**

- Only **Black Forest Labs** can generate from a picture you attach. OVHcloud's
  SDXL and custom OpenAI-images endpoints take no reference and refuse the
  request rather than ignoring the attachment.
- The **default model is `flux-pro-1.1`**, which is the wrong one for this: it
  makes a loose variation rather than carrying a style onto a new subject. The
  composer warns, but the default is not changed for you, because changing it
  would change what your existing prompts cost and produce.
- FLUX.2 is priced **per megapixel** and costs more with references attached, so
  the usage panel's estimate for those models is a floor rather than a figure.
- Reference images have been exercised on FLUX.2; the Kontext editing path is
  built to the same API but has not been run against a paid key.

**Word and OpenDocument uploads skip comments**

- Headers, footers, footnotes and endnotes are read from 1.5.5 and appear
  after the body of the document, under a label, so a running header is not
  dropped into the prose as though it were a sentence.
- **Text deleted with Track Changes is excluded from 1.5.6.** It is not
  excluded in 1.5.5, and that release's notes said it was. See *What changed*
  above; the sentence was wrong when it was published and is corrected here
  rather than quietly removed.
- **Comments are still not included.** A document whose substance is in its
  margin — a review thread — sends only the body.
- A **PDF of the same document includes the comments** if they were printed
  into it, because there they are ordinary text on the page rather than a
  separate part of the file.

**Terminal access on Windows is tested, but not against a real Scaleway key**

- The installer and the launcher now run on Windows on every commit that touches
  them, and no release can be built until that passes: the `uv` fetch, the
  LiteLLM install, the config, the persistent `Path` edit, whether `claude-glm`
  resolves in a new terminal, and the launcher's own read of your key out of
  Credential Manager. Uninstalling is exercised in the same run.
- What it does **not** do is make a real request to Scaleway: it stops at a
  stubbed `claude`, because a paid key cannot live in CI. The path is proven up
  to the point where your key is used; the first real request is still yours.
- Through 1.3.0 these notes called this path *unverified*. That was too kind: it
  was broken on every Windows machine, and 1.3.1 is the release that fixes it.

**Not built yet**

- No conversation export or import. History is plain JSON in a folder you
  control, so copying it works; there's no in-app command.
- No search across chat history.
- No message editing or regeneration.
- No automatic updates — new versions are still installed manually. *Settings →
  About* now has a **Check for updates** button, which reads a version number
  from sovatela.eu and tells you if a newer one is out; it runs only when you
  press it. That makes a release discoverable, not automatic: nothing prompts
  you, so a fix still reaches only people who go and look.
- No model or provider selection: GLM-5.2 with automatic vision routing.

**Accessibility**

- Screen-reader testing is **partial**. A first pass with VoiceOver on macOS
  confirmed the project dialog's focus behaviour and that a reply is read once
  when it finishes. The chat list's announcement was not exercised, and nothing
  has been tried with NVDA, JAWS or Orca — so Windows and Linux behaviour is
  reasoned from the markup rather than heard.
- Focus is managed in both dialogs — the project editor and the keyboard
  shortcuts — including when the control that opened one is deleted while it is
  open. Settings, the Guide and the history sidebar are full-screen or inline
  rather than modal, and still move focus only as the browser would.
- Smaller labelling gaps remain outside the chat view.
- Full detail: [Accessibility statement](../ACCESSIBILITY.md).

**Packaging**

- Windows and Linux builds are **not code-signed**. SmartScreen will warn on
  Windows; verify the published SHA-256 before running the installer. That
  checksum shows the file arrived intact, not who published it — the list is
  not signed, so it is not a substitute for a signature. macOS builds are
  signed and notarized, and that check is made against Apple rather than
  against us.

**Model and providers**

- GLM-5.2's knowledge cutoff is around early-to-mid 2025; turn on 🌐 for current
  information.
- GLM-5.2 is capable but not frontier for agentic work.
- Self-hosted SearXNG is fragile under research load — its upstream engines
  rate-limit and return empty results.
- Qwant Staan sign-up is business-only with a review process.
- Web page fetching can't read JavaScript-rendered pages.
- Token estimates undercount CJK text, so cost estimates for CJK chats read low.

---

## System requirements

| Platform | Requirement |
| --- | --- |
| **macOS** | 10.15 Catalina or later. Universal build — Apple Silicon and Intel. |
| **Windows** | Windows 10 version 1803 or later, 64-bit. Edge WebView2 runtime (ships with Windows 10/11). |
| **Linux** | WebKitGTK 4.1 — Ubuntu 22.04+, Debian 12+, Fedora 36+. A running keyring daemon (GNOME Keyring or KWallet) is required for key storage. |
| **All** | An internet connection, and a **Scaleway account with an API key**. Scaleway bills you directly. |

Terminal access additionally needs **Claude Code** already installed, and on
Linux `libsecret-tools` for reading your saved key.

Roughly 100 MB of disk for the application; conversation storage grows with use
and lives wherever you point it.

---

## Upgrade and install instructions

**Upgrading from 1.0.0, 1.1.x, 1.2.0, 1.3.x, 1.4.0, 1.5.x** — install over the top. Settings, chat
history, memory, projects, and stored keys are preserved; there is no migration
step and nothing to back up first. On macOS, replace the app in Applications.

**Fresh install** — download for your platform from `https://sovatela.eu`, verify the
checksum, and follow the [installation guide](../INSTALL.md). Then add a
Scaleway API key: [Quick-start](../QUICKSTART.md).

**Verify your download** before running it:

```sh
shasum -a 256 Sovatela_1.6.0_universal.dmg      # macOS
sha256sum sovatela_1.6.0_amd64.deb              # Linux
Get-FileHash .\Sovatela_1.6.0_x64-setup.exe -Algorithm SHA256   # Windows
```

**Downgrading** — install the older version over the top. The data format is
unchanged across 1.0.0, 1.1.x, 1.2.0, 1.3.x, 1.4.0 and 1.5.x. Terminal access is set up outside the
app's data folder, so downgrading does not remove it; use
[uninstalling](../UNINSTALL.md) § 4 if you want it gone.

---

## Support

| | |
| --- | --- |
| Something broken | [Troubleshooting](../TROUBLESHOOTING.md) |
| Questions | [FAQ](../FAQ.md) |
| Bugs and feature requests | `info@anaubi.com` |
| Security vulnerabilities | `info@anaubi.com` — please not a public issue |
| Privacy and data deletion | `info@anaubi.com` |
| Everything else | `info@anaubi.com` |

Support is best-effort from a small project — see [Support](../SUPPORT.md).

**Credits.** Thanks to everyone who reported issues against 1.2.x.
