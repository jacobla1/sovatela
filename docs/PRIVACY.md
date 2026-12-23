# Privacy policy

Last updated: 2026-12-23 · Applies to: Sovatela v1.10.9 · Sovatela for iPhone and iPad 1.1.0

> **How this was written, since you are entitled to know.** By the publisher,
> not by a lawyer. It is written to be accurate about what the software does,
> and that half is checkable rather than asserted: the code that decides each
> destination in § 4 is public, and the destinations the app had at **1.7.3**
> were confirmed by capturing that released build's network traffic. Your
> cloud service was added later and has not been captured; a cloud download
> that completes has never been observed. An artifact's connections (§ 4) were
> found by an independent review of 1.10.6, not by a capture. *This paragraph
> is corrected:* it said every destination had been captured, which stopped
> being true as § 4 grew. What has *not* had professional review
> is the legal characterisation in § 5 — who is a controller for what. That is
> said here rather than left to be discovered, because an unreviewed policy you
> can read beats a reviewed one you cannot.

---

## 1. Who we are

**Jacob Bergmann Larsen** is the publisher of Sovatela and the data controller
for the limited processing described in § 5. Sovatela is published by an
individual rather than a company, and is provided free of charge.

**Contact:** `info@anaubi.com` — for privacy requests and everything else. A
postal address is available on request to that address, and to any supervisory
or enforcement authority that asks for it.


## 2. The short version

**Sovatela collects nothing.** It has no server, no account system, no
telemetry, no analytics, and no crash reporting of its own. The publisher
receives no data from the application — not usage statistics, not your
messages. On iPhone and iPad, Apple can pass on crash reports, and testers'
feedback, as described in § 4 under *On iPhone and iPad*.

Your data goes to **your own device** and to **the AI providers you choose to
connect**, using **your own accounts** with them. A few other destinations
receive requests too, each listed in section 4 with what it receives: the
version and price files, when you ask; the web pages the model reads, while
web search is on; the address your image provider hands back for collecting
a picture it made; and your cloud service, when you agree to download a file
of yours from it. *This paragraph is corrected:* it said "two places", which
left those out (independent review of 1.10.4).

**From the release after 1.10.9**, on a computer you can choose a chat model
that runs on the computer itself. Your messages then go to it instead of to
Scaleway, and a picture is read there or not sent at all. With *Read pictures
on this computer* on, pictures in a chat with GLM are read there too, so only
text about them goes to Scaleway. § 4 says what still leaves the computer.

## 3. What the application stores, and where

All on your device, in your operating system's application-data folder or a
folder you nominate. If the folder you nominate is one a cloud service syncs,
such as iCloud Drive, that service also holds what is in it, under its own
terms:

| Data | Where | Removable by |
| --- | --- | --- |
| Conversations and attachments | `conversations/` in this app's own data folder unless you choose another | Settings → Privacy & data; or delete the folder |
| Remembered facts, projects | Your data folder | Settings → Privacy & data |
| Preferences and provider configuration | `settings.json` | Delete the folder |
| Local usage and cost estimates | `usage.json` | Settings → Usage & cost → reset |
| API keys | Your OS credential store (`com.anaubi.sovatela`) | Settings → Scaleway API key → Remove key from this app |
| The engine and models for *A model Sovatela runs* (from the release after 1.10.9) | `engine/` and `models/` in this app's data folder, or a folder you choose for models | Settings → Chat model → *Delete this model*; or delete the folders |

The engine keeps a log of its own start-up in `engine/scratch`, without your
messages. What a model on the computer reads in a picture is kept in memory
while the app runs, so a chat is not read again on every turn, and is never
written to disk. Searching your workspace builds no index of its own: on a Mac
it uses Spotlight's, which macOS keeps whether or not Sovatela is installed,
and from the release after 1.10.9 Windows Search's on Windows, and Baloo's or
Tracker's on Linux where one is installed.

Recording of conversations can be switched off entirely, in which case **no
conversation text, attachment or generated image is written to disk**. Other
things still are: your settings, the usage and cost tally, any facts you have
approved for memory, and any projects you have made. Those are listed in the
table above with where each one lives and how to remove it. This sentence used
to say "nothing is written", which was broader than the truth.

Full instructions: [Uninstall and data deletion](UNINSTALL.md).

## 4. What is sent, and to whom

