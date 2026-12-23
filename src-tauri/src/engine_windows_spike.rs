//! Can the built-in engine run on Windows? A spike, not a feature.
//!
//! On Windows the engine would run in an AppContainer with no capabilities,
//! as the document reader does (`doc_confinement_windows`): no network, and
//! none of the user's files but what is granted. The catch is that Windows
//! also blocks loopback TCP between an AppContainer and ordinary programs, so
//! Sovatela could not reach the engine's port. llama-server can listen on a
//! socket file instead (`--host <path>.sock`, AF_UNIX), and Windows governs a
//! socket file by its permissions rather than by the firewall that blocks
//! loopback. Whether that holds across the container boundary is not
//! documented anywhere this project found. These tests measure it with the
//! real engine, and two things the design depends on:
//!
//! 1. The engine, inside the container, answers over a socket file in its
//!    scratch folder, to this process outside it: health, a refused request
//!    without the key, and a chat completion.
//! 2. The same engine listening on 127.0.0.1 cannot be reached from outside,
//!    which is why the socket file is needed (or, if it can, a simpler design
//!    is open).
//! 3. Given a model outside the folders granted to the container, the engine
//!    cannot read it, and does not start.
//!
//! Every test is `#[ignore]`. They need the unpacked llama.cpp CPU build in
//! `SOVATELA_SPIKE_ENGINE_DIR` and a GGUF model in `SOVATELA_SPIKE_MODEL`, and
//! are run by `.github/workflows/windows-engine-spike.yml`, by hand only:
//!
//! ```text
//! cargo test --lib engine_windows_spike -- --ignored --nocapture --test-threads=1
//! ```

use crate::doc_confinement_windows::{Confined, Scratch};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Loading a 1.1 GB model on a CPU, from a cold disk, with room to spare.
const READY: Duration = Duration::from_secs(240);

struct Setup {
    /// Holds `scratch`; removed at the end.
    base: PathBuf,
    scratch: Scratch,
    engine: PathBuf,
    key: String,
}

fn env_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set")))
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The container's identity as text, for `icacls`. The spike borrows the
/// document reader's container; an engine of its own would get its own.
fn container_sid() -> String {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::FreeSid;
    use windows::Win32::Security::Isolation::DeriveAppContainerSidFromAppContainerName;
    let name: Vec<u16> = "com.anaubi.sovatela.doc"
        .encode_utf16()
        .chain([0])
        .collect();
    unsafe {
        let sid = DeriveAppContainerSidFromAppContainerName(PCWSTR(name.as_ptr()))
            .expect("the container's identity");
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut text).expect("the identity as text");
        let out = text.to_string().expect("the identity as text");
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        let _ = FreeSid(sid);
        out
    }
}

/// The scratch grant is read, write and delete, deliberately without
/// execute, and reaches only the folder's own entries. The engine's folder
/// needs read and execute, passed down to every file in it.
fn grant_read_execute(dir: &Path) {
    let status = std::process::Command::new("icacls")
        .arg(dir)
        .arg("/grant")
        .arg(format!("*{}:(OI)(CI)RX", container_sid()))
        .arg("/T")
        .arg("/Q")
        .status()
        .expect("icacls runs");
    assert!(status.success(), "icacls could not grant the engine folder");
}

