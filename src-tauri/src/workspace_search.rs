//! Searching the workspace folder for words, and returning the passages that
//! hold them.
//!
//! The question goes to the system's own index, which already holds the text
//! of the files on the computer, so Sovatela keeps no index of its own:
//!
//! - **macOS:** Spotlight, through `mdfind`, held to the workspace folder with
//!   `-onlyin`.
//! - **Windows:** Windows Search, asked in its SQL through PowerShell's
//!   built-in OLE DB connector, held to the folder with `SCOPE`. The script is
//!   fixed and sent encoded; the query reaches it in an environment variable.
//! - **Linux:** KDE's Baloo (`baloosearch6` or `baloosearch`, held to the
//!   folder with `-d`), or else GNOME's Tracker (`localsearch search` or
//!   `tracker3 search`), whose answers are filtered to the folder here.
//!
//! Each is started from its fixed path, with the words as arguments, never
//! through a shell, and is answered from the local index; nothing is sent
//! anywhere. An index finds files, not passages, so each file found is then
//! read the way `read_workspace_file` reads it — a document through the
//! confined document helper — and the passages holding the words are cut out.
//!
//! An index can be missing or behind — a folder it doesn't index, a disk too
//! full for it to keep up, a file it hasn't reached yet, a system with none —
//! and nothing says so. So a walk of the folder always runs beside it,
//! matching file names and the text of plain-text files; and when the index
//! finds nothing at all, the walk also opens the most recent documents
//! (PDF, Word, Excel, PowerPoint) itself, within a time limit. The answer says
//! what was searched.
//!
//! The query comes from the model, which a page or a file can steer. Only
//! letters and digits survive into any index's query, so it cannot be widened
//! or broken; and every file found is checked against the workspace rules
//! (inside the folder, no hidden or linked paths, nothing whose contents are
//! only in iCloud) before anything is read.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// At most this many words of a query are used.
const MAX_TERMS: usize = 8;
/// Files whose text is read and searched for passages.
const MAX_FILES_READ: usize = 12;
/// Files that make it into the answer.
const MAX_FILES_SHOWN: usize = 8;
/// Passages per file, and their length in characters.
const PASSAGES_PER_FILE: usize = 3;
const PASSAGE_CHARS: usize = 360;
/// The whole answer, in characters.
const MAX_ANSWER_CHARS: usize = 9_000;
/// How long the system's index gets for one question.
const INDEX_WAIT: Duration = Duration::from_secs(10);
/// The most files one question to an index may return.
const INDEX_MAX_RESULTS: usize = 200;
/// The walk: files looked at, and the largest it opens.
const WALK_MAX_FILES: usize = 3_000;
const WALK_MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Documents the walk opens itself when the index found nothing, newest
/// first, and how long it may spend on them.
const WALK_MAX_DOCUMENTS: usize = 40;
const WALK_DOCUMENT_TIME: Duration = Duration::from_secs(25);

/// The words of a query: letters and digits only, lower-cased, without
/// repeats, at least two characters each.
pub fn terms(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in query.split(|c: char| !c.is_alphanumeric()) {
        let word = word.to_lowercase();
        if word.chars().count() >= 2 && !out.contains(&word) {
            out.push(word);
        }
        if out.len() == MAX_TERMS {
            break;
        }
    }
    out
}

/// The Spotlight query for these words: each must be the beginning of a word
/// in the file's text or appear in its name (`all`), or any one of them must.
/// Case and accents are ignored (`cd`); `w` matches word beginnings, so
/// "faktura" also finds "fakturaer".
///
/// The words are letters and digits only (see `terms`), so nothing in them
/// can end a string or add a clause.
pub fn spotlight_query(terms: &[String], all: bool) -> String {
    let clauses: Vec<String> = terms
        .iter()
        .filter(|t| t.chars().all(char::is_alphanumeric))
        .map(|t| format!("(kMDItemTextContent == \"{t}*\"cdw || kMDItemFSName == \"*{t}*\"cd)"))
        .collect();
    clauses.join(if all { " && " } else { " || " })
}