The application transmits data using your own credentials, to the providers you
configured. Seven destinations are not providers, and are listed here rather
than left to be discovered:

- `sovatela.eu`, when you press *Check for updates* (or at launch, if you
  switch that on);
- `raw.githubusercontent.com`, when you press *Check for updated prices*;
- `github.com` and `huggingface.co`, with the download hosts they send you
  on to, when you press *Download* under Settings → Chat model (from the
  release after 1.10.9, on Macs with Apple silicon and on Linux). They receive the request
  for the engine or a model file, and nothing from your conversations; each
  file is checked against a checksum built into the app before it is kept.
  Both are US-based, so this request leaves Europe;
- while web search is on, whichever public page the model decides to read;
- after an image is generated, the delivery address your image provider
  returns for it, which need not be the address you configured; it receives
  the request for your picture and nothing else;
- your cloud service (iCloud Drive, or another service through macOS), only
  when you choose a file whose contents are in the cloud and agree to
  download it. macOS does the fetching; nothing from your conversations is
  sent. (Until 1.10.7, searching your chats or deleting one also asked macOS
  for a chat whose file was only in the cloud, without asking you first; it
  no longer does.)
- on Windows and Linux, any host named by an artifact you run. An artifact
  cannot load anything, but it can make the app open a connection to a host
  it names, and look that name up through your DNS resolver. That tells the
  host the artifact ran, and your IP address, and the name itself can carry
  what the artifact holds, which can include text from your conversation.
  Run artifacts only from chats you trust. On macOS, from 1.10.7, the app
  refuses every network address an artifact names, connections of this kind
  included. From the release after 1.10.9 it does so on Windows and Linux as
  well, and checks when it starts that it does; until that has been confirmed
  on installed builds, this entry stays.

*This list is corrected:* it named three and missed the image delivery
address and the cloud service (independent review of 1.10.4), and then
missed the artifact connections and the two history reads (independent
review of 1.10.6). See [Security](../SECURITY.md) for what each
one sends. Every request, to any destination, also carries what any request
does: your IP address and the time. Where this page says a request sends
"nothing about you", it means nothing beyond that:

| Provider | Receives | When |
| --- | --- | --- |
| Scaleway (France) | Your Scaleway key, and nothing else — `GET /models`, asking whether the key still works | **Automatically, when the app starts**, and again when the chat view opens anew (after you leave Settings, for example). This is the connection dot in the corner |
| Scaleway (France) | Your messages, attached file text, images, and system context | Every message, unless chat is set to a model on your own computer. With *Read pictures on this computer* on, a picture is replaced by what a model on your computer read in it, and the picture itself is not sent |
| A chat model on your own computer: the one Sovatela runs, or an engine you run (desktop only, from the release after 1.10.9, if you choose it under Settings → Chat model) | Your messages, attached file text, system context, and pictures if the model reads them; the engine's key, if it has one | Every message, and the connection check for an engine you run. It stays on the computer (127.0.0.1), and while it is chosen nothing about chat goes to Scaleway |
| Scaleway's account API (`api.scaleway.com`, France) | The key you pasted and the Access Key ID you typed; what to make (an application, a policy for the AI models only, a key); the deletion of the pasted key | Only when you press *Make a models-only key* in Settings, and only after you confirm each change in a dialog. The pasted key is used for this alone and is never stored |
| IONOS's account and token APIs (`api.ionos.com`, Germany) | The IONOS token you pasted (on iPhone and iPad, the one you saved); what to make (a group allowed only to use the AI Model Hub, a user with the email address you typed and a random password, a token for that user); the deletion of the old token | Only when you press *Make a pictures-only token* in Settings, and only after you confirm each change in a dialog. The pasted token is used for this alone and is never stored; the password is used once, to get the new token, and is not kept |
| Your search provider (Linkup / Qwant Staan / your SearXNG) | Search queries the model generates | Only when web search is on |
| Your image provider (IONOS / Regolo / Black Forest Labs / OVHcloud / your endpoint) | Image prompts, and any reference images you attach to the request | Only when you generate an image |

**Terminal access (`claude-glm`)** is a separate case, because what it sends is
not chosen by this app. If you set it up under Settings → Advanced, Claude Code
runs on your machine and sends your prompts and whatever repository context it
gathers through a local proxy to Scaleway. But Claude Code is an agent: it also
runs commands, installs packages, fetches web pages, and talks to any MCP
servers you have configured, and those reach hosts of their own — including
outside Europe. Sovatela neither controls nor observes that traffic. If this
matters to you, the section names a firewall profile that bounds it, and the
feature is off until you install it.

