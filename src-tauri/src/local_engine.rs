//! Chat on this computer: finding an engine the user already runs, and the
//! engine Sovatela runs itself.
//!
//! **Finding an engine.** The finder asks a fixed list of addresses on this
//! computer — the ones the common engines use out of the box — for their
//! model list, and nothing else. No key goes with the question and no address
//! elsewhere is ever asked: the list is a constant, and a test holds every
//! entry to 127.0.0.1.
//!
//! **The built-in engine** (Macs with Apple silicon). Sovatela downloads
//! llama.cpp's `llama-server` and a model from a short catalogue, each checked
//! against a checksum written into this file, and runs the engine inside a
//! macOS sandbox that it writes for each start:
//!
//! - it may read its own folder and the one model file, and write one scratch
//!   folder, and nothing else on disk;
//! - it may accept connections on one port of 127.0.0.1 and make none of its
//!   own, so neither the engine nor anything a model says can reach the
//!   internet from inside it;
//! - it may not start programs.
//!
//! Each start gets a fresh random key, written to a file only the engine and
//! Sovatela read, so another program on this computer can't use the engine
//! even though it listens on a local port. The key never appears on a
//! command line, where other programs could read it. The engine stops when
//! Sovatela quits; one left behind by a crash is stopped on the next start,
//! after checking that the process really is this engine.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

// ---------------------------------------------------------------------------
// Finding an engine the user runs
// ---------------------------------------------------------------------------

/// An address an engine uses out of the box.
pub struct Candidate {
    pub name: &'static str,
    pub url: &'static str,
}

/// Where the finder looks. On this computer only — a test holds it to that.
pub const CANDIDATES: &[Candidate] = &[
    Candidate {
        name: "llama.cpp (llama-server)",
        url: "http://127.0.0.1:8080/v1",
    },
    Candidate {
        name: "LM Studio",
        url: "http://127.0.0.1:1234/v1",
    },
    Candidate {
        name: "Jan",
        url: "http://127.0.0.1:1337/v1",
    },
    Candidate {
        name: "Ollama",
        url: "http://127.0.0.1:11434/v1",
    },
];

/// An engine that answered.
#[derive(serde::Serialize, Debug, Clone, PartialEq)]
pub struct Found {
    /// The engine that usually sits at this address. A guess: two engines can
    /// share a port, so the interface shows the address beside it.
    pub name: String,
    pub url: String,
    /// It answered, but wants a key before it lists anything.
    pub needs_key: bool,
    pub models: Vec<String>,
}

const FIND_TIMEOUT: Duration = Duration::from_secs(2);
const LIST_TIMEOUT: Duration = Duration::from_secs(10);

/// Ask each candidate for its models, all at once. Addresses where nothing
/// answers, or something that isn't an engine answers, are left out.
pub async fn find_engines(client: &reqwest::Client, candidates: &[(String, String)]) -> Vec<Found> {
    let probes = candidates
        .iter()
        .map(|(name, url)| probe(client, name, url));
    futures_util::future::join_all(probes)
        .await
        .into_iter()
        .flatten()
        .collect()
}

async fn probe(client: &reqwest::Client, name: &str, url: &str) -> Option<Found> {
    let url = url.trim_end_matches('/');
    let resp = client
        .get(format!("{url}/models"))
        .timeout(FIND_TIMEOUT)
        .send()
        .await
        .ok()?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Some(Found {
            name: name.into(),
            url: url.into(),
            needs_key: true,
            models: Vec::new(),
        });
    }
    if !status.is_success() {
        return None;
    }
    let body: serde_json::Value = resp.json().await.ok()?;
    // Something answered with JSON that isn't a model list: not an engine.
    body.get("data")?.as_array()?;
    Some(Found {
        name: name.into(),
        url: url.into(),
        needs_key: false,
        models: model_ids(&body),
    })
}

/// The model names in an OpenAI-style model list, in the engine's order.
pub fn model_ids(body: &serde_json::Value) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for entry in body["data"].as_array().into_iter().flatten() {
        if let Some(id) = entry["id"].as_str().map(str::trim) {
            if !id.is_empty() && !ids.iter().any(|known| known == id) {
                ids.push(id.to_string());
            }
        }
    }
    ids
}

/// The models an engine offers, asked with the key if there is one.
pub async fn list_models(
    client: &reqwest::Client,
    url: &str,
    key: &str,
) -> Result<Vec<String>, String> {
    let url = url.trim().trim_end_matches('/');
    let request = client.get(format!("{url}/models")).timeout(LIST_TIMEOUT);
    let request = if key.is_empty() {
        request
    } else {
        request.bearer_auth(key)
    };
    let resp = request
        .send()
        .await
        .map_err(|_| format!("Nothing answered at {url}. Is the engine running?"))?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(
            "The engine wants a key before it lists its models. Enter the key it was \
             started with."
                .into(),
        );
    }
    if !status.is_success() {
        return Err(format!(
            "The engine answered {status}. Check the address, including /v1."
        ));
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|_| "The engine's answer was not a model list.".to_string())?;
    let ids = model_ids(&body);
    if ids.is_empty() {
        return Err(
            "The engine answered, but lists no models. Load one in the engine first.".into(),
        );
    }
    Ok(ids)
}

// ---------------------------------------------------------------------------
// The built-in engine: what it downloads
// ---------------------------------------------------------------------------

/// A model Sovatela can download and run.
#[derive(Debug)]
pub struct CatalogModel {
    pub id: &'static str,
    pub label: &'static str,
    pub file: &'static str,
    /// Pinned to a revision, so the file behind it cannot change.
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
    /// The computer memory it is suggested for, in GB.
    pub memory_gb: u64,
    /// The name the engine answers to.
    pub alias: &'static str,
    /// The file that lets the model read pictures, for a model that can.
    pub projector: Option<Projector>,
}

/// A model's picture reader (llama.cpp's "mmproj"): a second file, downloaded
/// and checked like the model and given to the engine beside it.
#[derive(Debug)]
pub struct Projector {
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

impl CatalogModel {
    /// Whether this model can read pictures.
    pub fn reads_pictures(&self) -> bool {
        self.projector.is_some()
    }