/// The Windows Search query for these words, held to `root`: each must
/// begin a word in the file's text or appear in its name (`all`), or any one
/// of them must. `None` if the folder cannot be written into the query.
///
/// The words are letters and digits only (see `terms`), so nothing in them
/// can end a string; the folder's own quotes are doubled, which is how its
/// SQL escapes them.
pub fn windows_search_sql(root: &Path, terms: &[String], all: bool) -> Option<String> {
    let text = root.to_str()?;
    // `canonicalize` gives `\\?\C:\...`; the index knows `C:\...`.
    let text = text.strip_prefix(r"\\?\").unwrap_or(text);
    if text.starts_with("UNC\\") || text.chars().any(char::is_control) {
        return None;
    }
    let scope = text.replace('\\', "/").replace('\'', "''");
    let clauses: Vec<String> = terms
        .iter()
        .filter(|t| !t.is_empty() && t.chars().all(char::is_alphanumeric))
        .map(|t| format!("(CONTAINS(*, '\"{t}*\"') OR System.FileName LIKE '%{t}%')"))
        .collect();
    if clauses.is_empty() {
        return None;
    }
    Some(format!(
        "SELECT TOP {INDEX_MAX_RESULTS} System.ItemPathDisplay FROM SystemIndex \
         WHERE SCOPE='file:{scope}' AND ({})",
        clauses.join(if all { " AND " } else { " OR " })
    ))
}

/// The PowerShell that asks Windows Search the query in `SOVATELA_SEARCH_SQL`
/// and writes each path found, NUL-separated, in UTF-8. Fixed: nothing from
/// the query is ever part of the script.
pub const WINDOWS_SEARCH_SCRIPT: &str = "$ErrorActionPreference='Stop';\
[Console]::OutputEncoding=[Text.Encoding]::UTF8;\
$c=New-Object -ComObject ADODB.Connection;\
$c.Open(\"Provider=Search.CollatorDSO;Extended Properties='Application=Windows';\");\
$r=$c.Execute($env:SOVATELA_SEARCH_SQL);\
while(-not $r.EOF){[Console]::Out.Write([string]$r.Fields.Item('System.ItemPathDisplay').Value+[char]0);$r.MoveNext()};\
$c.Close()";

/// `script` as PowerShell's `-EncodedCommand` wants it: UTF-16LE, base64.
pub fn encoded_command(script: &str) -> String {
    use base64::Engine as _;
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// The paths in Baloo's answer: one per line; anything else it prints, such
/// as how long it took, is not a path.
pub fn baloo_paths(out: &str) -> Vec<PathBuf> {
    out.lines()
        .map(str::trim)
        .filter(|l| l.starts_with('/'))
        .map(PathBuf::from)
        .collect()
}

/// The files in Tracker's answer, which names them as `file://` addresses
/// among snippets and headings.
pub fn tracker_paths(out: &str) -> Vec<PathBuf> {
    out.split(|c: char| c.is_whitespace())
        .filter_map(|word| {
            let start = word.find("file:///")?;
            // Escape codes for colour, if any, end at the first control byte.
            let uri: String = word[start + "file://".len()..]
                .chars()
                .take_while(|c| !c.is_control())
                .collect();
            percent_decode(&uri).map(PathBuf::from)
        })
        .collect()
}

/// `%XX` escapes decoded, as UTF-8. `None` for a broken escape.
pub fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Run an index's program and return what it wrote, or `None` if it could
/// not start, failed, or did not finish in time.
fn run_index(command: &mut std::process::Command) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut child = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = (&mut stdout).take(4 * 1024 * 1024).read_to_end(&mut out);
        out
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < INDEX_WAIT => {
                std::thread::sleep(Duration::from_millis(50))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let out = reader.join().ok()?;
    status.success().then_some(out)
}

/// The paths in a NUL-separated answer (mdfind -0, and the Windows script).
pub fn nul_paths(out: &[u8]) -> Vec<PathBuf> {
    out.split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .filter_map(|p| std::str::from_utf8(p).ok())
        .map(PathBuf::from)
        .collect()
}

/// What the system's index said: which index, and the files it found (none
/// if it found nothing or did not answer).
struct Indexed {
    by: &'static str,
    files: Vec<PathBuf>,
}

/// Ask this system's index, inside `root` only. `None` where there is no
/// index Sovatela can ask.
#[cfg(target_os = "macos")]
fn ask_index(root: &Path, words: &[String], all: bool) -> Option<Indexed> {
    let out = run_index(
        std::process::Command::new("/usr/bin/mdfind")
            .arg("-0")
            .arg("-onlyin")
            .arg(root)
            .arg(spotlight_query(words, all)),
    );
    Some(Indexed {
        by: "Spotlight",
        files: out.map(|o| nul_paths(&o)).unwrap_or_default(),
    })
}

#[cfg(target_os = "windows")]
fn ask_index(root: &Path, words: &[String], all: bool) -> Option<Indexed> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system = std::env::var_os("SystemRoot")?;
    let powershell = PathBuf::from(system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    if !powershell.is_file() {
        return None;
    }
    let files = windows_search_sql(root, words, all)
        .and_then(|sql| {
            run_index(
                std::process::Command::new(&powershell)
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-NoLogo",
                        "-EncodedCommand",
                    ])
                    .arg(encoded_command(WINDOWS_SEARCH_SCRIPT))
                    .env("SOVATELA_SEARCH_SQL", sql)
                    .creation_flags(CREATE_NO_WINDOW),
            )
        })
        .map(|o| nul_paths(&o))
        .unwrap_or_default();
    Some(Indexed {
        by: "Windows Search",
        files,
    })
}

