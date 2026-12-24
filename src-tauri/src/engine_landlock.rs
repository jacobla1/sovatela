//! The built-in engine's sandbox on Linux.
//!
//! On macOS the engine runs under `sandbox-exec` with a profile written for
//! each start (`local_engine::sandbox_profile`). Linux has no such wrapper, and
//! llama.cpp's server is not this project's code, so it cannot confine itself
//! the way the document helper does (`doc_confinement`). Instead Sovatela
//! builds the confinement before starting it, and the process applies it
//! between the fork and the exec, so the engine never runs a moment without
//! it:
//!
//! - **Landlock**, every filesystem right the kernel knows handled, and only
//!   these granted: read and run the engine's folder and the system's library
//!   folders; read the one model file, its picture reader, the key, and a few
//!   system files the loader and the CPU code read; read and write one scratch
//!   folder. TCP: bind the one port, connect nowhere.
//! - **A system-call filter**: a socket may be TCP over IPv4, or a netlink
//!   route socket (an interface lookup, which cannot send anything out), and
//!   nothing else, so UDP and raw sockets are refused, which Landlock does not
//!   cover; a send that would open a connection by TCP Fast Open is refused,
//!   since it does not pass through `connect`; io_uring is refused.
//! - `no_new_privs`, and every inherited descriptor closed at the exec.
//!
//! Landlock controls TCP only from kernel 6.7 (its interface version 4). On an
//! older kernel the engine is not offered at all, rather than run with the
//! network open.

// Compiled everywhere so the rules and the filter are tested on every machine;
// used only on Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use crate::doc_confinement::linux_policy::{self as policy, Insn};
use crate::local_engine::EnginePlan;
use std::path::{Path, PathBuf};

/// Landlock's filesystem rights, one by one (linux/landlock.h).
pub const EXECUTE: u64 = 1 << 0;
pub const WRITE_FILE: u64 = 1 << 1;
pub const READ_FILE: u64 = 1 << 2;
pub const READ_DIR: u64 = 1 << 3;
pub const REMOVE_DIR: u64 = 1 << 4;
pub const REMOVE_FILE: u64 = 1 << 5;
pub const MAKE_DIR: u64 = 1 << 7;
pub const MAKE_REG: u64 = 1 << 8;
/// The rights that make sense on a file rather than a folder. A rule for a
/// file that names any other right is refused by the kernel.
pub const FILE_RIGHTS: u64 =
    EXECUTE | WRITE_FILE | READ_FILE | policy::FS_TRUNCATE | policy::FS_IOCTL_DEV;

/// The interface version that controls TCP.
pub const NEEDED_VERSION: i64 = 4;

/// One thing the engine may reach, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub path: PathBuf,
    pub access: u64,
    /// A rule may name a path that does not exist on every system, such as
    /// `/lib64`; those are skipped. The plan's own files must exist.
    pub optional: bool,
}

/// The system folders the engine's program and its libraries load from.
pub(crate) const SYSTEM_CODE: &[&str] =
    &["/usr/lib", "/usr/lib64", "/lib", "/lib64", "/usr/libexec"];
/// System folders and files read, never run.
const SYSTEM_READ: &[&str] = &[
    "/sys/devices/system/cpu",
    "/sys/devices/system/node",
    "/usr/share/zoneinfo",
];
const SYSTEM_READ_FILES: &[&str] = &[
    "/etc/ld.so.cache",
    "/etc/ld.so.preload",
    "/etc/localtime",
    "/etc/ssl/openssl.cnf",
    "/usr/lib/ssl/openssl.cnf",
    "/proc/cpuinfo",
    "/proc/meminfo",
    "/dev/urandom",
];