    /// Bytes on disk with its picture reader, when it has one.
    pub fn total_size(&self) -> u64 {
        self.size + self.projector.as_ref().map(|p| p.size).unwrap_or(0)
    }
}

/// The model offered first: the one tested best with Sovatela's tools, fastest
/// of those tested, and able to read pictures.
pub const DEFAULT_MODEL: &str = "ministral-3-3b";

/// All Apache 2.0, in the Q4_K_M quantisation. The two that read pictures are
/// their makers' own conversions, with the picture reader those makers
/// publish; the Qwen3 text models are Unsloth's conversions, and the 4B one
/// is the model the text measurements in the changelog were made with. Every
/// checksum matched the file the measurements used.
pub const CATALOG: &[CatalogModel] = &[
    CatalogModel {
        id: "ministral-3-3b",
        label: "Ministral 3 3B (Mistral) — reads pictures; the best with tools and the \
                fastest of those tested",
        file: "Ministral-3-3B-Instruct-2512-Q4_K_M.gguf",
        url: "https://huggingface.co/mistralai/Ministral-3-3B-Instruct-2512-GGUF/resolve/eb599d408350ea2bb60452cb86be7c7b2fc28227/Ministral-3-3B-Instruct-2512-Q4_K_M.gguf",
        sha256: "9ed150d4367e68df0ac8e1540f6ddc65b42d0ee26378329d1ecbca60f93fc5f8",
        size: 2_147_023_008,
        memory_gb: 8,
        alias: "ministral-3-3b",
        projector: Some(Projector {
            file: "Ministral-3-3B-Instruct-2512-BF16-mmproj.gguf",
            url: "https://huggingface.co/mistralai/Ministral-3-3B-Instruct-2512-GGUF/resolve/eb599d408350ea2bb60452cb86be7c7b2fc28227/Ministral-3-3B-Instruct-2512-BF16-mmproj.gguf",
            sha256: "70ca26e41ecea9da997e2887462ad68b848fbf64da011ff4107bbe7353519ee0",
            size: 841_501_856,
        }),
    },
    CatalogModel {
        id: "qwen3-vl-4b",
        label: "Qwen3-VL 4B (Qwen) — reads pictures most accurately; slower, and less \
                dependable with tools",
        file: "Qwen3VL-4B-Instruct-Q4_K_M.gguf",
        url: "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/1cd86afb9a95c410a6038ab3b40d8b578c892266/Qwen3VL-4B-Instruct-Q4_K_M.gguf",
        sha256: "66358cb18bb6b3b1b6675aa412c7a88ef01d228f481184d13668e5201c730a0a",
        size: 2_497_281_664,
        memory_gb: 8,
        alias: "qwen3-vl-4b",
        projector: Some(Projector {
            file: "mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf",
            url: "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/1cd86afb9a95c410a6038ab3b40d8b578c892266/mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf",
            sha256: "30ba2c7dd3127a4561b6cba9d13d0f711c91bdb38742e2f56d73c8cb596bd06d",
            size: 453_974_304,
        }),
    },
    CatalogModel {
        id: "qwen3-1.7b",
        label: "Qwen3 1.7B — text only; the smallest, for computers with less than 8 GB",
        file: "Qwen3-1.7B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3-1.7B-GGUF/resolve/d7f544eead698dbd1f15126ef60b45a1e1933222/Qwen3-1.7B-Q4_K_M.gguf",
        sha256: "b139949c5bd74937ad8ed8c8cf3d9ffb1e99c866c823204dc42c0d91fa181897",
        size: 1_107_409_472,
        memory_gb: 0,
        alias: "qwen3-1.7b",
        projector: None,
    },
    CatalogModel {
        id: "qwen3-4b",
        label: "Qwen3 4B — text only",
        file: "Qwen3-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3-4B-GGUF/resolve/22c9fc8a8c7700b76a1789366280a6a5a1ad1120/Qwen3-4B-Q4_K_M.gguf",
        sha256: "f6f851777709861056efcdad3af01da38b31223a3ba26e61a4f8bf3a2195813a",
        size: 2_497_281_312,
        memory_gb: 8,
        alias: "qwen3-4b",
        projector: None,
    },
    CatalogModel {
        id: "qwen3-8b",
        label: "Qwen3 8B — text only; for computers with 16 GB or more",
        file: "Qwen3-8B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3-8B-GGUF/resolve/a6adef130ffb23ddaf1a62fec9dced968c9bc482/Qwen3-8B-Q4_K_M.gguf",
        sha256: "120307ba529eb2439d6c430d94104dabd578497bc7bfe7e322b5d9933b449bd4",
        size: 5_027_784_512,
        memory_gb: 16,
        alias: "qwen3-8b",
        projector: None,
    },
];

pub fn catalog_model(id: &str) -> Option<&'static CatalogModel> {
    CATALOG.iter().find(|m| m.id == id.trim())
}

/// The model offered first for this much memory: [`DEFAULT_MODEL`] wherever
/// it fits, and when the system would not say; on a smaller computer, the
/// largest that fits. The user chooses; this is only what is preselected.
pub fn recommended(memory_bytes: Option<u64>) -> &'static CatalogModel {
    let default = catalog_model(DEFAULT_MODEL).expect("the default model is in the catalogue");
    let Some(bytes) = memory_bytes else {
        return default;
    };
    let gb = bytes / (1 << 30);
    if default.memory_gb <= gb {
        return default;
    }
    CATALOG
        .iter()
        .filter(|m| m.memory_gb <= gb)
        .max_by_key(|m| m.memory_gb)
        .unwrap_or(&CATALOG[0])
}

/// llama.cpp's server, as released by its project.
pub struct EngineRelease {
    pub version: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
    /// The folder the archive unpacks to.
    pub dir: &'static str,
}

/// MIT-licensed. The project publishes no Intel Mac build of this version.
pub const ENGINE_MAC: EngineRelease = EngineRelease {
    version: "b13604",
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13604/llama-b13604-bin-macos-arm64.tar.gz",
    sha256: "6f1b5a131eb41899f116b56f26fb7d41853b9eafc8d960d6f9e5231b8c109b9a",
    size: 17_895_688,
    dir: "llama-b13604",
};

/// The same release's CPU build for 64-bit Intel and AMD Linux. Built on
/// Ubuntu 22.04, so it needs glibc 2.35 or later, and the system's OpenSSL 3
/// and C++ runtime; its own libraries are beside it.
pub const ENGINE_LINUX: EngineRelease = EngineRelease {
    version: "b13604",
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b13604/llama-b13604-bin-ubuntu-x64.tar.gz",
    sha256: "67a0d80fd05b0deaaf26825eeae23508dc96aef8083047dd6e8029b0a859fd49",
    size: 24_796_188,
    dir: "llama-b13604",
};

/// The build for this computer.
pub const ENGINE: EngineRelease = if cfg!(target_os = "linux") {
    ENGINE_LINUX
} else {
    ENGINE_MAC
};

/// Whether this computer can run the built-in engine: a Mac with Apple
/// silicon, or a 64-bit Intel or AMD Linux computer whose kernel's Landlock
/// can control TCP (6.7 and later; see `engine_landlock`). Elsewhere there is
/// no build to download, or no sandbox to run it in, and the engine is not run
/// unconfined instead.
pub fn supported() -> bool {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        crate::engine_landlock::version() >= crate::engine_landlock::NEEDED_VERSION
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        cfg!(all(target_os = "macos", target_arch = "aarch64"))
    }
}

// ---------------------------------------------------------------------------
// Downloading, checked against the checksums above
// ---------------------------------------------------------------------------