/// A scratch folder granted to the container, holding a copy of the engine
/// (granted read and execute) and, when asked, of the model (which inherits
/// the folder's grant). The originals, where the workflow put them, are not
/// granted anything.
fn setup(tag: &str, copy_model: bool) -> Setup {
    // Short: a socket path must fit in 108 bytes.
    let base = std::env::temp_dir().join(format!("sv{tag}{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let scratch = Scratch::new(base.join("s")).expect("a scratch folder granted to the container");
    let engine = scratch.path().join("engine");
    copy_dir(&env_path("SOVATELA_SPIKE_ENGINE_DIR"), &engine);
    grant_read_execute(&engine);
    if copy_model {
        std::fs::copy(
            env_path("SOVATELA_SPIKE_MODEL"),
            scratch.path().join("model.gguf"),
        )
        .unwrap();
    }
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).unwrap();
    let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(scratch.path().join("engine.key"), &key).unwrap();
    Setup {
        base,
        scratch,
        engine,
        key,
    }
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

fn log_of(s: &Setup) -> String {
    std::fs::read_to_string(s.scratch.path().join("engine.log")).unwrap_or_default()
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(25)..].join("\n")
}

/// Start the engine inside the container, its output drained so a full pipe
/// cannot stall it, and its own log in the scratch folder.
fn start(s: &Setup, listen: &str, model: &Path) -> Confined {
    let line = format!(
        "{} {listen} --api-key-file {} --model {} --offline --no-webui --ctx-size 2048 \
         --parallel 1 --log-file {}",
        quoted(&s.engine.join("llama-server.exe")),
        quoted(&s.scratch.path().join("engine.key")),
        quoted(model),
        quoted(&s.scratch.path().join("engine.log")),
    );
    println!("SPIKE command line: {line}");
    let mut child = Confined::spawn(&line, &s.scratch).expect("the engine starts in the container");
    drop(child.stdin.take());
    if let Some(mut out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut sink = Vec::new();
            let _ = out.read_to_end(&mut sink);
        });
    }
    child
}