**Setting it up is the app's own traffic**, and it leaves Europe: the app
downloads `uv` from GitHub and the LiteLLM proxy from PyPI (the Python Package
Index), both US-based, and each checked against a checksum shipped inside the
app. Nothing from your conversations is sent. It happens only when you press
the setup button and confirm.

**Chat on your own computer** (from the release after 1.10.9). Under
*Settings → Chat model* you can send chat to a model on the computer instead
of to Scaleway: one that Sovatela downloads and runs itself (Macs with Apple
silicon), or an engine you run, such as llama.cpp, LM Studio, Jan or Ollama.
Everything that reads the conversation goes there: the reply, each tool step,
the summary of a long chat, the shortened search query and suggested
memories. The app refuses an address that is not on the computer, and sends
the key only to the address it was saved for. A picture goes to the model only
if the model reads pictures; otherwise it is read on the computer (below) or
the message is not sent, and it is never sent to Scaleway instead. *Find an
engine on this computer* asks four fixed addresses on the computer itself and
nothing else. What still leaves the computer: search queries and the pages the
model reads while web search is on, image prompts to your image provider, and
the other destinations in this section.

**The model Sovatela runs** is other people's software, llama.cpp's engine and
a model file published by Mistral, Qwen or Unsloth, which Sovatela downloads,
checks and starts in a sandbox that allows no outgoing connections (macOS's
own; on Linux, from the release after 1.10.9, Landlock and a system-call
filter), so the engine cannot reach the internet or read your files. That is
tested in the app's own test suite, on Linux not yet on a Linux computer, and
has not been independently reviewed;
[Security](../SECURITY.md) describes the sandbox. **An engine you run
yourself** is outside Sovatela: what it or its model logs, keeps or sends is
governed by their own terms, and Sovatela neither controls nor observes it.

**Reading pictures on this computer** (off by default; from the release after
1.10.9). With it on, a picture in a chat with GLM, or with an engine of yours
that does not read pictures, is read by a picture model Sovatela runs, in the
same sandbox, and the chat model gets what it read as text; the picture itself
is not sent. With it off, a picture in a chat with GLM goes to Mistral's vision
model on Scaleway, as the table says.

**Searching your workspace** (from the release after 1.10.9) sends nothing
anywhere by itself. The app asks the system's own index, which answers from
the computer (Spotlight on a Mac; from the release after 1.10.9, Windows
Search on Windows, and Baloo or Tracker on Linux where one is installed), and
also looks through the files itself, because that index can be missing or
behind; where there is no index, it only looks through the files itself. The passages it finds go to your chat
model as part of the conversation, as a file the model reads does, and web
access closes for the rest of that reply.

**Asking before the web** (off by default; from the release after 1.10.9).
With *Ask me before each search and page read* on, each search, with who
receives it, and each page address is shown in a dialog first, and nothing is
sent until you agree.

Each provider processes that data under **its own terms and privacy policy**,
which you accept when you create an account with them. Links to each provider's
policy are shown in the app where you enable that provider.

The app makes no network connections beyond those listed in this section.
**One is automatic by default**, and it is the first row of the table: when the
chat view opens, at startup and after leaving Settings, the app asks your
Scaleway endpoint whether your key still works, which is what the coloured dot beside the model
name is reporting. It sends your key and nothing else — no message, nothing about
you or your machine. Turning off the key removes it; there is no setting that
suppresses it while a key is stored.

**A second automatic call exists only if you switch it on.** *Settings ▸ About ▸
Check for a new version when Sovatela starts* is off until you enable it. When
enabled, the app reads the same static version file that the *Check for updates*
button reads — no query string, nothing about you or your machine — and tells you
if a newer version exists. Nothing installs itself; updating remains a download
you choose.