/// Where a download may be sent on to. The catalogue's addresses are on
/// Hugging Face and GitHub, which hand the file over from their own storage
/// hosts; a redirect anywhere else is refused, and https is required
/// throughout. The checksum is what makes a file trustworthy — this keeps the
/// list of places a download touches as short as the documentation says.
pub fn download_host_allowed(url: &reqwest::Url) -> bool {
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    let under = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    under("huggingface.co")
        || under("hf.co")
        || host == "github.com"
        || under("githubusercontent.com")
}

/// The client for catalogue downloads.
pub fn download_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 6 {
                attempt.error("too many redirects")
            } else if download_host_allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("the download was sent somewhere other than Hugging Face or GitHub")
            }
        }))
        .build()
        .map_err(|e| format!("could not start the network client ({e})"))
}

pub const CANCELLED: &str =
    "The download was stopped. Start it again to continue where it left off.";

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

fn hash_file(path: &Path) -> std::io::Result<Sha256> {
    let mut hasher = Sha256::new();
    let mut file = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            return Ok(hasher);
        }
        hasher.update(&buf[..n]);
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Download `url` to `dest`, keeping it only if it has exactly `size` bytes
/// and the given SHA-256. A stopped or broken download resumes from where it
/// got to; a file that fails the check is deleted, never kept.
pub async fn download_verified(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    sha256: &str,
    size: u64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    use futures_util::StreamExt;
    let part = part_path(dest);
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let mut hasher = Sha256::new();
    if have >= size {
        let _ = std::fs::remove_file(&part);
        have = 0;
    } else if have > 0 {
        let path = part.clone();
        hasher = tokio::task::spawn_blocking(move || hash_file(&path))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("could not read the earlier part of the download ({e})"))?;
    }
    let mut request = client.get(url);
    if have > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={have}-"));
    }
    let resp = request
        .send()
        .await
        .map_err(|e| format!("could not reach the download ({e})"))?;
    let status = resp.status();
    let resumed = have > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
    if !resumed {
        if !status.is_success() {
            return Err(format!("the download answered {status}"));
        }
        have = 0;
        hasher = Sha256::new();
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(&part)
        .map_err(|e| format!("could not write {} ({e})", part.display()))?;
    progress(have, size);
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::SeqCst) {
            let _ = file.flush();
            return Err(CANCELLED.into());
        }
        let chunk = chunk.map_err(|e| {
            format!("the download broke off ({e}). Start it again to continue where it left off.")
        })?;
        have += chunk.len() as u64;
        if have > size {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err("the download was larger than expected, so it was deleted".into());
        }
        hasher.update(&chunk);
        file.write_all(&chunk)
            .map_err(|e| format!("could not write {} ({e})", part.display()))?;
        progress(have, size);
    }
    file.sync_all()
        .map_err(|e| format!("could not write {} ({e})", part.display()))?;
    drop(file);
    if have != size {
        return Err(
            "the download ended early. Start it again to continue where it left off.".into(),
        );
    }
    if hex(&hasher.finalize()) != sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(
            "the downloaded file did not match the checksum built into Sovatela, so it was \
             deleted"
                .into(),
        );
    }
    std::fs::rename(&part, dest).map_err(|e| format!("could not put the download in place ({e})"))
}

/// The engine program, under the folder the engine is installed in.
pub fn engine_binary(root: &Path) -> PathBuf {
    root.join(ENGINE.dir).join("llama-server")
}

fn engine_marker(root: &Path) -> PathBuf {
    root.join(ENGINE.dir).join(".sovatela-verified")
}

/// Installed, from the archive with this file's checksum.
pub fn engine_installed(root: &Path) -> bool {
    engine_binary(root).is_file()
        && std::fs::read_to_string(engine_marker(root))
            .map(|s| s.trim() == ENGINE.sha256)
            .unwrap_or(false)
}

/// Download and unpack the engine, unless this version already is.
pub async fn install_engine(
    client: &reqwest::Client,
    root: &Path,
    cancel: &AtomicBool,
    progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    if engine_installed(root) {
        return Ok(());
    }
    if !supported() {
        return Err(NOT_SUPPORTED.into());
    }
    std::fs::create_dir_all(root)
        .map_err(|e| format!("could not create {} ({e})", root.display()))?;
    let archive = root.join(format!("{}.tar.gz", ENGINE.dir));
    download_verified(
        client,
        ENGINE.url,
        &archive,
        ENGINE.sha256,
        ENGINE.size,
        cancel,
        progress,
    )
    .await?;
    let staging = root.join(".unpacking");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    // The system's tar, which refuses absolute paths and `..` in an archive by
    // default. The archive's checksum was checked first, so this unpacks the
    // exact files the project released.
    let tar = ["/usr/bin/tar", "/bin/tar"]
        .into_iter()
        .find(|t| Path::new(t).is_file())
        .ok_or("could not unpack the engine: this computer has no tar")?;
    let status = std::process::Command::new(tar)
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&staging)
        .stdin(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("could not unpack the engine ({e})"))?;
    let unpacked = staging.join(ENGINE.dir);
    if !status.success() || !unpacked.join("llama-server").is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("could not unpack the engine".into());
    }
    let target = root.join(ENGINE.dir);
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&unpacked, &target).map_err(|e| e.to_string())?;
    std::fs::write(engine_marker(root), ENGINE.sha256).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_file(&archive);
    Ok(())
}

pub const NOT_SUPPORTED: &str =
    "Sovatela can run a model itself on Macs with Apple silicon, and on 64-bit \
     Intel or AMD Linux with kernel 6.7 or later. On this computer, use an \
     engine you run yourself instead.";

// ---------------------------------------------------------------------------
// Running it, sandboxed
// ---------------------------------------------------------------------------

/// Everything one start of the engine is given.
#[derive(Debug, Clone)]
pub struct EnginePlan {
    pub engine: PathBuf,
    pub model: PathBuf,
    /// The model's picture reader, when it has one: a second file, read only.
    pub projector: Option<PathBuf>,
    pub scratch: PathBuf,
    pub key_file: PathBuf,
    pub port: u16,
    pub alias: String,
}

