//! Keeping generated code off the network.
//!
//! An artifact runs in a sandboxed frame under `default-src 'none'`, which
//! stops it loading anything. It did not stop a `<link rel="preconnect">`:
//! WebKit looked the named host up and opened a connection to it, which tells
//! whoever runs that host that the artifact ran, and from where, and can carry
//! what the artifact holds in the name it looks up (the 1.10.6 review, A1).
//!
//! The window itself loads nothing over the network: its pages come from the
//! app, its requests to the app go over `ipc:`, and everything that does reach
//! the internet is made in Rust. So the window's engine can be told to refuse
//! the network outright, which costs the window nothing.
//!
//! - **macOS:** a content rule list blocking `http(s)` and `ws(s)` is attached
//!   to the main webview, and WebKit applies it to preconnects as well as to
//!   loads. Measured: the review's connecting variants reached a local
//!   listener without the list and nothing reached it with the list, while the
//!   artifact still ran. A proxy on the data store was not used for
//!   preconnects at all.
//! - **Linux:** the same list, attached through WebKitGTK's content filters.
//!   It is the same engine; the app's pages there are `tauri:`, `ipc:` and
//!   `artifact:` addresses, as on macOS, so the rules cannot block the app.
//! - **Windows:** WebView2 serves the app from `http://*.localhost`, which a
//!   rule of that shape would block. Instead the engine is started with every
//!   connection sent to a proxy whose name cannot be looked up, the usual
//!   exemption for this computer's own addresses removed, and every name
//!   lookup refused but the app's own `*.localhost` ones ([`windows_args`]).
//!
//! **Each is then proved on the machine** ([`prove`]): Sovatela listens on a
//! random local port, the window is asked to preconnect and prefetch to it,
//! and if anything arrives the block is not working and artifacts stay off.
//! It fails closed throughout: until the block is attached and the proof has
//! passed, artifacts are not run (see [`ready`]).
//!
//! [`harden`] is applied everywhere as well, as a second layer.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

const PENDING: u8 = 0;
const IN_PLACE: u8 = 1;
const FAILED: u8 = 2;
/// Attached, and not yet proved.
const ATTACHED: u8 = 3;

static STATE: AtomicU8 = AtomicU8::new(PENDING);
static FAILURE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Every address on the network, refused. The dev build's own server is let
/// through, or `tauri dev` could not load the interface it serves.
pub fn rules() -> String {
    let mut rules = vec![
        r#"{"trigger":{"url-filter":"^https?://"},"action":{"type":"block"}}"#,
        r#"{"trigger":{"url-filter":"^wss?://"},"action":{"type":"block"}}"#,
    ];
    if cfg!(debug_assertions) {
        rules.push(
            r#"{"trigger":{"url-filter":"^https?://localhost:1420/"},"action":{"type":"ignore-previous-rules"}}"#,
        );
        rules.push(
            r#"{"trigger":{"url-filter":"^wss?://localhost:1420/"},"action":{"type":"ignore-previous-rules"}}"#,
        );
    }
    format!("[{}]", rules.join(","))
}

/// The proxy every connection from the Windows window is sent to. `.invalid`
/// is reserved never to resolve, and the lookup rules refuse it as well, so
/// a connection fails before a packet leaves.
const NOWHERE: &str = "sovatela-no-network.invalid";

/// WebView2's start-up arguments on Windows. They replace wry's own, whose
/// three are repeated first. `debug` lets the dev build reach its own server.
pub fn windows_args(debug: bool) -> String {
    let mut bypass = String::from("<-loopback>");
    let mut lookups = String::from("MAP * ~NOTFOUND, EXCLUDE *.localhost");
    if debug {
        bypass.push_str(";localhost:1420");
        lookups.push_str(", EXCLUDE localhost");
    }
    format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --proxy-server=http://{NOWHERE}:9 --proxy-bypass-list={bypass} \
         --host-resolver-rules=\"{lookups}\""
    )
}

/// Attach the block to `window`'s webview. Compiling the list is asynchronous
/// and takes milliseconds; `ready` reports whether it has landed.
#[cfg(target_os = "macos")]
pub fn install<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) {
    let attached = window.with_webview(|platform| unsafe {
        use objc2::MainThreadMarker;
        use objc2_foundation::{NSError, NSString};
        use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore, WKWebView};

        let Some(mtm) = MainThreadMarker::new() else {
            fail("the webview was not reached on the main thread".into());
            return;
        };
        let view: &WKWebView = &*(platform.inner() as *const WKWebView);
        let controller = view.configuration().userContentController();
        let Some(store) = WKContentRuleListStore::defaultStore(mtm) else {
            fail("WebKit offered no content rule store".into());
            return;
        };
        let done =
            block2::RcBlock::new(
                move |list: *mut WKContentRuleList, err: *mut NSError| match list.as_ref() {
                    Some(list) => {
                        controller.addContentRuleList(list);
                        attached();
                    }
                    None => fail(
                        err.as_ref()
                            .map(|e| e.localizedDescription().to_string())
                            .unwrap_or_else(|| "WebKit did not compile the rule list".into()),
                    ),
                },
            );
        store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
            Some(&NSString::from_str("sovatela-no-network")),
            Some(&NSString::from_str(&rules())),
            Some(&done),
        );
    });
    if let Err(e) = attached {
        fail(e.to_string());
    }
}

