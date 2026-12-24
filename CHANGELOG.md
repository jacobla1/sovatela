# Changelog

## 1.11.0 — 2026-12-24

The first published release with the changes listed under 1.10.9 below:
1.10.9 was tagged, built and checked, then held so that what follows went out
with it. From 1.10.8, both lists apply.

- **An artifact that stops with an error says so.** Code that does not run
  used to show an empty panel and nothing else. The panel now gives the error
  and its line, and **Ask to fix it** puts a request for a corrected artifact
  in the message box, to read and send. A reply that stops arriving while the
  model is still thinking says that none of the answer had arrived, rather
  than pointing at Continue.

- **Files a reply wrote are named under it, and working notes can be removed
  in one step.** The model can mark a file it writes to the workspace folder
  as a working note, a plan or spec it writes only to help itself; the
  approval dialog says so. Under the finished reply, **Remove working notes…**
  asks by name and moves them to the Trash on a Mac (deletes them on Windows
  and Linux). It goes by a record Sovatela kept when it wrote each note, never
  by a path from the window, and keeps a note that has changed since or is in
  a workspace folder no longer in use.

- **A heartbeat under a reply that is still coming.** A dot under the reply
  pulses while anything arrives from the model, its thinking included, and
  stops when nothing does, beside the time since the message was sent. After
  30 seconds with nothing it says so, and that Stop ends the wait and keeps
  what has arrived; a screen reader hears it once, after a minute. While the
  model is thinking, **Answer now** beside it stops the thinking and has the
  answer written straight away, marked Quick. GLM-5.3's thinking levels do
  not cap it: at "low" it still thought for all 24,576 tokens on a table of
  60 cities, and got a hard sum wrong that the default level got right, so
  the default stays and the person decides when it has thought long enough.

- **Long answers and large artifacts get past the length limit.** GLM-5.3
  asks for 24,576 tokens of output, the limit Scaleway lists for it, where
  16,384 was GLM-5.2's; if Scaleway refuses that, the refusal states its
  limit and the request is made again within it. An answer cut off at the
  limit is continued by itself, up to twice, in the same reply, with thinking
  off for the continuation. An artifact cut off at the limit is written again
  in parts, one reply each, and joined into one artifact that runs; the half
  that was cut off is replaced. The model is also told that its thinking and
  its answer share one limit, to plan briefly before a long answer and to
  write artifacts compactly. Each continuation or part sends the conversation
  again, so a reply that needs one costs more input; a reply that fits costs
  what it did.

- **A reply that falls short says how to get the rest.** Every message that
  ends a reply without the answer, or with part of it, now says what to do in
  Sovatela, and a button does it where one can. A reply cut off at the length
  limit gets **Continue**; an artifact cut off there gets **Write it
  shorter**, which asks for the whole of it again, written to fit. When GLM
  spends a whole reply thinking and writes nothing, Sovatela asks once more
  with thinking off, which is what gets an answer; that answer is marked like
  a Quick answer. If that also comes back empty, the message says to ask for
  less in one message. Provider refusals (a rate limit, an outage, billing, a
  model that is gone) are worded as what to do, with what the provider said
  kept after it, and so are a picture provider's. The research path's
  fallback after an empty reply had half the length limit of the reply
  before it, so it ran out the same way; it now has the full limit. Found by
  the owner on 1.10.9, where a large artifact twice ended in "I ran into
  trouble writing up the answer — please try asking again." Not yet in the
  iPhone and iPad app.

- **The document reader is confined on Linux too.** On macOS and Windows the
  helper that reads documents has run in an operating-system sandbox since
  1.10.0; on Linux it had only its memory and time limits. Now it confines
  itself with Landlock before reading the document: it can open no file or
  folder, and a system-call filter stops it creating a network socket of any
  kind. It keeps none of Sovatela's environment and cannot gain privileges. On
  a Linux kernel without Landlock (before 5.13, or with it switched off) the
  document is refused rather than read unconfined. Not yet run on a Linux
  machine.

- **Scanned PDFs read on Linux, where Tesseract is installed.** Linux has no
  text recogniser of its own, so a scan was refused there. Where the
  system's Tesseract is installed (the `tesseract-ocr` package), the
  document reader now starts it from inside its own confinement, which for a
  PDF also lets it read and run Tesseract, the system's libraries and the
  language data, and nothing else. Pages are read in your locale's language
  and English, among those installed. Where Tesseract is missing, the
  message says how to install it. Reading a scan stops after 80 seconds and
  keeps the pages already read. Not yet run on a Linux machine.

- **Artifacts kept off the network on Windows and Linux too, and the block
  checked at every start.** Until now only macOS stopped an artifact's
  `<link rel="preconnect">` from opening a connection to a host it names.
  Linux now gets the same WebKit rule list, through WebKitGTK's content
  filters. Windows starts its web view with every connection sent to a proxy
  that cannot be reached and every name lookup refused but the app's own, so
  the window, which loads nothing from the internet itself, cannot reach it
  at all. On every platform Sovatela then listens on a random local port and
  has the window try to reach it; if anything arrives, artifacts are switched
  off and the panel says why, and they do not run until the check has
  passed. Neither new block has been checked on an installed build yet, so
  until it has, run artifacts on Windows and Linux only from chats you trust.

- **A model Sovatela runs itself, sandboxed** (Macs with Apple silicon).
  *Settings → Chat model* has a third choice beside GLM on Scaleway and an
  engine you run yourself: Sovatela downloads llama.cpp's `llama-server`
  (b13604, from GitHub) and a model from its catalogue (from Hugging Face;
  see the next entry), preselects one that suits the computer's memory, and keeps each
  download only if it matches the checksum written into Sovatela; the model
  addresses are pinned to a revision, so the file behind them cannot change,
  and a redirect anywhere but Hugging Face's and GitHub's own hosts is
  refused. A stopped download continues where it left off, and a download
  that would leave less than 1 GB free is refused up front. Models can be
  kept in another folder, such as an external drive. The engine starts with
  the first message, in a macOS sandbox written for that start: it may read
  its own folder and the one model file, write one scratch folder, and
  accept connections on one port of 127.0.0.1, and nothing else, so it can
  neither reach the internet, read your files nor start programs. Each start
  gets a fresh random key, passed in a file rather than on the command line,
  so no other program on the computer can use the engine. It gets none of
  Sovatela's environment, gives its memory back after five idle minutes,
  stops when Sovatela quits or chat is switched elsewhere, and one left
  behind by a crash is stopped on the next start (after checking the process
  really is the engine). Windows and Intel Macs don't offer it: there is no
  build to download for Intel Macs, and no sandbox for it yet on Windows, and
  the engine is not run unconfined instead. Linux: see the next entry.

- **The model Sovatela runs, on Linux too** (64-bit Intel or AMD, kernel 6.7
  or later). Sovatela downloads the same llama.cpp release's Linux build,
  checked the same way, and starts it confined by Landlock and a system-call
  filter it applies itself before the engine's first instruction: the engine
  may read its own folder, the system libraries and the one model file, write
  one scratch folder and accept connections on one port, and nothing else; it
  can make no outgoing connection and no UDP or other socket. Landlock can
  control network connections only from kernel 6.7, so on older kernels the
  engine is not offered. Not yet run on a Linux machine.

- **Pictures on this computer.** Two models that read pictures join the
  catalogue: **Ministral 3 3B** (Mistral), now the model offered first, and
  **Qwen3-VL 4B** (Qwen), both Apache 2.0, each with the picture reader its
  maker publishes, pinned and checked like the model and the one more file
  the sandbox allows. In a test on an M3 Mac with 8 GB, Ministral 3 3B
  answered 4 of 5 picture questions (it added the VAT to a receipt's total a
  second time), used tools correctly in 7 of 8 cases and answered in 3–6
  seconds; Qwen3-VL 4B answered all 5 but used tools correctly in 5 of 8 and
  took up to 30 seconds. The choice stays the user's; the Qwen3 text models
  remain. An engine you run yourself gets pictures when *This model can read
  pictures* is ticked. New, off by default: *Read pictures on this computer*
  has a picture model Sovatela runs read each picture in a chat with GLM on
  Scaleway, or with a text-only engine you run, and passes on what it read as
  text, so the picture itself never leaves the computer; off, GLM chats send
  pictures to Mistral on Scaleway as before. Chat on this computer now sends
  a single system message first, because Ministral 3's template refuses any
  other (it also refused the wrap-up instruction after tool results, which
  now joins that message, as it already did for Mistral on Scaleway).

- **Finding an engine you run yourself.** *Find an engine on this computer*
  asks the addresses llama.cpp, LM Studio, Jan and Ollama use out of the box
  (all on 127.0.0.1, with no key) what models they offer, and fills in the
  address; *Show models* asks the engine at the address typed, with its key,
  and offers its models as a list instead of a name to type.

- **Ask before each search and page read.** A new option under *Web
  search* shows each search, with who receives it, and each page address in
  a native dialog before it leaves the computer, so web content in the
  window cannot answer it. A declined search or page read is not sent, and
  the model is told not to try it again. With the option on, a page that
  redirects to another site is not followed without a new question. Off by
  default.

- **Search the workspace folder.** The assistant can search the text of every
  file in the workspace folder, PDFs and Office documents included, and gets
  the matching passages with their file names (`search_workspace`). On a Mac
  it asks Spotlight, the Mac's own index, held to the folder, so Sovatela
  keeps no index of its own and nothing leaves the computer. Spotlight's
  index can be missing or behind without saying so (on a nearly full disk it
  stops adding files), so a walk of the folder runs beside it, matching file
  names and plain-text files, and when Spotlight finds nothing the walk opens
  the newest documents itself. The answer says how it searched. A search
  counts as reading the files: web access closes for the rest of the turn.
  On Windows it asks Windows Search, and on Linux Baloo or Tracker where one
  is installed, the same way; not yet tried on either system, and where the
  index doesn't answer, the walk searches.

- **Chat with a model on your own computer.** *Settings → Chat model* now
  offers *A model on this computer* beside GLM on Scaleway: an
  OpenAI-compatible engine you run yourself, such as llama.cpp's
  `llama-server`, at an address on this computer (`localhost` or
  `127.0.0.1`; an address elsewhere is refused). The conversation then goes
  only there, and so does everything else that reads it: the summaries that
  condense a long chat, a shortened search query and the memory suggestions.
  What still leaves the computer is said in Settings. With web search on,
  search terms go to the search provider and pages are read from the
  internet. A picture in a message is refused with a reason, rather than
  sent to Scaleway's vision model as it would be with GLM. The key, if the
  engine has one, is kept in the credential store and sent only to the
  address it was saved for. Replies are labelled with the model and *this
  computer*, the connection dot asks that engine, and nothing is booked in
  *Usage*, because nothing is billed. Long chats are condensed sooner (from
  about 8,000 tokens rather than 24,000), because such a model holds much
  less. When search is forced, the first round offers the search tool alone
  and requires a call: llama.cpp does not hold a model to a named tool, and
  a 4B model without thinking then called nothing and repeated itself.
  *Quick answers* turns the model's thinking off the way such engines
  understand (`chat_template_kwargs`). Tried on an M3 Mac with 8 GB, with
  Qwen3 4B in a sandboxed llama.cpp: it answers and uses the tools, but is
  far less capable than GLM, and takes 15–45 seconds a step while thinking.
  The prompt suite (`qa/prompt-suite`) can now be run against such a model
  (`QA_LOCAL_CHAT_URL`, `QA_LOCAL_CHAT_MODEL`), so it can be compared with
  GLM like for like.

- **Pictures made on your own computer.** A picture engine running on the
  computer itself, such as stable-diffusion.cpp with FLUX.2 [klein] 4B,
  takes minutes rather than seconds, and Sovatela gave up on every endpoint
  after two minutes. When the custom endpoint's address is on this computer
  (`localhost` or `127.0.0.1`), Sovatela now waits up to 10 minutes, and
  *Stop* ends the wait (it could not stop a custom endpoint before). Such an
  endpoint also gets a *Picture size* choice, with a default that suits the
  computer: 768 × 768 from 8 GB of memory, 1024 × 1024 from 24 GB, and
  512 × 512 below 8 GB or if the memory can't be read. Settings says why, and
  that 1024 × 1024 is there for sharper pictures at the cost of a longer
  wait. Measured on an M3 Mac with 8 GB: about a minute at 512 × 512, 75
  seconds at 768 × 768 and 3 minutes at 1024 × 1024. Sovatela reads the
  amount of memory on the computer only to make this suggestion, and sends
  it nowhere. Endpoints elsewhere are unchanged: two minutes, 1024 × 1024.

- **Dependencies.** `pin-project-lite` 0.2.19 replaces 0.2.17, which was
  withdrawn from crates.io. Vite 6.4.6, a build tool, fixes an advisory about
  a development server exposed to the network; Sovatela's listens only on
  this computer and is not part of the app. `jsdom` 27, used only by the
  tests, brings `parse5` 8.1.1, which fixes a denial of service. The licence
  notes now name what Sovatela downloads when asked (llama.cpp and the
  models) and the system Tesseract it uses on Linux, none of which it ships.

## 1.10.9 — 2026-12-08 (tagged, not published)

Tagged, built and checked on an installed Mac build (all but the IONOS and
Regolo set-ups), then held: chat on your own computer, workspace search and
the other changes listed under 1.11.0 had been merged since, and the owner
chose to publish everything together as 1.11.0. Its draft release was never
published.