/// Baloo answers every word (`all`) itself; Tracker's command line takes
/// every word too, so "any word" is asked one word at a time.
#[cfg(target_os = "linux")]
fn ask_index(root: &Path, words: &[String], all: bool) -> Option<Indexed> {
    let asked: Vec<Vec<String>> = if all {
        vec![words.to_vec()]
    } else {
        words.iter().map(|w| vec![w.clone()]).collect()
    };
    let installed =
        |candidates: &[&'static str]| candidates.iter().copied().find(|p| Path::new(p).is_file());
    if let Some(baloo) = installed(&["/usr/bin/baloosearch6", "/usr/bin/baloosearch"]) {
        let mut files = Vec::new();
        for words in asked {
            let out = run_index(
                std::process::Command::new(baloo)
                    .arg("-d")
                    .arg(root)
                    .arg("-l")
                    .arg(INDEX_MAX_RESULTS.to_string())
                    .arg(words.join(" ")),
            );
            files.extend(
                out.map(|o| baloo_paths(&String::from_utf8_lossy(&o)))
                    .unwrap_or_default(),
            );
        }
        return Some(Indexed { by: "Baloo", files });
    }
    if let Some(tracker) = installed(&["/usr/bin/localsearch", "/usr/bin/tracker3"]) {
        let mut files = Vec::new();
        for words in asked {
            let out = run_index(
                std::process::Command::new(tracker)
                    .arg("search")
                    .arg("--limit")
                    .arg(INDEX_MAX_RESULTS.to_string())
                    .args(&words),
            );
            files.extend(
                out.map(|o| tracker_paths(&String::from_utf8_lossy(&o)))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|p| p.starts_with(root)),
            );
        }
        return Some(Indexed {
            by: "Tracker",
            files,
        });
    }
    None
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn ask_index(_root: &Path, _words: &[String], _all: bool) -> Option<Indexed> {
    None
}

/// A found file as a path relative to the workspace, if the workspace rules
/// allow reading it: inside the folder, no hidden part, not a link, and its
/// contents on this computer.
fn readable_relative(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for part in rel.components() {
        match part {
            std::path::Component::Normal(p) => {
                let p = p.to_str()?;
                if p.starts_with('.') {
                    return None;
                }
                parts.push(p);
            }
            _ => return None,
        }
    }
    if parts.is_empty() {
        return None;
    }
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || crate::is_cloud_placeholder(path) {
        return None;
    }
    Some(parts.join("/"))
}

/// Text files the fallback walk opens; everything else is matched by name.
fn plain_text(name: &str) -> bool {
    let l = name.to_lowercase();
    [
        ".txt",
        ".md",
        ".markdown",
        ".csv",
        ".tsv",
        ".json",
        ".html",
        ".htm",
        ".xml",
        ".rtf",
        ".log",
        ".yaml",
        ".yml",
    ]
    .iter()
    .any(|ext| l.ends_with(ext))
}

/// Documents whose text needs the document helper to read.
fn document(name: &str) -> bool {
    let l = name.to_lowercase();
    [".pdf", ".docx", ".odt", ".pptx", ".xlsx"]
        .iter()
        .any(|ext| l.ends_with(ext))
}

/// What the walk found: matching files, and the documents it passed over,
/// which `search` may open itself.
struct Walked {
    found: Vec<PathBuf>,
    documents: Vec<PathBuf>,
}

/// Walk the folder, skipping hidden and linked entries as the listing does,
/// and keep files whose name holds a word, or whose text holds every word if
/// they are plain text.
fn walk(root: &Path, terms: &[String]) -> Walked {
    let mut found = Vec::new();
    let mut documents = Vec::new();
    let mut seen = 0usize;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() {
                stack.push(path);
                continue;
            }
            seen += 1;
            if seen > WALK_MAX_FILES {
                return Walked { found, documents };
            }
            let lower = name.to_lowercase();
            let by_name = terms.iter().any(|t| lower.contains(t.as_str()));
            let by_text = !by_name
                && plain_text(&name)
                && entry
                    .metadata()
                    .map(|m| m.len() <= WALK_MAX_BYTES)
                    .unwrap_or(false)
                && !crate::is_cloud_placeholder(&path)
                && std::fs::read_to_string(&path)
                    .map(|t| {
                        let t = t.to_lowercase();
                        terms.iter().all(|w| t.contains(w.as_str()))
                    })
                    .unwrap_or(false);
            if by_name || by_text {
                found.push(path);
            } else if document(&name) {
                documents.push(path);
            }
        }
    }
    Walked { found, documents }
}

