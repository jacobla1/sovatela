<script module>
  // How long the pairing code stays up. It is the sync key itself.
  export const CODE_SECONDS = 60;
</script>

<script>
  // Settings → Sync with your iPhone. Shown only when the backend says sync is
  // available (`sync_status`, `src-tauri/src/sync/mod.rs`), which it doesn't
  // until the engine that reads and writes the folder is in the build. The
  // commands this calls come with that engine; every confirmation is a native
  // dialog in Rust, as for "Delete all data", so the page can't approve its own
  // request and nobody meets two dialogs for one decision.
  //
  // The words here are the ones the documentation will use
  // (docs/DRAFT-SYNC-DOCS.md, local): what syncs, what never does, what Apple
  // still sees, and what stopping and removing a device do (owner's decisions,
  // 2026-11-19).
  import { invoke } from "@tauri-apps/api/core";

  /**
   * @typedef {{ id: string, name: string, kind: string, last_seen_ms: number, this_device: boolean, needs_pairing?: boolean }} Device
   * @typedef {{ available: boolean, on: boolean, folder: string | null, devices: Device[], problem: string | null }} Status
   */

  /** @type {{ status: Status, recording: boolean, onChanged?: () => void }} */
  let { status, recording, onChanged } = $props();

  let busy = $state(false);
  let actionError = $state("");
  /** The pairing code as an image, while it is shown; null otherwise. */
  let code = $state(null);
  let left = $state(0);
  let tick = null;

  const kindName = (kind) => (kind === "mac" ? "Mac" : kind === "iphone" ? "iPhone" : kind);

  function lastSeen(d) {
    if (d.this_device) return "This Mac";
    if (d.needs_pairing) return "Needs to pair again: show the code, then scan it on that device";
    if (!d.last_seen_ms) return "Not synced yet";
    return `Last synced ${new Date(d.last_seen_ms).toLocaleString()}`;
  }

  /** Runs a sync command; a declined native dialog is not an error. */
  async function run(cmd, args) {
    actionError = "";
    busy = true;
    try {
      await invoke(cmd, args);
      onChanged?.();
    } catch (e) {
      const reason = String(e?.message ?? e);
      if (reason !== "cancelled") actionError = reason;
    } finally {
      busy = false;
    }
  }

  // Only an image the backend drew is shown: a data URL of an SVG or a PNG.
  const isCodeImage = (s) =>
    typeof s === "string" && /^data:image\/(svg\+xml|png);base64,[A-Za-z0-9+/=]+$/.test(s);

  async function showCode() {
    actionError = "";
    try {
      const shown = await invoke("sync_show_code");
      if (!isCodeImage(shown?.image)) {
        actionError = "The pairing code could not be shown.";
        hideCode();
        return;
      }
      code = shown.image;
      left = CODE_SECONDS;
      clearInterval(tick);
      tick = setInterval(() => {
        left -= 1;
        if (left <= 0) hideCode();
      }, 1000);
    } catch (e) {
      actionError = String(e?.message ?? e);
    }
  }

  /** Takes the code down, here and in the backend (which lets the window be
   *  captured again). Safe to call when nothing is shown. */
  function hideCode() {
    const wasShown = code !== null;
    clearInterval(tick);
    tick = null;
    code = null;
    left = 0;
    if (wasShown) invoke("sync_hide_code").catch(() => {});
  }

  // Leaving the window hides the code: someone who switches away has stopped
  // pairing, and a code left up is a key left on the screen.
  $effect(() => {
    const onBlur = () => hideCode();
    const onVisibility = () => {
      if (document.visibilityState === "hidden") hideCode();
    };
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onVisibility);
      hideCode();
    };
  });
</script>