/// Attach the block on Linux: the same rule list, compiled by WebKitGTK into
/// `store_dir` and added to the main webview's content manager.
#[cfg(target_os = "linux")]
pub fn install<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>, store_dir: std::path::PathBuf) {
    let attached = window.with_webview(move |platform| unsafe {
        use glib::translate::ToGlibPtr;
        use webkit2gtk::WebViewExt;

        let Some(manager) = platform.inner().user_content_manager() else {
            fail("WebKitGTK offered no content manager".into());
            return;
        };
        if let Err(e) = std::fs::create_dir_all(&store_dir) {
            fail(format!("could not create {} ({e})", store_dir.display()));
            return;
        }
        let Some(path) = store_dir
            .to_str()
            .and_then(|p| std::ffi::CString::new(p).ok())
        else {
            fail(format!(
                "{} is not a usable folder name",
                store_dir.display()
            ));
            return;
        };
        let store = webkit2gtk_sys::webkit_user_content_filter_store_new(path.as_ptr());
        if store.is_null() {
            fail("WebKitGTK offered no content filter store".into());
            return;
        }
        let source = rules();
        let bytes = glib_sys::g_bytes_new(source.as_ptr().cast(), source.len());
        let id = c"sovatela-no-network";
        // The callback owns one reference to the manager and the store.
        let manager: *mut webkit2gtk_sys::WebKitUserContentManager = manager.to_glib_full();
        webkit2gtk_sys::webkit_user_content_filter_store_save(
            store,
            id.as_ptr(),
            bytes,
            std::ptr::null_mut(),
            Some(linux_saved),
            manager.cast(),
        );
        glib_sys::g_bytes_unref(bytes);
    });
    if let Err(e) = attached {
        fail(e.to_string());
    }
}

#[cfg(target_os = "linux")]
unsafe extern "C" fn linux_saved(
    source: *mut gobject_sys::GObject,
    result: *mut gio_sys::GAsyncResult,
    data: glib_sys::gpointer,
) {
    let store: *mut webkit2gtk_sys::WebKitUserContentFilterStore = source.cast();
    let manager: *mut webkit2gtk_sys::WebKitUserContentManager = data.cast();
    let mut error: *mut glib_sys::GError = std::ptr::null_mut();
    let filter =
        webkit2gtk_sys::webkit_user_content_filter_store_save_finish(store, result, &mut error);
    if filter.is_null() {
        let why = if error.is_null() {
            "WebKitGTK did not compile the rule list".to_string()
        } else {
            let message = std::ffi::CStr::from_ptr((*error).message)
                .to_string_lossy()
                .into_owned();
            glib_sys::g_error_free(error);
            message
        };
        fail(why);
    } else {
        webkit2gtk_sys::webkit_user_content_manager_add_filter(manager, filter);
        webkit2gtk_sys::webkit_user_content_filter_unref(filter);
        attached();
    }
    gobject_sys::g_object_unref(manager.cast());
    gobject_sys::g_object_unref(store.cast());
}

/// On Windows the block is in the arguments the window was created with
/// ([`windows_args`]); the proof says whether the engine took them.
#[cfg(target_os = "windows")]
pub fn install() {
    attached();
}

fn fail(why: String) {
    *FAILURE.lock().unwrap() = why;
    STATE.store(FAILED, Ordering::SeqCst);
}

/// Runs JavaScript in the main window. Set when its page has loaded.
type Eval = Box<dyn Fn(&str) -> Result<(), String> + Send>;
static EVAL: std::sync::Mutex<Option<Eval>> = std::sync::Mutex::new(None);
static PROVING: AtomicBool = AtomicBool::new(false);

/// The block is attached; prove it once the page can be asked to try.
fn attached() {
    if STATE
        .compare_exchange(PENDING, ATTACHED, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        maybe_prove();
    }
}

/// The main window's page has loaded: `eval` runs script in it.
pub fn page_loaded(eval: Eval) {
    *EVAL.lock().unwrap() = Some(eval);
    maybe_prove();
}

