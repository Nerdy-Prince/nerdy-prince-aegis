//! Process discovery and *family* grouping, for application-scoped tunneling.
//!
//! A single app rarely is a single process: a browser, an Electron app or an IDE spawns
//! helpers, GPU/render workers, crash handlers and updaters. Tunneling "the app" therefore
//! means tunneling its whole **family**: the root process plus every descendant, merged with
//! any process that shares the same install directory.
//!
//! Linux is read directly from `/proc` (no external tools). Other platforms return an empty
//! list and the UI says so honestly — we never fake process data.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// One running process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    /// Process id.
    pub pid: u32,
    /// Parent process id.
    pub ppid: u32,
    /// Short command name (`/proc/<pid>/comm`).
    pub comm: String,
    /// Absolute executable path, if readable.
    pub exe: Option<String>,
    /// Full command line.
    pub cmdline: String,
    /// Resident memory in kilobytes.
    pub rss_kb: u64,
    /// Owning user id.
    pub uid: u32,
}

impl Process {
    /// The best display name we can derive: comm, else the exe file name.
    fn name(&self) -> String {
        if !self.comm.is_empty() {
            return self.comm.clone();
        }
        self.exe
            .as_deref()
            .and_then(|path| Path::new(path).file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("pid {}", self.pid))
    }

    /// The directory an executable lives in, used to merge an app into one family.
    fn install_dir(&self) -> Option<String> {
        let exe = self.exe.as_deref()?;
        let parent = Path::new(exe).parent()?;
        Some(parent.to_string_lossy().into_owned())
    }
}

/// A group of processes that belong to one application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// Stable identifier (the merged install directory or the root name).
    pub id: String,
    /// Human name shown in the UI.
    pub name: String,
    /// Executable used to relaunch the family (the root member's exe).
    pub launch_exe: Option<String>,
    /// Total resident memory in kilobytes.
    pub total_rss_kb: u64,
    /// Distinct executables in the family.
    pub exes: Vec<String>,
    /// Members, sorted by memory (largest first).
    pub members: Vec<Process>,
}

impl Family {
    /// Number of processes in the family.
    pub fn count(&self) -> usize {
        self.members.len()
    }

    /// Total resident memory in megabytes.
    pub fn total_mb(&self) -> u64 {
        self.total_rss_kb / 1024
    }
}

/// Whether process scanning is implemented on this host.
pub const fn supported() -> bool {
    cfg!(target_os = "linux")
}

/// Why scanning is unavailable, for the UI.
pub fn supported_note() -> &'static str {
    if supported() {
        "Read live from /proc — real processes, real memory, no guessing."
    } else {
        "Full process discovery is implemented on Linux; on this OS Aegis can still launch an app with a proxy, but it cannot enumerate families yet."
    }
}

/// Scan all readable processes on the host.
pub fn scan() -> Vec<Process> {
    if !supported() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return out;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if let Some(process) = read_process(pid) {
            out.push(process);
        }
    }
    out
}

/// Scan the host and group the result into application families in one call.
pub fn scan_families() -> Vec<Family> {
    families(&scan())
}

pub(crate) fn read_process(pid: u32) -> Option<Process> {
    let base = format!("/proc/{pid}");
    let stat = std::fs::read_to_string(format!("{base}/stat")).ok()?;
    let (comm, state_ppid) = parse_stat(&stat)?;
    let ppid = state_ppid;

    let uid = std::fs::read_to_string(format!("{base}/status"))
        .ok()
        .and_then(|status| parse_uid(&status))
        .unwrap_or(0);
    let exe = std::fs::read_link(format!("{base}/exe"))
        .ok()
        .map(|path| path.to_string_lossy().into_owned());
    let cmdline = std::fs::read(format!("{base}/cmdline"))
        .map(|bytes| {
            bytes
                .split(|b| *b == 0)
                .filter(|part| !part.is_empty())
                .map(|part| String::from_utf8_lossy(part).into_owned())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    let rss_kb = std::fs::read_to_string(format!("{base}/statm"))
        .ok()
        .and_then(|statm| {
            statm
                .split_whitespace()
                .nth(1)
                .and_then(|v| v.parse::<u64>().ok())
        })
        .map(|pages| pages.saturating_mul(4))
        .unwrap_or(0);

    Some(Process {
        pid,
        ppid,
        comm,
        exe,
        cmdline,
        rss_kb,
        uid,
    })
}

/// Parse `comm` and `ppid` from a `/proc/<pid>/stat` line.
///
/// `comm` can contain spaces and parentheses, so we split on the **last** `)`, which is the
/// only correct way to read this file.
fn parse_stat(stat: &str) -> Option<(String, u32)> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    if close <= open {
        return None;
    }
    let comm = stat[open + 1..close].to_owned();
    let mut fields = stat[close + 1..].split_whitespace();
    let state = fields.next()?; // field 3
    let _ = state;
    let ppid = fields.next()?.parse::<u32>().ok()?; // field 4
    Some((comm, ppid))
}

fn parse_uid(status: &str) -> Option<u32> {
    status.lines().find_map(|line| {
        line.strip_prefix("Uid:")
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|value| value.parse::<u32>().ok())
    })
}