/// Everything one start of the engine may reach, for a kernel whose Landlock
/// handles `handled` filesystem rights.
pub fn rules(plan: &EnginePlan, handled: u64) -> Result<Vec<Rule>, String> {
    let engine_dir = plan
        .engine
        .parent()
        .ok_or_else(|| "the engine has no folder".to_string())?;
    let mut rules = vec![Rule {
        path: engine_dir.to_path_buf(),
        access: READ_FILE | READ_DIR | EXECUTE,
        optional: false,
    }];
    let file = |path: &Path, access: u64| Rule {
        path: path.to_path_buf(),
        access,
        optional: false,
    };
    rules.push(file(&plan.model, READ_FILE));
    if let Some(projector) = &plan.projector {
        rules.push(file(projector, READ_FILE));
    }
    rules.push(file(&plan.key_file, READ_FILE));
    rules.push(Rule {
        path: plan.scratch.clone(),
        access: READ_FILE
            | READ_DIR
            | WRITE_FILE
            | REMOVE_DIR
            | REMOVE_FILE
            | MAKE_DIR
            | MAKE_REG
            | policy::FS_REFER
            | policy::FS_TRUNCATE,
        optional: false,
    });
    for dir in SYSTEM_CODE {
        rules.push(Rule {
            path: dir.into(),
            access: READ_FILE | READ_DIR | EXECUTE,
            optional: true,
        });
    }
    for dir in SYSTEM_READ {
        rules.push(Rule {
            path: dir.into(),
            access: READ_FILE | READ_DIR,
            optional: true,
        });
    }
    for path in SYSTEM_READ_FILES {
        rules.push(Rule {
            path: path.into(),
            access: READ_FILE,
            optional: true,
        });
    }
    rules.push(Rule {
        path: "/dev/null".into(),
        access: READ_FILE | WRITE_FILE,
        optional: true,
    });
    // A right the kernel does not handle cannot be granted.
    for rule in &mut rules {
        rule.access &= handled;
    }
    Ok(rules)
}

/// A processor's system-call numbers, as the engine's filter needs them.
#[derive(Debug, Clone, Copy)]
pub struct EngineArch {
    pub audit: u32,
    pub socket: u32,
    pub sendto: u32,
    pub sendmsg: u32,
    pub sendmmsg: u32,
    pub io_uring_setup: u32,
}

pub const X86_64: EngineArch = EngineArch {
    audit: 0xC000_003E,
    socket: 41,
    sendto: 44,
    sendmsg: 46,
    sendmmsg: 307,
    io_uring_setup: 425,
};
pub const AARCH64: EngineArch = EngineArch {
    audit: 0xC000_00B7,
    socket: 198,
    sendto: 206,
    sendmsg: 211,
    sendmmsg: 269,
    io_uring_setup: 425,
};

pub const AF_INET: u32 = 2;
pub const AF_NETLINK: u32 = 16;
pub const SOCK_STREAM: u32 = 1;
pub const NETLINK_ROUTE: u32 = 0;
pub const MSG_FASTOPEN: u32 = 0x2000_0000;
const ALU_AND_K: u16 = 0x54; // BPF_ALU | BPF_AND | BPF_K
pub const JSET_K: u16 = 0x45; // BPF_JMP | BPF_JSET | BPF_K

/// Where a system call's argument `i` is in `struct seccomp_data` (its low
/// half, on these little-endian processors).
pub const fn arg(i: u32) -> u32 {
    16 + 8 * i
}

/// One instruction, with its jumps by name; `""` is the next instruction.
struct Op {
    label: &'static str,
    code: u16,
    k: u32,
    jt: &'static str,
    jf: &'static str,
}

fn assemble(ops: &[Op]) -> Vec<Insn> {
    let at = |name: &str| {
        ops.iter()
            .position(|o| o.label == name)
            .unwrap_or_else(|| panic!("no label {name}"))
    };
    ops.iter()
        .enumerate()
        .map(|(pc, op)| {
            let offset = |name: &str| {
                if name.is_empty() {
                    0
                } else {
                    u8::try_from(at(name) - (pc + 1)).expect("jump too far")
                }
            };
            Insn {
                code: op.code,
                jt: offset(op.jt),
                jf: offset(op.jf),
                k: op.k,
            }
        })
        .collect()
}