/// Starts the proof when both the block and the page are there, once.
fn maybe_prove() {
    if STATE.load(Ordering::SeqCst) != ATTACHED || EVAL.lock().unwrap().is_none() {
        return;
    }
    if PROVING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| match prove(PROOF_WAIT) {
        Ok(()) => {
            let _ = STATE.compare_exchange(ATTACHED, IN_PLACE, Ordering::SeqCst, Ordering::SeqCst);
            eprintln!("artifacts: the network block is in place and proved");
        }
        Err(why) => {
            eprintln!("artifacts: switched off, {why}");
            fail(why);
        }
    });
}

/// How long the proof waits for a connection that should never come. A
/// preconnect is made at once; seconds are ample.
const PROOF_WAIT: Duration = Duration::from_millis(2500);

/// The script the proof runs in the window: what an artifact would do to
/// reach out, aimed at `port` on this computer, by address and by a
/// `.localhost` name (which Windows' lookup rules let through).
fn proof_script(port: u16) -> String {
    format!(
        "(()=>{{for(const[r,h]of[['preconnect','http://127.0.0.1:{port}/'],\
         ['preconnect','http://sovatela-proof.localhost:{port}/'],\
         ['prefetch','http://127.0.0.1:{port}/prefetch'],\
         ['dns-prefetch','http://sovatela-proof.localhost:{port}/']]){{\
         const l=document.createElement('link');l.rel=r;l.href=h;\
         document.head.appendChild(l);setTimeout(()=>l.remove(),5000)}}}})()"
    )
}