/// Wait until `ready` says so, or the engine exits, or time runs out.
/// `Ok(())` when ready; `Err` says which of the other two happened.
fn wait_for(child: &Confined, mut ready: impl FnMut() -> bool) -> Result<(), String> {
    let started = Instant::now();
    loop {
        if let Some(code) = child.try_exit_code() {
            return Err(format!("the engine exited with {code}"));
        }
        if ready() {
            return Ok(());
        }
        if started.elapsed() > READY {
            return Err("the engine was not ready in time".into());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// One HTTP request over an AF_UNIX socket, read to the end.
fn over_socket(path: &Path, request: &str) -> std::io::Result<String> {
    use windows::Win32::Networking::WinSock::{
        closesocket, connect, recv, send, setsockopt, socket, WSAGetLastError, WSAStartup,
        ADDRESS_FAMILY, AF_UNIX, SEND_RECV_FLAGS, SOCKADDR, SOCKADDR_UN, SOCK_STREAM, SOL_SOCKET,
        SO_RCVTIMEO, WSADATA,
    };
    let fail = |what: &str| std::io::Error::other(what.to_string());
    let bytes = path
        .to_str()
        .ok_or_else(|| fail("not a text path"))?
        .as_bytes();
    if bytes.len() >= 108 {
        return Err(fail("the socket path is too long"));
    }
    unsafe {
        let mut data = WSADATA::default();
        let rc = WSAStartup(0x0202, &mut data);
        if rc != 0 {
            return Err(fail(&format!("WSAStartup answered {rc}")));
        }
        let s = socket(i32::from(AF_UNIX), SOCK_STREAM, 0)
            .map_err(|e| fail(&format!("socket(AF_UNIX) failed ({e})")))?;
        let mut addr = SOCKADDR_UN {
            sun_family: ADDRESS_FAMILY(AF_UNIX),
            sun_path: [0; 108],
        };
        for (d, b) in addr.sun_path.iter_mut().zip(bytes) {
            *d = *b as i8;
        }
        let timeout: u32 = 120_000;
        let _ = setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, Some(&timeout.to_ne_bytes()));
        if connect(
            s,
            std::ptr::from_ref(&addr).cast::<SOCKADDR>(),
            std::mem::size_of::<SOCKADDR_UN>() as i32,
        ) != 0
        {
            let e = WSAGetLastError();
            let _ = closesocket(s);
            return Err(fail(&format!("connect failed ({e:?})")));
        }
        let request = request.as_bytes();
        let mut sent = 0;
        while sent < request.len() {
            let n = send(s, &request[sent..], SEND_RECV_FLAGS(0));
            if n <= 0 {
                let e = WSAGetLastError();
                let _ = closesocket(s);
                return Err(fail(&format!("send failed ({e:?})")));
            }
            sent += n as usize;
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = recv(s, &mut buf, SEND_RECV_FLAGS(0));
            if n <= 0 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
        }
        let _ = closesocket(s);
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

fn get(path: &str, key: Option<&str>) -> String {
    let auth = key
        .map(|k| format!("Authorization: Bearer {k}\r\n"))
        .unwrap_or_default();
    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n{auth}Connection: close\r\n\r\n")
}

fn status_of(response: &str) -> &str {
    response.lines().next().unwrap_or("")
}

#[test]
#[ignore = "needs a Windows machine, the engine and a model; see the module comment"]
fn the_engine_answers_over_a_socket_file_from_inside_an_appcontainer() {
    let s = setup("a", true);
    let sock = s.scratch.path().join("e.sock");
    let child = start(
        &s,
        &format!("--host {}", quoted(&sock)),
        &s.scratch.path().join("model.gguf"),
    );
    let mut last = String::new();
    let ready = wait_for(&child, || {
        match over_socket(&sock, &get("/health", Some(&s.key))) {
            Ok(r) => {
                last = status_of(&r).to_string();
                r.starts_with("HTTP/1.1 200")
            }
            Err(e) => {
                last = e.to_string();
                false
            }
        }
    });
    if let Err(why) = ready {
        panic!(
            "SPIKE socket: {why}; last answer: {last}\n--- engine log ---\n{}",
            tail(&log_of(&s))
        );
    }
    println!("SPIKE socket: health answered over the socket file");

    let refused = over_socket(&sock, &get("/v1/models", None)).unwrap();
    assert!(
        refused.starts_with("HTTP/1.1 401"),
        "without the key: {}",
        status_of(&refused)
    );

    let body =
        r#"{"messages":[{"role":"user","content":"Reply with the word OK."}],"max_tokens":16}"#;
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        s.key,
        body.len()
    );
    let answer = over_socket(&sock, &request).unwrap();
    assert!(
        answer.starts_with("HTTP/1.1 200"),
        "chat: {}",
        tail(&answer)
    );
    assert!(answer.contains("\"choices\""), "chat: {}", tail(&answer));
    println!(
        "SPIKE socket: a chat completion came back: {}",
        tail(&answer).lines().last().unwrap_or("")
    );
    drop(child);
    let base = s.base.clone();
    drop(s);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
#[ignore = "needs a Windows machine, the engine and a model; see the module comment"]
fn the_engine_in_the_container_cannot_be_reached_over_loopback_tcp() {
    let s = setup("b", true);
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let child = start(
        &s,
        &format!("--host 127.0.0.1 --port {port}"),
        &s.scratch.path().join("model.gguf"),
    );
    let listening = wait_for(&child, || log_of(&s).contains("listening"));
    match listening {
        Err(why) => {
            println!(
                "SPIKE loopback: the engine never listened ({why}), so TCP is no route either\n{}",
                tail(&log_of(&s))
            );
        }
        Ok(()) => {
            let reached = std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
                Duration::from_secs(5),
            );
            println!("SPIKE loopback: listening inside, connect from outside: {reached:?}");
            assert!(
                reached.is_err(),
                "loopback TCP into the container worked, so the socket file is not needed and a \
                 simpler design is open; this is a finding, not a security failure"
            );
        }
    }
    drop(child);
    let base = s.base.clone();
    drop(s);
    let _ = std::fs::remove_dir_all(base);
}

#[test]
#[ignore = "needs a Windows machine, the engine and a model; see the module comment"]
fn the_engine_in_the_container_cannot_read_a_model_it_was_not_given() {
    let s = setup("c", false);
    let sock = s.scratch.path().join("e.sock");
    let outside = env_path("SOVATELA_SPIKE_MODEL");
    // The control: this process, outside the container, can read it.
    assert!(
        std::fs::File::open(&outside).is_ok(),
        "the model is not readable even outside"
    );
    let child = start(&s, &format!("--host {}", quoted(&sock)), &outside);
    let result = wait_for(&child, || {
        over_socket(&sock, &get("/health", Some(&s.key)))
            .map(|r| r.starts_with("HTTP/1.1 200"))
            .unwrap_or(false)
    });
    let log = log_of(&s);
    println!("SPIKE files: {result:?}\n{}", tail(&log));
    assert!(
        result.is_err(),
        "the engine loaded a model outside the folders granted to it"
    );
    drop(child);
    let base = s.base.clone();
    drop(s);
    let _ = std::fs::remove_dir_all(base);
}