/// The engine's system-call filter.
pub fn filter(arch: EngineArch) -> Vec<Insn> {
    use policy::{
        ALLOW, ARCH, ERRNO_EPERM, JEQ_K, JGE_K, KILL_PROCESS, LD_W_ABS, NR, RET_K, X32_BIT,
    };
    let op = |label, code, k, jt, jf| Op {
        label,
        code,
        k,
        jt,
        jf,
    };
    assemble(&[
        op("", LD_W_ABS, ARCH, "", ""),
        op("", JEQ_K, arch.audit, "native", "kill"),
        op("native", LD_W_ABS, NR, "", ""),
        op("", JGE_K, X32_BIT, "kill", ""),
        op("", JEQ_K, arch.io_uring_setup, "deny", ""),
        op("", JEQ_K, arch.socket, "socket", ""),
        op("", JEQ_K, arch.sendto, "flags3", ""),
        op("", JEQ_K, arch.sendmmsg, "flags3", ""),
        op("", JEQ_K, arch.sendmsg, "flags2", ""),
        op("", RET_K, ALLOW, "", ""),
        // socket(domain, type, protocol)
        op("socket", LD_W_ABS, arg(0), "", ""),
        op("", JEQ_K, AF_INET, "", "netlink"),
        op("", LD_W_ABS, arg(1), "", ""),
        // The type without SOCK_NONBLOCK and SOCK_CLOEXEC.
        op("", ALU_AND_K, 0xf, "", ""),
        op("", JEQ_K, SOCK_STREAM, "allow", "deny"),
        op("netlink", JEQ_K, AF_NETLINK, "", "deny"),
        op("", LD_W_ABS, arg(2), "", ""),
        op("", JEQ_K, NETLINK_ROUTE, "allow", "deny"),
        // sendto(.., flags, ..) and sendmmsg(.., flags)
        op("flags3", LD_W_ABS, arg(3), "", ""),
        op("", JSET_K, MSG_FASTOPEN, "deny", "allow"),
        // sendmsg(fd, msg, flags)
        op("flags2", LD_W_ABS, arg(2), "", ""),
        op("", JSET_K, MSG_FASTOPEN, "deny", "allow"),
        op("allow", RET_K, ALLOW, "", ""),
        op("deny", RET_K, ERRNO_EPERM, "", ""),
        op("kill", RET_K, KILL_PROCESS, "", ""),
    ])
}

#[cfg(target_os = "linux")]
pub use linux::{command, version};

#[cfg(target_os = "linux")]
pub(crate) mod linux {
    use super::*;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    #[cfg(target_arch = "x86_64")]
    const ARCH: Option<EngineArch> = Some(X86_64);
    #[cfg(target_arch = "aarch64")]
    const ARCH: Option<EngineArch> = Some(AARCH64);
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    const ARCH: Option<EngineArch> = None;

    const RULE_PATH_BENEATH: libc::c_int = 1;
    const RULE_NET_PORT: libc::c_int = 2;
    const CLOSE_RANGE_CLOEXEC: libc::c_uint = 1 << 2;

    /// `struct landlock_path_beneath_attr`, which is packed.
    #[repr(C, packed)]
    struct PathBeneath {
        allowed_access: u64,
        parent_fd: i32,
    }

    /// `struct landlock_net_port_attr`.
    #[repr(C)]
    struct NetPort {
        allowed_access: u64,
        port: u64,
    }

    /// The version of Landlock's interface this kernel offers; 0 without it.
    pub fn version() -> i64 {
        // SAFETY: the documented way to ask: no attribute, size 0, the
        // version flag.
        let v = unsafe {
            libc::syscall(
                libc::SYS_landlock_create_ruleset,
                std::ptr::null::<policy::RulesetAttr>(),
                0usize,
                1u32,
            )
        };
        v.max(0)
    }

    fn os(what: &str) -> String {
        format!("{what} ({})", std::io::Error::last_os_error())
    }

    /// Closes a descriptor when dropped.
    struct Fd(libc::c_int);
    impl Drop for Fd {
        fn drop(&mut self) {
            // SAFETY: a descriptor this code opened and owns.
            unsafe { libc::close(self.0) };
        }
    }

