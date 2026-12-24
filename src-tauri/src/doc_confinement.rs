//! OS privilege restrictions for the document child.
//!
//! macOS uses Seatbelt, before stdin is consumed. Its parent owns two private
//! directories so it can clean them after killing the child. Vision uses both
//! Darwin's temporary and cache paths; TMPDIR alone does not redirect the latter.
//!
//! Linux uses Landlock and a system-call filter, also before stdin is
//! consumed. The Linux helper needs nothing from the filesystem once it is
//! running: its parsers are pure Rust, and there is no text recogniser to
//! load (`ocr`). So the Landlock ruleset handles every filesystem right the
//! kernel knows and grants none of them, and refuses TCP and, where the kernel
//! can, abstract sockets and signals to processes outside it. Landlock does not
//! cover UDP, nor TCP before kernel 6.7, so a filter also refuses creating a
//! socket at all, and io_uring, which can create one without the system call.
//! A kernel without Landlock gets no reading: the helper refuses the document
//! rather than run without the boundary. Windows confines from the parent
//! instead (`doc_confinement_windows`).

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{CStr, CString};
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const SUFFIX_ENV: &str = "SOVATELA_DOC_SANDBOX_SUFFIX";
    const TEMP_ENV: &str = "SOVATELA_DOC_SANDBOX_TEMP";
    const CACHE_ENV: &str = "SOVATELA_DOC_SANDBOX_CACHE";
    const PREFIX: &str = "com.anaubi.sovatela.doc-";

    extern "C" {
        fn sandbox_init(
            profile: *const libc::c_char,
            flags: u64,
            error: *mut *mut libc::c_char,
        ) -> i32;
        fn sandbox_free_error(error: *mut libc::c_char);
        // Apple SPI used by WebKit for per-process Darwin cache isolation.
        fn _set_user_dir_suffix(suffix: *const libc::c_char) -> bool;
    }

    fn failure(message: &str) -> io::Error {
        io::Error::other(message)
    }

    fn darwin_directory(key: i32) -> io::Result<PathBuf> {
        let mut buf = vec![0u8; 4096];
        let len = unsafe { libc::confstr(key, buf.as_mut_ptr().cast(), buf.len()) };
        if len == 0 || len > buf.len() {
            return Err(failure("Darwin scratch directory unavailable"));
        }
        use std::os::unix::ffi::OsStrExt;
        Ok(PathBuf::from(std::ffi::OsStr::from_bytes(&buf[..len - 1])))
    }

    fn verify_directory(path: &Path) -> io::Result<PathBuf> {
        let metadata = std::fs::symlink_metadata(path)?;
        if !metadata.is_dir()
            || metadata.uid() != unsafe { libc::getuid() }
            || metadata.mode() & 0o777 != 0o700
        {
            return Err(failure("scratch directory is not private"));
        }
        std::fs::canonicalize(path)
    }

    fn valid_suffix(suffix: &str) -> bool {
        suffix
            .strip_prefix(PREFIX)
            .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    fn close_inherited_files() -> io::Result<()> {
        // Enumerate rather than trusting the current soft fd limit: inherited
        // descriptors can have numbers above a subsequently lowered limit.
        let pid = unsafe { libc::getpid() };
        let size = std::mem::size_of::<libc::proc_fdinfo>();
        for _ in 0..4 {
            let needed = unsafe {
                libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0)
            };
            if needed <= 0 || needed > 8 * 1024 * 1024 {
                return Err(failure("could not enumerate inherited descriptors"));
            }
            let slots = needed as usize / size + 64;
            let mut fds = vec![
                libc::proc_fdinfo {
                    proc_fd: 0,
                    proc_fdtype: 0
                };
                slots
            ];
            let capacity = (fds.len() * size) as i32;
            let used = unsafe {
                libc::proc_pidinfo(
                    pid,
                    libc::PROC_PIDLISTFDS,
                    0,
                    fds.as_mut_ptr().cast(),
                    capacity,
                )
            };
            if used <= 0 {
                return Err(failure("could not read inherited descriptors"));
            }
            if used >= capacity {
                continue;
            }
            for fd in &fds[..used as usize / size] {
                if fd.proc_fd > 2 {
                    unsafe { libc::close(fd.proc_fd) };
                }
            }
            return Ok(());
        }
        Err(failure("inherited descriptor list did not stabilise"))
    }

    /// The owning parent keeps this until the child has exited or been killed.
    pub struct Prepared {
        suffix: String,
        temp: PathBuf,
        cache: PathBuf,
    }

    impl Prepared {
        pub fn new() -> io::Result<Self> {
            let mut random = [0u8; 16];
            unsafe { libc::arc4random_buf(random.as_mut_ptr().cast(), random.len()) };
            let suffix = format!(
                "{PREFIX}{}",
                random
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            );
            let temp = std::fs::canonicalize(darwin_directory(libc::_CS_DARWIN_USER_TEMP_DIR)?)?
                .join(&suffix);
            let cache = std::fs::canonicalize(darwin_directory(libc::_CS_DARWIN_USER_CACHE_DIR)?)?
                .join(&suffix);
            std::fs::DirBuilder::new().mode(0o700).create(&temp)?;
            if let Err(error) = std::fs::DirBuilder::new().mode(0o700).create(&cache) {
                let _ = std::fs::remove_dir(&temp);
                return Err(error);
            }
            let prepared = Self {
                suffix,
                temp,
                cache,
            };
            verify_directory(&prepared.temp)?;
            verify_directory(&prepared.cache)?;
            Ok(prepared)
        }

        pub fn configure(&self, command: &mut Command) {
            // Do not inherit API keys, proxy settings or dynamic-loader overrides.
            command
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", &self.temp)
                .env("CFFIXED_USER_HOME", &self.temp)
                .env("TMPDIR", &self.temp)
                .env(SUFFIX_ENV, &self.suffix)
                .env(TEMP_ENV, &self.temp)
                .env(CACHE_ENV, &self.cache)
                .current_dir(&self.temp);
        }
    }

    impl Drop for Prepared {
        fn drop(&mut self) {
            // remove_dir_all does not follow symlinks, including a replaced root.
            // Only these two unpredictable directories are ever cleanup targets.
            let _ = std::fs::remove_dir_all(&self.temp);
            let _ = std::fs::remove_dir_all(&self.cache);
        }
    }

    // SBPL strings are Scheme strings, not shell strings. Reject control bytes
    // and escape both metacharacters; paths never become profile expressions.
    fn quote(path: &Path) -> io::Result<String> {
        let text = path
            .to_str()
            .ok_or_else(|| failure("non-UTF-8 sandbox path"))?;
        if !path.is_absolute() || text.chars().any(char::is_control) {
            return Err(failure("invalid sandbox path"));
        }
        Ok(format!(
            "\"{}\"",
            text.replace('\\', "\\\\").replace('"', "\\\"")
        ))
    }

    /// The application bundle the executable runs from, if it runs from one.
    ///
    /// `X.app/Contents/MacOS/<executable>` gives `X.app`; anything else, such as
    /// a bare binary under `target/`, gives nothing.
    fn bundle_root(executable: &Path) -> Option<&Path> {
        let macos = executable.parent()?;
        let contents = macos.parent()?;
        let bundle = contents.parent()?;
        (macos.file_name()? == "MacOS"
            && contents.file_name()? == "Contents"
            && bundle.extension()? == "app")
            .then_some(bundle)
    }

    fn profile(temp: &Path, cache: &Path, executable: &Path) -> io::Result<CString> {
        let mut result = include_str!("doc_seatbelt.sb").to_owned();
        for directory in [temp, cache] {
            let path = quote(directory)?;
            result.push_str(&format!("\n(allow file-read* file-write* (subpath {path}))\n(allow file-read-metadata file-test-existence (path-ancestors {path}))\n"));
        }
        let exe = quote(executable)?;
        let parent = quote(
            executable
                .parent()
                .ok_or_else(|| failure("missing executable parent"))?,
        )?;
        result.push_str(&format!("\n(allow file-read-metadata file-test-existence (literal {exe}) (path-ancestors {exe}))\n(allow file-read-data (literal {exe}) (literal {parent}))\n"));
        // Read-only access to the helper's own application bundle.
        //
        // Inside `Sovatela.app`, CoreFoundation resolves the main bundle — its
        // directory and `Info.plist` — and Vision fails without it: the
        // notarized 1.10.0 draft refused every scan with "__objc2.missingError"
        // while the same source read them as a bare binary. Every check before
        // then, local and CI, ran the helper bare, so none could see it. The
        // bundle is the application's own signed code and resources; reading
        // it grants nothing the helper's user could not already see.
        if let Some(bundle) = bundle_root(executable) {
            let bundle = quote(bundle)?;
            result.push_str(&format!("\n(allow file-read* (subpath {bundle}))\n"));
        }
        CString::new(result).map_err(|_| failure("invalid sandbox profile"))
    }

    /// Keeps scratch alive for direct CLI invocations (QA tools). App invocations
    /// instead use the parent's guard, which also survives a child crash.
    pub struct Active {
        _owned: Option<Prepared>,
    }

    /// Must run once, on the helper's main thread, before parsing any input.
    pub fn enter() -> io::Result<Active> {
        let owned = if std::env::var_os(SUFFIX_ENV).is_none() {
            Some(Prepared::new()?)
        } else {
            None
        };
        let (suffix, expected_temp, expected_cache) = if let Some(p) = &owned {
            (p.suffix.clone(), p.temp.clone(), p.cache.clone())
        } else {
            let suffix =
                std::env::var(SUFFIX_ENV).map_err(|_| failure("missing scratch suffix"))?;
            let temp =
                std::env::var_os(TEMP_ENV).ok_or_else(|| failure("missing temporary directory"))?;
            let cache =
                std::env::var_os(CACHE_ENV).ok_or_else(|| failure("missing cache directory"))?;
            (suffix, PathBuf::from(temp), PathBuf::from(cache))
        };
        if !valid_suffix(&suffix) {
            return Err(failure("invalid scratch suffix"));
        }
        let suffix = CString::new(suffix).map_err(|_| failure("invalid scratch suffix"))?;
        if !unsafe { _set_user_dir_suffix(suffix.as_ptr()) } {
            return Err(failure("could not isolate Darwin scratch paths"));
        }
        let temp = verify_directory(&darwin_directory(libc::_CS_DARWIN_USER_TEMP_DIR)?)?;
        let cache = verify_directory(&darwin_directory(libc::_CS_DARWIN_USER_CACHE_DIR)?)?;
        if temp != expected_temp || cache != expected_cache {
            return Err(failure(
                "Darwin scratch paths differ from the parent's paths",
            ));
        }
        std::env::set_var("TMPDIR", &temp);
        std::env::set_var("HOME", &temp);
        std::env::set_var("CFFIXED_USER_HOME", &temp);
        std::env::set_current_dir(&temp)?;
        let executable = std::fs::canonicalize(std::env::current_exe()?)?;
        let policy = profile(&temp, &cache, &executable)?;
        // Do not retain arbitrary inherited file descriptors alongside the two
        // IPC pipes and stderr. This cannot revoke pre-existing Mach ports.
        close_inherited_files()?;
        let mut error = std::ptr::null_mut();
        let status = unsafe { sandbox_init(policy.as_ptr(), 0, &mut error) };
        let message = if error.is_null() {
            "could not install document sandbox".to_owned()
        } else {
            let message = unsafe { CStr::from_ptr(error) }
                .to_string_lossy()
                .into_owned();
            unsafe { sandbox_free_error(error) };
            message
        };
        if status != 0 {
            return Err(failure(&message));
        }
        Ok(Active { _owned: owned })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn paths_cannot_inject_profile_rules() {
            assert_eq!(
                quote(Path::new("/tmp/a\"b\\c")).unwrap(),
                "\"/tmp/a\\\"b\\\\c\""
            );
            assert!(quote(Path::new("relative")).is_err());
            assert!(quote(Path::new("/tmp/a\n(allow default)")).is_err());
        }

        #[test]
        fn the_bundle_is_found_only_for_an_app_executable() {
            assert_eq!(
                bundle_root(Path::new("/Applications/Sovatela.app/Contents/MacOS/scale")),
                Some(Path::new("/Applications/Sovatela.app"))
            );
            for bare in [
                "/Users/x/Scale/src-tauri/target/debug/scale",
                "/Applications/Sovatela.app/Contents/Resources/scale",
                "/tmp/Contents/MacOS/scale",
                "/scale",
            ] {
                assert_eq!(bundle_root(Path::new(bare)), None, "{bare}");
            }
        }

        #[test]
        fn a_bundled_helper_may_read_its_own_bundle_and_a_bare_one_gains_nothing() {
            let temp = Path::new("/private/var/folders/x/T/s");
            let cache = Path::new("/private/var/folders/x/C/s");
            let bundled = profile(
                temp,
                cache,
                Path::new("/Applications/Sovatela.app/Contents/MacOS/scale"),
            )
            .unwrap();
            assert!(bundled
                .to_str()
                .unwrap()
                .contains("(allow file-read* (subpath \"/Applications/Sovatela.app\"))"));
            let bare = profile(temp, cache, Path::new("/opt/scale/target/debug/scale")).unwrap();
            assert!(!bare
                .to_str()
                .unwrap()
                .contains("(allow file-read* (subpath \"/opt"));
        }

        #[test]
        fn suffix_cannot_escape_private_directory() {
            assert!(valid_suffix(&format!("{PREFIX}{}", "a".repeat(32))));
            for suffix in [
                "../outside",
                "",
                PREFIX,
                "com.anaubi.sovatela.doc-../../outside",
            ] {
                assert!(!valid_suffix(suffix));
            }
        }

        #[test]
        fn scratch_cleanup_does_not_follow_a_symlink() {
            let scratch = Prepared::new().unwrap();
            let other = Prepared::new().unwrap();
            let canary = other.temp.join("canary");
            std::fs::write(&canary, b"keep").unwrap();
            std::os::unix::fs::symlink(&other.temp, scratch.temp.join("outside")).unwrap();
            let paths = [scratch.temp.clone(), scratch.cache.clone()];
            drop(scratch);
            assert!(paths.iter().all(|p| !p.exists()));
            assert_eq!(std::fs::read(canary).unwrap(), b"keep");
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos::{enter, Prepared};

/// The Linux confinement as data. Compiled everywhere, so that what it
/// refuses can be tested on any machine; applied only on Linux.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) mod linux_policy {
    /// Landlock filesystem rights, by the version of its interface that
    /// introduced them (linux/landlock.h).
    pub const FS_V1: u64 = (1 << 13) - 1; // execute .. make_sym
    pub const FS_REFER: u64 = 1 << 13; // version 2
    pub const FS_TRUNCATE: u64 = 1 << 14; // version 3
    pub const FS_IOCTL_DEV: u64 = 1 << 15; // version 5
    pub const NET_BIND_TCP: u64 = 1 << 0; // version 4
    pub const NET_CONNECT_TCP: u64 = 1 << 1; // version 4
    pub const SCOPE_ABSTRACT_UNIX: u64 = 1 << 0; // version 6
    pub const SCOPE_SIGNAL: u64 = 1 << 1; // version 6

    /// `struct landlock_ruleset_attr`. Passed whole to every kernel: one
    /// that knows fewer fields accepts the larger struct as long as the
    /// fields it does not know are zero, which `ruleset` sees to.
    #[repr(C)]
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct RulesetAttr {
        pub handled_access_fs: u64,
        pub handled_access_net: u64,
        pub scoped: u64,
    }

    /// Everything this kernel's Landlock can refuse. No rule is added
    /// afterwards, so every right handled here is refused outright.
    pub fn ruleset(version: i64) -> RulesetAttr {
        let mut fs = FS_V1;
        if version >= 2 {
            fs |= FS_REFER;
        }
        if version >= 3 {
            fs |= FS_TRUNCATE;
        }
        if version >= 5 {
            fs |= FS_IOCTL_DEV;
        }
        RulesetAttr {
            handled_access_fs: fs,
            handled_access_net: if version >= 4 {
                NET_BIND_TCP | NET_CONNECT_TCP
            } else {
                0
            },
            scoped: if version >= 6 {
                SCOPE_ABSTRACT_UNIX | SCOPE_SIGNAL
            } else {
                0
            },
        }
    }

    /// `struct sock_filter`: one classic BPF instruction.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Insn {
        pub code: u16,
        pub jt: u8,
        pub jf: u8,
        pub k: u32,
    }

    pub const LD_W_ABS: u16 = 0x20; // BPF_LD | BPF_W | BPF_ABS
    pub const JEQ_K: u16 = 0x15; // BPF_JMP | BPF_JEQ | BPF_K
    pub const JGE_K: u16 = 0x35; // BPF_JMP | BPF_JGE | BPF_K
    pub const RET_K: u16 = 0x06; // BPF_RET | BPF_K
    pub const KILL_PROCESS: u32 = 0x8000_0000;
    pub const ERRNO_EPERM: u32 = 0x0005_0000 | 1;
    pub const ALLOW: u32 = 0x7fff_0000;
    /// Offsets into `struct seccomp_data`.
    pub const NR: u32 = 0;
    pub const ARCH: u32 = 4;
    /// Set in the number of every x32 system call on x86_64.
    pub const X32_BIT: u32 = 0x4000_0000;

    /// A processor's system-call numbers, as the filter needs them.
    #[derive(Debug, Clone, Copy)]
    pub struct Arch {
        pub audit: u32,
        pub socket: u32,
        pub io_uring_setup: u32,
    }
    // Each is used only where Sovatela is built for that processor (and by
    // the tests); the other would otherwise be dead code there.
    #[cfg_attr(not(target_arch = "x86_64"), allow(dead_code))]
    pub const X86_64: Arch = Arch {
        audit: 0xC000_003E,
        socket: 41,
        io_uring_setup: 425,
    };
    #[cfg_attr(not(target_arch = "aarch64"), allow(dead_code))]
    pub const AARCH64: Arch = Arch {
        audit: 0xC000_00B7,
        socket: 198,
        io_uring_setup: 425,
    };

    /// No new socket, by any route. A call from another processor's
    /// convention, or an x32 call, ends the process: those are numbered
    /// differently, so the checks below would not mean what they say.
    pub fn no_sockets(arch: Arch) -> Vec<Insn> {
        let i = |code, jt, jf, k| Insn { code, jt, jf, k };
        vec![
            i(LD_W_ABS, 0, 0, ARCH),
            i(JEQ_K, 1, 0, arch.audit),
            i(RET_K, 0, 0, KILL_PROCESS),
            i(LD_W_ABS, 0, 0, NR),
            i(JGE_K, 0, 1, X32_BIT),
            i(RET_K, 0, 0, KILL_PROCESS),
            i(JEQ_K, 2, 0, arch.socket),
            i(JEQ_K, 1, 0, arch.io_uring_setup),
            i(RET_K, 0, 0, ALLOW),
            i(RET_K, 0, 0, ERRNO_EPERM),
        ]
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Classic BPF, as much of it as `no_sockets` uses.
        fn run(program: &[Insn], nr: u32, arch: u32) -> u32 {
            let (mut pc, mut acc) = (0usize, 0u32);
            loop {
                let insn = program[pc];
                pc += 1;
                match insn.code {
                    LD_W_ABS => {
                        acc = match insn.k {
                            NR => nr,
                            ARCH => arch,
                            other => panic!("load from {other}"),
                        }
                    }
                    JEQ_K | JGE_K => {
                        let taken = if insn.code == JEQ_K {
                            acc == insn.k
                        } else {
                            acc >= insn.k
                        };
                        pc += usize::from(if taken { insn.jt } else { insn.jf });
                    }
                    RET_K => return insn.k,
                    other => panic!("instruction {other:#x}"),
                }
            }
        }

        #[test]
        fn the_filter_refuses_sockets_and_io_uring_and_nothing_else() {
            for arch in [X86_64, AARCH64] {
                let program = no_sockets(arch);
                assert!(program.len() < 4096);
                assert_eq!(run(&program, arch.socket, arch.audit), ERRNO_EPERM);
                assert_eq!(run(&program, arch.io_uring_setup, arch.audit), ERRNO_EPERM);
                // read, write, mmap, exit_group and the like are untouched.
                for nr in [0, 1, 9, 60, 63, 64, 222, 231, 94] {
                    if nr != arch.socket && nr != arch.io_uring_setup {
                        assert_eq!(run(&program, nr, arch.audit), ALLOW, "{nr}");
                    }
                }
                assert_eq!(run(&program, arch.socket, 0x4000_0003), KILL_PROCESS);
                assert_eq!(run(&program, X32_BIT | 41, arch.audit), KILL_PROCESS);
            }
        }

        #[test]
        fn every_right_the_kernel_knows_is_handled_and_no_unknown_one() {
            assert_eq!(
                ruleset(1),
                RulesetAttr {
                    handled_access_fs: 0x1fff,
                    ..Default::default()
                }
            );
            assert_eq!(ruleset(3).handled_access_fs, 0x7fff);
            assert_eq!(ruleset(3).handled_access_net, 0);
            assert_eq!(
                ruleset(4),
                RulesetAttr {
                    handled_access_fs: 0x7fff,
                    handled_access_net: 3,
                    scoped: 0
                }
            );
            assert_eq!(
                ruleset(6),
                RulesetAttr {
                    handled_access_fs: 0xffff,
                    handled_access_net: 3,
                    scoped: 3
                }
            );
            // A newer kernel than this code knows gets what this code knows.
            assert_eq!(ruleset(9), ruleset(6));
            assert_eq!(std::mem::size_of::<RulesetAttr>(), 24);
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::linux_policy as policy;
    use std::io;
    use std::process::Command;

    #[cfg(target_arch = "x86_64")]
    const ARCH: Option<policy::Arch> = Some(policy::X86_64);
    #[cfg(target_arch = "aarch64")]
    const ARCH: Option<policy::Arch> = Some(policy::AARCH64);
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    const ARCH: Option<policy::Arch> = None;

    const LANDLOCK_CREATE_RULESET_VERSION: u32 = 1;

    fn failure(message: String) -> io::Error {
        io::Error::other(message)
    }

    fn os_failure(what: &str) -> io::Error {
        failure(format!("{what} ({})", io::Error::last_os_error()))
    }

    /// The parent's side: none of the application's environment but what
    /// starting the binary needs. An AppImage finds its own libraries through
    /// `LD_LIBRARY_PATH`, so that one is kept. Besides, the languages a scan
    /// is read in (`ocr::tesseract`), worked out here from the locale and
    /// passed as Tesseract's names only.
    pub fn configure(command: &mut Command) {
        let kept: Vec<_> = ["PATH", "LD_LIBRARY_PATH"]
            .into_iter()
            .filter_map(|name| std::env::var_os(name).map(|value| (name, value)))
            .collect();
        command
            .env_clear()
            .envs(kept)
            .env(
                crate::ocr::tesseract::LANGUAGES_ENV,
                crate::ocr::tesseract::for_helper(),
            )
            .current_dir("/");
    }

    /// Nothing to clean up on Linux; held so the helper reads the same on
    /// every platform.
    pub struct Active;

    /// Must run on the helper's main thread before any other thread exists
    /// and before parsing any input. Landlock and the filter bind the calling
    /// thread and the threads it starts afterwards, not threads already
    /// running, so it refuses to run beside another thread.
    pub fn enter() -> io::Result<Active> {
        let threads = std::fs::read_dir("/proc/self/task")
            .map_err(|e| failure(format!("could not count threads ({e})")))?
            .count();
        if threads != 1 {
            return Err(failure(format!("{threads} threads are running, not one")));
        }
        confine()?;
        Ok(Active)
    }

    /// The confinement itself, for the calling thread and what it starts.
    pub(super) fn confine() -> io::Result<()> {
        let version = unsafe {
            libc::syscall(
                libc::SYS_landlock_create_ruleset,
                std::ptr::null::<policy::RulesetAttr>(),
                0usize,
                LANDLOCK_CREATE_RULESET_VERSION,
            )
        };
        if version < 1 {
            return Err(os_failure("this system does not offer Landlock"));
        }
        let arch =
            ARCH.ok_or_else(|| failure("no system-call filter for this processor".into()))?;

        // Only stdin, stdout and stderr stay open.
        if unsafe { libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) } != 0 {
            return Err(os_failure("could not close inherited descriptors"));
        }
        // A crash leaves no core file holding the document.
        let none = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        if unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) } != 0 {
            return Err(os_failure("could not refuse core files"));
        }
        let zero: libc::c_ulong = 0;
        if unsafe {
            libc::prctl(
                libc::PR_SET_NO_NEW_PRIVS,
                1 as libc::c_ulong,
                zero,
                zero,
                zero,
            )
        } != 0
        {
            return Err(os_failure("could not refuse new privileges"));
        }

        let attr = policy::ruleset(version);
        let ruleset = unsafe {
            libc::syscall(
                libc::SYS_landlock_create_ruleset,
                &attr as *const policy::RulesetAttr,
                std::mem::size_of::<policy::RulesetAttr>(),
                0u32,
            )
        };
        if ruleset < 0 {
            return Err(os_failure("could not create the Landlock ruleset"));
        }
        let ruleset = ruleset as libc::c_int;
        // For a PDF, where Tesseract is installed: let it be read and run, and
        // let it read its libraries and language data (`ocr::tesseract::rules`).
        // If any of that cannot be allowed, the ruleset is started again
        // without it, and a scan is then refused as on a system without
        // Tesseract rather than every PDF being refused.
        let mut tesseract = false;
        let ruleset = match crate::ocr::tesseract::ready() {
            Some(Ok(setup)) => {
                let rules = crate::ocr::tesseract::rules(setup, attr.handled_access_fs);
                match crate::engine_landlock::linux::add_rules(ruleset, &rules) {
                    Ok(()) => {
                        tesseract = true;
                        ruleset
                    }
                    Err(why) => {
                        eprintln!("Tesseract will not be used: {why}");
                        unsafe { libc::close(ruleset) };
                        let fresh = unsafe {
                            libc::syscall(
                                libc::SYS_landlock_create_ruleset,
                                &attr as *const policy::RulesetAttr,
                                std::mem::size_of::<policy::RulesetAttr>(),
                                0u32,
                            )
                        };
                        if fresh < 0 {
                            return Err(os_failure("could not create the Landlock ruleset"));
                        }
                        fresh as libc::c_int
                    }
                }
            }
            _ => ruleset,
        };
        let restricted = unsafe { libc::syscall(libc::SYS_landlock_restrict_self, ruleset, 0u32) };
        let restrict_error = io::Error::last_os_error();
        unsafe { libc::close(ruleset) };
        if restricted != 0 {
            return Err(failure(format!(
                "could not apply the Landlock ruleset ({restrict_error})"
            )));
        }
        if tesseract {
            crate::ocr::tesseract::grant();
        }

        let mut program: Vec<libc::sock_filter> = policy::no_sockets(arch)
            .into_iter()
            .map(|i| libc::sock_filter {
                code: i.code,
                jt: i.jt,
                jf: i.jf,
                k: i.k,
            })
            .collect();
        let filter = libc::sock_fprog {
            len: program.len() as libc::c_ushort,
            filter: program.as_mut_ptr(),
        };
        if unsafe {
            libc::prctl(
                libc::PR_SET_SECCOMP,
                libc::SECCOMP_MODE_FILTER as libc::c_ulong,
                &filter as *const libc::sock_fprog,
            )
        } != 0
        {
            return Err(os_failure("could not install the system-call filter"));
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_filter_numbers_are_this_systems() {
            let arch = ARCH.unwrap();
            assert_eq!(i64::from(arch.socket), libc::SYS_socket);
            assert_eq!(i64::from(arch.io_uring_setup), libc::SYS_io_uring_setup);
        }

        #[test]
        fn the_parent_passes_on_only_what_starting_needs() {
            let mut command = Command::new("true");
            configure(&mut command);
            let names: Vec<_> = command
                .get_envs()
                .filter(|(_, value)| value.is_some())
                .map(|(name, _)| name.to_string_lossy().into_owned())
                .collect();
            assert!(
                names.iter().all(|n| n == "PATH"
                    || n == "LD_LIBRARY_PATH"
                    || n == "SOVATELA_OCR_LANGUAGES"),
                "{names:?}"
            );
            assert_eq!(command.get_current_dir(), Some(std::path::Path::new("/")));
        }

        const PROBE: &str = "SOVATELA_TEST_LANDLOCK_PROBE";
        const NAME: &str =
            "doc_confinement::linux::tests::a_confined_helper_reaches_no_file_and_no_socket";

        /// Re-runs itself in a child, which confines its test thread and
        /// tries what a hostile document would want: read a file, list a
        /// folder, write one, open a socket of either kind.
        #[test]
        fn a_confined_helper_reaches_no_file_and_no_socket() {
            let scratch =
                std::env::temp_dir().join(format!("sovatela-landlock-{}", std::process::id()));
            if std::env::var_os(PROBE).is_some() {
                let target = std::path::PathBuf::from(std::env::var_os(PROBE).unwrap());
                if let Err(e) = confine() {
                    println!("PROBE failed {e}");
                    return;
                }
                let read = std::fs::read("/proc/self/status").is_ok()
                    || std::fs::read("/etc/passwd").is_ok();
                let list = std::fs::read_dir("/").is_ok();
                let write = std::fs::write(&target, b"x").is_ok();
                let udp = std::net::UdpSocket::bind("127.0.0.1:0").is_ok();
                let tcp = std::net::TcpListener::bind("127.0.0.1:0").is_ok();
                println!("PROBE read={read} list={list} write={write} udp={udp} tcp={tcp}");
                return;
            }
            let out = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
                .env(PROBE, &scratch)
                .output()
                .unwrap();
            let _ = std::fs::remove_file(&scratch);
            let text = String::from_utf8_lossy(&out.stdout);
            let line = text
                .lines()
                .find_map(|l| l.find("PROBE ").map(|at| &l[at..]))
                .unwrap_or_else(|| panic!("no probe line: {text}"));
            assert_eq!(
                line,
                "PROBE read=false list=false write=false udp=false tcp=false"
            );
        }

        const OCR_PROBE: &str = "SOVATELA_TEST_TESSERACT_PROBE";
        const OCR_NAME: &str =
            "doc_confinement::linux::tests::a_confined_helper_runs_tesseract_and_still_reaches_nothing_else";

        /// Where Tesseract is installed: a child confined as a PDF helper is
        /// can start it and have a page read, and still cannot read a file,
        /// list a folder or write one. Says so and passes where it is not.
        #[test]
        fn a_confined_helper_runs_tesseract_and_still_reaches_nothing_else() {
            if !std::path::Path::new(crate::ocr::tesseract::PROGRAM).is_file() {
                eprintln!("Tesseract is not installed here; nothing to probe");
                return;
            }
            let scratch =
                std::env::temp_dir().join(format!("sovatela-tesseract-{}", std::process::id()));
            if std::env::var_os(OCR_PROBE).is_some() {
                let target = std::path::PathBuf::from(std::env::var_os(OCR_PROBE).unwrap());
                crate::ocr::tesseract::offer();
                if let Err(e) = confine() {
                    println!("PROBE failed {e}");
                    return;
                }
                let granted = crate::ocr::tesseract::granted();
                // A white page: nothing to read, but Tesseract must start,
                // load its libraries and its language data, and answer.
                let page = crate::ocr::read_pixels(600, 800, vec![255; 600 * 800 * 3]);
                let ran = match &page {
                    Ok(_) => "true".to_string(),
                    Err(why) => format!("false ({why})"),
                };
                let read = std::fs::read("/etc/passwd").is_ok();
                let list = std::fs::read_dir("/home").is_ok();
                let write = std::fs::write(&target, b"x").is_ok();
                println!("PROBE granted={granted} ran={ran} read={read} list={list} write={write}");
                return;
            }
            let out = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", OCR_NAME, "--nocapture", "--test-threads=1"])
                .env(OCR_PROBE, &scratch)
                .env(crate::ocr::tesseract::LANGUAGES_ENV, "eng")
                .output()
                .unwrap();
            let _ = std::fs::remove_file(&scratch);
            let text = String::from_utf8_lossy(&out.stdout);
            let line = text
                .lines()
                .find_map(|l| l.find("PROBE ").map(|at| &l[at..]))
                .unwrap_or_else(|| panic!("no probe line: {text}"));
            assert_eq!(
                line,
                "PROBE granted=true ran=true read=false list=false write=false"
            );
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::{configure, enter};