/// The passages of `text` that hold the most of the words, best first, each
/// cut to a readable length around its first match.
pub fn passages(text: &str, terms: &[String]) -> Vec<String> {
    let mut scored: Vec<(usize, usize, String)> = Vec::new();
    // Paragraphs where there are blank lines; otherwise lines.
    let blocks: Vec<&str> = if text.contains("\n\n") {
        text.split("\n\n").collect()
    } else {
        text.lines().collect()
    };
    for (at, block) in blocks.iter().enumerate() {
        let block = block.trim();
        if block.is_empty() {
            continue;
        }
        let lower = block.to_lowercase();
        let hits = terms.iter().filter(|t| lower.contains(t.as_str())).count();
        if hits == 0 {
            continue;
        }
        scored.push((hits, at, cut_around(block, &lower, terms)));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored
        .into_iter()
        .take(PASSAGES_PER_FILE)
        .map(|(_, _, p)| p)
        .collect()
}

/// About `PASSAGE_CHARS` characters of `block`, starting a little before the
/// first match, with the cuts marked.
fn cut_around(block: &str, lower: &str, terms: &[String]) -> String {
    let chars: Vec<char> = block.chars().collect();
    let one_line = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
    if chars.len() <= PASSAGE_CHARS {
        return one_line(block.to_string());
    }
    // The match's position in characters. Lower-casing can change a string's
    // length, so the position is found in the lower-cased text and mapped by
    // character count, which is close enough for choosing where to cut.
    let first = terms
        .iter()
        .filter_map(|t| lower.find(t.as_str()))
        .min()
        .map(|byte| lower[..byte].chars().count())
        .unwrap_or(0);
    let start = first
        .saturating_sub(80)
        .min(chars.len().saturating_sub(PASSAGE_CHARS));
    let end = (start + PASSAGE_CHARS).min(chars.len());
    let mut out: String = chars[start..end].iter().collect();
    if start > 0 {
        out = format!("…{out}");
    }
    if end < chars.len() {
        out.push('…');
    }
    one_line(out)
}

/// Search the workspace at `root` (already canonical) for `query`, reading
/// each file found with `read` — which takes a workspace-relative path and
/// applies the same rules as `read_workspace_file`. Returns the text for the
/// model.
pub fn search(root: &Path, query: &str, read: impl Fn(&str) -> Result<String, String>) -> String {
    let words = terms(query);
    if words.is_empty() {
        return "No words to search for. Give one or more words that the files should \
                contain."
            .into();
    }
    // The system's index: every word first; any of them if that finds nothing.
    let mut index = ask_index(root, &words, true);
    if words.len() > 1 && index.as_ref().is_some_and(|i| i.files.is_empty()) {
        if let Some(any) = ask_index(root, &words, false) {
            index = Some(any);
        }
    }
    let by = index.as_ref().map(|i| i.by);
    // In the same form as `root`, which is canonical (on Windows `\\?\C:\..`,
    // where an index answers `C:\..`), or they could never match.
    let mut found: Vec<PathBuf> = index
        .map(|i| i.files)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| std::fs::canonicalize(p).ok())
        .collect();
    let index_found = !found.is_empty();
    let walked = walk(root, &words);
    found.extend(walked.found);
    // The index had nothing: open the newest documents here instead.
    let mut opened = 0usize;
    let mut texts: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if !index_found {
        let mut docs: Vec<(PathBuf, std::time::SystemTime)> = walked
            .documents
            .into_iter()
            .filter_map(|p| {
                let m = std::fs::metadata(&p).ok()?;
                (m.len() <= WALK_MAX_BYTES).then_some(())?;
                Some((p, m.modified().ok()?))
            })
            .collect();
        docs.sort_by_key(|d| std::cmp::Reverse(d.1));
        let started = Instant::now();
        for (path, _) in docs.into_iter().take(WALK_MAX_DOCUMENTS) {
            if started.elapsed() > WALK_DOCUMENT_TIME {
                break;
            }
            let Some(rel) = readable_relative(root, &path) else {
                continue;
            };
            opened += 1;
            if let Ok(text) = read(&rel) {
                let lower = text.to_lowercase();
                if words.iter().any(|w| lower.contains(w.as_str())) {
                    found.push(path);
                    texts.insert(rel, text);
                }
            }
        }
    }
    let how = how_it_searched(by, index_found, opened);
    let mut files: Vec<(String, std::time::SystemTime)> = found
        .iter()
        .filter_map(|p| {
            let rel = readable_relative(root, p)?;
            let modified = std::fs::metadata(p).and_then(|m| m.modified()).ok()?;
            Some((rel, modified))
        })
        .collect();
    files.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    files.dedup_by(|a, b| a.0 == b.0);
    if files.is_empty() {
        return format!(
            "Nothing in the workspace folder matched {}. Searched with {how}. Try other \
             words, or list the files.",
            words.join(", ")
        );
    }

    let total = files.len();
    let mut shown: Vec<(usize, String, Vec<String>)> = Vec::new();
    for (rel, _) in files.iter().take(MAX_FILES_READ) {
        let found_by_name = {
            let lower = rel.to_lowercase();
            words.iter().any(|w| lower.contains(w.as_str()))
        };
        let text = match texts.remove(rel) {
            Some(text) => Ok(text),
            None => read(rel),
        };
        let bits = match text {
            Ok(text) => passages(&text, &words),
            Err(_) => Vec::new(),
        };
        if bits.is_empty() && !found_by_name {
            continue;
        }
        let score = bits
            .first()
            .map(|p| {
                let l = p.to_lowercase();
                words.iter().filter(|w| l.contains(w.as_str())).count()
            })
            .unwrap_or(0);
        shown.push((score, rel.clone(), bits));
    }
    shown.sort_by_key(|s| std::cmp::Reverse(s.0));
    shown.truncate(MAX_FILES_SHOWN);
    if shown.is_empty() {
        return format!(
            "{total} file(s) matched {}, but none could be read for passages. Searched with \
             {how}.",
            words.join(", ")
        );
    }

    let mut out = format!(
        "{} file(s) in the workspace match {} (searched with {how}). The passages below are \
         excerpts; read a file in full with read_workspace_file.\n",
        total,
        words.join(", ")
    );
    for (_, rel, bits) in &shown {
        let mut section = format!("\n### {rel}\n");
        if bits.is_empty() {
            section.push_str("(matched by its name)\n");
        }
        for bit in bits {
            section.push_str(&format!("- {bit}\n"));
        }
        if out.chars().count() + section.chars().count() > MAX_ANSWER_CHARS {
            out.push_str("\n[More files matched; search with more specific words to see them.]\n");
            break;
        }
        out.push_str(&section);
    }
    if total > shown.len() {
        out.push_str(&format!(
            "\n({} more file(s) matched but are not shown.)\n",
            total - shown.len()
        ));
    }
    out
}