/// A path as a sandbox-profile string. Refused rather than escaped when it
/// holds anything that could end the string early or isn't text.
fn sbpl_string(path: &Path) -> Result<String, String> {
    let text = path
        .to_str()
        .ok_or_else(|| format!("{} is not a usable folder name", path.display()))?;
    if text.chars().any(|c| c.is_control()) {
        return Err(format!("{text} is not a usable folder name"));
    }
    Ok(format!(
        "\"{}\"",
        text.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

/// The sandbox the engine runs in. Written for each start, naming the exact
/// files and the one port it may use; anything not allowed here is refused.
pub fn sandbox_profile(plan: &EnginePlan) -> Result<String, String> {
    let engine = sbpl_string(&plan.engine)?;
    let engine_dir = sbpl_string(
        plan.engine
            .parent()
            .ok_or_else(|| "the engine has no folder".to_string())?,
    )?;
    let model = sbpl_string(&plan.model)?;
    let projector = match &plan.projector {
        Some(p) => format!(
            "\n;; Its picture reader, read only.\n(allow file-read* (literal {}))\n",
            sbpl_string(p)?
        ),
        None => String::new(),
    };
    let scratch = sbpl_string(&plan.scratch)?;
    let key_file = sbpl_string(&plan.key_file)?;
    let port = plan.port;
    Ok(format!(
        r#"(version 1)
(deny default)
(deny nvram* dynamic-code-generation)
(allow process-info* (target self))

;; The engine and the libraries beside it; no other program may be started.
(allow process-exec (literal {engine}))
(allow file-read* file-map-executable (subpath {engine_dir}))

;; The one model file, read only.
(allow file-read* (literal {model}))
{projector}
;; One scratch folder: temporary files and the GPU's shader cache.
(allow file-read* file-write* (subpath {scratch}))

;; The key requests must carry.
(allow file-read* (literal {key_file}))

;; The system's shared library cache, which the loader maps before the engine runs.
(allow file-read* file-map-executable
    (subpath "/System/Volumes/Preboot/Cryptexes")
    (subpath "/System/Cryptexes")
    (subpath "/private/preboot/Cryptexes")
    (subpath "/System/Library/dyld")
    (subpath "/private/var/db/dyld"))
(allow file-read-metadata file-test-existence
    (path-ancestors "/System/Volumes/Preboot/Cryptexes")
    (path-ancestors "/private/var/db/dyld"))

;; Signed system code and data.
(allow file-read*
    (subpath "/System/Library/Frameworks")
    (subpath "/System/Library/PrivateFrameworks")
    (subpath "/System/Library/CoreServices")
    (subpath "/System/Library/Extensions")
    (subpath "/usr/lib")
    (subpath "/usr/share/icu")
    (literal "/dev/null")
    (literal "/dev/urandom")
    (literal "/dev/random"))
(allow file-write-data (literal "/dev/null"))
(allow file-map-executable
    (subpath "/System/Library/Frameworks")
    (subpath "/System/Library/PrivateFrameworks")
    (subpath "/System/Library/CoreServices")
    (subpath "/System/Library/Extensions")
    (subpath "/usr/lib"))
(allow file-read-metadata file-test-existence
    (literal "/")
    (literal "/var")
    (literal "/private")
    (literal "/System/Library")
    (path-ancestors "/System/Library")
    (path-ancestors "/usr/lib")
    (path-ancestors {engine_dir})
    (path-ancestors {model})
    (path-ancestors {scratch})
    (literal "/System/Volumes/Data")
    (literal "/System/Volumes/Preboot"))
(allow file-read-data (literal "/"))
(allow sysctl-read
    (sysctl-name-prefix "hw.")
    (sysctl-name "kern.bootargs" "security.mac.lockdown_mode_state")
    (sysctl-name "kern.osrelease" "kern.osversion" "kern.ostype"
                 "kern.version" "kern.osproductversion"))

;; The GPU. These services run outside this process.
(allow mach-lookup (global-name "com.apple.MTLCompilerService"))
(allow iokit-open
    (iokit-user-client-class
        "IOSurfaceRootUserClient"
        "AGXDeviceUserClient"
        "AGXDevice"
        "AGXCommandQueue"
        "AGXSharedUserClient"))

;; Network: accept connections on one port of this computer. There is no
;; outgoing rule at all, so nothing inside can reach the internet.
(allow network-bind (local ip "localhost:{port}"))
(allow network-inbound (local ip "localhost:{port}"))
"#
    ))
}

/// The engine's settings. The key is read from a file, never given on the
/// command line, where other programs on this computer could read it.
pub fn engine_args(plan: &EnginePlan) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = vec![
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        plan.port.to_string().into(),
        "--api-key-file".into(),
        plan.key_file.clone().into_os_string(),
        "--model".into(),
        plan.model.clone().into_os_string(),
    ];
    if let Some(projector) = &plan.projector {
        args.push("--mmproj".into());
        args.push(projector.clone().into_os_string());
    }
    for a in [
        "--alias",
        plan.alias.as_str(),
        // The chat template from the model file, which tool calls need.
        "--jinja",
        // Never fetch anything; the sandbox would refuse it anyway.
        "--offline",
        // No browser chat page on the port.
        "--no-webui",
        "--ctx-size",
        "16384",
        "--parallel",
        "1",
        "--flash-attn",
        "on",
        "--cache-type-k",
        "q8_0",
        "--cache-type-v",
        "q8_0",
        // Unload the model after five idle minutes, giving its memory back.
        "--sleep-idle-seconds",
        "300",
    ] {
        args.push(a.into());
    }
    args
}

struct Running {
    child: std::process::Child,
    model_id: &'static str,
    port: u16,
    key: String,
    scratch: PathBuf,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// Where a running engine answers.
#[derive(Debug, Clone)]
pub struct Endpoint {
    pub endpoint: String,
    pub key: String,
    pub alias: String,
}

fn endpoint_of(port: u16, key: &str, model: &CatalogModel) -> Endpoint {
    Endpoint {
        endpoint: format!("http://127.0.0.1:{port}/v1"),
        key: key.to_string(),
        alias: model.alias.to_string(),
    }
}

/// The running engine, if it is running this model.
fn current(model: &'static CatalogModel) -> Option<Endpoint> {
    let mut guard = RUNNING.lock().ok()?;
    let running = guard.as_mut()?;
    let alive = matches!(running.child.try_wait(), Ok(None));
    (alive && running.model_id == model.id).then(|| endpoint_of(running.port, &running.key, model))
}

/// Whether the engine is running now.
pub fn is_running() -> bool {
    RUNNING
        .lock()
        .ok()
        .and_then(|mut g| g.as_mut().map(|r| matches!(r.child.try_wait(), Ok(None))))
        .unwrap_or(false)
}

/// Stop the engine, if Sovatela started one, and remove its key.
pub fn stop() {
    let taken = RUNNING.lock().ok().and_then(|mut g| g.take());
    if let Some(mut running) = taken {
        let _ = running.child.kill();
        let _ = running.child.wait();
        let _ = std::fs::remove_file(running.scratch.join(PID_FILE));
        let _ = std::fs::remove_file(running.scratch.join(KEY_FILE));
    }
}

const PID_FILE: &str = "engine.pid";
const KEY_FILE: &str = "engine.key";
const LOG_FILE: &str = "engine.log";

/// Stop an engine left behind by a Sovatela that did not quit cleanly —
/// only if the process with the recorded number really is this engine, so a
/// stale number that now belongs to something else is left alone.
fn stop_left_behind(scratch: &Path, engine: &Path) {
    let pid_file = scratch.join(PID_FILE);
    let Some(pid) = std::fs::read_to_string(&pid_file)
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .filter(|p| *p > 1)
    else {
        return;
    };
    #[cfg(unix)]
    if process_path(pid).as_deref() == Some(engine) {
        // SAFETY: kill(2) with a positive pid that was just checked to be
        // this engine's program.
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    // Windows does not offer the engine, so there is nothing to stop.
    #[cfg(not(unix))]
    let _ = (engine, pid);
    let _ = std::fs::remove_file(pid_file);
}

#[cfg(target_os = "macos")]
fn process_path(pid: i32) -> Option<PathBuf> {
    extern "C" {
        fn proc_pidpath(pid: libc::c_int, buffer: *mut libc::c_void, size: u32) -> libc::c_int;
    }
    let mut buf = vec![0u8; 4096];
    // SAFETY: the buffer is as long as the size given.
    let n = unsafe { proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if n <= 0 {
        return None;
    }
    buf.truncate(n as usize);
    String::from_utf8(buf).ok().map(PathBuf::from)
}

#[cfg(target_os = "linux")]
fn process_path(pid: i32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe")).ok()
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn process_path(_pid: i32) -> Option<PathBuf> {
    None
}

/// The engine, ready to start inside this system's sandbox.
#[cfg(target_os = "macos")]
fn sandboxed(plan: &EnginePlan) -> Result<std::process::Command, String> {
    let profile = sandbox_profile(plan)?;
    let mut command = std::process::Command::new("/usr/bin/sandbox-exec");
    command.arg("-p").arg(&profile).arg(&plan.engine);
    Ok(command)
}

#[cfg(target_os = "linux")]
fn sandboxed(plan: &EnginePlan) -> Result<std::process::Command, String> {
    crate::engine_landlock::command(plan)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn sandboxed(_plan: &EnginePlan) -> Result<std::process::Command, String> {
    Err(NOT_SUPPORTED.into())
}

fn free_port() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("could not find a free port on this computer ({e})"))?;
    listener
        .local_addr()
        .map(|a| a.port())
        .map_err(|e| e.to_string())
}

fn random_key() -> Result<String, String> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|e| format!("could not make a key ({e})"))?;
    Ok(hex(&bytes))
}

fn write_key(path: &Path, key: &str) -> Result<(), String> {
    let _ = std::fs::remove_file(path);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|e| format!("could not write the engine's key ({e})"))?;
    file.write_all(key.as_bytes())
        .map_err(|e| format!("could not write the engine's key ({e})"))
}

/// The last lines the engine wrote, for a start that failed.
fn log_tail(scratch: &Path) -> String {
    let text = std::fs::read_to_string(scratch.join(LOG_FILE)).unwrap_or_default();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(3)..].join(" / ")
}

static STARTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const READY_WAIT: Duration = Duration::from_secs(180);

/// The engine, running this model — started, sandboxed, if it isn't.
///
/// `root` is the folder the engine is installed in; `models` the folder the
/// model file is in. `on_status` hears about a start, which takes a while.
pub async fn ensure_running(
    root: &Path,
    models: &Path,
    model: &'static CatalogModel,
    on_status: impl Fn(&str),
) -> Result<Endpoint, String> {
    let _starting = STARTING.lock().await;
    if let Some(endpoint) = current(model) {
        return Ok(endpoint);
    }
    // A different model, or an engine that has stopped by itself.
    stop();
    if !supported() {
        return Err(NOT_SUPPORTED.into());
    }
    if !engine_installed(root) {
        return Err(
            "The engine isn't downloaded yet. Download it in Settings → Chat model.".into(),
        );
    }
    let model_file = models.join(model.file);
    let projector_file = model.projector.as_ref().map(|p| models.join(p.file));
    if !model_file.is_file() || projector_file.as_ref().is_some_and(|p| !p.is_file()) {
        return Err(format!(
            "{} isn't downloaded yet. Download it in Settings → Chat model.",
            model.alias
        ));
    }
    // Real paths: the sandbox compares the paths the engine opens, which are
    // resolved, with what the profile names.
    let real = |p: &Path| {
        std::fs::canonicalize(p).map_err(|e| format!("could not open {} ({e})", p.display()))
    };
    let engine = real(&engine_binary(root))?;
    let model_file = real(&model_file)?;
    let projector_file = projector_file.as_deref().map(real).transpose()?;
    let scratch = root.join("scratch");
    std::fs::create_dir_all(scratch.join("cache"))
        .map_err(|e| format!("could not create {} ({e})", scratch.display()))?;
    let scratch = real(&scratch)?;
    stop_left_behind(&scratch, &engine);

    let port = free_port()?;
    let key = random_key()?;
    let key_file = scratch.join(KEY_FILE);
    write_key(&key_file, &key)?;
    let plan = EnginePlan {
        engine: engine.clone(),
        model: model_file,
        projector: projector_file,
        scratch: scratch.clone(),
        key_file,
        port,
        alias: model.alias.to_string(),
    };
    let mut command = sandboxed(&plan)?;
    let log = std::fs::File::create(scratch.join(LOG_FILE))
        .map_err(|e| format!("could not start the engine ({e})"))?;
    let log_err = log.try_clone().map_err(|e| e.to_string())?;
    on_status("Starting the model on this computer…");
    // Nothing from Sovatela's own environment is passed on: the engine gets
    // its scratch folder as home and temporary folder, and nothing else.
    let mut child = command
        .args(engine_args(&plan))
        .current_dir(&scratch)
        .env_clear()
        .env("HOME", &scratch)
        .env("TMPDIR", format!("{}/", scratch.display()))
        .env("XDG_CACHE_HOME", &scratch)
        .env("LLAMA_CACHE", scratch.join("cache"))
        .stdin(std::process::Stdio::null())
        .stdout(log)
        .stderr(log_err)
        .spawn()
        .map_err(|e| format!("could not start the engine ({e})"))?;
    let _ = std::fs::write(scratch.join(PID_FILE), child.id().to_string());

    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| e.to_string())?;
    let started = std::time::Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            let _ = std::fs::remove_file(scratch.join(PID_FILE));
            let _ = std::fs::remove_file(scratch.join(KEY_FILE));
            return Err(format!(
                "The model on this computer stopped while starting ({status}). {}",
                log_tail(&scratch)
            ));
        }
        let ready = client
            .get(format!("http://127.0.0.1:{port}/health"))
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false);
        if ready {
            break;
        }
        if started.elapsed() > READY_WAIT {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(scratch.join(PID_FILE));
            let _ = std::fs::remove_file(scratch.join(KEY_FILE));
            return Err("The model on this computer took too long to start.".into());
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    let endpoint = endpoint_of(port, &key, model);
    if let Ok(mut guard) = RUNNING.lock() {
        *guard = Some(Running {
            child,
            model_id: model.id,
            port,
            key,
            scratch,
        });
    }
    Ok(endpoint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_finder_only_ever_looks_on_this_computer() {
        for c in CANDIDATES {
            let url = reqwest::Url::parse(c.url).unwrap();
            assert_eq!(url.host_str(), Some("127.0.0.1"), "{}", c.url);
            assert_eq!(url.scheme(), "http");
            assert!(url.path().ends_with("/v1"), "{}", c.url);
        }
    }

    #[test]
    fn model_lists_are_read_in_order_without_repeats() {
        let body = serde_json::json!({ "data": [
            { "id": "qwen3-4b" }, { "id": " " }, { "id": "llama" }, { "id": "qwen3-4b" }, { "x": 1 }
        ]});
        assert_eq!(model_ids(&body), vec!["qwen3-4b", "llama"]);
        assert!(model_ids(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn every_download_is_pinned_and_checked() {
        let hexy = |s: &str| {
            s.len() == 64
                && s.chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        };
        let pinned = |u: &str, file: &str| {
            let url = reqwest::Url::parse(u).unwrap();
            assert!(download_host_allowed(&url), "{u}");
            assert_eq!(url.host_str(), Some("huggingface.co"));
            // Pinned to a revision, not to a branch that can move.
            let revision = url.path().split('/').nth(4).unwrap();
            assert!(
                revision.len() == 40 && revision.chars().all(|c| c.is_ascii_hexdigit()),
                "{u}"
            );
            assert!(u.ends_with(file));
            revision.to_string()
        };
        for m in CATALOG {
            let revision = pinned(m.url, m.file);
            assert!(hexy(m.sha256), "{}", m.id);
            assert!(m.size > 100_000_000);
            assert_eq!(catalog_model(m.id).unwrap().id, m.id);
            if let Some(p) = &m.projector {
                // From the same repository, at the same revision.
                assert_eq!(pinned(p.url, p.file), revision, "{}", m.id);
                assert_eq!(
                    p.url.rsplit_once('/').unwrap().0,
                    m.url.rsplit_once('/').unwrap().0
                );
                assert!(hexy(p.sha256), "{}", m.id);
                assert!(p.size > 100_000_000);
                assert_ne!(p.file, m.file);
                assert_eq!(m.total_size(), m.size + p.size);
            }
        }
        let ids: Vec<_> = CATALOG.iter().map(|m| m.id).collect();
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "ids are unique");
        for engine in [&ENGINE_MAC, &ENGINE_LINUX] {
            let url = reqwest::Url::parse(engine.url).unwrap();
            assert!(download_host_allowed(&url));
            assert_eq!(url.host_str(), Some("github.com"));
            assert!(url
                .path()
                .starts_with("/ggml-org/llama.cpp/releases/download/"));
            assert!(engine.url.contains(engine.version));
            assert!(engine.url.ends_with(&format!(
                "{}-bin-{}.tar.gz",
                engine.dir,
                if engine.url.contains("ubuntu") {
                    "ubuntu-x64"
                } else {
                    "macos-arm64"
                }
            )));
            assert!(hexy(engine.sha256));
        }
        // Both builds of one release, so a model works the same on either.
        assert_eq!(ENGINE_MAC.version, ENGINE_LINUX.version);
        assert_eq!(
            ENGINE.url,
            if cfg!(target_os = "linux") {
                ENGINE_LINUX.url
            } else {
                ENGINE_MAC.url
            }
        );
    }

    #[test]
    fn downloads_go_only_to_hugging_face_and_github_over_https() {
        let ok = |u: &str| download_host_allowed(&reqwest::Url::parse(u).unwrap());
        assert!(ok("https://huggingface.co/x"));
        assert!(ok("https://cas-bridge.xethub.hf.co/x"));
        assert!(ok("https://cdn-lfs.huggingface.co/x"));
        assert!(ok("https://github.com/x"));
        assert!(ok("https://release-assets.githubusercontent.com/x"));
        assert!(!ok("http://huggingface.co/x"));
        assert!(!ok("https://huggingface.co.example.com/x"));
        assert!(!ok("https://evilhf.co/x"));
        assert!(!ok("https://example.com/x"));
        assert!(!ok("https://github.com.example.com/x"));
    }

    #[test]
    fn the_suggested_model_fits_the_computer() {
        let gb = |n: u64| Some(n << 30);
        assert_eq!(recommended(gb(4)).id, "qwen3-1.7b");
        // The default wherever it fits, however much memory there is: the user
        // chooses a larger one.
        for n in [8, 12, 16, 64] {
            assert_eq!(recommended(gb(n)).id, DEFAULT_MODEL);
        }
        assert_eq!(recommended(None).id, DEFAULT_MODEL);
        assert!(catalog_model(DEFAULT_MODEL).unwrap().reads_pictures());
    }

    #[test]
    fn which_models_read_pictures() {
        let reads = |id: &str| catalog_model(id).unwrap().reads_pictures();
        assert!(reads("ministral-3-3b"));
        assert!(reads("qwen3-vl-4b"));
        assert!(!reads("qwen3-1.7b"));
        assert!(!reads("qwen3-4b"));
        assert!(!reads("qwen3-8b"));
    }

    fn plan() -> EnginePlan {
        EnginePlan {
            engine: "/Users/a b/Library/Application Support/x/engine/llama-b13604/llama-server"
                .into(),
            model: "/Volumes/Big/models/Qwen3-4B-Q4_K_M.gguf".into(),
            projector: None,
            scratch: "/Users/a b/Library/Application Support/x/engine/scratch".into(),
            key_file: "/Users/a b/Library/Application Support/x/engine/scratch/engine.key".into(),
            port: 51234,
            alias: "qwen3-4b".into(),
        }
    }

    #[test]
    fn the_sandbox_allows_one_port_one_model_and_nothing_outgoing() {
        let p = sandbox_profile(&plan()).unwrap();
        assert!(p.contains("(deny default)"));
        assert!(p.contains(r#"(allow network-bind (local ip "localhost:51234"))"#));
        assert!(p.contains(r#"(allow network-inbound (local ip "localhost:51234"))"#));
        assert!(!p.contains("network-outbound"), "no outgoing rule at all");
        assert!(!p.contains("network*"));
        assert!(p.contains(
            r#"(allow file-read* (literal "/Volumes/Big/models/Qwen3-4B-Q4_K_M.gguf"))"#
        ));
        // Only the model file, not its folder.
        assert!(!p.contains(r#"(subpath "/Volumes/Big/models")"#));
        assert_eq!(p.matches("process-exec").count(), 1);
        assert_eq!(p.matches("file-write*").count(), 1, "one writable place");
        assert!(!p.contains("picture reader"));
    }

    #[test]
    fn a_model_that_reads_pictures_gets_its_reader_and_nothing_more() {
        let mut with = plan();
        with.projector = Some("/Volumes/Big/models/mmproj.gguf".into());
        let p = sandbox_profile(&with).unwrap();
        assert!(p.contains(r#"(allow file-read* (literal "/Volumes/Big/models/mmproj.gguf"))"#));
        assert!(!p.contains(r#"(subpath "/Volumes/Big/models")"#));
        assert!(!p.contains("network-outbound"));
        assert_eq!(
            p.matches("file-write*").count(),
            1,
            "still one writable place"
        );
        // Everything else is as it is without one.
        let without = sandbox_profile(&plan()).unwrap();
        assert_eq!(
            p.lines()
                .filter(|l| !l.contains("mmproj") && !l.contains("picture reader"))
                .count(),
            without.lines().count() + 1,
            "one rule and its comment added, and the blank line before them"
        );
        let args: Vec<String> = engine_args(&with)
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let at = args.iter().position(|a| a == "--mmproj").unwrap();
        assert_eq!(args[at + 1], "/Volumes/Big/models/mmproj.gguf");
        assert!(!engine_args(&plan()).iter().any(|a| a == "--mmproj"));
        // A reader's path is held to the same rule as the model's.
        with.projector = Some("/tmp/x\")) (allow default) ((\"".into());
        assert!(!sandbox_profile(&with)
            .unwrap()
            .contains("\n(allow default)"));
        with.projector = Some("/tmp/a\nb".into());
        assert!(sandbox_profile(&with).is_err());
    }

    #[test]
    fn a_path_cannot_break_out_of_the_sandbox_profile() {
        let mut bad = plan();
        bad.model = "/tmp/x\")) (allow default) ((\"".into();
        let p = sandbox_profile(&bad).unwrap();
        assert!(p.contains(r#"(literal "/tmp/x\")) (allow default) ((\"")"#));
        assert!(!p.contains("\n(allow default)"));
        bad.model = "/tmp/a\nb".into();
        assert!(sandbox_profile(&bad).is_err());
    }

    #[test]
    fn the_key_is_never_on_the_command_line() {
        let args: Vec<String> = engine_args(&plan())
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let at = |flag: &str| args.iter().position(|a| a == flag).unwrap();
        assert_eq!(args[at("--host") + 1], "127.0.0.1");
        assert_eq!(args[at("--port") + 1], "51234");
        assert!(args[at("--api-key-file") + 1].ends_with("engine.key"));
        assert!(!args.iter().any(|a| a == "--api-key"));
        assert!(args.iter().any(|a| a == "--offline"));
        assert!(args.iter().any(|a| a == "--no-webui"));
        assert!(args.iter().any(|a| a == "--jinja"));
        assert!(!args.iter().any(|a| a.contains("0.0.0.0")));
    }

    #[cfg(not(target_os = "windows"))]
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sovatela-engine-{name}-{}-{}",
            std::process::id(),
            random_key().unwrap()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(not(target_os = "windows"))]
    fn sha(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    #[cfg(not(target_os = "windows"))]
    #[tokio::test]
    async fn a_download_is_kept_only_if_it_matches_its_checksum() {
        use wiremock::{matchers::method, Mock, MockServer, ResponseTemplate};
        let body: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
            .mount(&server)
            .await;
        let dir = temp("dl");
        let client = reqwest::Client::new();
        let cancel = AtomicBool::new(false);

        let dest = dir.join("good.gguf");
        let mut last = (0, 0);
        download_verified(
            &client,
            &server.uri(),
            &dest,
            &sha(&body),
            body.len() as u64,
            &cancel,
            |d, t| last = (d, t),
        )
        .await
        .unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);
        assert_eq!(last, (body.len() as u64, body.len() as u64));
        assert!(!part_path(&dest).exists());

        let wrong = dir.join("wrong.gguf");
        let err = download_verified(
            &client,
            &server.uri(),
            &wrong,
            &sha(b"other"),
            body.len() as u64,
            &cancel,
            |_, _| {},
        )
        .await
        .unwrap_err();
        assert!(err.contains("checksum"), "{err}");
        assert!(
            !wrong.exists() && !part_path(&wrong).exists(),
            "nothing kept"
        );

        let short = dir.join("short.gguf");
        let err = download_verified(
            &client,
            &server.uri(),
            &short,
            &sha(&body),
            body.len() as u64 + 10,
            &cancel,
            |_, _| {},
        )
        .await
        .unwrap_err();
        assert!(err.contains("ended early"), "{err}");
        assert!(!short.exists());

        let big = dir.join("big.gguf");
        let err = download_verified(
            &client,
            &server.uri(),
            &big,
            &sha(&body),
            1000,
            &cancel,
            |_, _| {},
        )
        .await
        .unwrap_err();
        assert!(err.contains("larger"), "{err}");
        assert!(!big.exists() && !part_path(&big).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(not(target_os = "windows"))]
    #[tokio::test]
    async fn a_stopped_download_continues_where_it_left_off() {
        use wiremock::{
            matchers::{header, method},
            Mock, MockServer, ResponseTemplate,
        };
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 241) as u8).collect();
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(header("range", "bytes=50000-"))
            .respond_with(ResponseTemplate::new(206).set_body_bytes(body[50_000..].to_vec()))
            .expect(1)
            .mount(&server)
            .await;
        let dir = temp("resume");
        let dest = dir.join("m.gguf");
        std::fs::write(part_path(&dest), &body[..50_000]).unwrap();
        let cancel = AtomicBool::new(false);
        download_verified(
            &reqwest::Client::new(),
            &server.uri(),
            &dest,
            &sha(&body),
            body.len() as u64,
            &cancel,
            |_, _| {},
        )
        .await
        .unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), body);

        // Stopped: the part is kept for next time, nothing is put in place.
        let dest2 = dir.join("n.gguf");
        let stopped = AtomicBool::new(true);
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
            .mount(&server)
            .await;
        let err = download_verified(
            &reqwest::Client::new(),
            &server.uri(),
            &dest2,
            &sha(&body),
            body.len() as u64,
            &stopped,
            |_, _| {},
        )
        .await
        .unwrap_err();
        assert_eq!(err, CANCELLED);
        assert!(!dest2.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(not(target_os = "windows"))]
    #[tokio::test]
    async fn the_finder_reports_engines_and_keys_and_skips_the_rest() {
        use wiremock::{
            matchers::{method, path},
            Mock, MockServer, ResponseTemplate,
        };
        let open = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": [{ "id": "qwen3-4b" }]
            })))
            .mount(&open)
            .await;
        let locked = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&locked)
            .await;
        let other = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({ "hello": 1 })),
            )
            .mount(&other)
            .await;
        let nothing = format!("http://127.0.0.1:{}/v1", free_port().unwrap());
        let candidates = vec![
            ("A".to_string(), format!("{}/v1", open.uri())),
            ("B".to_string(), format!("{}/v1", locked.uri())),
            ("C".to_string(), format!("{}/v1", other.uri())),
            ("D".to_string(), nothing),
        ];
        let found = find_engines(&reqwest::Client::new(), &candidates).await;
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].models, vec!["qwen3-4b"]);
        assert!(!found[0].needs_key);
        assert!(found[1].needs_key);
        // No key was sent with any question.
        for server in [&open, &locked, &other] {
            for r in server.received_requests().await.unwrap() {
                assert!(r.headers.get("authorization").is_none());
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    #[tokio::test]
    async fn listing_models_sends_the_key_and_explains_failures() {
        use wiremock::{
            matchers::{header, method, path},
            Mock, MockServer, ResponseTemplate,
        };
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .and(header("authorization", "Bearer k1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": [{ "id": "a" }, { "id": "b" }]
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;
        let client = reqwest::Client::new();
        let url = format!("{}/v1/", server.uri());
        assert_eq!(
            list_models(&client, &url, "k1").await.unwrap(),
            vec!["a", "b"]
        );
        assert!(list_models(&client, &url, "")
            .await
            .unwrap_err()
            .contains("key"));
        let nothing = format!("http://127.0.0.1:{}/v1", free_port().unwrap());
        assert!(list_models(&client, &nothing, "")
            .await
            .unwrap_err()
            .contains("Nothing answered"));
    }

    /// The real engine, started the way Sovatela starts it. Needs the engine
    /// installed under `SOVATELA_TEST_ENGINE_ROOT` and the 4B model in
    /// `SOVATELA_TEST_MODELS`; run by hand:
    ///
    /// ```text
    /// SOVATELA_TEST_ENGINE_ROOT=… SOVATELA_TEST_MODELS=… cargo test --lib \
    ///   local_engine::tests::the_built_in_engine_runs_sandboxed -- --ignored --nocapture
    /// ```
    #[tokio::test]
    #[ignore]
    async fn the_built_in_engine_runs_sandboxed() {
        let root = PathBuf::from(std::env::var("SOVATELA_TEST_ENGINE_ROOT").unwrap());
        let models = PathBuf::from(std::env::var("SOVATELA_TEST_MODELS").unwrap());
        let client = download_client().unwrap();
        let cancel = AtomicBool::new(false);
        install_engine(&client, &root, &cancel, |_, _| {})
            .await
            .unwrap();
        assert!(engine_installed(&root));
        let model = catalog_model("qwen3-4b").unwrap();
        let ep = ensure_running(&root, &models, model, |s| eprintln!("{s}"))
            .await
            .unwrap();
        assert!(is_running());
        let http = reqwest::Client::new();
        let without = http
            .get(format!("{}/models", ep.endpoint))
            .send()
            .await
            .unwrap();
        assert_eq!(
            without.status(),
            401,
            "the engine refuses a request without its key"
        );
        let with = http
            .get(format!("{}/models", ep.endpoint))
            .bearer_auth(&ep.key)
            .send()
            .await
            .unwrap();
        assert!(with.status().is_success());
        let body: serde_json::Value = with.json().await.unwrap();
        assert_eq!(model_ids(&body), vec!["qwen3-4b"]);
        let reply: serde_json::Value = http
            .post(format!("{}/chat/completions", ep.endpoint))
            .bearer_auth(&ep.key)
            .json(&serde_json::json!({
                "model": "qwen3-4b", "max_tokens": 20,
                "messages": [{ "role": "user", "content": "Say hello in one word." }],
                "chat_template_kwargs": { "enable_thinking": false }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        eprintln!("reply: {}", reply["choices"][0]["message"]["content"]);
        assert!(reply["choices"][0]["message"]["content"].as_str().is_some());
        // The same model again: the running engine, not a second one.
        let again = ensure_running(&root, &models, model, |_| panic!("started twice"))
            .await
            .unwrap();
        assert_eq!(again.endpoint, ep.endpoint);
        stop();
        assert!(!is_running());
        assert!(
            !root.join("scratch").join(KEY_FILE).exists(),
            "the key is removed"
        );
        assert!(http
            .get(format!("{}/models", ep.endpoint))
            .send()
            .await
            .is_err());
    }

    /// The default model reads a picture through its picture reader, in the
    /// same sandbox. Needs the engine under `SOVATELA_TEST_ENGINE_ROOT`, the
    /// default model and its reader in `SOVATELA_TEST_MODELS`, and a PNG in
    /// `SOVATELA_TEST_PICTURE` showing `SOVATELA_TEST_PICTURE_TEXT`; run by
    /// hand with `-- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn the_built_in_engine_reads_a_picture_sandboxed() {
        use base64::prelude::*;
        let root = PathBuf::from(std::env::var("SOVATELA_TEST_ENGINE_ROOT").unwrap());
        let models = PathBuf::from(std::env::var("SOVATELA_TEST_MODELS").unwrap());
        let picture = std::fs::read(std::env::var("SOVATELA_TEST_PICTURE").unwrap()).unwrap();
        let expected = std::env::var("SOVATELA_TEST_PICTURE_TEXT").unwrap();
        let model = catalog_model(DEFAULT_MODEL).unwrap();
        let ep = ensure_running(&root, &models, model, |s| eprintln!("{s}"))
            .await
            .unwrap();
        let reply: serde_json::Value = reqwest::Client::new()
            .post(format!("{}/chat/completions", ep.endpoint))
            .bearer_auth(&ep.key)
            .json(&serde_json::json!({
                "model": model.alias, "max_tokens": 300,
                "messages": [{ "role": "user", "content": [
                    { "type": "text", "text": "Copy out the text in this picture." },
                    { "type": "image_url", "image_url": {
                        "url": format!("data:image/png;base64,{}", BASE64_STANDARD.encode(&picture)) } }
                ]}]
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("");
        eprintln!("reply: {text}");
        stop();
        assert!(text.contains(&expected), "{reply}");
    }

    /// A download from the catalogue stays on Hugging Face's own hosts:
    /// asks for the first bytes of the smallest model and checks they are a
    /// model file. Run by hand; it reaches huggingface.co.
    #[tokio::test]
    #[ignore]
    async fn catalogue_downloads_stay_on_allowed_hosts() {
        let client = download_client().unwrap();
        let files = CATALOG.iter().flat_map(|m| {
            std::iter::once((m.id, m.url)).chain(m.projector.as_ref().map(|p| (m.id, p.url)))
        });
        for (id, url) in files {
            let resp = client
                .get(url)
                .header(reqwest::header::RANGE, "bytes=0-3")
                .send()
                .await
                .unwrap();
            eprintln!(
                "{id} {} → {} {}",
                url.rsplit('/').next().unwrap_or(""),
                resp.url().host_str().unwrap_or(""),
                resp.status()
            );
            assert_eq!(resp.status(), 206);
            assert_eq!(&resp.bytes().await.unwrap()[..], b"GGUF");
        }
        let resp = client
            .get(ENGINE.url)
            .header(reqwest::header::RANGE, "bytes=0-1")
            .send()
            .await
            .unwrap();
        eprintln!(
            "engine → {} {}",
            resp.url().host_str().unwrap_or(""),
            resp.status()
        );
        assert!(resp.status().is_success());
    }
}