{#if status.problem}
  <p class="warn-text" role="alert">{status.problem}</p>
{/if}

{#if !status.on}
  <p class="hint">
    Keep your chats, projects and personal context the same on this Mac and your
    iPhone. They are <strong>sealed on this Mac with a key only your devices
    hold</strong>, then kept in a folder in your iCloud Drive. Apple stores the
    sealed files and can't read them, and neither can we. Sync is off until you
    turn it on.
  </p>
  <div class="sync-lists">
    <div>
      <h4>What syncs</h4>
      <ul>
        <li>Chats, with their images</li>
        <li>Projects, with their reference files</li>
        <li>About you, custom instructions and remembered facts</li>
      </ul>
    </div>
    <div>
      <h4>What never syncs</h4>
      <ul>
        <li>Any API key: each device has its own</li>
        <li>Your switches: recording, Quick answers, auto-memory</li>
        <li>The usage and cost tally, and terminal access</li>
      </ul>
    </div>
  </div>
  <p class="fineprint">
    Apple can still see how many devices sync, roughly how many chats and
    projects there are, how large each sealed file is and when each device
    syncs: the shape of your history, not what is in it. Advanced Data
    Protection is not needed. If you lose every device that holds the key, the
    synced copy can't be opened by anyone, us included; the chats on each
    device stay.
  </p>
  <div class="actions">
    <button class="primary" disabled={busy} onclick={() => run("sync_turn_on")}>
      Turn on sync…
    </button>
  </div>
{:else}
  <p class="hint">
    Syncing through <strong>{status.folder ?? "your iCloud Drive folder"}</strong>.
  </p>
  <h4 id="sync-devices">Devices</h4>
  <ul class="sync-devices" aria-labelledby="sync-devices">
    {#each status.devices as d (d.id)}
      <li>
        <span class="sync-device-name">{d.name}</span>
        <span class="sync-device-meta">{kindName(d.kind)} · {lastSeen(d)}</span>
        {#if !d.this_device}
          <button
            class="link"
            disabled={busy}
            aria-label={`Remove ${d.name} from sync`}
            onclick={() => run("sync_remove_device", { device: d.id })}
          >
            Remove…
          </button>
        {/if}
      </li>
    {/each}
  </ul>
  <p class="fineprint">
    Removing a device makes a new key, and this Mac seals everything again with
    it. That protects what is written afterwards; it can't take back what the
    removed device already read. Any other iPhone then asks to pair again.
  </p>

  {#if code}
    <div class="sync-code">
      <img src={code} alt="Pairing code for your iPhone" width="220" height="220" />
      <div class="sync-code-text">
        <p class="hint">
          On your iPhone, open Sovatela, then <em>Settings → Sync → Scan code</em>.
        </p>
        <p class="fineprint">
          <strong>This code is the sync key.</strong> Anyone who photographs it
          and can also get into your iCloud account could read your synced
          chats. Screenshots and screen recordings don't show it, and it hides
          after a minute or when you leave this window.
        </p>
        <p class="fineprint" aria-hidden="true">Hides in {left} s</p>
        <button class="ghost" onclick={hideCode}>Hide the code</button>
      </div>
    </div>
  {:else}
    <div class="actions">
      <button class="primary" disabled={busy} onclick={showCode}>Add an iPhone…</button>
    </div>
  {/if}

  {#if !recording}
    <p class="hint">
      Recording is off, so nothing new is written to the sync folder either.
    </p>
  {/if}

  <div class="actions">
    <button class="danger" disabled={busy} onclick={() => run("sync_stop")}>Stop syncing…</button>
  </div>
  <p class="fineprint">
    Stopping removes this Mac's part of the sync folder and the key on this Mac.
    Your other devices keep their copies, and the chats on this Mac stay. The
    last device to stop also removes the folder's sync record.
  </p>
{/if}

{#if actionError}
  <p class="warn-text" role="alert">{actionError}</p>
{/if}

<style>
  .sync-lists {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--sp-3);
    margin: var(--sp-2) 0;
  }
  .sync-lists h4,
  h4 {
    margin: var(--sp-2) 0 var(--sp-1);
    font-size: var(--fs-sm);
  }
  .sync-lists ul {
    margin: 0;
    padding-left: var(--sp-4);
    font-size: var(--fs-sm);
  }
  .sync-devices {
    list-style: none;
    margin: 0 0 var(--sp-2);
    padding: 0;
  }
  .sync-devices li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--sp-2);
    padding: var(--sp-2) 0;
    border-bottom: 1px solid var(--border);
  }
  .sync-device-name {
    font-weight: 600;
  }
  .sync-device-meta {
    color: var(--muted);
    font-size: var(--fs-sm);
    flex: 1;
  }
  .sync-code {
    display: flex;
    flex-wrap: wrap;
    gap: var(--sp-4);
    align-items: flex-start;
    padding: var(--sp-3);
    margin: var(--sp-2) 0;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    background: var(--panel);
  }
  .sync-code img {
    /* A QR code needs a light quiet zone in either theme to scan. */
    background: #fff;
    padding: var(--sp-2);
    border-radius: var(--r-sm);
  }
  .sync-code-text {
    flex: 1;
    min-width: 200px;
  }
</style>