/// Listen on a random port of this computer, have the window try to reach
/// it, and fail if anything does.
fn prove(wait: Duration) -> Result<(), String> {
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .map_err(|e| format!("the check could not listen ({e})"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("the check could not listen ({e})"))?
        .port();
    {
        let eval = EVAL.lock().unwrap();
        let eval = eval
            .as_ref()
            .ok_or_else(|| "the window was not there to check".to_string())?;
        eval(&proof_script(port)).map_err(|e| format!("the check could not run ({e})"))?;
    }
    nothing_arrives(&listener, wait)
}

/// `Ok` if no connection reaches `listener` within `wait`.
fn nothing_arrives(listener: &std::net::TcpListener, wait: Duration) -> Result<(), String> {
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("the check could not listen ({e})"))?;
    let until = std::time::Instant::now() + wait;
    while std::time::Instant::now() < until {
        match listener.accept() {
            Ok(_) => {
                return Err(
                    "a test connection from the window got through, so the window can \
                            reach the network"
                        .into(),
                )
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(e) => return Err(format!("the check stopped ({e})")),
        }
    }
    Ok(())
}

/// Whether an artifact may run: only once the block is attached and proved.
pub fn ready() -> Result<(), String> {
    match STATE.load(Ordering::SeqCst) {
        IN_PLACE => Ok(()),
        PENDING | ATTACHED => {
            Err("Artifacts are still being set up. Try again in a moment.".into())
        }
        _ => Err(format!(
            "Artifacts are switched off: the protection that keeps them off the network could \
             not be put in place ({}). Restarting Sovatela may help.",
            FAILURE.lock().unwrap()
        )),
    }
}

/// Link hints that make the engine reach out without loading anything.
const HINTS: &[&str] = &[
    "preconnect",
    "dns-prefetch",
    "prefetch",
    "preload",
    "modulepreload",
    "prerender",
];

/// Runs before anything the model wrote: a link created by script with one of
/// these hints has it dropped before the link is inserted.
const NEUTRALISE: &str = "<script>(()=>{const H=/^(preconnect|dns-prefetch|prefetch|preload|modulepreload|prerender)$/i;\
const keep=v=>String(v).split(/\\s+/).filter(t=>!H.test(t)).join(' ');\
const L=HTMLLinkElement.prototype,d=Object.getOwnPropertyDescriptor(L,'rel');\
Object.defineProperty(L,'rel',{get(){return d.get.call(this)},set(v){d.set.call(this,keep(v))},configurable:false});\
const sa=Element.prototype.setAttribute;Element.prototype.setAttribute=function(n,v){\
return sa.call(this,n,this instanceof HTMLLinkElement&&String(n).toLowerCase()==='rel'?keep(v):v)};\
const add=DOMTokenList.prototype.add;DOMTokenList.prototype.add=function(...t){return add.apply(this,t.filter(x=>!H.test(x)))};\
})();</script>";

/// Interim hardening, applied on every platform before an artifact is staged.
///
/// Strips the hints above from every `<link` tag as written, and prepends
/// `NEUTRALISE` for links created later. **It can be got past** — an entity
/// inside the attribute value, or a link cloned from a template, are two ways —
/// which is why macOS does not rely on it.
pub fn harden(html: &str) -> String {
    let tag = regex::Regex::new(r"(?is)<link\b[^>]*>").unwrap();
    let rel = regex::Regex::new(r#"(?is)\brel\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap();
    let stripped = tag.replace_all(html, |t: &regex::Captures| {
        rel.replace_all(&t[0], |r: &regex::Captures| {
            let value = r[1].trim_matches(['"', '\'']);
            let kept: Vec<&str> = value
                .split_whitespace()
                .filter(|v| !HINTS.iter().any(|h| v.eq_ignore_ascii_case(h)))
                .collect();
            format!("rel=\"{}\"", kept.join(" "))
        })
        .into_owned()
    });
    // After a doctype, not before it: anything ahead of `<!doctype html>`
    // puts the page in quirks mode, which changes how it lays out.
    let doctype = regex::Regex::new(r"(?is)^\s*<!doctype[^>]*>").unwrap();
    match doctype.find(&stripped) {
        Some(d) => format!(
            "{}{NEUTRALISE}{}",
            &stripped[..d.end()],
            &stripped[d.end()..]
        ),
        None => format!("{NEUTRALISE}{stripped}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_block_every_network_scheme() {
        let rules: serde_json::Value = serde_json::from_str(&rules()).unwrap();
        let filters: Vec<&str> = rules
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["action"]["type"] == "block")
            .map(|r| r["trigger"]["url-filter"].as_str().unwrap())
            .collect();
        assert_eq!(filters, ["^https?://", "^wss?://"]);
        // WebKit's rule regexes have no alternation; one that used it did not
        // compile, which is how the first attempt at this failed.
        assert!(filters.iter().all(|f| !f.contains('|')));
    }

    #[test]
    fn windows_sends_every_connection_nowhere() {
        let release = windows_args(false);
        // wry's own three, which these replace.
        assert!(
            release.starts_with("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ")
        );
        assert!(release.contains("--proxy-server=http://sovatela-no-network.invalid:9"));
        // Not even this computer's own addresses skip the proxy.
        assert!(release.contains("--proxy-bypass-list=<-loopback> "));
        assert!(release.contains(r#"--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE *.localhost""#));
        assert!(!release.contains("1420"));
        let debug = windows_args(true);
        assert!(debug.contains("--proxy-bypass-list=<-loopback>;localhost:1420 "));
        assert!(debug.contains("EXCLUDE localhost\""));
    }

    /// Windows makes the main window itself, with the blocking arguments, so
    /// tauri.windows.conf.json must hold the same window marked not to be
    /// made, and nothing else.
    #[test]
    fn the_windows_window_is_the_configured_one() {
        let main: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let windows: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.windows.conf.json")).unwrap();
        let mut expected = main["app"]["windows"][0].clone();
        assert_eq!(expected["label"], "main");
        expected["create"] = false.into();
        assert_eq!(
            windows,
            serde_json::json!({ "app": { "windows": [expected] } })
        );
    }

    #[test]
    fn the_proof_tries_what_an_artifact_would() {
        let js = proof_script(51234);
        for want in [
            "'preconnect','http://127.0.0.1:51234/'",
            "'preconnect','http://sovatela-proof.localhost:51234/'",
            "'prefetch','http://127.0.0.1:51234/prefetch'",
            "'dns-prefetch'",
        ] {
            assert!(js.contains(want), "{want} missing: {js}");
        }
        assert!(js.starts_with("(()=>{") && js.ends_with("})()"), "{js}");
    }

    #[test]
    fn the_proof_fails_when_a_connection_arrives_and_passes_when_none_does() {
        let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        assert!(nothing_arrives(&quiet, Duration::from_millis(200)).is_ok());

        let reached = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = reached.local_addr().unwrap().port();
        let knock = std::thread::spawn(move || std::net::TcpStream::connect(("127.0.0.1", port)));
        let result = nothing_arrives(&reached, Duration::from_secs(5));
        knock.join().unwrap().unwrap();
        assert!(result.unwrap_err().contains("got through"));
    }

    #[test]
    fn hints_are_stripped_from_links_as_written() {
        let html = r#"<link rel="preconnect" href="http://a"><LINK REL=dns-prefetch href=//b>
<link href="x.css" rel='stylesheet preload'><link rel="icon" href="i.png">"#;
        let out = harden(html);
        let body = out.strip_prefix(NEUTRALISE).unwrap();
        for hint in HINTS {
            assert!(
                !body.to_lowercase().contains(hint),
                "{hint} survived: {body}"
            );
        }
        assert!(body.contains(r#"rel="stylesheet""#));
        assert!(body.contains(r#"rel="icon""#));
    }

    #[test]
    fn the_neutraliser_runs_before_anything_the_model_wrote() {
        assert!(harden("<p>x</p>").starts_with("<script>"));
        assert!(harden("").starts_with(NEUTRALISE));
        // But after a doctype, which must stay first.
        let out = harden("<!DOCTYPE html>\n<html><script>mine()</script>");
        assert!(out.starts_with("<!DOCTYPE html>"));
        assert!(out.find(NEUTRALISE).unwrap() < out.find("mine()").unwrap());
    }
}