It is there because a security fix otherwise reaches only the people who think to
press a button, and because the usual remedy for that — a mailing list — would
mean this project holding a database of email addresses to solve a notification
problem. It holds none: there is no sign-up, no account and no list, and this
call leaves nothing behind at the other end beyond an ordinary web request. The
[release feed](https://sovatela.eu/releases.atom) is the same trade made the
other way round, with your feed reader doing the asking.

**Being told about a new version collects nothing.** There is no mailing list
and no signup, and that is a deliberate choice rather than an omission: a list
of subscribers would be personal data held by the publisher, taken on to solve a
notification problem for a project whose whole claim is that it holds nothing
about you. Instead the subscription is at your end — a
[release feed](https://sovatela.eu/releases.atom) your reader fetches, or
GitHub's *Watch → Releases only*, which GitHub holds and the publisher never
sees. Neither involves telling anyone here who you are, and the application
itself does not fetch the feed; your reader does.

Everything else waits for you. The version and price files, and the engine
and model downloads, are reached by a button you press, the pages and the image delivery address by something you
asked for (a search, an image), and your cloud service only when you agree to
a download, with the one exception described just above and repeated here — because a summary that quietly drops it is how a policy comes to
contradict itself: *Check for a new version when Sovatela starts* is off by
default, and switching it on moves the version check from a press to the moment
the app opens. Nothing is reported about you or your machine, no remote resource
is loaded into the interface, and nothing installs itself — the version check
reads a static file and tells you what it said.

**This paragraph is corrected.** Through 1.6.0 it said that nothing happens on
its own and that nothing runs in the background. The launch connection check has
existed since before that was written, and [Security](../SECURITY.md) has
described it accurately since 1.5.2 while this page did not. A privacy policy
that is wrong about the one automatic call is worse than one that says nothing,
so it is stated here first and in the table above.

### On iPhone and iPad

Sovatela for iPhone and iPad is installed from Apple's App Store, or by
testers through Apple's TestFlight. It does the same things with fewer
destinations, and this subsection is where it differs from the rest of § 3
and § 4.

**What it stores.** Conversations, attachments and pictures, About you, your
instructions, remembered facts and projects are files in the app's own
storage on the device. They cannot be read while the device is locked (iOS
Data Protection), and they are excluded from iCloud Backup and computer
backups, so restoring a device does not bring them back. Three switches
(recording, quick answers, suggested memories) are kept in the app's ordinary
preferences, which a backup does include. Keys are kept in the device's
Keychain: readable only while it is unlocked, never synced to your other
devices and never in a backup. Deleting the app deletes its files, but iOS can
keep an app's Keychain entries after the app is gone, so remove your keys in
Settings first if that matters to you (and revoke them with the provider).

**What it sends.** The table above applies, with these differences:

- No *Check for updates*, no price check and no terminal access: the App
  Store delivers updates, prices are those bundled with the build, and there
  is no terminal on the device. The account APIs (Scaleway's and IONOS's)
  are used from 1.1, by *Make a key for the AI models only* and *Make a token
  for pictures only*, starting from the key or token saved on the device.
- The connection check (the table's first row) runs when the app opens, each
  time it returns to the foreground, and when you tap the status dot.
- Before a key is saved, the first screen says what is sent to Scaleway and
  asks you to agree. Search and image providers are off until you set them
  up in Settings, where the same is said for each.
- Pages the model reads, and the image delivery address, are fetched from the
  device as § 4 describes, with addresses on your own network refused.
- Artifacts run in a web view with every network request blocked by rule
  and every navigation refused. This is tested in the app's own test suite
  against a listener in the iOS simulator; it has not been independently
  reviewed.
- Documents and scanned pages are read on the device (scanned pages by the
  device's own text recognition); only their text is sent, as part of your
  message.
- Chat with a model on the device itself, reading pictures on it, workspace
  search and asking before the web are desktop features; the iPhone and iPad
  app has none of them.

**Apple.** Apple delivers the app and handles your Apple Account under its own
terms; the publisher sees none of that, only aggregate counts in App Store
Connect (downloads, and usage figures from people who chose to share them).
If you chose, in iOS Settings → Privacy & Security → Analytics &
Improvements, to share with app developers, Apple passes crash reports for
this app to the publisher. **Through TestFlight**, Apple also passes on crash
reports from testers, and any feedback a tester chooses to send (text and
screenshots), with the tester's name or email address as TestFlight knows it.
A crash report describes the device, its iOS version and the code that was
running when the app stopped. The publisher reads them in App Store Connect
and Xcode, does not copy them elsewhere, and uses them only to fix the app.

## 5. Legal basis and roles

The publisher is a controller for one narrow thing:

| What | Legal basis |
| --- | --- |
| **Direct correspondence** — support, security and privacy email | Legitimate interests (Art. 6(1)(f)): answering the message you sent |
| **Crash reports and TestFlight feedback** that Apple passes on (iPhone and iPad, § 4) | Legitimate interests (Art. 6(1)(f)): finding and fixing faults in the app. Apple holds them under its retention rules; the publisher keeps no copy |

That is the whole of it. The website is not a second entry — it is hosted by
GitHub Pages, and we keep no logs of it. See § 6.

The application itself is outside this. It has no server component and sends the
publisher nothing, so there is no processing to have a basis for — the publisher
is **not a controller and not a processor of your conversations**, and has no
access to them.

Your relationship with Scaleway and your other providers is direct: your
account, your key, their terms. The publisher is not a party to it and cannot
act on your behalf there.

## 6. Website

`https://sovatela.eu` — the download page and these policy pages.

The site is **hosted by GitHub Pages**. We run no server for it, so we keep no
access logs and receive no visitor data — not your IP address, not which pages
you read, not what you downloaded. There is nothing for us to hand over,
because there is nothing for us to hold.

**The site sets no cookies and runs no analytics.** There is no tracking script,
no tag manager, and no consent banner, because there is nothing to consent to.

GitHub serves the pages and the installer downloads, and processes requests —
including your IP address — under
[GitHub's privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement),
as it would for any site it hosts. We do not receive that data and cannot
access it.

Aggregate counts are the one thing we can see: GitHub reports how many times
each release file has been downloaded, and page-view totals for a public
repository. Both are numbers only — no IP addresses, no identifiers, and
nothing that distinguishes one visitor from another.

## 7. Your rights

Under the GDPR you have rights of access, rectification, erasure, restriction,
portability, and objection.

For **data held by the publisher**: the application sends us nothing and the
website gives us nothing, so in practice this is only the correspondence you
have sent us. Contact `info@anaubi.com`; we respond within one month.

For **data on your device**: you exercise these rights directly — the data is in
files you own, and the app can delete them for you.

For **data held by Scaleway or other providers**: contact them. We cannot act on
your behalf, as we have no relationship with your account there.

You may lodge a complaint with `Datatilsynet (the Danish Data Protection Agency)`.

## 8. Security

Keys are stored in the OS credential store, never in files. Generated artifacts
run sandboxed, with no access to your files or the app, and cannot load
anything from the network; on Windows and Linux they can still open a
connection to a host they name, as § 4 describes. *Corrected:* this said they
had no network access. See
[`SECURITY.md`](../SECURITY.md), which documents what the design does *not*
protect against as well as what it does.

## 9. Changes

Material changes get a new "last updated" date above and a note in the release
notes. Prior versions are available on request.

<!-- public:end -->

---

## Reviewer's checklist

- [ ] Confirm the controller analysis in §5 is complete — this was also stated
      inline in §5 until 1.6.0, where it rendered onto the public page. The
      question is unchanged: whether publishing software that facilitates a
      transfer to a provider creates any residual obligation, which is the one
      unusual question this product raises
- [x] §6 website processing — **removed rather than documented.** The site was
      self-hosted and its nginx logs recorded IP addresses, which would have
      required a log format, a truncation decision, a retention period, a
      legitimate-interests balancing test and a second-purpose declaration for
      the visit counts. Moving to GitHub Pages on 2026-08-10 deleted the
      processing instead. §6 now states what is true: no server, no logs, no
      cookies, no analytics, GitHub as host under its own statement, and only
      aggregate counts visible to us
- [ ] If a CDN or proxy is ever placed in front of the site, it becomes a
      recipient and must be named in §6, with a transfer basis if it sits
      outside the EU. Note that Cloudflare typically sets a `__cf_bm` cookie,
      which would also retire the "no cookies" claim
- [x] Minimum age — **no section needed**. Art. 8 engages only where a service
      processes a child's data on the basis of consent; the publisher processes
      none of the user's data through the app, and website logs run on
      legitimate interests, so the trigger never fires. A bare "not directed at
      children" line would have been a claim with nothing behind it. The one
      true statement — that using the app needs a provider account, which the
      provider requires capacity to hold — belongs in `TERMS.md`, not here
- [x] Art. 27 EU representative — **not required**; the publisher is established
      in Denmark, and Art. 27 applies only to controllers outside the Union
- [ ] Fill every `[PLACEHOLDER]` — see `PUBLISHER.md`