/// Group processes into application families.
///
/// Algorithm:
/// 1. Trivial/one-shot names are ignored (kernel threads, `kworker`, and the scanner itself).
/// 2. Each process is attached to its nearest **ancestor that is an "app root"** (a process
///    whose parent is init/systemd, i.e. launched by the user/session).
/// 3. Roots that share an install directory are merged, so a browser and its crashpad handler
///    become one family.
/// 4. Families are ranked by total memory.
pub fn families(processes: &[Process]) -> Vec<Family> {
    let by_pid: HashMap<u32, &Process> = processes.iter().map(|p| (p.pid, p)).collect();

    // An "app root" is a process the session started: its parent is init (1) or it has no parent.
    let is_root = |process: &Process| -> bool {
        process.ppid == 1 || process.ppid == 0 || !by_pid.contains_key(&process.ppid)
    };

    // Walk up to the highest ancestor that still qualifies as a root.
    let root_of = |process: &Process| -> u32 {
        let mut current = process.pid;
        let mut steps = 0;
        while let Some(parent) = by_pid.get(&current) {
            if is_root(parent) || steps > 64 {
                return current;
            }
            current = parent.pid;
            steps += 1;
        }
        current
    };

    // Bucket by root pid.
    let mut buckets: BTreeMap<u32, Vec<Process>> = BTreeMap::new();
    for process in processes {
        if is_noise(process) {
            continue;
        }
        buckets
            .entry(root_of(process))
            .or_default()
            .push(process.clone());
    }

    // Merge buckets that share an app-specific install directory (one installed app, many
    // roots). Roots that merely live in a shared system bin dir stay separate.
    let mut merged: BTreeMap<String, Vec<Process>> = BTreeMap::new();
    for (root, members) in buckets {
        let key = family_key(&members, root);
        merged.entry(key).or_default().extend(members);
    }

    // Second pass: a key that is a sub-directory of another app-specific key joins it, so an
    // app that keeps helpers in `core/`, `helpers/` or a versioned subdir stays one family.
    let keys: Vec<String> = merged.keys().cloned().collect();
    let mut grouped: BTreeMap<String, Vec<Process>> = BTreeMap::new();
    for (key, members) in merged {
        let mut target = key.clone();
        for other in &keys {
            if other != &key
                && other.len() < target.len()
                && key.starts_with(&format!("{other}/"))
                && !is_generic_dir(other)
            {
                target = other.clone();
            }
        }
        grouped.entry(target).or_default().extend(members);
    }

    let mut out: Vec<Family> = grouped
        .into_iter()
        .map(|(key, mut members)| {
            members.sort_by_key(|p| std::cmp::Reverse(p.rss_kb));
            let total_rss_kb = members.iter().map(|p| p.rss_kb).sum();
            let mut exes: Vec<String> = members.iter().filter_map(|p| p.exe.clone()).collect();
            exes.sort();
            exes.dedup();
            let name = family_name(&members, &key);
            let launch_exe = members
                .iter()
                .find(|p| p.exe.is_some())
                .and_then(|p| p.exe.clone());
            Family {
                id: key,
                name,
                launch_exe,
                total_rss_kb,
                exes,
                members,
            }
        })
        .collect();
    out.sort_by_key(|f| std::cmp::Reverse(f.total_rss_kb));
    out
}

/// The grouping key: an app-specific shared install dir, else the root's executable.
fn family_key(members: &[Process], root: u32) -> String {
    let dirs: Vec<String> = members
        .iter()
        .filter_map(Process::install_dir)
        .collect::<Vec<_>>();
    if let Some(first) = dirs.first() {
        // Only merge on directory when every member agrees *and* the directory is specific
        // to one app (not a shared system bin dir such as `/usr/bin`).
        if dirs.iter().all(|dir| dir == first) && !is_generic_dir(first) {
            return first.clone();
        }
    }
    members
        .iter()
        .find(|p| p.pid == root)
        .and_then(|p| p.exe.clone())
        .or_else(|| members.iter().find_map(|p| p.exe.clone()))
        .or_else(|| members.first().map(Process::name))
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Directories shared by many unrelated executables; never merge across them.
fn is_generic_dir(dir: &str) -> bool {
    matches!(
        dir,
        "/usr/bin"
            | "/usr/sbin"
            | "/bin"
            | "/sbin"
            | "/usr/local/bin"
            | "/usr/local/sbin"
            | "/usr/games"
            | "/snap/bin"
            | "/usr/lib"
            | "/usr/lib64"
            | "/usr/lib32"
            | "/usr/libexec"
            | "/usr/lib/x86_64-linux-gnu"
            | "/lib"
            | "/lib64"
            | "/lib32"
            | "/lib/x86_64-linux-gnu"
    )
}

fn family_name(members: &[Process], key: &str) -> String {
    // Prefer the heaviest member that has a real command name.
    if let Some(process) = members.iter().find(|p| !is_noise(p) && !p.comm.is_empty()) {
        let name = process.name();
        if !name.starts_with('[') {
            return name;
        }
    }
    Path::new(key)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| key.to_owned())
}