/// How the search was made, said in the answer. An index is named only where
/// one was asked: elsewhere there is none to have found nothing, and saying
/// so would send the reader looking for an index that doesn't exist.
fn how_it_searched(by: Option<&str>, found: bool, opened: usize) -> String {
    let why = match by {
        Some(name) => format!(
            "because {name} found nothing here (it may not index this folder, or be behind)"
        ),
        None => "because this system has no index Sovatela can ask".to_string(),
    };
    match by {
        Some(name) if found => {
            format!("{name}, and a search of file names and plain-text files")
        }
        _ if opened > 0 => format!(
            "a search of file names and plain-text files, and the {opened} most recent \
             document(s) opened one by one, {why}"
        ),
        _ => format!("a search of file names and plain-text files, {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_index_is_named_only_where_one_was_asked() {
        let none = [
            how_it_searched(None, false, 0),
            how_it_searched(None, false, 3),
        ];
        for how in &none {
            for name in ["Spotlight", "Windows Search", "Baloo", "Tracker"] {
                assert!(!how.contains(name), "{how}");
            }
            assert!(how.contains("no index Sovatela can ask"), "{how}");
        }
        assert!(none[1].contains("the 3 most recent document(s) opened one by one"));
        for name in ["Spotlight", "Windows Search", "Baloo", "Tracker"] {
            let empty = how_it_searched(Some(name), false, 2);
            assert!(
                empty.contains(&format!("because {name} found nothing here")),
                "{empty}"
            );
            assert!(how_it_searched(Some(name), true, 0).starts_with(name));
        }
        // As the Mac has always said it.
        assert_eq!(
            how_it_searched(Some("Spotlight"), true, 0),
            "Spotlight, and a search of file names and plain-text files"
        );
    }

    #[test]
    fn the_windows_search_query_holds_only_words_and_the_folder() {
        let t = terms("faktura elpris");
        let sql =
            windows_search_sql(Path::new(r"\\?\C:\Users\Jo O'Brien\Arbejde"), &t, true).unwrap();
        assert_eq!(
            sql,
            "SELECT TOP 200 System.ItemPathDisplay FROM SystemIndex WHERE \
             SCOPE='file:C:/Users/Jo O''Brien/Arbejde' AND \
             ((CONTAINS(*, '\"faktura*\"') OR System.FileName LIKE '%faktura%') AND \
             (CONTAINS(*, '\"elpris*\"') OR System.FileName LIKE '%elpris%'))"
        );
        assert!(windows_search_sql(Path::new("C:/x"), &t, false)
            .unwrap()
            .contains("%') OR (CONTAINS"));
        // A word that is not letters and digits never reaches it.
        let hostile = vec!["x') OR 1=1 --".to_string()];
        assert_eq!(windows_search_sql(Path::new("C:/x"), &hostile, true), None);
        assert!(
            !windows_search_sql(Path::new("C:/x"), &terms("x') OR SCOPE='file:D:"), true)
                .unwrap()
                .contains("D:")
        );
        assert_eq!(
            windows_search_sql(Path::new(r"\\?\UNC\server\share"), &t, true),
            None
        );
        assert_eq!(windows_search_sql(Path::new("C:/a\nb"), &t, true), None);
    }

    #[test]
    fn the_windows_search_script_is_fixed_and_encoded_for_powershell() {
        assert!(WINDOWS_SEARCH_SCRIPT.contains("$env:SOVATELA_SEARCH_SQL"));
        assert!(WINDOWS_SEARCH_SCRIPT.contains("Search.CollatorDSO"));
        // "hi" in UTF-16LE is 68 00 69 00.
        assert_eq!(encoded_command("hi"), "aABpAA==");
    }

    #[test]
    fn baloo_and_tracker_answers_are_read_as_paths() {
        assert_eq!(
            baloo_paths("/home/u/Arbejde/a.pdf\n/home/u/Arbejde/b c.docx\nElapsed: 0.42 msecs\n"),
            vec![
                PathBuf::from("/home/u/Arbejde/a.pdf"),
                PathBuf::from("/home/u/Arbejde/b c.docx")
            ]
        );
        let tracker =
            "Files:\n  file:///home/u/Arbejde/Faktura%20marts.pdf\n    …the faktura for…\n  \
                       \u{1b}[32mfile:///home/u/%C3%98resund.txt\u{1b}[0m\n";
        assert_eq!(
            tracker_paths(tracker),
            vec![
                PathBuf::from("/home/u/Arbejde/Faktura marts.pdf"),
                PathBuf::from("/home/u/Øresund.txt")
            ]
        );
        assert_eq!(percent_decode("a%2"), None);
        assert_eq!(percent_decode("a%zz"), None);
    }

    #[test]
    fn only_letters_and_digits_reach_spotlight() {
        assert_eq!(
            terms("Faktura 2026, Øresund!"),
            vec!["faktura", "2026", "øresund"]
        );
        assert_eq!(terms("a\"b*c\\d"), Vec::<String>::new());
        let q = spotlight_query(&terms("x\") || kMDItemFSName == \"*"), true);
        assert!(!q.contains("\") ||"), "{q}");
        // "x" is too short; kmditemfsname is a harmless word.
        assert_eq!(q, "(kMDItemTextContent == \"kmditemfsname*\"cdw || kMDItemFSName == \"*kmditemfsname*\"cd)");
        assert_eq!(terms(&"ord ".repeat(20)).len(), 1);
        let many: String = (0..20).map(|i| format!("w{i} ")).collect();
        assert_eq!(terms(&many).len(), MAX_TERMS);
    }

    #[test]
    fn every_word_or_any_word() {
        let t = terms("faktura elpris");
        assert!(spotlight_query(&t, true).contains(") && ("));
        assert!(spotlight_query(&t, false).contains(") || ("));
    }

    #[test]
    fn passages_hold_the_words_best_first() {
        let text = "Intro uden noget.\n\nFakturaen for elpris i marts var 420 kr.\n\nEn anden faktura.\n\nIntet her.";
        let p = passages(text, &terms("faktura elpris"));
        assert_eq!(p[0], "Fakturaen for elpris i marts var 420 kr.");
        assert_eq!(p[1], "En anden faktura.");
        assert_eq!(p.len(), 2);
        let long = format!("{} faktura {}", "x ".repeat(400), "y ".repeat(400));
        let p = passages(&long, &terms("faktura"));
        assert!(p[0].starts_with('…') && p[0].ends_with('…'));
        assert!(p[0].contains("faktura"));
        assert!(p[0].chars().count() <= PASSAGE_CHARS + 2);
    }

    fn temp(name: &str) -> PathBuf {
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "sovatela-search-{name}-{}-{}",
            std::process::id(),
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    #[test]
    fn found_files_are_held_to_the_workspace_rules() {
        let root = temp("rules");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        std::fs::write(root.join("sub/a.txt"), "x").unwrap();
        std::fs::write(root.join(".hidden/b.txt"), "x").unwrap();
        assert_eq!(
            readable_relative(&root, &root.join("sub/a.txt")).as_deref(),
            Some("sub/a.txt")
        );
        assert_eq!(readable_relative(&root, &root.join(".hidden/b.txt")), None);
        assert_eq!(readable_relative(&root, Path::new("/etc/hosts")), None);
        assert_eq!(
            readable_relative(&root, &root.join("sub")),
            None,
            "a folder"
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hosts", root.join("link.txt")).unwrap();
            assert_eq!(readable_relative(&root, &root.join("link.txt")), None);
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn without_spotlight_the_walk_finds_text_and_names() {
        let root = temp("walk");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/noter.md"), "Elpris og faktura for marts.").unwrap();
        std::fs::write(root.join("docs/andet.md"), "Kun elpris.").unwrap();
        std::fs::write(root.join("Faktura-marts.pdf"), b"%PDF").unwrap();
        std::fs::write(root.join(".skjult.md"), "elpris faktura").unwrap();
        let walked = walk(&root, &terms("faktura elpris"));
        assert_eq!(walked.documents.len(), 0, "the pdf matched by name");
        let mut found: Vec<String> = walked
            .found
            .iter()
            // By component, so Windows' separator gives the same names.
            .map(|p| {
                p.strip_prefix(&root)
                    .unwrap()
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .collect();
        found.sort();
        assert_eq!(found, vec!["Faktura-marts.pdf", "docs/noter.md"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_answer_names_files_and_passages_and_how_it_searched() {
        let root = temp("answer");
        std::fs::write(
            root.join("noter.md"),
            "Indledning.\n\nElpris og faktura for marts: 420 kr.",
        )
        .unwrap();
        let answer = search(&root, "faktura elpris", |rel| {
            std::fs::read_to_string(root.join(rel)).map_err(|e| e.to_string())
        });
        assert!(answer.contains("### noter.md"), "{answer}");
        assert!(
            answer.contains("- Elpris og faktura for marts: 420 kr."),
            "{answer}"
        );
        assert!(answer.contains("searched with"), "{answer}");
        assert!(
            !answer.contains("Indledning"),
            "only matching passages: {answer}"
        );
        // A document Spotlight hasn't indexed is opened and searched here.
        std::fs::write(root.join("rapport.pdf"), b"%PDF").unwrap();
        let answer = search(&root, "kvartal", |rel| {
            if rel == "rapport.pdf" {
                Ok("Forside.\n\nOmsætningen steg i tredje kvartal.".into())
            } else {
                std::fs::read_to_string(root.join(rel)).map_err(|e| e.to_string())
            }
        });
        assert!(answer.contains("### rapport.pdf"), "{answer}");
        assert!(
            answer.contains("- Omsætningen steg i tredje kvartal."),
            "{answer}"
        );
        assert!(answer.contains("opened one by one"), "{answer}");
        let none = search(&root, "zebra", |_| Ok(String::new()));
        assert!(
            none.starts_with("Nothing in the workspace folder matched zebra"),
            "{none}"
        );
        assert!(search(&root, "!!", |_| Ok(String::new())).starts_with("No words"));
        let _ = std::fs::remove_dir_all(root);
    }

    /// Spotlight itself, on a folder it has indexed, for a word known to be in
    /// it. Run by hand on a Mac: `SOVATELA_SPOTLIGHT_DIR=<folder>
    /// SOVATELA_SPOTLIGHT_WORD=<word> cargo test --lib
    /// workspace_search::tests::spotlight_answers_from_its_index -- --ignored --nocapture`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn spotlight_answers_from_its_index() {
        let dir = PathBuf::from(std::env::var("SOVATELA_SPOTLIGHT_DIR").unwrap())
            .canonicalize()
            .unwrap();
        let word = std::env::var("SOVATELA_SPOTLIGHT_WORD").unwrap();
        let found = ask_index(&dir, &terms(&word), true).unwrap().files;
        assert!(!found.is_empty(), "Spotlight found nothing");
        assert!(
            found.iter().all(|p| p.starts_with(&dir)),
            "outside the folder: {found:?}"
        );
        let answer = search(&dir, &word, |rel| {
            std::fs::read_to_string(dir.join(rel)).map_err(|e| e.to_string())
        });
        eprintln!("{answer}");
        assert!(answer.contains("searched with Spotlight"), "{answer}");
        assert!(answer.contains("### "), "{answer}");
    }
}