    /// Allow each rule in a Landlock ruleset. A path a rule may lack on some
    /// systems is skipped; any other that cannot be opened is an error.
    pub(crate) fn add_rules(ruleset: libc::c_int, rules: &[Rule]) -> Result<(), String> {
        for rule in rules {
            let path = std::ffi::CString::new(rule.path.as_os_str().as_bytes())
                .map_err(|_| format!("{} is not a usable path", rule.path.display()))?;
            // SAFETY: a NUL-terminated path; O_PATH opens nothing for reading.
            let fd = unsafe { libc::open(path.as_ptr(), libc::O_PATH | libc::O_CLOEXEC) };
            if fd < 0 {
                if rule.optional {
                    continue;
                }
                return Err(os(&format!("could not open {}", rule.path.display())));
            }
            let parent = Fd(fd);
            // A rule for a file may hold only a file's rights.
            let is_dir = std::fs::metadata(&rule.path)
                .map(|m| m.is_dir())
                .unwrap_or(false);
            let access = if is_dir {
                rule.access
            } else {
                rule.access & FILE_RIGHTS
            };
            if access == 0 {
                continue;
            }
            let attr = PathBeneath {
                allowed_access: access,
                parent_fd: parent.0,
            };
            // SAFETY: a valid ruleset and attribute.
            let added = unsafe {
                libc::syscall(
                    libc::SYS_landlock_add_rule,
                    ruleset,
                    RULE_PATH_BENEATH,
                    &attr as *const PathBeneath,
                    0u32,
                )
            };
            if added != 0 {
                return Err(os(&format!("could not allow {}", rule.path.display())));
            }
        }
        Ok(())
    }

    fn ruleset(plan: &EnginePlan, version: i64) -> Result<Fd, String> {
        let attr = policy::ruleset(version);
        // SAFETY: a valid attribute of the size given.
        let fd = unsafe {
            libc::syscall(
                libc::SYS_landlock_create_ruleset,
                &attr as *const policy::RulesetAttr,
                std::mem::size_of::<policy::RulesetAttr>(),
                0u32,
            )
        };
        if fd < 0 {
            return Err(os("could not create the engine's Landlock ruleset"));
        }
        let ruleset = Fd(fd as libc::c_int);
        add_rules(ruleset.0, &rules(plan, attr.handled_access_fs)?)?;
        let port = NetPort {
            allowed_access: policy::NET_BIND_TCP,
            port: u64::from(plan.port),
        };
        // SAFETY: a valid ruleset and attribute.
        let added = unsafe {
            libc::syscall(
                libc::SYS_landlock_add_rule,
                ruleset.0,
                RULE_NET_PORT,
                &port as *const NetPort,
                0u32,
            )
        };
        if added != 0 {
            return Err(os("could not allow the engine's port"));
        }
        Ok(ruleset)
    }