/// Kernel threads and one-shot helpers that should never be shown as "an app".
fn is_noise(process: &Process) -> bool {
    let comm = process.comm.as_str();
    if comm.is_empty() || comm.starts_with('[') {
        return true;
    }
    if process.pid <= 2 {
        return true;
    }
    // kernel workers, migrations, etc.
    comm.starts_with("kworker")
        || comm.starts_with("kthread")
        || comm.starts_with("ksoftirq")
        || comm == "migration"
        || comm == "rcu_sched"
        || comm == "rcu_gp"
        || comm == "watchdog"
        || comm.starts_with("cpuhp")
        || comm == "idle"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, ppid: u32, comm: &str, exe: &str, rss_kb: u64) -> Process {
        Process {
            pid,
            ppid,
            comm: comm.to_owned(),
            exe: Some(exe.to_owned()),
            cmdline: comm.to_owned(),
            rss_kb,
            uid: 1000,
        }
    }

    #[test]
    fn parses_stat_with_spaces_in_comm() {
        // comm is `my app)` and ppid is the 4th field.
        let stat = "42 (my app)) S 1 42 42 0 -1 4194560";
        let (comm, ppid) = parse_stat(stat).expect("stat parses");
        assert_eq!(comm, "my app)");
        assert_eq!(ppid, 1);
    }

    #[test]
    fn groups_children_under_the_root() {
        let processes = vec![
            proc(100, 1, "browser", "/opt/browser/browser", 100_000),
            proc(101, 100, "renderer", "/opt/browser/renderer", 50_000),
            proc(102, 101, "gpu", "/opt/browser/gpu", 20_000),
            proc(200, 1, "editor", "/usr/bin/editor", 30_000),
        ];
        let families = families(&processes);
        assert_eq!(families.len(), 2);
        // Browser (three processes, shared dir) must be the biggest family.
        assert_eq!(families[0].name, "browser");
        assert_eq!(families[0].count(), 3);
        assert_eq!(families[0].total_mb(), 166);
        assert_eq!(families[0].members[0].pid, 100);
    }

    #[test]
    fn merges_roots_that_share_an_install_dir() {
        // Chrome launches several roots (zygote + crashpad) from the same directory.
        let processes = vec![
            proc(10, 1, "chrome", "/opt/google/chrome/chrome", 300_000),
            proc(11, 10, "chrome", "/opt/google/chrome/chrome", 100_000),
            proc(
                12,
                1,
                "chrome_crashpad",
                "/opt/google/chrome/chrome_crashpad_handler",
                2_000,
            ),
        ];
        let families = families(&processes);
        assert_eq!(families.len(), 1, "same install dir must merge");
        assert_eq!(families[0].count(), 3);
        assert!(families[0]
            .exes
            .iter()
            .any(|e| e.ends_with("chrome_crashpad_handler")));
    }

    #[test]
    fn ignores_kernel_threads() {
        let processes = vec![
            Process {
                pid: 3,
                ppid: 2,
                comm: "kworker/0:0".to_owned(),
                exe: None,
                cmdline: String::new(),
                rss_kb: 0,
                uid: 0,
            },
            proc(100, 1, "app", "/usr/bin/app", 1000),
        ];
        let families = families(&processes);
        assert_eq!(families.len(), 1);
        assert_eq!(families[0].name, "app");
    }

    #[test]
    fn merges_helpers_kept_in_a_subdirectory() {
        // An app whose daemon lives in `core/` should still be one family.
        let processes = vec![
            proc(30, 1, "app", "/opt/app/app", 200_000),
            proc(31, 1, "app-core", "/opt/app/core/app-core", 40_000),
            proc(32, 31, "app-tun", "/opt/app/core/app-tun", 20_000),
        ];
        let families = families(&processes);
        assert_eq!(families.len(), 1, "sub-directory helpers must merge upward");
        assert_eq!(families[0].count(), 3);
    }

    #[test]
    fn orders_families_by_memory() {
        let processes = vec![
            proc(100, 1, "small", "/usr/bin/small", 1_000),
            proc(200, 1, "big", "/opt/big/big", 900_000),
        ];
        let families = families(&processes);
        assert_eq!(
            families.len(),
            2,
            "unrelated system-bin apps must not merge"
        );
        assert_eq!(families[0].name, "big");
        assert_eq!(families[1].name, "small");
    }
}