- **Regolo: European pictures for everyone.** IONOS sells only to
  businesses, so private people had no European picture provider once
  OVHcloud retires SDXL. Regolo, run by the Italian hosting company Seeweb,
  runs Qwen-Image (Alibaba's open model, strong at lettering) in European
  data centres, says it keeps no prompts or pictures, and sells to private
  people, with a free trial. It is now the first choice listed on the Mac and the
  iPhone and iPad (then IONOS, Black Forest Labs and the others), with step-by-step sign-up and a key limited to
  Qwen-Image, at about €0.016 a picture. IONOS's note now points people
  without a company to Regolo rather than Black Forest Labs. Tried with a
  real key through the custom endpoint before it was built in.

- **IONOS says up front that it is for businesses.** Setting up an IONOS Cloud
  account asks for a company name and its tax identification number, which
  the setup steps only said halfway through, and only as "a company name".
  The IONOS choice now says *businesses only* on the Mac and the iPhone and
  iPad, the steps name the tax number, and people without a company are
  pointed to Regolo.

- **Sovatela can make a pictures-only IONOS token.** The token IONOS's steps
  produce belongs to the account's owner and can manage everything in the
  account, including servers that cost money. *Settings → Image generation →
  IONOS → Safer: a token that can only make pictures* now does what IONOS
  recommends, with your consent at each step: it makes a group allowed only
  to use the AI Model Hub, a user in that group (with an email address you
  type and a long random password Sovatela uses once and forgets), and a
  token for that user, valid a year. It keeps the new token only once it
  reaches the AI Model Hub, deletes what it made if a step fails, and then
  offers to delete the old token. IONOS has no Scaleway-style application
  keys, which is why a user is needed. Where an account requires two-factor
  sign-in for every user, IONOS can't issue the new user's token this way,
  and Sovatela says so; the steps by hand are still there. On the iPhone and
  iPad it works from the saved token. Written from IONOS's API reference and
  tested against a fake IONOS; not yet run against a real account.

- **Replies are easier to read.** On the Mac, messages are set at 16 pixels
  rather than 14 (at the default text size), with more space between lines
  and between paragraphs, headings that stand apart from the text before
  them, room between list items, and tables ruled by row rather than boxed.
  On the iPhone and iPad a reply now shows tables as tables (they arrived as
  rows of `|` characters), quotes with a bar instead of `>`, dividers as
  lines, and list items that hang from their bullet or number, so a wrapped
  line stays under its text.

- **IONOS: pictures made in Germany.** OVHcloud retires SDXL, the
  model Sovatela recommended for pictures, on 10 February 2027, and its
  catalog has no successor. IONOS, a German company, runs FLUX.2 [klein] 4B
  (Black Forest Labs' open model, Apache 2.0) on its own hardware in Germany.
  IONOS says prompts and pictures are handled only there, are never logged or
  used for training, and pass through no sub-processors. It costs about
  €0.013 a picture. *Settings → Image generation* lists IONOS, with the
  steps to sign up, unlock the account and generate a token, and how to make a
  token that can only use the AI Model Hub. IONOS Cloud is sold to businesses,
  and the sign-up asks for a company name. Black Forest Labs stays the
  higher-quality choice. OVHcloud still works until 10 February 2027, and
  anyone who chose it keeps it until they switch. On the iPhone and iPad the
  same choice and steps are in Settings and in the setup card.

- **Prices checked on 2026-12-06.** Qwant's Staan now costs €0.002 a search,
  with 2,000 free a month (it was €0.001, with 1,000 free). OVHcloud's catalog
  lists SDXL as free, and says it will retire SDXL on 10 February 2027, so
  OVHcloud pictures are now estimated at nothing. Linkup's $20 of free credit
  a month is for accounts made with a work email address. The dollar rate is
  0.926 (the ECB's rate for 4 December). Scaleway's and Black Forest Labs'
  prices are unchanged. Past usage keeps the prices it was recorded at.

- **An artifact cut off with its reply says why.** When a reply ended inside
  an artifact (the length limit, an error, a stop), the chat showed "Building…"
  for good, and the app's closing line was hidden in the unfinished code. Now
  "Building…" shows only while that reply is arriving; afterwards the chip
  says the artifact is unfinished and not run, gives the reason, and the code
  written so far can be opened as text.

- **Sovatela can make the key for the AI models only.** Under *Settings →
  Scaleway API key*, paste the key you have and type its Access Key ID.
  Sovatela then makes three things in your Scaleway Organization: an
  application, a policy giving it only `GenerativeApisModelAccess`, and a key
  for it (and a second key for the terminal, if you want). The application
  and policy are named for the computer and the time, for example "Sovatela
  Mac 2026-12-06 0941 UTC", because Scaleway refuses a second one with a name
  already in the Organization. If a step fails, the message says which one.
  The key it makes expires after a year, as the key steps advise for a key
  made by hand, so a copy of it stops working by itself.
  - It asks in a native dialog before making anything.
  - It keeps the new key only once it reaches the models.
  - It asks again before deleting the key you pasted, and checks afterwards
    that the pasted key no longer works.
  - A failure part-way deletes what was made, or names what couldn't be.
  - The pasted key is never stored.
- **"GLM-5.3", written out.** The window title, header, composer, Guide,
  welcome screens and docs name the model with its version again, as
  intended for 1.10.8. The name comes from one constant that a test ties to
  the model the app requests, so it cannot drift from it.
- **A crafted JSON file or reply can no longer crash the app.**
  `serde_json`, which reads every chat file and every provider's answer,
  limits how deeply JSON may nest, but a special key got round the limit
  (RUSTSEC-2026-0650). With the version in 1.10.8, 85 KB of such JSON
  overflowed the stack, which closes the app. It could come from a chat file
  someone sent you to import, or from a provider's reply. Nothing is read or
  sent by it. `serde_json` is now 1.0.157, which refuses such JSON. That
  version also fixes RUSTSEC-2026-0649, in a feature Sovatela's code does not
  use.
- `url` 2.5.9 (RUSTSEC-2026-0592) and `cookie` 0.18.3 (RUSTSEC-2026-0594).
  Sovatela does not use the function either advisory is about, so no release
  was exposed. `ws` 8.23.1 (GHSA-37g9-w4hg-h9qr) is used only by the tests
  and is not in the app.
- **`zip` 9.2.2**, from 2.6.1: the library that reads and writes Word,
  Excel, PowerPoint and OpenDocument files. It fixes RUSTSEC-2026-0429 and the
  three advisories the dependency audit had ignored since 1.10.5
  (RUSTSEC-2026-0367 to 0369). All four are about unpacking an archive onto
  disk, which Sovatela never does, so no release was exposed. The audit now
  ignores nothing. A document with a part this build cannot decompress is
  still refused whole, as before; the tests now check that against the new
  version's behaviour, which lists such a part and fails when it is read,
  where 2.6.1 left it out of the list.
- `async-executor` 1.14.1, from 1.14.0, which its authors withdrew from
  crates.io. It is in Linux builds only, through the D-Bus library the link
  opener uses.
- `rustls-webpki` 0.103.16, from 0.103.15, for RUSTSEC-2026-0382 (a
  certificate check that could accept a distrusted intermediate). It is an
  unused entry in `Cargo.lock` and is not compiled into Sovatela, whose HTTPS
  goes through the operating system, so no release was exposed.

- **Three document fixes.** A workbook or document whose parts are named
  from the package root (`/xl/worksheets/…`, which the format allows) lost
  those parts without a word; they are read now. A number format with quoted
  text, such as `"days" 0`, made the column show as dates. And `&` written
  inside a cell (`A &amp; B`) was dropped, so the cell read "A  B".

- **A refused key is no longer called valid.** Scaleway answers 403, not 401,
  for a key it does not recognise: a random string, a revoked key, or the
  access key pasted in place of the secret key. Sovatela read a 403 as "the
  key is valid but lacks permission", which sent people looking in the wrong
  place. A 401 or 403 now gets one message that names the likeliest cause
  first, the access key, and then a revoked key or missing permission.
- DOMPurify, which cleans every reply before it is shown, is updated from
  3.4.16 to 3.5.1. Five advisories against the versions between need a
  setting Sovatela does not use: GHSA-cg2g-xh64-v4q7 needs
  `SAFE_FOR_TEMPLATES` with a DOM output mode, GHSA-qm7q-q8h9-jg8q and
  GHSA-hrxw-jjj6-2g2j need `SAFE_FOR_TEMPLATES`, GHSA-mrv2-3pqr-j5jr needs
  `IN_PLACE`, and GHSA-c6gr-qvv4-5v3f needs the XHTML parser. Sovatela sanitizes a string, with the HTML parser,
  and its one hook only sets a link's title. No release was exposed; it
  is updated so that it does not ship a sanitizer with known advisories.

## 1.10.8 — 2026-10-19

- **GLM-5.3.** Scaleway deprecated GLM-5.2 on 16 October and retires it on
  16 November 2026. Sovatela now asks for GLM-5.3, which has the same context,
  output limit, tools and price, and, like GLM-5.2, reads text only, so images
  still go to the vision model. The pricing table keeps GLM-5.2, so usage
  recorded under it is still priced (#77).
- **"GLM", not a version, in the app's name and text.** The window title,
  header, composer, guide, site and docs say GLM; the guide's model table
  names GLM-5.3 (#77).
- **Terminal access must be set up again before 16 November.** The proxy
  `claude-glm` runs lives outside the app and still asks for GLM-5.2 until
  setup is run again; Settings now says so (#77).
- **The dividers beside the chat can be moved,** by dragging or from the
  keyboard, and the widths are remembered. The chat always keeps at least
  320 px when the window allows (#78).
- Settings no longer suggests a separate terminal key would split the
  Scaleway invoice, and its warnings wrap normally (#77).

## 1.10.7 — 2026-10-18

Fixes for what an independent review of 1.10.6 found before its
announcement, and two problems found since. Nothing here was known to have
been exploited. Terminal access needs action from anyone who uses it; see the
release notes.

- **Terminal access hands over one key, not all of them.** On macOS the
  `claude-glm` launcher read the whole credential item with `security`, and
  our documents said to answer the prompt with Always Allow, which let any
  program read every stored key. The launcher now asks Sovatela for the
  terminal key alone, so `security` needs no grant. Settings recognises an
  older launcher and says to run setup again. Any program running as you can
  still ask Sovatela for that one key, which is why a key for the AI models
  only is now the advice for terminal access (#67, #71). Found by the review
  (T1).
- **A web page can no longer crash the app.** A page nested tens of
  thousands of levels deep overflowed the page reader's stack. Such a page is
  refused before it is converted, converting runs where the time limit and
  Stop can abandon it, and Stop ends a page read straight away (#64; R1, R2).
- **Workspace writes stay away from what starts at login.** Your home
  folder, a folder containing it, and the top of a disk are no longer
  accepted as the workspace; a folder chosen before is not used, and Settings
  says why. Login items, start-up folders and shell start-up files are
  refused anywhere in a workspace; on Windows a runnable file is not replaced;
  the approval says how many lines it does not show (#66; W1, W2).
- **Artifacts are kept off the network on macOS.** A preconnect in an
  artifact made the app open a connection to any host it named. The macOS
  window now refuses every network address, and artifacts do not run if that
  cannot be put in place. Elsewhere the link hints are stripped, which can be
  got past (#68; A1).
- **A reply that cannot be formatted is shown as plain text**, instead of
  leaving the previous chat's reply on screen (#63; R3).
- **Searching and deleting chats no longer fetch ones that are only in
  iCloud**; the search says how many it could not look inside (#65; F3b).
- **A chat with an image no longer fails mid-research.** Its replies come
  from the vision model, which refused the "start concluding" instruction
  placed after a tool result (#72). Found by the owner.
- Smaller: a link's real destination shows on hover, and a link whose text
  names another host asks first; settings that cannot be read say so; a
  not-JSON import says what to choose; IPv4-translated addresses count as
  private; the Linux package has a description (#69; L1, I4, U2, I1, H-b).
- **Documents.** The privacy policy, security page, README and FAQ said
  artifacts had no network access, and several cloud-folder and workspace
  claims overstated 1.10.6; corrected on the site on 2026-10-18, ahead of
  this release (#62). The Quick Start now says what a key made for *Myself*
  can do, and how to make one for the AI models only (#70, #71). Three
  places said a terminal key from its own Project splits the Scaleway
  invoice; it does not, and they are corrected.

## 1.10.6 — 2026-10-17

The first published release with the fixes from an independent review of
1.10.4, which are listed under 1.10.5 below, and one more found while checking
them.

- A refusal is shown, not only spoken. A chat file the importer refused, an
  export that failed, a chat that could not be opened or deleted, and a
  failed link, image save, copy or stop now put the reason in a bar at the
  top of the chat window, which stays until dismissed. Import and export failures had gone only to
  the screen-reader announcer and the rest only to the developer console, so
  for most people the click seemed to do nothing. A project that could not be
  saved or deleted says so in its panel, with the edits still there; a
  document preview or artifact that could not be shown says why in its
  place; and in Settings, the update-check switch, memories, *Show folder*
  and *Reset tally* report a failure beside the control. Found by the
  installed-build check of the 1.10.5 draft. *Corrected 2026-10-18:* this
  entry gave a chat whose file iCloud has moved off the Mac as one whose
  delete now reports its reason. Deleting such a chat reads its file first,
  which waits for the download instead of refusing (independent review of
  1.10.6).

## 1.10.5 — 2026-10-17 (tagged, not published)

Fixes for what an independent review of 1.10.4 found before its announcement.
Nothing here was known to have been exploited.

Tagged and built, then held: checking the installed draft found that a
refused import showed nothing on screen (the first entry under 1.10.6). The
draft was deleted and the tag `v1.10.5` left in place, so its attestations
still name the commit they were made for. These changes first reach users in
1.10.6.

- An imported chat can no longer make the window do unbounded work. The
  import check did not look at a reply's research steps, and the window drew
  whatever was there, so a tiny crafted file could claim a billion steps. The
  importer refuses steps that are not a short list of short lines, and the
  window draws only a real list, capped. Found by an independent review of
  1.10.4.
- A history folder in iCloud Drive, or another cloud service, is now covered
  by the cloud-placeholder check when saving, moving the folder, sorting its
  files and deleting all data. Saving, moving the
  folder, deciding which files in it are the app's, and deleting all data read
  history files directly, so an evicted file could leave saving waiting.
  Moving the folder or deleting all data now refuses before changing anything,
  and names the files to download first. *Corrected:* 1.10.4's notes said a
  history folder in iCloud Drive was covered; those four reads were not.
  Found by the same review. *Corrected 2026-10-18:* this entry said
  "everywhere it is read". Searching chats and deleting one still read
  without the check (independent review of 1.10.6).
- The privacy policy names every place data goes. It listed three
  destinations besides the AI providers and missed two: the address an image
  provider returns for collecting a finished picture, and your cloud service
  when you agree to download a file from it. It also said image providers
  receive prompts, where reference images you attach go too, and now says
  that every request carries your IP address. Published on the site on
  2026-10-17, ahead of this release. Found by the same review.
- Corrected, from the same review: the security page said the key check runs
  once at launch and is the only automatic call (it runs whenever the chat
  view opens, and is the only one *by default*), and that keys are used only
  in the Rust backend (the optional terminal integration's launcher uses the
  Scaleway key too). Four code comments described behaviour the code no
  longer has: Windows document confinement, why an artifact cannot reach the
  app, a proxy probe that was removed, and a shared client that no longer
  follows redirects.
- The dependency audit ignores three advisories against `zip`
  (RUSTSEC-2026-0367 to 0369), the project's first exception. All three are
  about unpacking an archive onto disk, which Sovatela never does; a test
  fails if it ever starts. Upgrading to `zip` 9, which fixes them, waits until
  that version has been out two weeks.

## 1.10.4 — 2026-10-16

The rest of what an independent review of 1.10.2 found, and files that a cloud
service has moved off the Mac. Nothing here was known to have been exploited.

- `zip` is updated from 2.4.2 to 2.6.1 and `chacha20` from 0.10.1 to 0.10.2;
  both versions had been yanked by their publishers. No advisory applied to
  either. Word's 252 bundled templates and the review's fixtures give the same
  results with the update, and its documents open in Word as before.
- A quotation in a generated Word document is a quotation. Markdown's
  `> quoted text` came out as that text with the `>` in front, which reads as
  a fault in a finished document. It now uses the template's own *Quote*
  style when it has one, the built-in style when there is no template, and an
  indented paragraph ruled down its left edge otherwise. In a deck it is the
  quoted words, without the marker; the preview shows it as the file will.
- Workspace writes are refused, before you are asked, when the file name
  contains characters that disguise it (a right-to-left override, for
  example), when the file is in a hidden folder such as `.git` or `.vscode`,
  or when it would replace a file that can be run. The question now shows how
  the content begins. Found by an independent review of 1.10.2.
- The page reader treats a few more IPv6 forms as private (site-local, 6to4,
  Teredo, documentation and local-use NAT64), and stops a page after 45
  seconds in all; only each read had a limit, so a page trickling bytes could
  hold a turn open for minutes. Found by the same review.
- A link is opened exactly as it was checked. The address was checked after
  parsing and opened as typed, and the two can differ on tabs, newlines and
  backslashes. No way to exploit it was found. Found by the same review.
- `scripts/verify-release.sh` checks what its headings say. It accepted an
  attestation from any workflow in the repository, at any branch or tag, and
  now names the release workflow, the tag and the commit. A file the signed
  list names may no longer be missing, and a file on the release that the list
  does not cover, such as an added installer, fails the check; before, both
  passed. `SOVATELA_RELEASE_DIR` verifies files already downloaded. Found by an
  independent review of 1.10.2.
- The third-party manifest inside every installer lists what a release
  compiles: 487 Rust crates rather than 609. It listed every crate the
  lockfile could resolve, optional ones nothing turns on included, which is
  how rustls came to be named in the records as the app's TLS library though
  it is not compiled in. It is now generated from Cargo's own view of each
  release target's build. Found by an independent review of 1.10.2.
- The macOS app is signed in a job that compiles nothing. The release used to
  compile and sign in one job, so every dependency's install and build
  scripts ran beside the Apple certificate, and a dependency compromised
  upstream could have taken the signing identity. Now the app is compiled
  with no secrets in reach, and the signing job runs only the Tauri CLI,
  installed alone from its own lockfile, on that binary. Found by an
  independent review of 1.10.2.
- `qa/artifact-ipc/` builds a chat to import whose artifact tries every route
  to the app's internal bridge and reports each one, with a local listener as
  proof. It is the release check the same review asked for: whether code in
  an artifact can reach the app was last tested in a running app for 1.6.0.
- A template's other parts are examined, not only its fields. Its settings
  are no longer copied: they rode into every document built from it, holding
  whatever the template put there (an attached template, mail merge, update
  fields on opening, read-only protection), though Word never read them,
  because nothing in the document pointed at them. A link inside the
  template that does not lead to a part of the file, such as one to a web
  address that was not marked as external, refuses it, and so does a picture
  named by address in older-style drawing markup. Found by an independent
  review of 1.10.2; Word fetched nothing for the cases tried, but nothing in
  Sovatela was what stopped it.
- A mail-merge template with a field nested right after a quote, as in
  `IF … "{ MERGEFIELD Title }"`, is accepted. 1.10.2's field check refused it
  while protecting nothing more; it now checks that the outer field's type is
  settled instead. Found by the same review.
- Four of Word's own bundled templates (Newsprint, Thatch, Perspective, and
  the Traditional Chinese "Headers") are accepted. Their main part starts with
  a byte-order mark, which made the page setup Sovatela copies come out cut
  off, and the template was refused as malformed. Three were also refused for
  the link to the template they were attached to, which now stays behind
  with the settings. All 252 templates bundled with Word are now accepted.
- Replies are filtered against the allowlist of tags and attributes that
  SECURITY.md has long described. A setting beside it had been replacing that
  list with the sanitiser's full HTML set, so markup such as `<dialog open>`,
  `popover`, `<details>`, `<font>`, autoplaying `<video>`, `tabindex` and
  `download` got through; a reply could place a dialog over the conversation.
  Nothing could run and nothing was fetched. Links are now limited to `http`
  and `https`, the only kinds the app opens. Found by an independent review of
  1.10.2.
- A saved chat's images are read only by the names the app gives them, for
  that chat. The check refused `/`, `\` and `..`, which on Windows left names
  like `C:secret.txt`: those are relative to a drive, and could have read a
  file from outside the image folder into an imported chat. Suspected, not
  reproduced. Found by the same review.
- A file you choose whose contents are in the cloud can be downloaded on the
  spot. When you choose an attachment, a template or a chat to import, and
  its contents are not on the Mac, Sovatela asks, naming the file, whether to
  download it. If you agree, macOS fetches it while a notice says so, with
  Cancel, and Sovatela gives up after two minutes, saying why
  the download may not finish (a full disk, or a folder no longer connected
  to the service). Nothing is fetched without that answer, and the request
  is listed in SECURITY.md with everything else the app contacts.
- The paperclip and a project's *Add files* now open their picker in
  Sovatela itself rather than in the window, as every other picker in the app
  already did. The window's own picker hands over a file's contents but never
  says where it is, so the app could not offer the download above. The
  window still never names a path.
- A file whose contents a cloud service has moved off the Mac no longer
  leaves the app waiting. This covers iCloud Drive, and Dropbox, OneDrive or Google Drive
  through macOS's File Provider. Reading such a file blocks until macOS
  fetches it, and when the fetch never came, choosing it as a template, or
  importing it as a chat, left Settings or the import waiting with no message
  and no way out short of quitting. Since 1.6.0. A file you choose is now
  offered for download, as above. A history or workspace folder in iCloud
  Drive is covered as well:
  - an evicted chat is left out of the sidebar until it is downloaded;
  - an evicted image in a chat shows as missing;
  - the assistant is told an evicted workspace file cannot be read yet.

  For those, Sovatela never starts a download, because nobody asked for one.

  A file dropped onto the window is still read by the window, which cannot
  see whether a file is in the cloud. Dropping an evicted file did nothing at
  all. Now a file that hasn't finished reading after 15 seconds is given up
  on, with a message that names cloud storage as the likely reason and says
  how to download the file.

## 1.10.3 — 2026-10-16

Fixes for what an independent review of 1.10.2 found before its public
announcement, and a Download button that had not worked since 1.6.0.

- 1.10.2's fix for GHSA-xj29-h3wq-6h2w was incomplete. Word treats every
  character between a field's start and its separator as the instruction,
  ordinary text included, but the check read only the part marked as
  instruction text — so a fetching field written as ordinary text there still
  passed, and stayed in every document built from the template. An
  instruction beginning with `""` was skipped rather than judged. Both are now
  refused. Found by an independent review of 1.10.2 before its announcement;
  no exploitation is known. Word's 252 bundled templates get the same
  verdicts as with 1.10.2: 248 accepted and 4 refused, the four for a fault
  in reading their page setup that is fixed after 1.10.3. *Corrected: this
  said they "pass as before", which read as all of them.*
- Corrected: 1.10.2's records called rustls "the TLS library behind every
  HTTPS connection". It is not compiled into Sovatela at all; HTTPS goes
  through the operating system's TLS (Security.framework on macOS, SChannel on
  Windows, OpenSSL on Linux). rustls appears only as an unused optional entry
  in `Cargo.lock`, which is what the dependency audit flagged.
- rustls in `Cargo.lock` is updated to 0.23.46 for four advisories published
  on 2026-10-14 (RUSTSEC-2026-0346 to 0349), so the dependency audit passes.
  As above, it is not compiled into Sovatela, which was not exposed.
- The Download button under a generated image works again. From 1.6.0 on it
  hung the app with no dialog and no error: the save waited on the main
  thread for a dialog that only the main thread could show. Download Image
  in the right-click menu still does nothing — WebKit offers the item but
  gives the app no way to receive it — so a right-click on a generated image
  now says to use the button.
- The key that signs `SHA256SUMS.txt` is new, and only the approved release
  job can use it. The previous key was a repository secret, readable by any
  workflow in the public repository without approval; it could not be moved,
  so it was replaced. 1.7.0 to 1.10.2 verify against the earlier key, kept as
  `minisign-1.7.0-to-1.10.2.pub`; `scripts/verify-release.sh` picks the key
  by version, and no longer takes a `minisign.pub` from the download folder.

## 1.10.2 — 2026-10-08

Fixes for what an independent re-review of 1.10.1 found before its public
announcement.

- A document template can no longer hide a field that fetches a web address.
  Templates were already refused for carrying one, but the check could be
  misled — most simply by a second, unrelated attribute placed in front of
  the real instruction — and then every document built from the template kept
  the field. When a recipient updated the fields in Word, it fetched the
  address, telling whoever controls it that the document was opened. Present
  since templates arrived in 1.6.0; no exploitation is known. Advisory
  GHSA-xj29-h3wq-6h2w. A template is now refused if its fields are written in
  any way Word does not write them itself.
- rustls is updated to 0.23.45, which fixes RUSTSEC-2026-0285: 0.23.41
  accepted some TLS 1.3 handshake messages it should have rejected. (This
  entry first called it the TLS library behind every HTTPS connection; it is
  not compiled into Sovatela — see Unreleased.)
- DOMPurify, which cleans every reply before it is shown, is updated from
  3.4.14 to 3.4.16. Two advisories against 3.4.14 (GHSA-p98j-92pf-mc4p,
  GHSA-6688-9rhm-gjv2) affect only its in-place mode, which Sovatela does not
  use, so this release was not exposed; it is updated so that it does not ship
  a sanitizer with known advisories.
- The README's release procedure described builds drafted in a private
  repository. Installers have been built in the public one since 1.7.0.

## 1.10.1 — 2026-09-27

Fixes for three problems an independent review of 1.10.0 found before its
public announcement.

- A Black Forest Labs API key is no longer sent onward if BFL's endpoint
  answers with a redirect. Provider requests now follow no redirects at all.
  Present since 1.0.0; no exploitation is known. Advisory
  GHSA-h696-pjhx-m886. Rotate your BFL key if you want to rule out exposure.
- Web and image fetches no longer go through a configured proxy, which
  resolved the address again itself and so bypassed the check that keeps
  those fetches off private networks.
- Custom document templates are now vetted and built inside the document
  sandbox. In 1.10.0 they were parsed in the app's own process.
- The download page, security page and README no longer describe mixed-PDF
  scans as unread, or a remote plain-http image endpoint as accepted; both
  were out of date.

## 1.10.0 — 2026-09-26

- Read documents inside a sandbox on macOS. The helper that reads PDFs and
  Word, OpenDocument, PowerPoint and Excel files installs a Seatbelt policy
  before it reads a byte of the document. It has no network, cannot start other
  programs, and cannot read your files: it may read the system's frameworks,
  fonts and language data, and write only to a private scratch directory. The
  system text recogniser's own services run outside it.
- Read documents inside a sandbox on Windows. The helper that reads PDFs and
  Word, OpenDocument, PowerPoint and Excel files now runs in an AppContainer
  with no capabilities. In testing it was refused files outside its own
  scratch directory and the network; like any regular AppContainer it keeps
  some system files, registry keys and COM objects.
- Neither sandbox isolates one document from the next: each protects the rest
  of the machine from a hostile document. Limits are in `SECURITY.md`.
- On both, a document is refused with "the document reader could not start
  safely" if the sandbox cannot be entered, rather than read without it.
  Linux keeps its resource limits and has no sandbox.

## 1.9.0 — 2026-09-13

- Read the scanned pages of a mixed PDF. A typed cover sheet in front of a
  scan no longer stops the scan being read: pages with no digital text are
  now read from their own pictures, named as such in the warning, in the body
  and on the attachment badge. Recognised text carries the recogniser's
  caveat, because it can be wrong in ways the file's own text cannot.
- Copy inherited `/Resources` onto pages that lack their own before looking
  for images, so a page whose resources live on the `Pages` node is no longer
  invisible to image discovery.
- This is not complete mixed-PDF extraction. Content painted through a
  pattern, a soft mask or a glyph program is not an extractable image and is
  still not read, and fax-compressed scans still cannot be decoded — both now
  say which, instead of reporting a possibly blank page.

## 1.8.9 — 2026-09-13

- Detect scanned content reached indirectly: Type 3 glyph programs, fonts
  selected through the graphics state rather than `Tf`, glyphs nested inside
  other glyphs, tiling patterns used to fill text, and soft-mask groups.
  A page whose only picture arrives by one of those routes now warns.
- Treat a page as unread when extraction yields nothing a reader can use.
  Control characters, U+FFFD, Private Use codepoints and format characters
  such as zero-width spaces, soft hyphens, word joiners and variation
  selectors no longer count as digital text. Meaningful text is preserved.
- The mixed-PDF badge is a button that opens its explanation and names the
  pages it knows about; the chip wraps so the explanation is readable.
- The release wording guard reads documents through an HTML parser and
  Unicode properties instead of a hand-written entity list.
- Correct the network-verification instruction: capturing traffic shows more
  than the providers you configured, and the endpoint table says what.
- Publish `docs/ACCESSIBILITY.md`, so the public tree can build its own site.

## 1.8.8 — 2026-09-11

- Detect partial digital PDF extraction page by page. Preserve digital text,
  number pages with no readable digital text, and show a persistent warning
  when images, forms, graphics or annotations may be omitted. Mixed PDFs do
  not gain OCR support; pure scans retain the existing OCR fallback.
- State that page fetching can contact public websites worldwide with any
  search provider, independently of the provider's own location.
- Correct Windows-signing wording in FAQ and troubleshooting and extend the
  guard to all tracked Markdown and HTML documentation.
- Update launch wording for model provenance, provider data paths, usage costs
  and the mixed-PDF warning.

## 1.8.7 — 2026-09-10

### Fixed

- An OCR refusal now discloses when only the first 20 pages of a longer scan
  were attempted. Consecutive pages with the same failure are grouped into a
  numbered range; different reasons remain separate.
- Scans with four failed pages keep all four numbers in the attachment badge.
  Longer lists show the first three numbers and a remaining count, with every
  failed page number in the tooltip and accessible label. This applies before
  sending, in the conversation and after reopening saved history.
- Code fences recognise additional language labels, including `c#` and `f#`,
  and accept a tab between the language and title. Closed and streaming forms
  behave consistently.
- Streaming a prose fence no longer duplicates the text before it. Prose labels
  such as `markdown`, `md` and `quote`, and unknown labels, remain in the reply.

### Verification and wording

- Added production-helper checks for 21 unreadable pages, exactly 20 unreadable
  pages and two differently failed pages. Native OCR checks run on macOS and
  Windows; Linux continues to disclose that it has no OCR engine.
- Clarified the 1.8.6 page-accounting and fence claims below. Its public CI ran
  616 frontend tests; 604 was the public 1.8.5 count. The 1.8.7 counts and release
  evidence are recorded in `docs/release/QA-1.8.7.md`.

## 1.8.6 — 2026-09-10

> **Clarification added in 1.8.7.** The page reasons below cover the pages OCR
> attempts, up to 20. In 1.8.6 an all-failed refusal did not disclose that cap,
> and badges replaced more than three failed page numbers with a count. The
> quotation fix applies to prose and unrecognised fence labels; recognised code
> and document formats still open the artifact panel. The public 1.8.6 frontend
> count is 616; references to 604 below concern the previous 1.8.5 tag.

*1.8.5 fixed one way a scanned page could vanish and described the fix as
though it covered all of them. An external review asked to judge whether the
release could be announced said no, and showed which paths were still open and
which sentences did not survive checking. This closes the first and corrects
the second.*

*No security fix. 1.8.5 is not withdrawn.*

### Fixed

- **A page the recogniser fails on no longer takes the rest of the document
  with it.** Failures in *decoding* a page were collected and reported; a
  failure inside the text recogniser was not — it abandoned the whole
  extraction and discarded every page already read. A page laid out in two
  columns is such a failure, so one two-column page in an ordinary twenty-page
  report threw away the nineteen that had been read. They are kept now, and the
  page that failed is named alongside them.
- **When nothing at all can be read, attempted pages carry their reasons.**
  The refusal reported the first reason it found and dropped the page numbers,
  so a two-page scan that failed twice for different reasons reported one of
  them and accounted for neither page.
- **The attachment chip says which page is missing.** The numbered gap went
  into the text sent to the model and was shown to nobody: a filename, a
  character count and a general OCR badge look the same for a scan read whole
  and one missing a page. The chip reads *"page 2 unreadable"* now, before you
  send — while you can still re-scan it or narrow the question.
- **Prose and unrecognised fence labels keep the quotation in the reply.** The
  previous fix named four labels meaning plain text and treated everything else
  as code, so a passage marked `markdown`, `md` or `quote` still went behind a
  chip offering to "run" it. A fenced block now becomes an artifact only if the
  panel can show it or it is a recognised programming language; anything else
  stays in the message. An unfamiliar label fails towards being readable.

### Corrected

*Claims that did not survive checking. All found by the same review.*

- The 1.8.5 notes said **every page** is accounted for, that a document is never
  refused because one page failed, and that the gap is one **you** can see. All
  three described intent rather than code.
- The download page said Windows and Linux are **"not signed yet"**. They are
  unsigned by choice; signing is not planned. The test written to forbid that
  exact phrase missed it because the sentence wrapped between "signed" and
  "yet" — it reads across line breaks now.
- The download page said *Check for updates* **"only helps if you press it"**.
  An optional check also runs at launch, off until switched on.
- The accessibility statement said it **"does not currently conform fully"** to
  WCAG 2.1 AA. That is the qualified formulation the same page argues against;
  the adverb is gone.
- The announcement draft claimed history lives "in a folder you choose" (a fresh
  install uses the app's own), that the security **reviews** are public (the
  findings and fixes are; the July reports are held back and offered on request),
  that image attachments are extracted locally (their text is; images are sent to
  Scaleway's vision model), and that the security page explains how to verify
  *every* claim (it covers the privacy, network and release-integrity ones).
- **604 frontend tests, not 623.** The larger figure is the private repository's:
  several suites generate one check per document and it holds documents withheld
  from the public mirror. 604 is what the public v1.8.5 tag runs.

### Known, and not fixed here

- A poor scan can still lose a **line** within a page without marking it.
- The conversation list still flashes empty while a refused edit rolls back.
- The Windows real-scan check still has not been run on a real document.

## 1.8.5 — 2026-09-10

*A patch release for one defect in 1.8.4 that people can hit, and three more
found by finally running the walkthrough that 1.8.4 published without.*

*1.8.4 is not withdrawn. It stays installable, its signatures verify as they
always did, and its release notes now carry a notice naming the defect below.*

### Fixed

- **A scan whose pages could not all be read no longer loses the ones that
  failed.** A page that could not be decoded recorded its reason and then had it
  thrown away the moment any *other* page succeeded — so a two-page contract
  whose second page failed came back as a complete-looking one-page document.
  No warning, no gap, nothing to say a page had ever been there. Every page is
  now named, and a page that could not be read says so where its text would have
  been. Someone who can see which page is missing can go and look at it; the
  previous behaviour gave them nothing to look for. Found by an external review,
  reproduced against the published 1.8.4 installer before it was believed.
- **The warning that comes with a scan says what actually goes wrong.** It said
  the text "may contain mistakes", which points at the words you can see. The
  danger is the sentence you cannot: words, figures or whole lines can be
  missing with nothing marking where, and it now says so — and asks that names,
  dates and amounts not be repeated back as certain. That warning also used to
  be a tooltip on something you could not focus, so it reached a mouse and
  nobody else. It has an accessible name now.
- **A time of day no longer breaks document generation.** A prompt containing
  `11:40 pm` failed to build, because the colon was being read as the separator
  in an XML namespace rather than as part of an ordinary sentence.
- **Text quoted from your document stays in the reply.** Quoted passages were
  being classified as code and lifted out of the message into the artifact
  panel, so the answer referred to a quotation you could not see.
- **A refusal is allowed to finish its sentence.** When a file was refused, the
  attachment chip clipped the message with an ellipsis — and the half it cut was
  the half that told you what to do about it.

### Corrected

*Not code. Things the project said about itself that did not survive being
checked, which for a release whose claim is "verifiable" is its own kind of
defect. All seven were found by an external review.*

- `SECURITY.md` said `SHA256SUMS.txt` "is not signed". True when written, false
  for several releases, and contradicted a few paragraphs further down the same
  page by the instructions for verifying the signature.
- `TECHNICAL-SPEC.md` asserted "No keys" in the renderer. A key you type is
  typed into a field in the renderer. What actually holds — and what
  `SECURITY.md` already said correctly — is that no *stored* key is ever handed
  back to it, and no provider request is made from there.
- `PRIVACY.md` said the three non-provider destinations are "each a button you
  press", twenty-five lines after correctly describing the opt-in version check
  that runs at launch.
- `ACCESSIBILITY.md` claimed to be "partially conformant with WCAG 2.1 AA". That
  formulation is for content outside the author's control, not for an author's
  own known gaps. It now says plainly that it does not yet conform, and lists
  both what is met and what is not.
- The 1.8.4 release notes claimed that marking a scan makes the assistant
  "hedge". Nothing here can compel a model to do anything. They also described
  unreadable pages as "refused by name" — behaviour the code did not have, which
  is the defect at the top of this entry.
- A mailing list would make the publisher a **controller** of that data, not a
  processor. The wrong term was used in three places.
- The conversations row in the privacy table implied that a folder you chose is
  the normal case. A fresh install uses the app's own.

### Known, and not fixed here

- **The conversation list flashes empty while a refused edit rolls back.** The
  edit commits first and is undone after, so if the provider refuses — or your
  connection drops — you watch your history vanish and come back. Nothing is
  lost and your text is returned to the composer, but there is no indication it
  is coming back. Removing the flash means staging the edit until the provider
  accepts, which is a design change rather than a patch.
- **OCR can still drop a *line* within a page** without marking it, on a scan
  poor enough. What is fixed above is a whole page going missing. The warning
  covers both, and it remains the whole mitigation.

## 1.8.4 — 2026-09-09

*There is no 1.8.0, 1.8.1, 1.8.2 or 1.8.3. Each was tagged and then withdrawn:
the first when the release was held back for more work; the second when its
build failed at the test gate before anything was produced; the third when an
external review of the frozen source found defects in the code written to fix
the previous round's; the fourth when a new check — one that confirms the
release's own provenance record describes the files being signed — rejected a
release it should have passed. That last one built all six installers, signed
and notarized the macOS one, and then refused itself at the final step, because
the check counted the installers it had just downloaded into its own working
directory as though they were part of the published source.*

*A tag that has been public once is not made to point somewhere else, because
anyone who fetched in that window holds it against a commit that no longer
exists. So all four numbers are burned rather than reused. Everything intended
for them is below.*

### Corrected before release
*Found by review and testing of unreleased code, not reported from a released
version. They are listed because several changed what the app does, and because
a record of only what users noticed is not a record of what happened.*

- **A scan is read down the page rather than across it.** The recogniser does
  not promise to return lines in reading order, and this app was using the order
  they arrived in. On a clean scan that happens to be top to bottom and nothing
  looks wrong; on a poor one it is not, and a contract came back with its
  reference line above the figure it referred to — every word present, in an
  order nobody wrote. Lines are now placed by where they sit on the page. Both
  platforms share that code, which also stopped Windows returning a whole page
  run together as a single line.
- **A page that cannot be read in order is refused rather than guessed at.** Two
  columns, or two pictures where it is not clear which one is the scan, now says
  so by name. Reading columns properly means redrawing the page, which this app
  deliberately does not do, and returning them interleaved is worse than
  refusing.
- **Text read from a picture says so to you, not only to the model.** A scanned
  attachment carries an OCR mark, before you send it and in the saved chat. A
  recogniser can misread a figure or miss a line with nothing to show for it,
  and a filename with a character count looks identical whether a document was
  read or recognised.
- **An edit the provider refuses no longer destroys the reply it replaced.**
  Editing discards what came after a message and asks again; if that request was
  then refused — a bad key, no network, a quota — the conversation had been
  shortened for nothing and the shortening was saved. It is put back now, and
  put back even when you have moved to another chat while it failed, which is
  the case where nothing on screen would have told you.
- **Editing keeps the settings the message was sent with.** A question asked
  with web search forced replayed unforced and was answered from memory instead;
  a picture prompt could reach the chat provider, or a question the image
  provider, depending which buttons happened to be on. Each turn now records how
  it was sent.
- **A document with a part this app cannot open is refused whole.** A Word,
  PowerPoint, Excel or OpenDocument file containing something unreadable — an
  unsupported compression, or a password — used to have that part quietly
  skipped and the rest read, which also made it invisible to the checks that
  look at what a file contains.
- **Several ways a PDF can describe an image were misread rather than refused.**
  Malformed compression labels, decoding parameters this app cannot apply, and
  colour mappings in an unexpected form now name themselves instead of producing
  pixels that are not the ones in the file.

### Security
- **The interface is granted what it uses, rather than a bundle.** Tauri's
  default permission sets, taken here as a whole, include reading a file from
  disk and handing back its pixels, along with file open and save dialogs this
  interface has never called. None of it was reachable through this app's own
  commands, which is why an audit of those commands did not find it. The main
  window now holds nine named permissions, with no image or file-picker access.
- **A conversation from a file cannot decide where a later request goes.** An
  imported chat is data, and its record of how a message was sent is checked
  rather than believed.

### New
- **Search your saved chats.** A field above the chat list searches what was
  said, not just the titles — message text, attachment names, and the contents
  of text you attached — and shows the matching line beside each result, so the
  list answers "which chat was that" rather than only "which chats matched".
  It reads the files rather than keeping an index: an index is a second copy of
  the truth that can go stale, and searching a few hundred conversations is
  fast enough without one. Image data is skipped, being megabytes of base64
  that cannot match anything you would type.
- **Save a chat to a file.** Every row in the chat list has an export button.
  Choosing a `.md` name writes Markdown to read and keep; choosing `.json`
  writes the file exactly as the app stores it, so it can be moved to another
  machine or read back. Images are named rather than embedded — a chat with two
  screenshots would otherwise open as a wall of encoded bytes. The privacy
  policy has always said your history is a folder you own; this makes that a
  button rather than an instruction to go and find the folder.

- **Name your own chats.** Double-click a chat in the list, or press <kbd>F2</kbd>
  on it, and type. A chat you have named keeps that name from then on; one you
  have not goes on taking its title from its first message. The name is what the
  export is called and what the delete dialog asks about.
- **Read a chat back in from a file.** The ↑ on the chat-list heading imports a
  chat exported as JSON. It always arrives as a copy under a new name, so an
  import can never replace a chat you already have, and a name you chose
  survives the round trip. A Markdown export cannot come back — it is for
  reading — and choosing one says so rather than reporting a parser error.
- **Edit a message and ask again.** Hover one of your own messages for *Edit*.
  Editing discards the messages below it and asks the model again, and the box
  says how many messages that is before you send. *Try again* on the last reply
  does the same to that reply alone. Neither can be undone, which is why the
  count is there. Replies cannot be edited: a saved chat should not misreport
  what was said.
- **A table in a generated slide deck is a real table.** It used to be
  flattened to one line per row joined with dashes: every word survived and the
  tabulation did not, so you could no longer tell which figure belonged to which
  column. Tables now get a slide of their own, with the heading they were
  written under, and a long one continues onto further slides with its header
  row repeated.

- **Lists in a generated Word document are real lists.** They used to be
  indented paragraphs carrying a bullet or a number as ordinary text: they read
  and printed correctly, and Word's list tools could not see them, so nothing
  renumbered when you added an item. They are now numbering definitions — Tab
  demotes, adding an item renumbers the rest. Markdown written `1.` on every
  line, which is how most of it is written, now comes out 1, 2, 3; a list
  continuing from earlier text keeps its own starting number; and two lists
  with a paragraph between them each start again rather than the second
  carrying on from the first. Your template's
  own list definitions are kept alongside, never replaced.
- **A generated spreadsheet's headings behave like headings.** The first row is
  bold and frozen, so it stays on screen while you scroll the figures. A heading
  that reads as a number, like a year, stays bold too.
- **Scanned PDFs are read rather than refused, on macOS and Windows.** A scan
  is a picture of a page with no text in it. It is now read on your device — no
  upload, no service — using the recogniser built into the operating system, and
  only after the ordinary extraction finds nothing, so an ordinary PDF is
  unaffected. Linux has no system recogniser: there the file is refused, with a
  message that names the reason and points at `ocrmypdf`. Copier compression
  (CCITT fax, JBIG2) is not read on any platform, and says which compression it
  is rather than coming back empty.
- **Drop files onto the window to attach them.** Anywhere on the conversation,
  not just the composer. Dragging text from another application is ignored,
  rather than promising an attachment that never appears.
- **A staged attachment shows what it is.** Images show a thumbnail instead of
  only a filename — a screenshot and the wrong screenshot look the same written
  down. Documents show how much text was extracted, which is the only way to see
  before sending that a PDF gave up three characters rather than three thousand.
### Interface
- The chat list's row controls have a 24×24 minimum target, which the
  accessibility review noted they did not. Export and delete are separated by a
  gap, and delete takes a warning colour when you reach it — deleting a chat
  already asks in a dialog naming the chat, so a mis-click destroys nothing, but
  the dialog cannot tell you which button you are about to press.
- **Copy your own message**, not just the reply. The button sits beside *Edit*,
  and copies the message exactly as you typed it — a code block you pasted in to
  ask about comes back as the code, not as a note saying there was one.
- <kbd>F2</kbd> is listed in the keyboard shortcuts sheet. Double-click is the
  familiar way to rename and no keyboard has it, so the shortcut is the half
  that makes renaming reachable at all.

### Security
- **An imported file cannot make the app fetch a URL it was handed.** An image
  attachment's address is also what gets sent to the provider when a chat is
  continued, and the renderer's content security policy does not reach that. A
  crafted file could have had Scaleway fetch an arbitrary address on your
  behalf. Imported images must carry their data inline, and a file that does not
  is refused rather than repaired.

## 1.7.3 — 2026-09-05

### Security
- **An unrelated key save could rebind an endpoint token to another host.** The
  binding added in 1.7.2 was written whenever anything on the panel was saved,
  so saving a Linkup or BFL key re-described which host the custom endpoint's
  token belonged to — and after a failed settings write, that description was
  the old host. The token being moved away from a server was quietly bound back
  to it. The origin now changes only when the token it describes changes, and
  the regression test walks the sequence of saves rather than the check itself.
- **A memory file that could not be read was treated as no memories at all.**
  Any error — a permission failure, a locked file, a transient I/O error — meant
  an empty list, and adding or deleting a fact then wrote that empty list back.
  One unreadable read could erase everything you had asked it to remember.
  Only a missing file means empty now; anything else is reported.
- **Document templates can no longer be left half-written.** The file and its
  details were two ordinary writes; each is now written completely or not at
  all. The pair is still not transactional — the details commit first, so a
  crash between the two writes can leave details naming a template not yet
  swapped in — and the first version of this entry claimed otherwise.
- **Malformed tool arguments are no longer copied into the system log.** They
  are model output built from your own material — a query, a path, a line of a
  document — and stderr is captured by the operating system. A length and a
  shape say as much about a truncated stream, which is what the line is for.
- **A recovered tool call now counts against the search budget.** When the model
  emits a search as text instead of a structured call, the app salvages and runs
  it; that path skipped the counter, so "six searches" could quietly be more.

### Documentation
- `SECURITY.md`'s network table said the update check sends "nothing". No
  application data is sent, but the page is hosted by GitHub, which sees the
  request — as the same document says elsewhere. Corrected, and the correction
  recorded. The test that guards this class now sweeps the published documents
  as well as the source, which is why it had not fired.

## 1.7.2 — 2026-09-04

### Security
- **An endpoint token can no longer reach a host it was not stored for.** 1.7.1
  validated the address before writing the secret, which fixed the case that was
  reported. It did not fix the class: the token lives in the credential store
  and the address in a settings file, so any failure between the two writes — a
  full disk, an unwritable folder, a crash — left them describing different
  hosts, and the next request would have sent the new token to the old address.
  For the shared search server this app documents, that address belongs to
  somebody else. Each endpoint token now records the origin it was stored for
  and is withheld when the address in use disagrees, whichever write failed.
  Tokens saved before this are honoured and bound on the next save, so nothing
  working stops working.
- **Turning the workspace folder off could report success it had not got.** The
  panel cleared the folder before the backend confirmed and logged failure to a
  console, so a refused write left the interface saying the assistant had no
  access while it still did.
- **The update prompt claimed to be a dialog** without moving or trapping focus,
  which tells a screen reader you have entered something you have not.
- **The consent copy said the update check "sends nothing".** No application
  data is sent, but sovatela.eu is hosted by GitHub, which sees the request —
  as this project's own privacy policy says. All three places now say so.

### Interface
- The update question is shorter, its decline button looks like a button rather
  than plain text, and it no longer grows taller as the window gets smaller.
- **A banner above the view could push the window's contents off the top**,
  hiding a heading behind the title bar with no way to scroll it back. The app
  is a flex column now.
- The model name in the header gives way instead of running through the buttons.
- The setup steps no longer say the app can tell when a key expires. It cannot:
  the date is held by Scaleway, and a refusal looks the same whether the key
  expired, was revoked, or was mistyped.

## 1.7.1 — 2026-09-04

### Security
- **Auto-memory's fix in 1.7.0 was incomplete, and the release notes overstated
  it.** The memory panel was corrected; the chat view kept its own copy of the
  same flag, initialised on, and that is the copy deciding whether a
  conversation is sent for extraction when you leave it. A slow settings read
  therefore still produced a billed request against a setting the user had
  declined. Both now stay off until the stored value has been read — "not read
  yet" and "turned off" are distinguished, so a read that fails never runs the
  scan — and the guard sweeps every file instead of the one the first fix
  touched.
- **A reply could paint a fake interface over the app.** Assistant markdown was
  sanitised against a list of forbidden tags, which caught `<style>` and missed
  the `style` *attribute* — and the window's policy permits inline style, so
  `position:fixed;inset:0` covered the whole window. No script and no sandbox
  escape: what it produced was a pixel-accurate impersonation of an app whose
  point is that you can trust what it shows you, and a poisoned search result
  or uploaded document is enough to ask the model for it. Replies are now
  filtered against an allowlist — `style`, `class` and `id` cannot survive —
  and the demonstrated payload is a regression test.
- **A rejected endpoint could keep the replacement token.** Web search and
  image settings stored the new secrets first and validated the address
  afterwards, while the comment beside them claimed the reverse. Paste a new
  token, mistype the URL, and the save was refused — with the new token already
  stored against the old address, so the next request sent it there. For the
  shared SearXNG this app documents, that address belongs to someone else, and
  rotating away from them is exactly when both fields get retyped. Nothing is
  written now until the whole configuration is accepted.
- **The interface reported work it had not done.** Removing the Scaleway key
  showed the welcome screen whether or not the keychain accepted the deletion,
  so a refused write looked exactly like success to someone clearing a machine.
  It now says what happened and stays put. Web search, image generation,
  terminal-key and memory saves each surface their own failure instead of
  logging to a console nobody opens.

### New
- **A dot beside *Settings* when a new version exists.** It appears only if the
  launch check is switched on, reads the result that check already fetched — no
  second network call — and stays until you have the newer version, where the
  banner was dismissible and gone for the session. The setting now says what
  declining it costs: with it off, there is no route by which a security fix can
  reach you, because there is no updater and no mailing list.
- **Sovatela asks, once, whether to check for updates at launch.** On the first
  start after this version, and never again whichever way it is answered. Both
  buttons are answers and there is no dismiss — a dismissal would leave the
  question open and bring it back next launch, which is how people learn to
  click past things. It leads with the reason: there is no updater and no
  mailing list, so declining means nothing can tell you about a security fix.
- **Keys that expire, and an app that explains them.** The setup steps now
  recommend giving a Scaleway key an expiry date rather than choosing *Never*.
  Nothing here can leak a key, but keys escape in ways an application has no say
  over — a screenshot, an old backup, a machine you no longer have — and a date
  limits how long that matters. When a key is refused, the app now says so where
  you are reading, names expiry as the likeliest cause for a key that worked
  yesterday, and points at generating a new one. It does not claim the key
  expired: Scaleway answers identically for expired, revoked and mistyped, and
  the app cannot see the date. Choosing *Never* is still offered, as a trade
  rather than an oversight.

  The previous advice was *choose Never*, justified by the error not mentioning
  the key. That justification is what this release removes.

### Release engineering
- **Publication runs from an allowlist.** Every tracked file must be classified
  as public or withheld; anything on neither list names itself and stops the
  publish. The previous denylist shipped whatever nobody remembered to exclude,
  in a tree that holds compliance notes and security assessments — and pushing
  one of those cannot be undone. `--force`, which waived the clean-tree
  guarantee, is removed.
- **Notarization is verified by the workflow, not by remembering to.** A macOS
  job runs `verify-notarization.sh` against the artifact on the draft release,
  and the checksums, signature and attestations do not run without it.

### Interface
- **Button rows have spacing again.** `.actions` carried no vertical margin, so
  a Save button sat flush against the field above it and against the paragraph
  below — fixed once for all eleven uses rather than per panel.
- **One type scale, two font families.** The monospace stack had drifted into
  three near-copies, one carrying Consolas and the others not, so a code span in
  Settings and one in a reply could resolve to different fonts on the same
  machine. Both families are tokens now.
- **The launch-check notice rendered as a coloured bar mid-sentence**, being an
  inline element among inline siblings. It is a paragraph, like every other hint
  in that panel.
- **Two banners ignored the text-size setting.** The update and key-removal
  notices were sized in pixels, so they did not grow with the 200% scaling the
  rest of the app honours, and their colours were fixed light-theme values that
  would have looked wrong in dark mode. Both now use the shared scale and derive
  their colours from the theme.

### Documentation
- The download page said the checksum list is not signed, two paragraphs above
  the section explaining its signature. The stale paragraph is gone, and a test
  fails on any page that claims both.

## 1.7.0 — 2026-09-03

### Security
- **One provider field could take the process down.** The tool-enabled chat path
  read `index` out of a tool-call delta and grew its vector until it reached that
  index, so `"index": 4000000000` was an allocation primitive rather than gradual
  growth. A custom endpoint is configurable, so "the provider would not send
  that" was not an argument available. Content, the SSE line buffer, tool
  arguments, ids and names are all bounded now. 1.6.2 capped the plain-chat
  decoder and announced caps; there are two decoders, and this was the other one.
- **`SECURITY.md` said the terminal defects were found "before the feature had
  reached anyone", and that no advisory was issued.** Both were false and both
  were live on /security: the first is the download-count argument the security
  note itself withdrew, the second was overtaken by GHSA-jpv9-3mvc-5v5c. A sweep
  with the right pattern already existed and never fired, because the claim was
  wrapped across a line break. Every documentation sweep now flattens paragraphs
  before matching.

- **The memory panel could switch on a collection nobody chose.** Auto-memory
  is stored off by default, because approved facts are personal data kept on
  disk. The two values that *write* that setting disagreed with it: the struct
  deserialized from the interface defaulted to on, so a payload omitting the
  field enabled the feature, and the panel's own toggle started on, so a fresh
  install saw it as already enabled. Typing a line of "About you" and pressing
  Save was enough to turn it on. Both fail closed now, with a guard on the
  stored default, the transfer struct and the interface's starting value.

### Release engineering
- **Releases are built in the public repository**, so every installer and the
  checksum list carry a build attestation binding them to the commit and workflow
  that produced them. GitHub publishes attestations free for public repositories
  and charges Enterprise Cloud for private ones, which is why this could not
  exist before. Notarization says Apple scanned the binary; an attestation says
  which source produced it.
- **`SHA256SUMS.txt` is signed** with minisign and generated in CI rather than by
  hand. The signing step fails when its key is missing rather than publishing an
  unsigned list.
- **The Apple certificate is scoped to one job**, behind an environment that
  pauses for the maintainer's approval.

### New
- **An optional update check at launch**, off by default, under *Settings ▸
  About*. It reads the same static version file the button reads and sends
  nothing; there is no sign-up, no account and no list, which is the whole point
  — a mailing list would have meant holding addresses to solve a notification
  problem.

### Documentation
- Windows signing is described as a decision everywhere, rather than as a
  decision in one document and a roadmap item in another.
- The download page marks Windows and Linux experimental at the download itself,
  not one page away from it.
- The README's roadmap listed screen-reader testing as if a pass were coming,
  after the accessibility statement had stopped saying so; the README now says
  the same as the statement. And `check_for_update`'s own doc comment still
  said "there is no call on launch" — true when written, made conditional by
  the opt-in launch check in this release. Both corrected.

## 1.6.2 — 2026-09-02

Six findings from the September 2026 external review, plus the corrections that
review found in the previous round's own records.

### Security
- **The renderer can no longer hand the operating system a URL.** It held
  `opener:default`, and a URL is not only an address: `file://` opens a local
  file in its registered handler and a custom scheme starts whatever claimed it,
  so a rendering bug was a route to launching a program. Links now go through
  `open_external` in Rust, which takes `https`/`http` without credentials. A
  compromised renderer can still open a public address, which is exfiltration
  rather than escalation, and `SECURITY.md` says so.
- **Writing to the workspace no longer follows a link at the final component.**
  `safe_join` validates a path and the open resolves it again; between the two
  the last component could be replaced. The overwrite branch used
  `std::fs::write`, which follows a symlink — `create_new` was already safe. Both
  reads and the overwrite now open with `O_NOFOLLOW`, and a test creates the link
  and asserts the file it pointed at is untouched. An ancestor directory swapped
  mid-operation is still followed, and Windows checks rather than guarantees;
  both are stated in TECHNICAL-SPEC § 7.2 rather than implied away.
- **A corrupt credential item can no longer erase the rest.** Carried over from
  the previous round and now unit-tested on all three platforms.

### Limits
- **Provider responses are read against a cap.** `resp.json()` and `resp.text()`
  read to the end of a stream whose length the far end chooses; every search
  backend, the chat completion, the rewrite and the summary call used them, so a
  provider — or anything answering as one — decided this process's memory. The
  guard that existed named three image functions; it now scans instead.
- **Streaming is bounded.** `decode_sse` accumulated a line buffer that was only
  drained on a newline, and reply content with no ceiling. A stream that never
  sends a newline was an unbounded allocation. Both are capped, and a reply that
  hits the ceiling is returned as truncated rather than thrown away.
- **A provider's error body is trimmed before it is shown**, by characters rather
  than bytes so it cannot split a multi-byte character.
- **Messages and conversation files have limits.** The composer had none, so a
  paste was bounded by what the machine could allocate. A conversation is refused
  before it is written past the size the app will reopen — the failure used to
  land on whoever clicked it next, with no way back.

### Interface
- **A paste too long to send becomes an attachment** instead of an error after
  you press send. Below the limit nothing changes.

### Documentation
- **Generated Office files say what they are**: real `.docx`/`.xlsx`/`.pptx` that
  open without a repair prompt, and also basic — one sheet, no formulas, no cell
  formatting, simplified lists and tables.
- **Releases can be subscribed to without anyone collecting an address.** The
  download page offers a static Atom feed and GitHub's *Watch → Releases only*.
  A mailing list would have meant holding personal data to solve a notification
  problem, for a project whose claim is that it holds nothing about anyone.

## 1.6.1 — 2026-09-01

Remediation of an external review of 1.6.0. **A patch release, not a re-cut of
1.6.0**: 1.6.0 is published and its artifacts stay exactly as they are. These are
safety and correctness fixes to a feature that shipped, so the affected-version
statements in the security note and in `docs/release/QA-1.6.0.md` deliberately
still name 1.6.0 and must not be swept to 1.6.1. The strongest parts of
that review's verdict stand — no publisher backend, keys in the OS credential
store, strict CSP, isolated artifacts, bounded document extraction — and what
follows is the rest of it.

### Security
- **The `claude-glm` launcher is rewritten, and the feature is back on macOS.** The Scaleway key is exported
  inside the one subshell that becomes the proxy and nowhere else; provider
  secrets already in the user's shell are stripped before Claude Code starts;
  the proxy is always this session's own child on a port the OS had just called
  free, never an adopted listener, with the port's owner checked against the
  child's id; it stops with the session, so there is no PID file and no
  long-lived proxy on a published port. The proxy installs into a virtual
  environment inside the app's own config directory with a lock file, instead of
  `uv tool install --force` replacing a LiteLLM installed for other work, and
  anything overwritten is backed up. `deploy/claude-glm/verify-launcher.sh` runs
  the launcher the installer embeds against a stub keychain, proxy and agent and
  asserts what each could see; it runs as part of the test suite.

  Three bugs were found by writing that script rather than by reading the code:
  the secret-stripping loop was a no-op in zsh (which does not word-split an
  unquoted parameter, so ten variable names were one), `status=` aborted every
  macOS run under `set -e` (`status` is read-only in zsh), and the first version
  of the harness passed against a copy of the launcher rather than the one that
  ships.
  It is enabled on **all three platforms**, each because something ran it:
  macOS installed and used in a real session; Linux by
  `deploy/claude-glm/verify-linux-docker.sh`, which runs the real installer and
  the real LiteLLM in a container and reads the proxy's environment through
  `/proc`; Windows by `.github/workflows/windows-terminal-access.yml` on a real
  runner. Each check is committed, and a test fails if one disappears.

  Every one of those checks found something the code review had not. The zsh
  word-splitting no-op and the read-only `status` came from the macOS harness;
  the Windows job failed first time on an identity check that compared the
  listening socket's owner against the pid `Start-Process` returned — on Windows
  that is the console-script shim, while python.exe binds — so the launcher
  refused its own proxy. A listener is ours if it descends from the process we
  started. The
  interface no longer keeps its own switch for this: `claude_glm_status`
  answers, and `install_claude_glm` refuses on the same answer, so the section
  being visible and the command being permitted cannot come apart.
- **The `claude-glm` defects are described in a
  [security note](docs/release/SECURITY-NOTE-2026-08-30-claude-glm.md), and they
  are present in every released version including 1.6.0.** The launcher exported
  `SCW_SECRET_KEY` and then ran `exec env … claude`, which keeps the existing
  environment — so the Scaleway key reached Claude Code and every command, hook
  and MCP server it spawned. It also treated any authenticated 200 on
  `127.0.0.1:4000` as proof its own proxy was up, so another local account could
  bind that port first and receive the prompts.

  An earlier version of this entry said the feature was "withdrawn in 1.6.0".
  **That was false**: the withdrawal was written after 1.6.0 was published, in an
  uncommitted working copy that was discarded when the work moved here. Nothing
  reached a release. **An existing
  installation is not repaired by updating** — the advisory says what to do.
- **The workspace grant moved into the backend.** `set_workspace_dir` took any
  string from the renderer, so the native folder picker was a courtesy rather
  than the trust boundary; anything reaching the IPC surface could grant itself
  `/` and have the model read from it. `choose_workspace_dir` now opens the
  picker in Rust and canonicalizes what it returns, and the renderer can only
  clear the grant.
- **Authenticated endpoints require HTTPS.** A custom SearXNG or image endpoint
  saved as `http://` received a bearer token, search queries and image prompts
  in cleartext. Plain HTTP is now accepted only for loopback. Checked when the
  setting is saved and again where the request leaves, since a hand-edited
  `settings.json` never passes through the setter.
- **A provider's reply is an image only if the bytes are one.** OVHcloud's path
  labelled an absent or non-image content type `image/jpeg` and embedded the
  body; every image path now reads against a cap and identifies the format from
  the bytes.
- **The two irreversible deletions confirm in the backend.** Deleting a chat
  and deleting all chats, projects and memory asked in Svelte — real native
  dialogs, but shown or not shown by the renderer, which put the check on the
  side of the boundary a compromised renderer controls. Both now ask in Rust,
  and the interface no longer asks a second time. The reversible, single-item
  commands deliberately do not, and that line is
  [written down](SECURITY.md#what-this-does-not-protect-against) rather than
  left implicit.
- **A link out of the update check can only point at sovatela.eu.**
  `version.json` carried an arbitrary `url` that the app opened in the system
  browser on a click — and the user is trusting the app at that moment, not
  reading the address. HTTPS, exact host, no credentials, no port; anything else
  falls back to the download page. Both the version and price bodies are now
  read against a cap.
- **A configured endpoint cannot redirect out of HTTPS.** The first version of
  the transport check looked at the address you type and nothing else, while the
  shared client followed redirects — so an endpoint reached over HTTPS could
  answer 302 and send the request onward in the clear. `reqwest` drops
  `Authorization` across a host-or-port change, which covers an ordinary
  downgrade but not a same-port one, and never covers the search terms in the
  query string or the image prompt in the body. Both callers now use a client
  that applies the same rule to every hop, and a live redirect test covers it.
- **A fetched price list is checked for being a price list.** `serde` accepted a
  negative rate, an implausible one, a currency the interface cannot label, and
  a `javascript:` source link — and the cost estimate is the number someone
  decides whether to keep going on. Rates, currencies and source links are
  validated before the table replaces one that was correct.
- **The published stop command could kill an unrelated process.**
  `kill "$(cat …/litellm.pid)"` appeared in the app and three documents; a
  reused PID meant it stopped whatever had inherited the number. Replaced
  everywhere with a command that verifies the process first.

### Fixed
- **A chat that could not be saved said so.** Save failures were a
  `console.error` behind fire-and-forget calls, so a full disk or a permission
  error lost whole conversations while the interface looked normal. There is now
  a banner naming the reason, a retry, and the failed snapshot kept in memory —
  and it survives switching chats, which is when it used to disappear.
- **"Deleted ✓" is only shown when the deletion happened.** Every removal in
  `delete_all_data` was a discarded result and the command reported success if
  it finished. Each removal is now verified by looking for the file afterwards,
  and what survived is reported.
- **Moving the history folder is all-or-nothing.** Failures were discarded and
  the new location was saved regardless, leaving chats split across two folders
  with the app reading one. A failed move now rolls back and keeps the old
  folder. A name collision no longer produces `id-moved-1.json`, which nothing
  could ever open again — ids are UUIDs, so a collision is the same
  conversation, and the newer copy wins under its own name.
- **A settings file that cannot be read is no longer treated as a fresh
  install.** Every read error produced defaults, and the next write put those
  defaults over the real file — discarding the history folder, personalization
  and provider settings on a transient error.
- **Writes are durable and no longer share one temp name.** Every write to a
  path used the same `<name>.tmp`, so two writers could publish each other's
  half-written bytes. Unique names created exclusively, contents flushed before
  the rename and the directory entry after it.
- **Deleting a chat removes the chat first**, then its images and index entry.
  The old order could leave a conversation that still opened with its pictures
  gone.
- **A usage tally that could not be written says so** rather than reporting
  figures as recorded.
- **A message has a budget, not just its files.** Per-file limits let a dropped
  folder through in full, to be extracted, held in the renderer and sent as one
  request.

### Accepted, not fixed
- **Four findings were accepted rather than fixed**, and are now written down
  in [Technical specification § 7.2](docs/TECHNICAL-SPEC.md#72-accepted-risks-from-the-august-2026-review)
  with what each would take and why the trade was made: the workspace symlink
  race, unsigned release metadata, untested Windows and Linux screen readers,
  and the website's missing response headers. An accepted risk that is not
  recorded is indistinguishable from one nobody noticed.
- **The public site carries what a static host can carry.** `sovatela.eu` is on
  GitHub Pages, which cannot set response headers, so both page templates now
  declare a strict `Content-Security-Policy` and `no-referrer` in meta tags —
  an outbound link to a provider no longer carries which page of a privacy tool
  the reader came from. `frame-ancestors` and `nosniff` have no meta form and
  are recorded in § 7.2 rather than claimed.

### Accessibility
- **The chat list should announce its positions under VoiceOver.** WebKit drops
  the implicit `listitem` role from a flex list item, and each chat row is one,
  so the list announced as a list while its rows announced as nothing — no
  "3 of 12". The `list` role had been restored on the container; the two are
  dropped by different rules and only one had been put back. **Not yet confirmed
  with a screen reader**, so the accessibility statement keeps the gap open, now
  with the cause and the change recorded against it. NVDA, JAWS and Orca remain
  untested and the statement still says so.

### Documentation
- **The privacy policy was wrong about the one automatic network call.** It said
  nothing happens on its own; the connection check has always run at launch.
  Corrected in the table and in the text, with a note saying so.
- Quick Start said Word headers and footers are not sent; they have been read
  since 1.5.5. Text scaling is 200%, not 150%, in three places.
- The uninstall text no longer claims deleting chats and keys "clears everything
  the app has saved" — it names what it leaves.
- An install page states plainly that the Windows and Linux packages are
  unsigned and have never been installed, upgraded or uninstalled on a clean
  machine.
- `docs/ACCESSIBILITY.md` is in the repository, which the test suite has
  required since it was written. The published tag did not pass its own tests.
- Terms of use carry a review date, an owner, and what to decide if the date
  passes. They said "Applies to: Sovatela v1.2.0" while 1.6.0 was public.

### Build
- **The third-party manifest ships.** `THIRD-PARTY-LICENSES.md` said one
  "should accompany any formal binary release" and none did.
  `scripts/gen-third-party-manifest.mjs` generates it from `cargo metadata` and
  the installed tree, it is bundled into every installer as a resource, and
  *Settings → About* opens it.

## 1.6.0 — 2026-08-29

Documents. The app writes Word documents, spreadsheets and slide decks, into a
template of yours if you supply one — and the release also carries a fix for
something that has been broken in the three releases before it.

### New
- **Documents are a first-class artifact type.** Ask for a report, a sheet or a
  deck and it arrives as an artifact you can preview and save, or have written
  into your workspace folder. The model writes Markdown or tabular text and the
  app builds the file; it never emits OOXML. A new `ooxml` module writes all
  three formats, and every file it produces is checked before anyone is handed
  it — a part cannot be present and undeclared, declared and absent, or point
  at something that is not there.
- **The preview is generated by the writer.** It used to be `marked` in the
  renderer while the file was built by a deliberately small parser in Rust;
  measured across twenty-four constructs they disagreed on sixteen. Both now
  read the same answer, so what you check before sending is what you send.
- **Bring your own template.** Point at any `.docx`, `.dotx`, `.pptx` or
  `.potx` in *Settings → Document templates* and generated files come out in
  its design — fonts, colours, headings, page size, and any header or footer.
  Its text, its slides and its pictures stay behind, so last quarter's report
  works as a template exactly as it is.

### Security
- **A template could make every document you generated phone home.** Templates
  are refused when they carry macros, link to something outside themselves, or
  hold a field that fetches when the document is opened — an `INCLUDEPICTURE`
  in a header reaches out on the *recipient's* machine, not yours. That check
  did not cover the one part copied out of a template without being checked:
  the section properties in `word/document.xml`. The same field placed there
  was accepted, written into every generated document, and fetched by Word when
  the file was opened. Found by pointing the URL at a listener and watching it
  arrive; the section now goes through the same check as everything else.
- **A template's pictures no longer ride along.** The media folder was copied
  whole, filtered only by whether a file was a picture rather than an
  executable — a check that cannot tell a logo the slide master draws from a
  photograph that was on slide 7. So an ordinary filled-in report used as a
  template carried its content images into every document generated from it:
  unreferenced, invisible to a reader, and inside a file you send to someone
  else. Only pictures a copied part actually points at are taken now.
- Every job in `ci.yml` is guarded against running on the public mirror. It was
  the one job in any workflow without that line.

### Fixed
- **Artifacts have not run their own JavaScript since 1.5.3.** The window
  stopped allowing inline script in that release — correctly; the built page
  has none. But an artifact frame was built with `srcdoc`, and a `srcdoc`
  document inherits the window's policy and cannot widen it, so every artifact
  inherited a rule that refused its scripts. Charts that animate, buttons that
  respond and anything interactive silently did nothing, and because the
  panel's own height reporting is an inline script too, every artifact appeared
  in a short fixed-height box whatever was in it. Development mode allows
  inline script, so nothing in ordinary use could show this. The frame is now
  served from its own scheme with its own policy, and the window keeps the
  stricter rule it gained in 1.5.3.
- A template whose footer reference came before its header reference was
  refused, with a message naming an internal identifier. Both orderings are
  ordinary Word output.
- A template using absolute relationship targets — legal, and what several
  tools write — had its header and footer treated as missing, and its page
  furniture silently dropped.
- Attaching a `.dotx` or `.potx` said "not a readable text file". They are what
  Word and PowerPoint save a template *as*, so the message now names the
  setting where a template goes.

### Found during release testing
Everything below was found by using a built copy of this release rather than by
reading the source, and none of it is new in 1.6.0.

- **Image generation had stopped working on Black Forest Labs.** BFL answers its
  EU endpoint with a polling address on a regional shard — `api.eu2.bfl.ai` —
  and the check required that address to equal the submit origin exactly, so
  every request was refused. The provider had moved; the app read it as
  tampering. Checking stays, because the key is sent on every poll and the
  address comes out of a response body: the rule is now HTTPS to
  `api.eu<digits>.bfl.ai`, which admits the next shard without a release.
  `api.us.bfl.ai` is still refused, and that is the sovereignty claim rather
  than a security one.
- **Losing your connection produced reqwest's own words and a clickable API
  URL** — *"error sending request for url (https://api.scaleway.ai/…)"* — while
  the status dot two inches above already said the useful thing. Both the
  pre-flight and mid-reply cases now name the problem and the action; the
  transport detail goes to stderr.
- **A long attachment error was cut off mid-word.** Attachment chips truncate at
  240px on one line, which is right for a filename and wrong for a sentence
  whose second half names the setting to go to.
- **The privacy policy contradicted itself about update checks** — §4 listed
  `sovatela.eu` among the destinations it reaches, §7 said the app does not
  check for updates. Both were written honestly; the second predates the
  feature. Raised by an external reviewer as the biggest trust problem in the
  repository, and they were right.


## 1.5.6 — 2026-08-28

A corrective release. Everything here came out of an external review of 1.5.5,
and most of it is something 1.5.5 introduced or claimed without doing.

### Security and privacy
- **Text deleted with Track Changes was extracted and sent.** Word does not
  remove deleted text; it marks it in `w:del`/`w:delText` so the change can be
  rejected later, and records where moved text came from in `w:moveFrom`.
  Extraction took every text node regardless of what enclosed it, so a redlined
  document reached the model carrying the reviewer's deletions — welded to the
  insertions that replaced them, since the two sit adjacent: *"The deal is worth
  5M CONFIDENTIAL8M"*. Those subtrees are now skipped, tracked by depth because
  they nest, leaving a separator so removing a deletion does not join the words
  either side of it. `w:ins` is kept: an insertion is part of the text as it
  reads. 1.5.5's release notes claimed this already worked; that sentence was
  wrong and is corrected in place rather than removed.
- **A `.docx` could exhaust memory.** 1.5.5 began reading headers, footers and
  notes, which made the per-entry cap the wrong bound: any number of
  individually-legal parts could be summed, all held until the truncation at the
  end. An 823 KB fixture with 40 headers reached 1.95 GB resident and 4.5
  seconds, in the main process. Now a total text budget across all parts, a cap
  on how many are read, and one archive opened once rather than reopened per
  part — `zip_entry_string` reparsed the central directory on every call, which
  made many parts superlinear as well as unbounded. The same fixture takes
  115 ms.
- **Every document format now parses in the killable child process**, not just
  PDF. Bounds remain and are unit-tested, but a bound is a number somebody
  chose and the next format gets to choose again; a process that cannot exceed
  its allowance whatever the parser does is the property that does not need
  revisiting. The helper takes a format token rather than the user's filename.

### Fixed
- Opening a chat whose project had been deleted put the sidebar into a project
  with no name and no instructions, and new chats started from there joined it.
  1.5.5 added a guard that watched the project *list*, which is the wrong
  moment — a stale id arrives when a conversation is opened. The check now runs
  where the id is assigned, and its tests exercise behaviour rather than source
  text; three of them fail against the 1.5.5 code.

### Documentation
- The technical specification said there is no automated dependency scanning.
  `npm audit` and `cargo audit` have run on every proposed change and weekly
  since 1.5.1, and Dependabot has proposed Actions updates since 1.5.5.
- Its debt list described all 19 `cargo audit` warnings as unmaintained GTK
  bindings. They are 17 unmaintained crates, one unsoundness advisory (`glib`),
  and one yanked version (`chacha20`) — and `unic-*`, `ttf-parser` and
  `proc-macro-error` are not GTK.

### Build
- The release workflow runs `cargo fmt --check` and Clippy. Both live in
  `audit.yml`, which does not run on a tag, so 1.5.5 was built, signed and
  published from source that failed the format check with nothing in the log to
  say so.

## 1.5.5 — 2026-08-28

### Security
- PDF text extraction now runs in a separate, memory-capped, killable process.
  A PDF's compressed streams were inflated with no ceiling, so a crafted file
  well inside the 20 MB upload limit could exhaust memory and have the
  application killed: measured at 1.39 GB resident and 34 seconds from a 3 MB
  fixture. `catch_unwind` never covered this — Rust aborts on allocation
  failure rather than unwinding, and an OOM kill does not unwind at all. The
  parse now happens in a child with a 768 MB live-allocation ceiling and a
  45-second deadline; past either, the child dies and the file is reported
  unreadable. The ceiling is a counting global allocator rather than an rlimit,
  because macOS rejects `RLIMIT_AS` and `RLIMIT_DATA` and Windows has neither.
  In the application the allocator is inert — one relaxed load per allocation.
- Helper replies are framed with a fixed marker, so a child that is not the
  helper cannot have its output returned as the contents of a document.

### Fixed — known debt
- Deleting a project left every conversation in it carrying a `project_id`
  that no longer resolved. Opening one set the sidebar to a project with no
  name or instructions, and new chats started from there joined it.
  `delete_project` now clears the membership from the conversation files and
  the sidebar index, touching only files this app wrote; the interface
  additionally reconciles its selection against the loaded projects, which
  covers a project deleted in another window or removed by hand.
- Word and OpenDocument uploads read only the body. Headers, footers,
  footnotes and endnotes live in sibling zip parts and were silently absent —
  a document marked confidential in its header arrived unmarked. They are now
  read and appended under a `[Headers, footers and notes]` label rather than
  merged into the prose, since a running header concatenated into the text
  reads as a sentence that is not one. A side part that is empty, oversized or
  malformed is skipped rather than failing the upload. Comments and tracked
  changes remain unread.
- The token estimate divided byte length by four. For CJK, where a character
  is three bytes and roughly one token, that read about 25% low — on exactly
  the conversations most likely to run long, so compaction triggered late and
  the context-limit error did the work instead. `estimate_text_tokens` now
  counts by script: ~4 ASCII characters per token, ~1 token per CJK character,
  ~2 characters per token in between.
- Stored conversations carry a format version. `app` said who wrote a file but
  not what shape it was in, so a future breaking change had nothing to migrate
  from. Absent means version 1, so existing chats are unaffected; a file from
  a newer version is now refused on load, because opening and then saving it
  would write this version's shape over the newer one.

### Supply chain
- Every GitHub Action is pinned to a full commit SHA instead of a tag. A tag can
  be moved to point at different code; the release workflow holds the Apple
  signing secrets and a token that can write releases, so what runs there should
  not be able to change without a diff. Dependabot now proposes those bumps
  monthly so the pins don't go stale, and a test fails the build if an action
  reappears on a movable reference.

### Fixed
- The keyboard-shortcuts sheet could be opened with `?` while the project dialog
  was already open, stacking two dialogs and stranding focus between them.
- Focus after closing a dialog now falls back to the sidebar when the control
  that opened it is gone — deleting a project no longer drops focus to the
  document body.
- `package-lock.json` still declared 1.5.0 after four releases. Nothing consumed
  the stale number, but it is published and it disagreed with every other file
  stating a version; a test now checks all eight agree.

### Documentation
- The accessibility statement claimed focus returns "even when the control that
  opened the dialog is gone", which the code did not do. The behaviour is now
  implemented, and the statement describes both dialogs accurately.
- The technical specification separated two things it had run together: outbound
  *requests* from the web view are blocked, while outbound *navigation* is
  permitted through `opener:default` so external links open in the real browser.
- Two tech-debt entries described the state before their own fixes shipped: CI
  dependency scanning (added in 1.5.2) and the `script-src` CSP exception
  (removed in 1.5.2).
- Recorded the deferred PDF decompression bound as known debt for 1.6.

## 1.5.4 — 2026-08-27

Everything here came out of an outside review of 1.5.3, and most of it is
something 1.5.3 either introduced or claimed without doing.

- **The accessibility statement was published with a broken table.** Removing
  rows from it left the blank lines behind, and a blank line ends a Markdown
  table — so the page went out as an empty table followed by its rows as raw
  text, on the page that was the release's headline feature. The tests passed;
  nobody looked at the page. It is corrected, and a test now checks every
  document that becomes a public page.

- **An address was checked and then a different one connected to.** Each image
  hop was vetted, the answer discarded, and the host looked up a second time to
  pin the connection — so a name could answer differently in between, which is
  the rebinding the pinning exists to stop and which the security page said was
  prevented. One lookup now, and a test fails if it ever becomes two.

- **The keyboard-shortcuts dialog was not a dialog.** Added in 1.5.3, it
  declared itself modal and did none of what that means: focus stayed outside,
  Tab walked into the page behind, and the shortcuts still drove the interface
  underneath. It shares the project dialog's behaviour now, from one place, and
  a test fails if any future dialog does without. Escape also stops at the
  dialog it closes rather than carrying on to stop a running reply.

- **The history marker guarded nothing.** It said *Delete all data* refuses a
  folder without it. Resolving the folder's path created the marker, so it was
  always there by the time anything looked — a check defeated by the call meant
  to perform it. Claiming a folder is now a separate step, deletion refuses an
  unclaimed one, and a `Sovatela` folder that already holds someone else's
  files is not taken over at all.

- **An uploaded document could cost unbounded memory.** A few kilobytes
  declaring gigabytes would have been decompressed in full; the 20 MB upload
  limit lived only in the interface; and the workspace reader loaded a whole
  file before keeping its first page. All three are bounded.

- **The terminal-access installer** now asks in the backend rather than only in
  the interface, and writes its script to a folder made for the occasion —
  unpredictably named, owner-only, removed afterwards — instead of a fixed path
  in the shared temp directory where it could be replaced between being written
  and being run.

- **A checksum tells you the file arrived intact, not who published it.** The
  download page said checking it did not depend on trusting us. It does: the
  list is unsigned and sits in the same release as the installers.

## 1.5.3 — 2026-08-26

Security fixes, and the accessibility work the statement had been promising.

- **Generated images could be fetched from anywhere.** Only the first address
  was checked; redirects were followed automatically and never looked at, so an
  image service could pass the check and then send the app to a loopback or
  private address only your machine can reach. Every hop is now judged —
  scheme, origin and resolved address — and the connection is pinned to the
  address that was checked. A response that is not an image is refused rather
  than embedded as one. `SECURITY.md` now describes what the code does, with a
  test behind it.

- **The vision model had reached end of life.** Images route to a Mistral model
  because GLM-5.2 has no vision encoder, and that model no longer appeared in
  Scaleway's list at all — requests kept working only because Scaleway was
  rerouting them, which is someone else's decision to withdraw. Now
  `mistral-small-3.2-24b-instruct-2506`, at the same price, confirmed by a real
  request. A credentialed test now fails if any model this app names stops
  being offered.

- **The last event of a reply could be dropped.** If the server finished
  without a trailing newline, the final piece was discarded — which showed up
  as a web search whose arguments arrived truncated, costing a round while the
  model was asked again. Nothing looked broken from the outside, which is why
  it lasted.

- **The window no longer allows inline script.** Nothing could exploit it, but
  the interface can call privileged commands, so a string that got past
  sanitising was closer to them than it should have been. Inline style is still
  allowed — two components size elements with it — and `eval` is refused
  everywhere.

- **Colour contrast is measured, and meets AA in both themes.** It had been
  listed as unmeasured. Nine pairs fell short, warning text worst at 2.77:1,
  and each was corrected rather than written down. With *increase contrast* set
  in your operating system it goes further — there is no setting to find in the
  app, because you have already made that choice.

- **Text scales to 200%**, and the layout scales with it rather than packing
  larger words into the same gaps.

- **Keyboard shortcuts**, with a reference at <kbd>?</kbd> and a button beside
  *Guide*: new chat, chat list, message box, Settings. Nothing is bound to a
  bare letter, because a bare letter is a character someone is typing.

- **The interface can be moved through with a screen reader.** Each view has
  one main region, the chat list is navigation holding real lists that announce
  their length, Settings is seven named sections, and the project dialog keeps
  focus the way it always claimed to. A reply is announced once when it is
  finished instead of a fragment at a time.

- **The welcome screen's wording is text**, not painted into the pictures, so
  it grows with the text-size setting and follows the theme.

## 1.5.2 — 2026-08-26

Findings from an external security and usability review, plus what running the
project's own tooling turned up.

- **A chat-history folder could lose files that were not ours.** History can be
  pointed at any folder — documents, a project, a synced drive. Changing the
  folder moved *every* `*.json` out of it, and *Delete all data* removed every
  `*.json` and the whole `assets/` directory. Neither had any idea which files
  this app wrote. Pointing history at a folder holding your own work and
  pressing Delete all data destroyed it.

  History now lives in a **`Sovatela/`** folder inside whatever you pick, so the
  app owns a directory instead of sharing one, and both operations identify
  files by reading them rather than by their extension. Chats saved by earlier
  versions directly in a folder you chose are moved into the subfolder the first
  time 1.5.2 opens it.

- **Web content could steer the app into reading local files and sending them
  out.** With web search on and a workspace granted, one loop offered both
  `fetch_page` — which takes a URL the model chose — and `read_workspace_file`.
  A hostile page could tell the model to read a file and put its contents in the
  next URL it requested. Reading a workspace file now closes web access for the
  rest of that turn. Research is unaffected; reading a file and *then* fetching
  is not possible in one turn, and that is the direction data leaves in.

- **Image generation looked unconfigured for OVHcloud users.** The interface
  tested for a Black Forest Labs key whichever provider was set, and defaulted
  an unset provider to BFL while the backend defaulted it to OVHcloud. An
  OVHcloud-only setup — the sovereign configuration this app recommends — was
  told to go and configure what was already configured.

- **A saved token followed its endpoint to a new host.** Changing a self-hosted
  search or image URL and leaving the token box blank sent the old token to the
  new address. It is cleared when the origin changes.

- **Narrower holes**, all closed: the Black Forest Labs polling address (which
  receives your key) is pinned to their origin; a generated image is fetched
  only over public HTTPS with a size cap, unless it is on the endpoint you
  configured yourself; `GLM_CHAT_ENDPOINT` is compiled into test builds only,
  so an inherited environment variable cannot redirect your key; workspace
  listings no longer follow symlinks out of the granted folder.

- **A custom image endpoint answering with an empty field** alongside a usable
  one produced an empty image and no error. Found by a lint that had never been
  run against this code.

- **Accuracy of the security and privacy pages.** Several statements described
  software this is not — that the app contacts only your providers, that
  uploaded files are never stored, that keys never enter the interface, that
  nothing is contacted at launch. Each is corrected and the reasons are stated
  rather than softened.

- **Accessible names** on the message box and the artifact selector, which
  screen readers previously announced without one.

- The download page no longer says Windows is "just run it". It is unsigned,
  SmartScreen warns, and the page now says so before you download rather than
  leaving you to discover it.

## 1.5.1 — 2026-08-25

- **Six dependency advisories closed**, four of them on the path that reads an
  uploaded document.

  - `lopdf` (RUSTSEC-2026-0187, 7.5): a stack overflow reachable from any PDF
    dropped into the composer. `pdf_to_text` already wrapped extraction in
    `catch_unwind`, which does not help — a stack overflow aborts the process
    rather than unwinding, so this was a crash nothing local could contain.
    Fixed by moving `pdf-extract` 0.7 → 0.12, which brings `lopdf` 0.42.
  - `quick-xml` (RUSTSEC-2026-0194 and -0195, both 7.5): quadratic time when
    checking a start tag for duplicate attributes, and unbounded allocation for
    namespace declarations. Fixed by 0.37 → 0.41.
  - `h2` (RUSTSEC-2026-0258): unbounded empty DATA frames. Fixed in range.
  - `dompurify` (GHSA-55q2-fjhq-7xh7): not exploitable here — it needs
    `IN_PLACE` and hook removal, and this app calls plain `sanitize()` with
    neither. Bumped anyway, because this library is the whole barrier between
    model output and the interface.
  - `nanoid` and `postcss`, both build-time only, through Vite.

- **Three defects in document text extraction**, all introduced by the
  `quick-xml` upgrade above and all caught before release by tests written for
  it. The library stopped folding entity references into surrounding text, and
  each fix exposed the next one: `Smith &amp; Sons` came out first as
  `Smith  Sons`, then as `Smith amp Sons`, then as `Smith& Sons`. Ampersands,
  quotes and angle brackets in Word and OpenDocument files now survive intact,
  along with the spacing around them.

- **A short API key was shown in full.** The interface displays the last five
  characters of a saved key so you can tell which one it is. A key of five
  characters or fewer was returned whole, so the hint was the key. Real
  Scaleway keys are far longer and never hit this. Short keys now show nothing.

- **Dependency scanning in CI**, on every proposed change and weekly — the
  weekly run being the point, since an advisory can be filed against a
  lockfile that has not changed in months.

- **Tests for the claims on the security page.** The artifact sandbox and the
  window policy are now pinned by tests rather than by reading the source, and
  document extraction is exercised with real files — a Word document with
  namespaces and tables, a PDF with a genuine cross-reference table — plus the
  malformed shapes the advisories above describe.

## 1.5.0 — 2026-08-25

- **The app can now tell you a release exists.** *Settings → About* gains
  **Check for updates**: it reads a version number from `sovatela.eu` and says
  whether a newer one is out, with a link to the download page.

  There is still no auto-updater, and this does not become one. Nothing runs on
  launch, there is no schedule, and no notification appears — the check happens
  only when the button is pressed. What changes is that a release is
  *discoverable* from inside the app at all. Until now it was not: 1.4.0 fixed
  two buttons that had never worked for anyone, and every 1.3.x install keeps
  them, because the only way to learn a version existed was to visit a website
  nothing prompted you to visit. One of those two buttons was *Check for
  updated prices*, which had never reached a single user for the same reason.

  The version number is read from `sovatela.eu`, the site that already serves
  the download page, rather than a code-hosting API — the check should not send
  anyone to a US endpoint to be told a European app has an update. The request
  carries no query string and nothing about you or your machine. A check that
  fails says so rather than reporting "you are up to date", because a false
  "up to date" is worse than having no check at all.

- **Two documentation claims corrected.** `SECURITY.md` and the technical
  specification both said the app contacts only the providers you configure.
  That was already untrue — *Check for updated prices* has fetched
  `raw.githubusercontent.com` since it was added. Both documents now list the
  two button-triggered fetches, and the security page states that the old
  sentence was wrong rather than quietly dropping it.

- **Tests gate a release.** The test suites ran on pull requests and on demand,
  but not on a version tag, and work lands straight on `main` — so a release
  could be built and published with failing tests and nothing to stop it. The
  release workflow now runs `npm test` and `cargo test` before it builds
  anything.

## 1.4.0 — 2026-08-21

- **Two buttons that had never worked.** Both pointed into the private working
  repository, so GitHub answered 404 for every user who clicked them:

  - *Settings → Web search → run it on this computer → "Get the starter"*, which
    is the only route to the local SearXNG files.
  - *Settings → Usage & cost → "Check for updated prices"*, which means price
    updates have never once reached anyone outside a maintainer's checkout.

  Nothing distinguishes a working link from a broken one by reading it, which is
  why these survived months and were found by accident. `npm test` now fails on
  any reference to the private repository from shipped code or release docs, and
  it found a third instance immediately.

- **An About section**, at the bottom of Settings. Version — read from the
  installed bundle, so it cannot drift from what you are actually running —
  licence, a link to the source, and where the name comes from. It also carries
  the affiliation statement, which Settings needed: it names ten companies and
  only the Claude Code section disclaimed its own.

- **The Scaleway key walkthrough is one walkthrough now.** Quick start and
  Settings each had their own copy, already drifted apart. Behind *Show me
  exactly what to click* there is now a click-by-click version, checked against
  Scaleway's documentation rather than written from memory. It says to choose
  **Never** for expiration — the usual advice is a short-lived key, which is
  right for a test integration and wrong for an app you open daily, because chat
  would stop on the day it lapsed with an error that never mentions a key. It
  also names the mistake that actually catches people: Scaleway shows an access
  key and a secret key together, and only the secret key works.

- **Spending limits, per provider**, in Usage & cost. The app cannot cap
  spending — every provider bills your own key — so it says where the controls
  are and that they are not the same control. Scaleway is post-paid with no hard
  cut-off, so a billing alert warns and does not stop; Black Forest Labs and
  Linkup are prepaid, where the balance is the ceiling; for OVHcloud and Staan
  no spending control was verified, and the copy says so rather than implying
  one exists.

- **Files at rest are now owner-only.** Conversations, memories, settings and
  the usage ledger were written at `0644` — the default umask — so on a shared
  machine every other local account could read them. On macOS this was masked by
  `~/Library` being `0700`, which is protection borrowed from the OS layout
  rather than asserted by the app, and it disappears the moment the history
  folder moves. Directories the app owns are narrowed to `0700` on every launch,
  which covers files written by earlier versions without a migration. A folder
  *you* chose is deliberately left alone.

  The History section now also says plainly that chats are saved as ordinary
  files, not encrypted — so a backup, or a synced folder, is readable by whoever
  holds it. It previously ended "under *your* account, not ours", which reads as
  a safety claim it does not make.

- **Automatic memory is opt-in.** Approved facts are personal data kept on disk,
  and a default that starts collecting them is not one a new user chose.
  Existing installs keep whatever they had.

- **A rejected key says which kind of rejection it was.** 401 and 403 shared one
  message, which described the symptom of the commonest setup mistake — pasting
  the access key — while hiding its cause.

- **The release workflow refuses a release carrying another version's
  installers.** 1.3.1 shipped with five of 1.3.0's attached and 1.3.0 with
  1.2.0's; three were downloaded, and none appeared in `SHA256SUMS.txt`. It also
  fails if any platform's installer is missing, which nothing checked for.

## 1.3.1 — 2026-08-18

- **Terminal access on Windows never worked, and now does.** Two defects, either
  of which was fatal on its own, and both invisible on macOS and Linux:

  - The installer wrote `litellm.yaml` with a **UTF-8 byte-order mark**, because
    `Set-Content -Encoding UTF8` adds one in Windows PowerShell 5.1. LiteLLM
    reads that file with a bare `open()`, so Python decoded it with the locale
    encoding — cp1252 on a stock Windows install — where the mark becomes three
    visible characters at the start of line 1 and stops it being a comment. The
    YAML parse then failed on `model_list:`.
  - The proxy died printing **its own startup banner**: LiteLLM's banner
    contains characters cp1252 cannot encode, and the launcher redirects its
    output to a log file, so Python used the locale encoding rather than the
    console's. It now runs in UTF-8 mode.

  Both surfaced identically — *"LiteLLM failed to start"* — with the real reason
  in a log file nothing tells you to open. Fixing one would have moved the
  failure rather than removed it.

  This is why 1.2.0 and 1.3.0 disclosed the Windows installer as unverified:
  nobody had run it. "Unverified" was too kind. It was broken, on every Windows
  machine, from the first release that offered it.

  The installer is compiled into the application, so this fix required a
  release; there was no way to repair an installed 1.3.0.

- **The Windows install path is now tested on every commit that touches it**, and
  no release can be built until it passes. A `windows-latest` runner runs the
  installer exactly as the documentation tells a user to, then drives the
  launcher it produces: the `uv` fetch, the LiteLLM install with its FastAPI
  pin, the config, the persistent `PATH` edit, whether `claude-glm` resolves in
  a terminal that reads `PATH` from the registry, and the launcher's own
  `CredReadW` read of a credential written exactly as the app writes it. Then it
  uninstalls, so the removal instructions are exercised too.

  The first version of that test passed against the broken build: it opened the
  config with an explicit encoding, which handles a byte-order mark silently,
  while the program under test does not. A check that reads a file more
  carefully than the software it is checking proves nothing.

## 1.3.0 — 2026-08-14

- **Generate an image from your images.** With 🎨 on and Black Forest Labs as
  the provider, the 📎 button now stages pictures for FLUX to work from: attach
  them, describe what you want, and they go with the prompt.

  What FLUX does with them depends entirely on the model set in *Settings →
  Image generation*, so the app now says which of the three you're getting
  before you send, and the model field offers the ids rather than expecting you
  to know them:

  - **`flux-2-*` — a matching set.** FLUX.2 takes up to **eight** references
    (four on `klein`) as `input_image`, `input_image_2`… and holds their style
    across a new image. This is the family to use for "more icons like these".
  - **`flux-kontext-*` — edit this picture.** One reference as `input_image`;
    it changes that picture rather than making a matching one. Kontext sizes
    the result from the reference, so the fixed 1024×1024 is no longer sent to
    those models.
  - **`flux-pro-1.1` and older — text prompts, really.** One reference as
    `image_prompt` (BFL's Redux), which only makes a loose variation and will
    not carry a style onto a new subject. The composer now warns when you
    attach a picture to one of these, since the result *looks* like the feature
    failing rather than the wrong model being asked.

  Attaching more references than the model reads is refused locally, before
  anything is billed, rather than being truncated into a picture that ignores
  half of them. OVHcloud's SDXL and custom OpenAI-images endpoints take no
  references at all and say so for the same reason. A refused prompt puts the
  pictures back in the composer, so the fix is Settings and Send again.

  Prices for the Kontext and FLUX.2 models were added to the bundled price list
  — the previous `flux.2-*` entries were dead keys that never matched a request,
  leaving Kontext Max and FLUX.2 Max estimated at half their real cost. FLUX.2
  is priced per megapixel and costs more with references attached, so its
  estimate is a floor. Collected from BFL's pricing page on 2026-08-13; the
  table's own date is unchanged, since the other providers weren't re-checked.

- **An illustrated first screen.** A fresh install now opens on a splash that
  answers "what will this take?" in four pictures — create a Scaleway account,
  generate a key, paste it in, chat — before asking for anything or expecting
  anyone to read instructions. **Let's get started →** leads into Quick start.

  Each step is now one rendered card — artwork, title and note in a single
  picture — bundled with the app rather than fetched, since this screen draws
  before anything is configured and possibly before there is a connection. The
  same set carries the setup strip on sovatela.eu.

  The cards are built by `scripts/build_step_cards.py` rather than used as
  delivered. The source renders each frame their subject differently and carry
  captions that do not match the product's own wording, so the script lifts the
  artwork out of each one, drops it into a single shared container — same
  geometry, bevel, shadow and backdrop for all of them — and sets each step's
  real wording underneath in Inter, the typeface the rest of the app uses. A row
  of them matches because it was drawn to, not because five renders happened to
  agree. 1254² sources at 1.7 MB come out as 640² WebP at ~15 KB.

  The type is composited in, which is the cost of this: it does not reflow, does
  not follow the theme, and does not grow with the text-size setting. It is
  therefore sized for the ~180px the cards are actually read at, and repeated
  verbatim in each image's `alt` — the only copy a screen reader reaches, and
  the only copy left if a picture fails to load.

  Reachable afterwards from *Settings → Appearance → Welcome screen*.

  This changes the first-run route. It was: no key → the key form. It is now:
  no key → splash → Quick start → Settings. The key form is one step further
  in, and both *Skip* and the Quick start button shortcut it.

## 1.2.0 — 2026-08-10

- **The usage panel now says what it does and does not count.** It counted only
  what the app itself sends, while presenting the total as "what you've actually
  used" — which understated a real July 2026 Scaleway invoice by a wide margin.
  Two exclusions are now stated in the panel: **terminal access**, which reaches
  Scaleway through the local proxy without passing through the app, and
  **replies you stop early**, whose token count arrives in a final message the
  app never receives once the connection is cut. The total is presented as a
  floor rather than a bill.

  Terminal access is the big one. An agent resends the whole conversation, tool
  output and file contents on every turn, so it can outweigh months of chatting.
  On the invoice that prompted this, the app had recorded 1.3M input tokens
  against an actual 10.5M.

  Stopped replies stay uncounted deliberately. Reading the stream to the end
  purely to collect the token count would keep the generation alive and bill you
  for a reply you had just rejected — a worse outcome than an imprecise tally.

- **Usage history survived the rename, but the panel had stopped reading it.**
  The GLM Chat → Sovatela rename moved the config directory, orphaning every
  month recorded before it. July 2026 displayed €0.48 against €3.53 actually
  recorded. The pre-rename ledger is now merged in once, on launch; the old file
  is left in place rather than deleted.

- **Optional separate Scaleway key for terminal access**
  (*Settings → Terminal access*). Leave it empty and `claude-glm` shares your
  chat key, exactly as before. Set one issued in its own Scaleway **Project**
  and the two arrive on separate invoice lines, which is what makes the app's
  estimate checkable — Scaleway itemises by Project, and a single shared key
  makes app and terminal usage indistinguishable there. This does not add
  terminal usage to the estimate; nothing does. *Corrected 2026-10-18:* the
  invoice split does not happen. Scaleway bills Generative APIs to the Project
  in the request's address, and the app and the launcher both use the default
  Project's, whichever key is sent.

  There is a security dividend too: terminal access can then be revoked without
  breaking chat.

- **Terminal access is back (Settings → Advanced).** Use GLM-5.2 from your
  terminal: it sets up a `claude-glm` launcher that runs **Claude Code** against
  Scaleway through a small local proxy, while your normal `claude` command keeps
  using Anthropic models. It reads the Scaleway key you already saved, so
  there's nothing extra to paste. Claude Code itself is the one prerequisite,
  and the section checks for it before enabling the button.

  It was hidden for the 1.0 and 1.1 releases because running Claude Code against
  a non-Anthropic model sits outside what Anthropic supports — their gateway
  documentation says it "doesn't support routing Claude Code to non-Claude
  models through any gateway". That is unchanged, and it is a support statement
  rather than a prohibition. What changed is the disclosure: the section now
  carries the caveat in the app, next to the button, instead of only in
  `deploy/claude-glm/README.md` — which no one reads before clicking.

  The second caveat is now in the app too, and it is the one that matters for
  this project: **terminal access is less sovereign than the app**. Prompts and
  repo context follow the local proxy to Scaleway, but Claude Code is an agent —
  it runs commands, installs packages, fetches pages, talks to MCP servers — and
  those can reach hosts outside Europe. The firewall profile that gives a hard
  boundary is spelled out in the section.

  Also fixes a documentation bug: `deploy/claude-glm/README.md` has been telling
  users to go to *Settings → Terminal access*, which did not exist in a shipped
  build.

  The section is now visible.

  **Known limitation — the Windows installer is unverified on hardware.**
  Terminal access has been tested end to end on macOS, and its installer script
  on Linux. On Windows the app side is now confirmed on real hardware: the
  section renders, Claude Code is detected, and the Scaleway key is read back
  out of Credential Manager. Pressing **Install** is the part nobody has run —
  fetching `uv` via `Invoke-RestMethod`, installing the proxy, editing your user
  `Path`, and whether the `claude-glm` shim resolves afterwards. The launcher
  reads your key through a different mechanism than the app does, so that is
  unconfirmed too. If it fails, *Uninstalling & your data* in Settings removes
  everything it wrote.

  Running this QA found four defects, every one of which would have reached
  users on all three platforms:

  - The proxy could not start at all — FastAPI 0.140 removed a function LiteLLM
    still imports, and LiteLLM declares no upper bound.
  - Every prompt returned *422 ROUTE NOT SUPPORTED* — LiteLLM sent Claude
    Code's requests to Scaleway's Responses API, which GLM-5.2 does not serve.
  - Every prompt returned *400* — Claude Code asked for a larger output budget
    than Scaleway allows for this model.
  - The proxy binary was looked up on a `PATH` the installer never guaranteed,
    so on some machines it reported *LiteLLM failed to start* with an empty log.

  All four were invisible at install time: the installer reported success in
  every case. That is why the section stayed hidden through 1.0 and 1.1 until
  its QA had actually been run, rather than assumed.

- **Text size is adjustable** (Settings → Appearance), up to 150%. The type
  scale was written in fixed pixels, so a reader who needed larger text had no
  way to get it — the accessibility statement called this the most serious gap
  in the product. The scale is now relative, which makes it responsive, and the
  app carries its own control, which makes that reachable: a desktop app has no
  address bar to zoom with, and neither macOS nor Windows passes its text-size
  setting through to one.

  The smallest text in the app was 10px. It is now 11px, and nothing renders
  below that.

  Not finished: the criterion asks for 200%, and spacing is still fixed, so
  larger settings tighten the layout rather than growing with it. The statement
  says so rather than claiming the gap closed.

- **The reduced-motion setting is respected.** With it on, animation and
  transitions stop — including a scripted scroll that CSS alone cannot reach.

  The two status dots that pulse to mean "in progress" are not simply frozen.
  "Checking" and "offline" are the same colour, and the pulse was the only
  thing telling them apart; stopping it would have deleted a state for exactly
  the readers the setting is meant to help. Both dots become unfilled rings
  instead, so indeterminate still reads as different from settled.

- **The accessibility statement no longer claims a selectable accent colour.**
  There has never been one. It also credited OS text scaling that did not work.
  Both are corrected, and the QA checklist now asks for each claim to be
  checked against the running app rather than the source.

- **Long replies are no longer cut off without saying so.** Asking for a large
  HTML artifact could end with a chip that had nothing in it and no
  explanation — the reply had hit the output limit mid-code, the artifact never
  closed, and nothing on screen said what had happened. It looked like the app
  had lost the answer.

  Two things were wrong. Plain chats had half the output budget that research
  answers get (8k against 16k), even though reasoning is charged against that
  budget and a short factual answer already spends ~86 tokens of it. And the
  plain path had no way to *detect* truncation, so the "answer cut off — ask me
  to continue" note that research replies already showed could never appear.

  Both paths now use the same 16k budget, which is the most Scaleway accepts for
  GLM-5.2, and a reply that runs out of room says so. The larger budget makes
  this rarer; the note is what makes it survivable, because the next answer that
  genuinely does not fit will fail the same way.

- **A screenshot no longer quietly holds a chat on the smaller model.** Sending
  an image routes that chat to a vision model, because GLM-5.2 cannot read
  images. That was always disclosed — but the disclosure said "this reply
  involves images" even when the image was several turns back and the question
  was plain text, so replies got noticeably weaker with nothing to explain why.

  It now distinguishes the two, and when an older image is holding the chat
  there it says that starting a new chat returns you to GLM-5.2. The routing is
  unchanged: images still go to the vision model, and a chat still returns to
  GLM-5.2 on its own once they age out of context.

## 1.1.1 — 2026-08-04

Documentation, and one addition to the in-app Guide.

- **"Isn't GLM-5.2 free to run in Ollama?"** — a new entry in the Guide, and the
  matching section in the README. Ollama lists `glm-5.2`, which reads as *this
  model is free on my own machine*. It isn't: the only tag is `glm-5.2:cloud`,
  there are no weights to download, and it runs on Ollama's servers in the US on
  an Ollama account. So the comparison isn't local versus hosted — both are
  hosted — it's whose cloud and under whose law. Ollama's genuinely local models
  are a real offline option, and the entry says so rather than talking them
  down.

- **A complete documentation set**, published alongside the app: installation
  and quick-start guides, an FAQ, troubleshooting, uninstall and data-deletion
  instructions, a support page, a security policy, and an accessibility
  statement. Privacy and terms are drafted and awaiting review.

- **The accessibility statement is honest about what doesn't work.** Text sizes
  are fixed in pixels, so the operating system's text-scaling setting has no
  effect — that is the most serious gap in the product for anyone who needs
  larger text, and it is listed as a defect rather than omitted. Reduced-motion
  settings are not respected either. Both are scheduled.

- **Three corrections found while writing the above**, all in the docs rather
  than the app: "delete all data" does not clear usage records or stored keys
  (they are separate actions and now say so), and the connection indicator has
  six states rather than the two the old wording implied.

## 1.1.0 — 2026-07-29

Faster replies, clearer feedback while one is being written, and a new opt-in
speed mode.

- **Quick answers (⚡, next to 🌐).** GLM-5.2 thinks before it answers, which is
  why even a one-word reply takes a moment — it spends 60–110 tokens reasoning
  before writing "OK". Quick answers skips that step: about **0.5s instead of
  1.5s** on a short exchange. It is **off by default and never turned on for
  you**, because skipping the reasoning costs accuracy on anything the model has
  to work out — in testing it answered "3" to a sum that comes to 3.5, and
  "Sunday" for 51 days after a Sunday. Use it for chat, rephrasing and
  quick lookups; leave it off for anything involving numbers, dates or several
  steps. It doesn't apply to research replies — without the reasoning step the
  model plans its searches badly and ends up taking *more* steps, not fewer — so
  with web search on the ⚡ button fades and says it is paused.

- **Quick answers replies say so.** A reply written with the reasoning step
  skipped carries a marker in its corner — *Quick · lower accuracy* — with the
  full caveat on hover. The caveat previously lived only in the toggle's
  tooltip, which is not where you are looking when you read the answer, and a
  wrong date or sum otherwise looks exactly like a right one. The marker follows
  what the model actually did rather than the toggle, so a research reply is
  never marked by mistake even with ⚡ left switched on.

- **Message times and reply duration.** Every message shows the local time it
  landed, and each reply also shows how long it took, from sending to the reply
  finishing. Useful for seeing what Quick answers actually saves, and for
  telling a slow model apart from a slow connection.

- **Every message starts a little faster.** The app built a new HTTP client for
  each message, and since that client *is* the connection pool, every message
  began with a fresh TCP and TLS handshake instead of reusing the open
  connection. Measured against Scaleway: about 150ms to the first byte on a cold
  connection versus about 45ms on a warm one. The connection is now shared for
  the life of the app.

- **Web search is no longer offered before it's set up.** With no provider
  configured, the 🌐 button still switched on and the model was still told it
  could search — so it would announce a search, run nothing, and answer from
  memory (or trail off). Worse, if a workspace folder was set the "web search
  isn't set up" notice was skipped entirely, leaving no explanation at all. The
  button is now greyed out until a provider resolves and opens Settings → Web
  search when clicked, the model is only told it can research when a provider
  actually exists, and the notice is shown on every path. When search is off or
  unavailable, the model is pointed at whichever step is actually next — the 🌐
  button if a provider is configured, Settings if not.

- **Long replies no longer slow down as they grow.** The guard that stops a
  model stuck repeating itself re-read the entire reply on *every* streamed
  token, so its cost climbed with the square of the reply length — by the end of
  a large artifact it was spending about 0.4s of pure CPU on a 65 KB reply, and
  1.5s on a 120 KB one, on the same thread delivering the text. It now samples
  every few KB instead, which spots a runaway just as promptly (within one
  sampling window) for roughly 1/500th of the work.

- **Web search no longer forces a fresh search on every follow-up.** Switching
  on 🌐 still guarantees a search on that turn — the click is the ask. But the
  toggle stays on for the rest of the chat, and until now *every* later message
  was pinned to a mandatory `web_search` first, so "shorten that" or "what did
  you mean by the second point?" each paid an extra model round-trip and a
  search-API call before they could be answered. Follow-ups now leave the choice
  to the model, which can judge it well because the earlier research is already
  in its context — and it will still search when a follow-up genuinely needs it.

- **The reply indicator no longer disappears while GLM-5.2 is thinking.** GLM
  streams its reasoning through the same channel as the answer, and that
  reasoning renders as nothing on screen — so the "🤔 Thinking…" line could
  vanish the moment reasoning began, leaving a blank bubble with only the
  sidebar dot to show anything was happening. The indicator now stays up until
  real answer text arrives, and falls back to the most recent step, so a reply
  in progress is never silent.

- **`claude-glm` installers read the renamed keychain item.** The pre-release
  rename moved the app's stored keys to `com.anaubi.sovatela`, but the
  terminal-access installers still looked for the old `com.scale.glmchat` name,
  which the app never writes — so they would have failed to find any key at all.
  Terminal access is hidden in this release, so this affects only the scripts in
  `deploy/claude-glm/`.

## 1.0.0 — 2026-07-28

First public release.

- **The app is called Sovatela.** A BYO-key desktop client for GLM-5.2 on
  Scaleway. It went by *GLM Chat* during development; the rename — including the
  internal app identifier and keychain entry — landed before this first release,
  so there is nothing to carry over and nothing to migrate.

- **Usage & cost tally (Settings → Usage & cost).** A running, on-device tally of
  what you've used across the three billable providers — AI chat (Scaleway
  tokens, split input/output), image generation, and web search — by calendar
  month with an all-time roll-up, a per-provider breakdown, and an indicative
  cost total. Counts are exact (read from the providers' own responses); the cost
  is an **estimate** = usage × a local price list that ships embedded (works
  offline) and is refreshable on demand. Each event's cost is **frozen at the
  prices in effect when it happened**, so refreshing prices only affects future
  usage. Free-tier notes and a reset are included; nothing leaves the device.

- **OVHcloud as a sovereign image provider.** Image generation now offers
  **OVHcloud AI Endpoints (SDXL)** — a French company, EU-hosted (Gravelines),
  with no US entity in the path — as the *recommended sovereign* option, next to
  **Black Forest Labs (FLUX)** for top quality and a **custom endpoint** for a
  self-hosted model. OVHcloud bills by compute time rather than per image, so its
  entry in the cost tally is shown as a clearly-labelled rough estimate.

- **Honest, per-provider sovereignty.** The app no longer flattens every provider
  as simply "European." Only the **chat core (GLM-5.2 on Scaleway)** is presented
  as genuinely EU-sovereign; each optional add-on now states its real caveat —
  **Linkup** keeps data in the EU but runs on **Microsoft Azure** (a US company,
  so subject to the US CLOUD Act); **Black Forest Labs** is German-American (a US
  entity, and trains on your inputs by default) though images are generated on its
  EU endpoint; **Qwant Staan** and a **local SearXNG** are the strongest search
  options — and every provider links its own privacy/security documentation.

- **New app icon.** A purpose-designed mark — a purple speech bubble with a
  keyhole (private / on-device chat) and an AI sparkle glint — replaces the
  placeholder. Shipped as a flat, name-independent SVG (`app-icon.svg`) with the
  full macOS/Windows/Linux/iOS/Android icon set generated from it.

- **"New chat" button** — reworked from a centered, boxed control to a
  left-aligned icon + label row (the ChatGPT/Claude sidebar pattern), so the eye
  lands on it instead of hunting for it.

- **Provider switches now take effect immediately.** Switching the **image** or
  **web-search** provider in Settings used to change only the on-screen
  selection — the choice wasn't saved until you pressed Save, so generation kept
  using the previous provider (defaulting to OVHcloud for images). Both now
  persist on switch. Selecting a **shared search server** notes that search
  stays off until you enter an address.

- **Generated images: model label + download.** Each generated image is now
  labelled with the provider/model that produced it (e.g. `OVHcloud · SDXL`,
  `Black Forest Labs · flux-pro-1.1`), and a **Download** button saves it to
  disk (the webview can't download a `data:` URL directly).

- **Artifacts render cleanly.** While an artifact streams, the chat shows a
  "Building…" placeholder instead of flashing the raw HTML that then vanished at
  render; wide content (a comparison table) is scrollable with visible
  scrollbars instead of looking truncated on macOS; the render sits in the panel
  with padding rather than edge-to-edge; the repetition guard no longer mistakes
  a bar chart's repeated rows for a runaway loop and cut it off mid-render; and
  chart guidance now steers explicit pixel heights so bars can't collapse to
  zero; and text (non-HTML) artifacts wrap to the panel width instead of
  overflowing and being clipped in a smaller window.

- **Faster chat-list loading.** The sidebar used to open and JSON-parse *every*
  saved conversation file just to build the list, so it slowed down as history
  grew — worse for large research chats, older inline-image chats, or a
  cloud-synced history folder. It now reads a small metadata index, kept current
  on save/delete and reconciled against the folder on load (dropping deleted
  chats, picking up new ones, rebuilt from scratch if missing), so the list
  appears near-instantly regardless of how much history you have.

- **Web search capped per turn.** A broad question could fan out into a dozen-plus
  searches — many near-duplicate rewordings — burning tokens and search credits.
  Searches are now capped per turn; once spent, further searches are refused
  with a nudge to answer from what was found, and the "wrap up" prompt fires when
  either rounds *or* searches run low. Reading a specific page (`fetch_page`)
  stays uncapped.

- **Settings & Guide copy — accuracy and consistency.** The Guide's Models list
  names each model's *developer* (SDXL → Stability AI; Mistral Small) rather than
  its host; the OVHcloud key steps route through the Public Cloud project; the
  web-search intro no longer implies an order different from the radios, and its
  Linkup note points "above" to the other options; the Black Forest Labs note
  clarifies the app uses BFL's **EU endpoint** (images are generated in the EU —
  the sovereignty caveat is the US corporate entity, not the data path); and the
  named search providers are consistently bolded.

- **Settings → Terminal access panel** — a new Settings section sets up
  `claude-glm` from inside the app. It shows a live readiness check (Claude
  Code installed — the one prerequisite, highlighted; Scaleway key present;
  launcher installed / proxy running), a **Set up claude-glm** button that runs
  the installer and streams its output into the panel, and a **Recheck**
  button. The prerequisite gates the button, so you can't run it before Claude
  Code is installed.

- **`claude-glm` one-shot installer (`deploy/claude-glm/`)** — sets up Claude
  Code against GLM-5.2 on Scaleway via a local LiteLLM proxy, on **macOS,
  Linux, and Windows** (`install-claude-glm.command` / `.sh` / `.ps1`). It
  checks the one prerequisite (Claude Code installed) up front and stops with
  instructions if missing, installs the proxy, and drops a `claude-glm`
  launcher. No key to paste — the launcher reads the **Scaleway key from the
  same credential store the desktop app uses** (macOS Keychain, Windows
  Credential Manager, or Linux Secret Service; item `com.scale.glmchat` /
  `secrets`), so it's set once in GLM Chat and shared, and never written to
  disk.

- **Removed the `glm-chat` CLI.** Terminal/agent use of GLM-5.2 is better served
  by pointing **Claude Code** at Scaleway through a local LiteLLM proxy (a
  `claude-glm` launcher) than by maintaining a bespoke chat CLI — so the
  in-repo CLI (`cli.rs`, the `glm-chat` binary, its `cli` cargo feature, and
  the release-workflow steps that built/attached it) is gone. The desktop app
  is unaffected: the shared Scaleway client and file-workspace code stay; only
  the CLI front-end and its now-orphaned bits (`stored_api_key`, the
  workspace `delete_file` the desktop never exposed, the `clap` dependency)
  were removed.

- **Empty-search guidance now fits the provider** — the "no results" hint that
  told the model to *stop retrying* (in case a self-hosted SearXNG was
  rate-limiting) was being shown for every backend. It now only applies to
  SearXNG; with a hosted API (Linkup, Staan) an empty result just means that
  query matched nothing, so the model is encouraged to broaden or rephrase
  instead of giving up.

- **Test coverage where the complexity is** — the whole chat/tool-loop engine
  is now exercised by a mock-server test suite (normal tool round-trip,
  tool-call-leaked-as-text salvage, runaway-repetition abort, and context
  compaction), and the frontend gained a vitest suite (`npm test`) covering
  reply-markup cleanup, artifact splitting, and the markdown sanitizer
  (script tags, event handlers, `javascript:` links, SVG/MathML payloads all
  verified stripped). DOMPurify is pinned to an exact version so the
  sanitization layer can't silently change under a semver-range update.

- **Security: `fetch_page` SSRF hardening (resolve-and-pin)** — the private-
  address guard now runs on the full IP predicate (adding IPv4-mapped IPv6
  like `::ffff:127.0.0.1`, CGNAT, NAT64, broadcast, benchmarking/TEST-NET/
  reserved ranges, and `.localhost`/`.internal` names), hostnames are
  resolved by the app itself with **every** resolved address vetted, and the
  connection is pinned to the vetted IP — closing the DNS-rebinding TOCTOU
  the July 2026 assessment flagged. Redirects are followed manually (≤5
  hops) with each hop re-vetted and re-pinned. Covered by new unit tests
  plus an opt-in live-network test (`cargo test -- --ignored`).

- **Chart-craft guidance for artifacts** — the model is now told to fit the
  chart form to the data (time series → line chart, bars only for few periods
  or category comparisons, bar value axes starting at zero), to use round
  axis-tick values, and to avoid data labels that can collide (label
  endpoints/key points or use tooltips). Fixes the grouped-bars-for-a-decade
  and overlapping-label habits seen in live runs.

- **Fix: one malformed tool call no longer kills the rest of the turn** — GLM
  occasionally streams tool-call arguments that aren't valid JSON (seen live:
  a `calculate` expression without quotes). The raw string was echoed back
  into the conversation, and since the API json-parses every `arguments`
  field, **every subsequent request in the turn failed with a 400** — the
  answer died right before the visualization. Arguments are now parsed once
  and the parsed form is both executed and echoed; a malformed call gets a
  corrective tool result telling the model to re-send it properly quoted.

- **Research agent prefers primary sources** — the agent is now told that
  `fetch_page` reads raw JSON/CSV (it always could), and to spend one step
  checking whether the authoritative source publishes a machine-readable
  endpoint (statistics agencies, central banks, World Bank/Eurostat/IMF/OECD
  APIs) before falling back to aggregators like macrotrends or Worldometer.
  Cuts multi-round aggregator-hopping on statistics questions down to a
  direct API fetch; the bounded "one step" phrasing keeps it from hunting
  for APIs that don't exist.

- **New web-search provider: Linkup** — a French, EU-hosted search API with
  self-serve sign-up and a free tier, making it the first search option
  non-technical users can set up entirely on their own (Staan requires a
  business review; SearXNG requires a server or Docker). Now the recommended
  default in Settings → Web search; the key lives in the OS keychain like all
  other secrets. Existing SearXNG/Staan setups are untouched.

## v0.9.0 — Research agent, file workspace & CLI

- **Workspace: let the assistant work with your files** — point it at one
  folder (Settings → Workspace) and it can list, read, and write files there
  for tasks like "summarise these documents" or "research this and save a
  report.md". It reads text files and **PDF/Word/ODT documents** (same
  extractor as chat uploads). Strictly bounded: access is confined to that one
  folder (no traversal, symlink escapes, or absolute paths), it asks you to
  **confirm before every write**, and it **cannot delete** anything. Off until
  you pick a folder; works with or without web search.


- **Kinder to the search backend, clearer when it's rate-limited** — a
  struggling model used to retry the same query round after round, wasting
  its budget and hammering a self-hosted SearXNG until its upstream engines
  throttled and returned nothing. Identical tool calls are now deduplicated
  within a turn (reusing the earlier result), and an empty search result tells
  the model to stop retrying and let the user know searches are coming back
  empty (with a pointer to Settings → Web search → Save & test).
- **Better source choices when a page can't be read** — `fetch_page` reads
  static HTML only, so JavaScript-rendered pages (official statistics-bank
  tables, marketplace search results) return nothing. The agent is now told
  this up front and, when a fetch fails that way, is pointed at static
  sources that already list the figures (aggregators, Wikipedia/Statista
  summaries, CSV exports) — so it routes around unreadable pages instead of
  giving up with one data point.
- **Long research answers aren't cut off mid-artifact** — a concluding answer
  that includes a full chart/dashboard could overflow the per-round token cap
  and truncate. The cap is raised to 16k so a synthesis plus a large artifact
  fit, and if a reply ever still hits the limit it ends with a clear "answer
  cut off — ask me to continue" note instead of stopping mid-sentence.
- **Deep research now concludes instead of running out** — a hard multi-source
  question could burn all its research steps without ever answering, then fail
  the forced wrap-up ("I ran into trouble writing up the answer"). The model is
  now told when it's nearly out of research budget so it concludes with what it
  has, and the final synthesis gets extra token headroom so reasoning doesn't
  starve the answer.
- **Deep research turns stay within the model's context** — a turn that
  fetches several pages could pile up tool results and overflow the context
  mid-research. Older tool results are now trimmed to a marker once a budget
  is spent (recent ones kept in full), and each fetched page is capped a bit
  smaller — so long multi-source research doesn't fail partway.
- **Token cost is now visible** — each reply shows the tokens billed to your
  Scaleway account, summed across all the requests a multi-step research turn
  makes, so an expensive search chain isn't a surprise on the bill.
- **Reliability: no more runaway "let me search…" loops** — the model could
  spiral into repeating narration endlessly (hundreds of KB, a multi-minute
  hang). Two guards now catch this: tool/research instructions are only given
  when web search is actually on (with it off, the model is told it has no
  tools and answers directly instead of promising a search it can't run), and
  the stream aborts fast if it detects a repetition loop (plus a max_tokens
  backstop). Orphan reasoning tags that leak from such loops are stripped.
- **Web search / image toggles are now per-conversation** — with chats
  running independently, each remembers its own 🌐/🎨 state instead of one
  global setting flipping the icon for every chat. A new chat inherits the
  current mode; switching to an existing chat restores that chat's own.
- **CLI file workspace** — the `glm-chat` CLI gained the agent's file tools:
  `--workspace [DIR]` (default: current directory) lets it read and list files
  (text + PDF/Word/ODT), `--allow-write` lets it write with a terminal
  confirmation before each write, and `--allow-delete` (separate flag) allows
  deletion, also confirmed. `--yes` auto-approves for scripts; without it, a
  non-interactive run declines writes/deletes. Same path-confinement guard as
  the desktop app. Bad flag combos fail fast, before any keychain access.
- **Command-line companion** — a `glm-chat` CLI binary that reuses the app's
  Scaleway client, model defaults, streaming decoder, and OS-keychain
  credential; supports one-shot and interactive use, config profiles, and
  env-var overrides (see the README).


- **Multi-step web research** — with 🌐 on, the assistant can now chain tools:
  `web_search` to find sources, then a new `fetch_page` to read a promising
  result in full (exact figures, tables, quotes that snippets only hint at),
  looping up to 8 steps before answering. `fetch_page` extracts readable text
  from HTML, caps size, and refuses local/private addresses (and redirects
  into them) so a hostile page can't steer it at your machine or LAN.
- **Step timeline** — a research reply shows its trail of actions live
  (searched X, reading Y…) and collapses to a "N steps" summary when done.
- Leaked-tool-call salvage now covers any tool (search or fetch), in both
  GLM-template and JSON leak formats.
- **Calculator tool** — the agent can now compute exactly (per-capita
  figures, ratios, percentage changes, conversions) instead of doing shaky
  mental math on the numbers it retrieves. Pure-Rust, f64 (no integer-division
  truncation), no I/O or shell. The prompt also pushes it to cross-check
  disagreeing sources and cite the source for each key figure.
- **Background research** — a run keeps going when you switch to another chat
  or start a new one. The sidebar shows a pulsing dot on a working chat and an
  accent dot when one finishes off-screen (cleared when you open it); Send/Stop
  and the composer are now per-conversation, so you can have several chats
  working at once. Reopening a running chat shows its live progress rather than
  reloading stale text.

## v0.8.1 — Field fixes: reliability, copy button, calmer keychain

- **Copy a response with one click** — assistant messages have a Copy action
  under the bubble (à la Claude/ChatGPT). It copies what you see — prose and
  tables — with artifacts as a named "[Artifact: …]" reference rather than
  hundreds of lines of their source (the artifact panel's own Copy button
  gives the code). Search-round narration and the final answer are also now
  separated by a paragraph break instead of fusing mid-sentence.
- **One keychain prompt instead of five** — all secrets (Scaleway, Staan,
  BFL, SearXNG/image tokens) now live in a single consolidated keychain item,
  cached in memory for the app's lifetime; legacy per-secret items and
  plaintext settings migrate automatically and are cleaned up only after the
  consolidated item is safely written. Keychain-touching commands run off the
  main thread, so a pending macOS consent dialog can no longer freeze the app
  (spinning beachball) — worst case one prompt per (unsigned) rebuild/update.

- **Fix: generated images no longer vanish from the model's memory** — an
  image-generation reply has a picture but no text, and was dropped from the
  API payload; in later turns the model believed the request was never
  answered and kept apologizing for having "no image tool". It now sees
  "[Generated the requested image]", and the system prompt tells it to point
  users at the 🎨 mode when asked for photos.
- **Fix: search turns can no longer end in silence** — when GLM leaks a
  follow-up tool call as hidden text markup instead of a structured call, the
  leaked query is now parsed and the search actually runs (both GLM-template
  and JSON leak formats); if there's nothing to salvage, a plain no-tools
  answer is forced, and every terminal pass is verified to have produced
  visible text — worst case the user gets an honest "please try again"
  instead of an empty bubble.
- **Proactive wrap-ups when data retrieval struggles** — when the search
  budget runs out (now 6 rounds, up from 4), the model is explicitly told to
  give its best answer, state what it couldn't retrieve or verify, and
  suggest a next step, instead of trailing off mid-investigation. Failed
  searches surface as a "⚠️ Search failed" status and the model is told to
  mention them. Errors and wrap-ups can no longer be swallowed by hidden
  reasoning markup (text is cleaned before they're appended), and reply text
  is scrubbed of leaked markup at turn end so it doesn't pollute history and
  future context.
- **Fix: long thinking no longer killed mid-reply** — GLM's reasoning phase
  can stall the visible stream for minutes; the 120-second idle timeout cut
  such replies off with a cryptic "error decoding response body". The idle
  allowance is now 5 minutes, a "🤔 Working on it…" indicator shows whenever
  the reply has no visible content yet, and mid-stream failures explain
  themselves ("Scaleway stopped responding mid-reply — please try again").

## v0.8.0 — Web search round & friendlier onboarding

- **Streaming search answers** — with 🌐 on, replies now stream token-by-token
  like normal chat (tool rounds are parsed from the stream), instead of
  arriving as one block after a long wait. Errors in the final round surface
  properly instead of a generic "couldn't find an answer".
- **"Save & test" for search settings** — runs one real query against your
  configured provider and shows the top result (or the actual error), so
  set-up problems are caught in Settings, not mid-conversation.
- **Honest, situation-based search setup** — the provider choice is now framed
  by how much setup you want: a shared SearXNG server (paste URL + token,
  easiest), local SearXNG on your machine (free/private, needs Docker, with
  step-by-step guidance), or Qwant Staan — now labelled truthfully: sign-up
  currently goes through a business-only review, so it's no longer
  "recommended" for personal users.
- **Search results match your language** — Staan queries use the fr-fr /
  de-de market on French/German systems and en-us otherwise (the three
  markets Staan supports, per its docs), instead of being hardwired to US
  English.
- **Over-long search queries are rewritten, not rejected** — queries beyond
  Staan's 400-character limit are compressed by GLM-5.2 to keep their intent
  (with a "✂️ Shortening the search query…" status); hard truncation remains
  only as the last-resort fallback, and the search tool asks the model for
  concise, keyword-style queries up front.
- **Explore before connecting** — the welcome screen is now skippable ("Skip
  for now — look around first"), and the skip is remembered across launches.
  Without a key the app is fully browsable: chat shows a gentle banner
  pointing to Settings, the key section honestly says "Not connected" with
  the setup steps inline, and sending without a key returns a friendly
  actionable message instead of a raw error.
- Onboarding and the Guide now state the requirement hierarchy plainly: the
  Scaleway key is the only requirement (chat, file & image understanding,
  artifacts); image generation (BFL) and web search (SearXNG/Staan) are
  optional add-ons.
- Fix: the shared-server and on-this-computer search options keep separate
  addresses — switching between them no longer shows (or overwrites) the
  other option's URL.

## v0.7.0 — Security, documents & data control

Result of a full security/product review; two rounds of fixes plus new
document handling.

### Security & privacy

- **The full API key no longer crosses into the webview.** The frontend now
  asks a boolean `has_api_key` instead of fetching the secret to check
  existence.
- **All provider secrets now live in the OS keychain** — Staan key, Black
  Forest Labs key, SearXNG token, and custom image-endpoint token were
  previously stored in the plaintext `settings.json`. Existing plaintext
  secrets are migrated into the keychain on first launch and blanked from the
  file. Settings reads return only "a key is saved" flags; secrets are never
  echoed back to the UI (leave a field blank to keep the stored value).
- **A Content-Security-Policy on the main window** — the webview can no longer
  connect to, or load scripts/images/fonts from, arbitrary hosts; only the
  Tauri IPC channel is allowed. Artifact iframes keep working (they rely on
  inherited `'unsafe-inline'`, which is why Tauri's automatic CSP hash
  injection is disabled for `script-src`/`style-src`).
- **Recording-off is now fully honored** — context-compaction recaps of a
  conversation are no longer written to disk when chat recording is off.
- Honest copy: the Guide/Settings/README no longer claim "your data never
  leaves the EU" unconditionally; SearXNG is described as the proxy it is.

### Reliability & correctness

- **Timeouts on all network calls** (connect + idle-read) — a stalled
  connection can no longer lock the composer forever.
- **Stop button** — chat streaming, web-search rounds, and Black Forest Labs
  image generation can be cancelled mid-flight.
- **Switching chats mid-reply is safe** — a streaming reply now keeps writing
  into (and is saved to) the conversation it belongs to, instead of corrupting
  whichever chat is on screen.
- **Atomic file writes** for conversations, settings, memories, projects, and
  compaction recaps — a crash mid-write can't truncate them.
- Native confirm dialogs for "Remove key" and "Delete project"
  (`window.confirm` is unreliable inside Tauri webviews).
- Image generation tolerates transient polling failures instead of aborting a
  paid request; empty assistant turns (image-only replies) are no longer sent
  back to the API where they could trigger 400s.

### Performance

- **Images are stored beside conversations, not inside them.** Large data URLs
  are externalized to an `assets/` folder (content-addressed, moved/deleted
  with their conversation), so the sidebar no longer reads megabytes of base64
  and every autosave stops rewriting them.

### Documents & data control

- **Real PDF / Word / OpenDocument uploads** — attaching a `.pdf`, `.docx`, or
  `.odt` now extracts its actual text (in Rust, on-device) instead of
  rejecting it. Legacy formats (`.doc`, `.rtf`, spreadsheets) get a clear
  message naming what to convert to. Works for chat attachments and project
  files alike.
- **Show folder** — Settings → Chat history can open the history folder in
  Finder/Explorer, so you can see and back up exactly what's stored.
- **Delete all data** — one confirmed action in Settings → Privacy & data
  erases every chat (including externalized images), project, remembered
  fact, and personalization text. Keys and provider settings are kept; the
  deletion only touches files this app wrote, so a user-chosen history folder
  keeps its other contents.

### UX & accessibility

- **Markdown rendering** for assistant replies (sanitized; links open in your
  browser). Fenced code blocks still open as artifacts.
- **Model transparency** — when the vision model (Mistral) answers because the
  conversation involves images, the reply says so; text-only payloads return
  to GLM-5.2 once images age out of the context window.
- Streaming no longer forces the view to the bottom while you're scrolled up
  reading; binary files (PDF/Word) are rejected with a clear message instead
  of being attached as garbage text; Enter no longer sends half-composed
  IME text (Chinese/Japanese/Korean input).
- Visible keyboard-focus rings, `aria` labels/states on the icon buttons, and
  the conversation announced as a live log to screen readers.

## v0.6.2 — Long conversations

- **Automatic context compaction** — very long chats no longer hit the model's
  context window and fail. When a conversation grows large, older turns are
  condensed into a running summary that's **cached per conversation**, so it's
  summarized occasionally rather than every turn. Your full scrollback is
  untouched — only what's sent to the model is condensed. A brief
  **"🧠 Condensing…"** indicator shows when it happens.
- **Friendlier limit handling** — if a conversation still can't fit, you get a
  clear "start a new chat" message instead of a raw API error.

## v0.6.1 — Performance

- Fix intermittent UI freezes (macOS beach ball): conversation, project, and
  memory storage now runs **off the main thread**, so file I/O — especially on a
  cloud-synced history folder — can't block the UI.
- The history sidebar updates **in place** after each message instead of
  re-reading and re-parsing every saved conversation, and listing conversations
  no longer parses the (large, image-heavy) message bodies just to show titles.

## v0.6.0 — Self-reliant: history, memory, projects

The release that makes GLM Chat stand on its own — no dependency on any
shared/hosted backend, every provider brought by the user, plus history,
memory, and projects.

### Self-reliance & providers

- **Per-user providers, no shared default.** Web search is now **Qwant Staan**
  (EU search API, default) or your **own SearXNG**; image generation is
  **native Black Forest Labs** (EU FLUX) or a custom endpoint. The old shared
  hosted-search default (and its build-time `GLM_SEARCH_TOKEN`) is gone.
- **Native image generation** via Black Forest Labs' EU endpoint — **no Docker,
  no GPU**. Generated images are embedded as data URLs so they persist.
- **More reliable web search** — a multi-round tool loop lets the model
  re-search instead of leaking tool-call markup as text, reasoning/tool markup
  is stripped, and the SearXNG engine set is broadened so a self-host isn't dead
  when one engine is blocked.

### Chat history

- **Local chat history** with a sidebar (☰) — reopen, rename by first message,
  and delete past conversations. Stored on-device as JSON; never uploaded.
- **Recording toggle** — turn history off entirely.
- **Choose where history is saved** — keep it in the app folder or point it at
  any folder you control, including one your cloud drive already syncs
  (Nextcloud, Proton Drive, iCloud…). Existing chats migrate when you switch.

### Memory

- **Personalization** — an *About you* and a *How the assistant should respond*
  field, applied to the start of every chat.
- **Auto-memory** — when a chat wraps up, the assistant proposes durable facts
  worth remembering; you approve each one, and saved facts inform future chats.
  Manage or add facts manually in Settings → Memory. Toggleable.

### Projects

- **Projects** — named containers with their own instructions and reference
  files, and their own grouped chats. A project's instructions + files are
  folded into every chat inside it.

### Fixes

- Recording / auto-memory toggles no longer need two clicks to apply.

## v0.5.2 — Embed generated images

- Generated images are downloaded and embedded as data URLs, so they persist in
  the session and don't break when the provider's (often short-lived) URL
  expires.

## v0.5.1 — Image model field + sovereign FLUX recipe

- Image settings gain a **Model** field, now sent in the request — required by
  real OpenAI-images endpoints (LiteLLM, etc.), so image generation works with
  actual servers.
- New `deploy/flux-litellm/`: a LiteLLM proxy to Black Forest Labs' **EU FLUX
  endpoint** — sovereign image generation with **no GPU** (bring your own BFL
  key, pay per image).

## v0.5.0 — Guide & Settings

- **First-run overview** tour of the features, shown once and reopenable anytime
  via a new **Guide** button in the chat header.
- **"Manage key" is now "Settings"** — an accordion with sections for Using GLM
  Chat, the Scaleway API key, web search, image generation, and privacy.
- The feature guide lives in the overview; Settings links to it and the overview
  links back to Settings (no duplicated content).
- A clear "Before you start" callout points new users to the API-key steps.

## v0.4.1 — Fixes

- Fix artifact auto-height: tall / viewport-height artifacts no longer grow
  unbounded and hide their output — they now cap at the panel height and scroll
  inside the frame.

## v0.4.0 — Image generation (bring your own endpoint)

- **Image generation** (🎨 in the composer) via a **user-supplied endpoint** —
  off by default to stay sovereign; no hosted default is shipped.
- Point it at your own image server (e.g. a self-hosted **FLUX.1-schnell** on an
  EU GPU). The Rust side sends an OpenAI-images-style request and tolerantly
  parses the result (`data[0].b64_json`/`url`, `images[0]`, or `image`).
- The 🎨 button is **greyed until an endpoint is set**; clicking it jumps
  straight to **Manage key → Image generation**, which explains the options
  (sovereign self-host vs. a non-sovereign hosted API) and the endpoint contract.
- Settings unified so search and image endpoints coexist.

## v0.3.0 — Artifact canvas

- Right-hand **canvas panel** for model-generated visuals (ChatGPT/Claude-style).
- **All fenced code** opens in the panel: `html`/`svg` render as a live,
  sandboxed preview (`allow-scripts`, no same-origin, CSP-blocked network);
  other languages show as code with a Copy button.
- **Titled artifacts** — from the fence info string (` ```html Bar chart `), an
  HTML `<title>`/heading, or a language label.
- **Persistent artifact index** — a session-wide dropdown plus an **Artifacts**
  header button to revisit any artifact without scrolling.
- **Auto-height** — frames self-report their content height, so short artifacts
  hug and tall ones let the panel scroll.

## v0.2.0 — File uploads, vision, and web search

- **File uploads**: attach text/code (folded into context) and **images**
  (routed to a Mistral vision model on Scaleway, since GLM-5.2 is text-only).
- **Web search** (toggle 🌐): the model is forced to search and is given the
  current date, so it grounds on live results instead of stale memory.
- **Search backends**: hosted EU SearXNG by default (bearer-token gated via
  nginx), overridable with a **local** SearXNG (`deploy/searxng-local`, click to
  run). The hosted token is injected at build time from `GLM_SEARCH_TOKEN`, never
  committed.
- Manage-key page gained SearXNG URL + token fields and a masked key indicator.

## v0.1.0 — Chat MVP

- BYO-key desktop chat client for GLM-5.2 on Scaleway (Tauri v2 + Svelte 5).
- Key stored in the OS keychain; Scaleway calls made from Rust to avoid CORS.
- Onboarding wizard, streaming chat, Manage-key page, privacy note.
- Cross-platform release workflow (macOS universal / Windows / Linux).