    /// The engine, ready to be started confined. Its arguments, folder and
    /// environment are the caller's to add.
    pub fn command(plan: &EnginePlan) -> Result<Command, String> {
        let version = version();
        if version < NEEDED_VERSION {
            return Err(crate::local_engine::NOT_SUPPORTED.into());
        }
        let arch = ARCH.ok_or_else(|| crate::local_engine::NOT_SUPPORTED.to_string())?;
        let ruleset = ruleset(plan, version)?;
        let mut program: Vec<libc::sock_filter> = filter(arch)
            .into_iter()
            .map(|i| libc::sock_filter {
                code: i.code,
                jt: i.jt,
                jf: i.jf,
                k: i.k,
            })
            .collect();
        let mut command = Command::new(&plan.engine);
        // SAFETY: runs in the child between fork and exec, so it may only
        // make system calls: it allocates nothing, and touches only the
        // ruleset descriptor and the filter, both made above.
        unsafe {
            command.pre_exec(move || {
                // Use the whole `Fd`, so the closure owns it. Naming only
                // `ruleset.0` would capture a copy of the number (closures
                // capture fields since the 2021 edition), the `Fd` would close
                // the ruleset when `command` returned, and the child would
                // hand Landlock whatever reused the number: CI found it as
                // EBADFD, with a pipe of `output()` in its place.
                let ruleset: &Fd = &ruleset;
                let fail = || Err(std::io::Error::last_os_error());
                if libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, CLOSE_RANGE_CLOEXEC) != 0 {
                    return fail();
                }
                let zero: libc::c_ulong = 0;
                if libc::prctl(
                    libc::PR_SET_NO_NEW_PRIVS,
                    1 as libc::c_ulong,
                    zero,
                    zero,
                    zero,
                ) != 0
                {
                    return fail();
                }
                if libc::syscall(libc::SYS_landlock_restrict_self, ruleset.0, 0u32) != 0 {
                    return fail();
                }
                let fprog = libc::sock_fprog {
                    len: program.len() as libc::c_ushort,
                    filter: program.as_mut_ptr(),
                };
                if libc::prctl(
                    libc::PR_SET_SECCOMP,
                    libc::SECCOMP_MODE_FILTER as libc::c_ulong,
                    &fprog as *const libc::sock_fprog,
                ) != 0
                {
                    return fail();
                }
                Ok(())
            });
        }
        Ok(command)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_filter_numbers_are_this_systems() {
            let a = ARCH.unwrap();
            for (ours, theirs) in [
                (a.socket, libc::SYS_socket),
                (a.sendto, libc::SYS_sendto),
                (a.sendmsg, libc::SYS_sendmsg),
                (a.sendmmsg, libc::SYS_sendmmsg),
                (a.io_uring_setup, libc::SYS_io_uring_setup),
            ] {
                assert_eq!(i64::from(ours), theirs);
            }
            assert_eq!(MSG_FASTOPEN as i32, libc::MSG_FASTOPEN);
            assert_eq!(AF_INET as i32, libc::AF_INET);
            assert_eq!(AF_NETLINK as i32, libc::AF_NETLINK);
        }

        const PROBE: &str = "SOVATELA_TEST_ENGINE_PROBE";
        const NAME: &str =
            "engine_landlock::linux::tests::a_confined_engine_reaches_its_port_and_nothing_else";

