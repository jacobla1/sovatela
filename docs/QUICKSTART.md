# Quick-start guide

From a fresh install to your first answer. About five minutes, most of it
waiting for Scaleway to email you.

---

## 1. Get a Scaleway API key

Sovatela has no AI of its own — it uses your Scaleway account, and Scaleway
bills you directly for what you use. This is the only thing you need; every
other feature is optional.

1. Create an account at
   [console.scaleway.com/register](https://console.scaleway.com/register).
2. Go to **IAM → API keys** and generate a key
   ([console.scaleway.com/iam/api-keys](https://console.scaleway.com/iam/api-keys)).
   Leave **Myself** as the bearer, pick **No** for Object Storage, and set an
   **expiry date** — a year is a good default. See *A key that expires* below
   for why, and for the case against. A key for *Myself* can do anything you
   can on Scaleway; *A key for the AI models only*, below, says when that
   matters and how to make one that cannot.
3. Copy the **secret key** — Scaleway shows it once, so do it before closing
   that window. Missed it? Generate another; old keys keep working until you
   delete them, so a spare costs nothing.

### A key for the AI models only

**Make one if you use terminal access (`claude-glm`), or if your Scaleway
account holds anything besides Sovatela.** For anyone else it is optional.

A Scaleway key can do whatever its bearer can. A key made for *Myself* carries
all of your own permissions: on an account you opened yourself, it could start
servers on your bill and, if you keep anything else there, read or delete it.
A key made for an application whose only permission is
**GenerativeApisModelAccess** can do one thing: ask the models for text, which
costs money and reads nothing. Terminal access is the case where a key is
easiest to lose: the coding agent it starts runs as you, and can obtain the
terminal key ([SECURITY.md](../SECURITY.md#credentials) says how). Scaleway
cannot cap what a key spends (its documentation says usage cannot be blocked
past a threshold), but you can set a **billing alert**.

**Sovatela can make it for you.** In *Settings → Scaleway API key*, paste the
key you have, open *Or let Sovatela make a key for the AI models only*, and
type that key's Access Key ID (it starts with `SCW`; Scaleway shows it beside
the secret). Then:
- Sovatela asks before making the application, the policy and the key below;
- it keeps the new key once that key reaches the models;
- it asks again before deleting the key you pasted.

The key it makes expires after a year, like the key you were advised to make.
On that day chat says the key was refused: make a key as you did the first
time, paste it, and run this again.

The pasted key is never stored. Deleting it also stops anything else that
uses it, such as the `scw` command, so keep it if something does. The
dialog says which key it is.

To do it yourself instead, in the console's **IAM** section
([console.scaleway.com/iam](https://console.scaleway.com/iam)):

1. **Applications → Create application.** Call it *Sovatela*.
2. **Policies → Create policy.** Choose the *Sovatela* application as the
   principal. In the rule, pick the permission set
   **GenerativeApisModelAccess** (under *Generative APIs*) and the scope
   **All projects**. Nothing else. Do not skip this step: an application with
   no policy can do nothing, Scaleway still lets you make a key for it, and
   Sovatela will then say the key was rejected. A new policy can take a minute
   or two to apply.
3. **API keys → Generate API key.** Choose the *Sovatela* application as the
   bearer, pick **No** for Object Storage, and set an expiry date.
4. Paste it into *Settings → Scaleway API key* (or *Settings → Terminal
   access* for the terminal), then delete the key it replaces in the console.

**Why "All projects".** Sovatela sends its requests to Scaleway's address for
your default Project. A policy limited to another Project would refuse them.

### A key that expires

Scaleway lets you give a key an expiry date, and it is worth using one.

Sovatela keeps your key in the operating system's credential store, never
shows it back to you after saving, and sends it only to Scaleway. But keys get
out in ways an application has no say over — a screenshot, a note you left
yourself, an old backup, a laptop you no longer have — and some it can only
limit (see *Credentials* in [SECURITY.md](../SECURITY.md#credentials)). An
expiry date is what limits how long any of that is worth anything to whoever
finds it.

**The cost is that chat stops on that day**, and the app cannot warn you in
advance, because it never sees the expiry date — only Scaleway knows it. What
it does instead is explain the failure when it happens: the status dot turns
red and a message says the key was refused, that an expiry date is the likeliest
reason, and that the fix is to generate a new one. Nothing you have saved is
affected, and it takes about a minute.

**Scaleway answers the same way for a key that expired, one that was revoked,
and one that was mistyped**, so the app names all three rather than guessing.

**Prefer not to be interrupted?** Choose **Never**. That is a reasonable
choice on a machine only you use — it just means the key stays valid until you
delete it yourself, so deleting it is then the only thing that stops it being
used.

**To renew:** open
[console.scaleway.com/iam/api-keys](https://console.scaleway.com/iam/api-keys),
generate a new key, paste it into *Settings → Scaleway API key*, and delete the
old one. Old keys keep working until deleted, so there is no gap.

> **What this costs.** You pay Scaleway per token, not a subscription. Typical
> chat use runs to a few cents a day. Sovatela's **Settings → Usage & cost**
> panel keeps a running estimate on your device so you can watch it — treat it
> as a floor rather than a bill, since it cannot see terminal-access usage or
> replies you stop early. Scaleway's invoice is the authority.

## 2. Add the key to Sovatela

On first launch the app opens on a welcome screen carrying these same three
steps — paste the key into step 3 and press **Connect**. If you skipped past it,
the same thing lives under **Settings → Scaleway API key**, and **Quick start**
in the header walks through it again at any time.

The app immediately makes a no-cost call to check the key works, and confirms
with **Connected**, showing the last few characters of what was actually stored.
The status dot beside "GLM-5.3 · Scaleway" in the header turns green.

The key goes straight into your operating system's credential store — macOS
Keychain, Windows Credential Manager, or the Linux Secret Service. It is never
written to a file and never shown back to you. Your OS may ask permission the
first time; on macOS choose **Always Allow** so it doesn't ask again.

## 3. Say something

Type in the box and press **Enter**. The reply streams in as it's written.

That's the whole core loop. Everything below is optional.

---

## Try these next

**Attach a file.** Click the paperclip and pick a PDF, Word document, ODT, or
any text or code file. The text is extracted on your machine and folded into the
conversation. Attach an image instead and it routes to a European vision model,
because GLM itself is text-only.

One thing to know about Word and ODT files: the body, headers, footers,
footnotes and endnotes are all sent — the last four after the body, under a
`[Headers, footers and notes]` label. **Comments and tracked-change deletions
are not**, and nothing warns you. If a note you want the model to see is a
comment rather than body text, paste it in or resolve it into the document
first.

*(Through 1.6.0 this said headers and footers were skipped too. They have been
read since 1.5.5; this page was not updated with the rest.)*

**Ask for something visual.** *"Chart the population of the Nordic countries"* or
*"build me a tip calculator"*. It renders live in a panel beside the chat, in a
sandbox with no access to your files, your keys, or the network.

**Turn on web search (🌐).** The model has a training cutoff and can't know
anything recent on its own. Connect a search provider in **Settings → Web
search** and the globe button lets it answer from current results with
citations. There are four options, differing in sovereignty, cost and setup
effort; Settings sets out each and links its privacy notes.

**Tell it about you.** **Settings → Memory & personalization** takes a few lines about who you are
and how you want replies written; they apply to every chat. When a conversation
wraps up it may propose a durable fact to remember, which you approve or reject.

**Group related work.** The ☰ sidebar holds **Projects** — named containers with
their own instructions and reference files, so a chat inside one starts with the
context already loaded.

**Give it a folder.** **Settings → Workspace** points the model at a directory it
can read and write: *"summarise these files"*, *"research this and save a
report.md"*. It asks before every write and cannot delete anything. Every file
a reply wrote is named under it. A plan or note the model wrote only to help
itself is marked *working note*, and **Remove working notes…** under the reply
moves them to the Trash (deletes them on Windows and Linux) once you are happy
with the result, after you confirm them by name. A note you have changed since
is kept. From 1.11.0.

---

## Things worth knowing early

**Quick answers (⚡)** skips the model's reasoning step — roughly 0.5s instead of
1.5s on a short exchange. It costs accuracy on anything involving numbers,
dates, or several steps, so it's off by default and replies written with it are
marked *Quick · lower accuracy*. Good for chat and rephrasing; leave it off for
anything you'd check.

**Your history is yours.** **Settings → Chat history** shows the folder, lets you
move it (a synced folder works, and follows you between machines), switch
recording off entirely, or delete everything in one step.

**If the text is too small**, **Settings → Appearance → Text size** scales the
whole interface up to 200%, which is what WCAG 1.4.4 asks for. A desktop app has no address bar to zoom with, and
neither macOS nor Windows passes its own text-size setting through to one, so
this is the control.

**Nothing is sent to the developer.** There is no Sovatela account and no
Sovatela server. Your messages go to the providers you configured. If you turn
web search on, the model can also open public pages it finds, anywhere in the
world, and the address it asks for can contain words from your conversation.

---

## If something isn't working

The status dot beside "GLM-5.3 · Scaleway" in the header is the first thing to
check. Hover it for the exact message, or click it to re-check:

| Dot | Meaning |
| --- | --- |
| Green | Connected to Scaleway |
| Red | Key rejected — expired, revoked or mistyped — or Scaleway returned an error |
| Amber | Can't reach Scaleway — check your internet connection |
| Amber, pulsing | Checking now |
| Grey | No API key connected — add one in Settings |

If you have reduced motion switched on in your system settings, the dots that
would pulse become unfilled rings instead, so "checking" still reads as
different from "settled".

Then see [Troubleshooting](TROUBLESHOOTING.md), or the [FAQ](FAQ.md).