        /// Starts this test binary as the "engine", confined as the engine
        /// would be, and has it try what an engine must and must not do.
        #[test]
        fn a_confined_engine_reaches_its_port_and_nothing_else() {
            if let Some(scratch) = std::env::var_os(PROBE) {
                let scratch = PathBuf::from(scratch);
                let port: u16 = std::env::var("SOVATELA_TEST_ENGINE_PORT")
                    .unwrap()
                    .parse()
                    .unwrap();
                let outside: u16 = std::env::var("SOVATELA_TEST_ENGINE_OUTSIDE")
                    .unwrap()
                    .parse()
                    .unwrap();
                let results = [
                    (
                        "own_port",
                        std::net::TcpListener::bind(("127.0.0.1", port)).is_ok(),
                    ),
                    (
                        "other_port",
                        std::net::TcpListener::bind("127.0.0.1:0").is_ok(),
                    ),
                    (
                        "connect",
                        std::net::TcpStream::connect(("127.0.0.1", outside)).is_ok(),
                    ),
                    ("udp", std::net::UdpSocket::bind("127.0.0.1:0").is_ok()),
                    (
                        "scratch",
                        std::fs::write(scratch.join("probe"), b"x").is_ok(),
                    ),
                    (
                        "home",
                        std::fs::read_dir("/home").is_ok() || std::fs::read("/etc/passwd").is_ok(),
                    ),
                    (
                        "tmp",
                        std::fs::write("/tmp/sovatela-engine-probe", b"x").is_ok(),
                    ),
                ];
                let line: Vec<String> = results.iter().map(|(n, ok)| format!("{n}={ok}")).collect();
                println!("PROBE {}", line.join(" "));
                return;
            }
            if version() < NEEDED_VERSION {
                eprintln!(
                    "this kernel's Landlock cannot control TCP; the engine is not offered here"
                );
                return;
            }
            let base =
                std::env::temp_dir().join(format!("sovatela-engine-test-{}", std::process::id()));
            let scratch = base.join("scratch");
            std::fs::create_dir_all(&scratch).unwrap();
            let scratch = std::fs::canonicalize(&scratch).unwrap();
            let model = scratch.join("model.gguf");
            std::fs::write(&model, b"x").unwrap();
            let key_file = scratch.join("engine.key");
            std::fs::write(&key_file, b"k").unwrap();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let outside = listener.local_addr().unwrap().port();
            let port = std::net::TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            let plan = EnginePlan {
                engine: std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap(),
                model,
                projector: None,
                scratch: scratch.clone(),
                key_file,
                port,
                alias: "probe".into(),
            };
            let out = command(&plan)
                .unwrap()
                .args(["--exact", NAME, "--nocapture", "--test-threads=1"])
                .env_clear()
                .env(PROBE, &scratch)
                .env("SOVATELA_TEST_ENGINE_PORT", port.to_string())
                .env("SOVATELA_TEST_ENGINE_OUTSIDE", outside.to_string())
                .output()
                .unwrap();
            let _ = std::fs::remove_dir_all(&base);
            let _ = std::fs::remove_file("/tmp/sovatela-engine-probe");
            let text = String::from_utf8_lossy(&out.stdout);
            let line = text
                .lines()
                .find_map(|l| l.find("PROBE ").map(|at| &l[at..]))
                .unwrap_or_else(|| {
                    panic!(
                        "no probe line: {text} {}",
                        String::from_utf8_lossy(&out.stderr)
                    )
                });
            assert_eq!(
                line,
                "PROBE own_port=true other_port=false connect=false udp=false scratch=true home=false tmp=false"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use policy::{ALLOW, ARCH, ERRNO_EPERM, JEQ_K, JGE_K, KILL_PROCESS, LD_W_ABS, NR, RET_K};

    /// Classic BPF, as much of it as `filter` uses.
    fn run(program: &[Insn], arch: u32, nr: u32, args: [u32; 4]) -> u32 {
        let (mut pc, mut acc) = (0usize, 0u32);
        loop {
            let insn = program[pc];
            pc += 1;
            match insn.code {
                LD_W_ABS => {
                    acc = match insn.k {
                        NR => nr,
                        ARCH => arch,
                        k if k >= 16 && (k - 16) % 8 == 0 => args[((k - 16) / 8) as usize],
                        other => panic!("load from {other}"),
                    }
                }
                ALU_AND_K => acc &= insn.k,
                JEQ_K | JGE_K | JSET_K => {
                    let taken = match insn.code {
                        JEQ_K => acc == insn.k,
                        JGE_K => acc >= insn.k,
                        _ => acc & insn.k != 0,
                    };
                    pc += usize::from(if taken { insn.jt } else { insn.jf });
                }
                RET_K => return insn.k,
                other => panic!("instruction {other:#x}"),
            }
        }
    }

    #[test]
    fn the_engine_may_have_tcp_and_an_interface_lookup_and_no_other_socket() {
        for a in [X86_64, AARCH64] {
            let p = filter(a);
            let socket =
                |domain, kind, protocol| run(&p, a.audit, a.socket, [domain, kind, protocol, 0]);
            assert_eq!(socket(AF_INET, SOCK_STREAM, 0), ALLOW);
            // SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK
            assert_eq!(socket(AF_INET, SOCK_STREAM | 0o2000000 | 0o4000, 0), ALLOW);
            assert_eq!(socket(AF_INET, 2, 0), ERRNO_EPERM, "UDP");
            assert_eq!(socket(AF_INET, 3, 1), ERRNO_EPERM, "raw");
            assert_eq!(socket(10, SOCK_STREAM, 0), ERRNO_EPERM, "IPv6");
            assert_eq!(socket(1, SOCK_STREAM, 0), ERRNO_EPERM, "Unix");
            assert_eq!(socket(AF_NETLINK, 3, NETLINK_ROUTE), ALLOW);
            assert_eq!(socket(AF_NETLINK, 3, 9), ERRNO_EPERM, "audit netlink");
            assert_eq!(socket(17, 3, 0), ERRNO_EPERM, "packet");
        }
    }

    #[test]
    fn a_send_may_not_open_a_connection_and_io_uring_is_refused() {
        for a in [X86_64, AARCH64] {
            let p = filter(a);
            for nr in [a.sendto, a.sendmmsg] {
                assert_eq!(run(&p, a.audit, nr, [3, 0, 0, 0]), ALLOW);
                assert_eq!(run(&p, a.audit, nr, [3, 0, 0, MSG_FASTOPEN]), ERRNO_EPERM);
                assert_eq!(
                    run(&p, a.audit, nr, [3, 0, 0, MSG_FASTOPEN | 0x40]),
                    ERRNO_EPERM
                );
            }
            assert_eq!(run(&p, a.audit, a.sendmsg, [3, 0, 0x40, 0]), ALLOW);
            assert_eq!(
                run(&p, a.audit, a.sendmsg, [3, 0, MSG_FASTOPEN, 0]),
                ERRNO_EPERM
            );
            assert_eq!(run(&p, a.audit, a.io_uring_setup, [0; 4]), ERRNO_EPERM);
            for nr in [0, 1, 9, 60, 63, 64, 231] {
                if ![a.socket, a.sendto, a.sendmsg, a.sendmmsg, a.io_uring_setup].contains(&nr) {
                    assert_eq!(run(&p, a.audit, nr, [0; 4]), ALLOW, "{nr}");
                }
            }
            assert_eq!(
                run(&p, 0x4000_0003, a.socket, [AF_INET, 1, 0, 0]),
                KILL_PROCESS
            );
            assert_eq!(run(&p, a.audit, policy::X32_BIT | 41, [0; 4]), KILL_PROCESS);
        }
    }

    fn plan() -> EnginePlan {
        EnginePlan {
            engine: "/home/u/.local/share/sovatela/engine/llama-b13604/llama-server".into(),
            model: "/media/u/models/ministral.gguf".into(),
            projector: Some("/media/u/models/ministral-mmproj.gguf".into()),
            scratch: "/home/u/.local/share/sovatela/engine/scratch".into(),
            key_file: "/home/u/.local/share/sovatela/engine/scratch/engine.key".into(),
            port: 41234,
            alias: "m".into(),
        }
    }

    #[test]
    fn the_engine_may_run_only_its_own_folder_and_the_system_libraries() {
        let all = policy::ruleset(6).handled_access_fs;
        let rules = rules(&plan(), all).unwrap();
        let may_run: Vec<_> = rules
            .iter()
            .filter(|r| r.access & EXECUTE != 0)
            .map(|r| r.path.to_str().unwrap())
            .collect();
        assert_eq!(
            may_run,
            [
                "/home/u/.local/share/sovatela/engine/llama-b13604",
                "/usr/lib",
                "/usr/lib64",
                "/lib",
                "/lib64",
                "/usr/libexec"
            ]
        );
        let may_write: Vec<_> = rules
            .iter()
            .filter(|r| r.access & (WRITE_FILE | MAKE_REG | MAKE_DIR | REMOVE_FILE) != 0)
            .map(|r| r.path.to_str().unwrap())
            .collect();
        assert_eq!(
            may_write,
            ["/home/u/.local/share/sovatela/engine/scratch", "/dev/null"]
        );
        // The user's files: only the model and its reader, read only.
        let home: Vec<_> = rules
            .iter()
            .filter(|r| r.path.starts_with("/home") || r.path.starts_with("/media"))
            .map(|r| (r.path.to_str().unwrap(), r.access))
            .collect();
        assert!(home.contains(&("/media/u/models/ministral.gguf", READ_FILE)));
        assert!(home.contains(&("/media/u/models/ministral-mmproj.gguf", READ_FILE)));
        assert!(!rules.iter().any(|r| r.path == Path::new("/")
            || r.path == Path::new("/home")
            || r.path == Path::new("/etc")
            || r.path == Path::new("/tmp")
            || r.path == Path::new("/proc")));
        // Only the plan's own paths are required to exist.
        assert!(rules
            .iter()
            .filter(|r| !r.optional)
            .all(|r| r.path.starts_with("/home") || r.path.starts_with("/media")));
    }

    #[test]
    fn a_right_the_kernel_does_not_handle_is_not_granted() {
        let v1 = policy::ruleset(1).handled_access_fs;
        for rule in rules(&plan(), v1).unwrap() {
            assert_eq!(rule.access & !v1, 0, "{rule:?}");
        }
    }
}
