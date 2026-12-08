//! Privileged helper: a single, long-lived child process that holds root for the whole
//! session, so the user is asked **once at startup** instead of on every action.
//!
//! Protocol: line-delimited JSON over stdin/stdout. The helper only understands a tiny,
//! audited set of verbs — it cannot be used as a general-purpose root shell.
//!
//!   -> {"op":"apply","rules":"table inet aegis_kill { … }"}
//!   <- {"ok":true,"out":"…”}
//!   -> {"op":"clear"}
//!   -> {"op":"ipv6","enabled":false}
//!   -> {"op":"status"}
//!   -> {"op":"quit"}

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

/// Is this invocation the privileged helper (`--helper`)?
#[must_use]
pub fn is_helper_invocation() -> bool {
    std::env::args().any(|a| a == "--helper")
}

/// Is this process already running with root privileges?
pub fn is_root() -> bool {
    match std::env::consts::OS {
        "linux" => std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|text| {
                text.lines()
                    .find(|line| line.starts_with("Uid:"))
                    .and_then(|line| line.split_whitespace().nth(1))
                    .and_then(|uid| uid.parse::<u32>().ok())
            })
            .is_some_and(|uid| uid == 0),
        _ => false,
    }
}

/// Is IPv6 currently disabled at the kernel level?
#[must_use]
pub fn ipv6_disabled() -> bool {
    std::fs::read_to_string("/proc/sys/net/ipv6/conf/all/disable_ipv6")
        .map(|text| text.trim() == "1")
        .unwrap_or(false)
}

/// Run the helper loop. Only ever called in the elevated child.
///
/// # Errors
///
/// Returns an error when stdin/stdout cannot be used.
pub fn run_helper() -> Result<(), String> {
    if !crate::privhelper::is_root() {
        return Err("the helper must run as root".to_owned());
    }
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let reader = BufReader::new(stdin.lock());
    for line in reader.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(cmd) = serde_json::from_str::<Value>(&line) else {
            let _ = writeln!(stdout, "{}", json!({"ok": false, "err": "bad json"}));
            let _ = stdout.flush();
            continue;
        };
        let op = cmd.get("op").and_then(Value::as_str).unwrap_or("");
        let reply = match op {
            "apply" => {
                let rules = cmd.get("rules").and_then(Value::as_str).unwrap_or("");
                match install_rules(rules) {
                    Ok(()) => json!({"ok": true, "out": "rules installed"}),
                    Err(e) => json!({"ok": false, "err": e}),
                }
            }
            "clear" => match clear_rules() {
                Ok(()) => json!({"ok": true, "out": "rules cleared"}),
                Err(e) => json!({"ok": false, "err": e}),
            },
            "ipv6" => {
                let enabled = cmd.get("enabled").and_then(Value::as_bool).unwrap_or(true);
                match set_ipv6(enabled) {
                    Ok(()) => json!({"ok": true, "out": "ipv6 updated"}),
                    Err(e) => json!({"ok": false, "err": e}),
                }
            }
            "status" => json!({
                "ok": true,
                "root": true,
                "ipv6Disabled": crate::privhelper::ipv6_disabled(),
                "containment": containment_loaded(),
            }),
            "quit" => {
                let _ = writeln!(stdout, "{}", json!({"ok": true}));
                let _ = stdout.flush();
                break;
            }
            _ => json!({"ok": false, "err": "unknown op"}),
        };
        let _ = writeln!(stdout, "{reply}");
        let _ = stdout.flush();
    }
    Ok(())
}

/// Reject anything that is not clearly *our* table: the helper must never be a root shell.
fn validate_rules(rules: &str) -> Result<(), String> {
    let trimmed = rules.trim();
    if !trimmed.starts_with(&format!("table inet {}", aegis_core::contain::TABLE)) {
        return Err("refusing rules that do not declare our table".to_owned());
    }
    for banned in [
        "flush ruleset",
        "insert ",
        "add table inet ip",
        "chain input",
        "chain forward",
    ] {
        if trimmed.contains(banned) {
            return Err(format!("refusing rules containing {banned:?}"));
        }
    }
    if trimmed.matches('{').count() != trimmed.matches('}').count() {
        return Err("unbalanced braces".to_owned());
    }
    Ok(())
}

fn install_rules(rules: &str) -> Result<(), String> {
    validate_rules(rules)?;
    // Clear any previous instance first so apply is idempotent.
    let _ = clear_rules();
    let mut child = Command::new("nft")
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("nft: {e}"))?;
    if let Some(stdin) = child.stdin.take() {
        let mut stdin = stdin;
        stdin
            .write_all(rules.as_bytes())
            .map_err(|e| format!("nft stdin: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("nft: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

fn clear_rules() -> Result<(), String> {
    let mut child = Command::new("nft")
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("nft: {e}"))?;
    if let Some(stdin) = child.stdin.take() {
        let mut stdin = stdin;
        let _ = stdin.write_all(aegis_core::contain::teardown_command().as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| format!("nft: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr).to_lowercase();
    if err.contains("no such") {
        Ok(())
    } else {
        Err(err)
    }
}

fn containment_loaded() -> bool {
    Command::new("nft")
        .args(["list", "tables"])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.contains(aegis_core::contain::TABLE))
        })
        .unwrap_or(false)
}

fn set_ipv6(enabled: bool) -> Result<(), String> {
    let value = if enabled { "0" } else { "1" };
    for key in [
        "net.ipv6.conf.all.disable_ipv6",
        "net.ipv6.conf.default.disable_ipv6",
    ] {
        let out = Command::new("sysctl")
            .args(["-w", &format!("{key}={value}")])
            .output()
            .map_err(|e| format!("sysctl: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
        }
    }
    Ok(())
}

/// Parent-side handle to the helper. Dropping it kills the helper and clears containment.
pub struct Helper {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Helper {
    /// Spawn the helper through the desktop privilege prompt (`pkexec`), or `sudo -n` if a
    /// cached credential exists. Returns `None` when no escalator is available.
    pub fn spawn() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
        let mut command = if crate::privhelper::is_root() {
            Command::new(&exe)
        } else if which("pkexec") {
            let mut c = Command::new("pkexec");
            c.arg(&exe);
            c
        } else if which("sudo") {
            let mut c = Command::new("sudo");
            c.args(["-n"]).arg(&exe);
            c
        } else {
            return Err("no privilege helper (pkexec/sudo) is available".to_owned());
        };
        command
            .arg("--helper")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|e| format!("could not start the privileged helper: {e}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "helper stdin unavailable".to_owned())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "helper stdout unavailable".to_owned())?;
        let mut helper = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        };
        // If the user declines the prompt, the child exits and this call fails cleanly.
        helper.call(json!({"op": "status"}))?;
        Ok(helper)
    }

    /// Send one command and read one reply.
    ///
    /// # Errors
    ///
    /// Returns a message when the helper is gone or reports a failure.
    pub fn call(&mut self, value: Value) -> Result<Value, String> {
        let line = serde_json::to_string(&value).map_err(|e| e.to_string())?;
        writeln!(self.stdin, "{line}").map_err(|e| format!("helper is gone: {e}"))?;
        self.stdin
            .flush()
            .map_err(|e| format!("helper is gone: {e}"))?;
        let mut buf = String::new();
        let n = self
            .stdout
            .read_line(&mut buf)
            .map_err(|e| format!("helper read: {e}"))?;
        if n == 0 {
            return Err("the privileged helper exited (permission declined?)".to_owned());
        }
        let reply: Value = serde_json::from_str(buf.trim()).map_err(|e| format!("helper: {e}"))?;
        if reply.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(reply)
        } else {
            Err(reply
                .get("err")
                .and_then(Value::as_str)
                .unwrap_or("helper failed")
                .to_owned())
        }
    }

    /// Install a ruleset built by the pure core module.
    pub fn apply(&mut self, c: &aegis_core::Containment) -> Result<(), String> {
        let rules = aegis_core::contain::ruleset(c)?;
        self.call(json!({"op": "apply", "rules": rules}))?;
        Ok(())
    }

    /// Remove the containment table.
    pub fn clear(&mut self) -> Result<(), String> {
        self.call(json!({"op": "clear"}))?;
        Ok(())
    }

    /// Enable or disable IPv6 system-wide.
    pub fn set_ipv6(&mut self, enabled: bool) -> Result<(), String> {
        self.call(json!({"op": "ipv6", "enabled": enabled}))?;
        Ok(())
    }

    /// Ask the helper what it sees.
    pub fn status(&mut self) -> Result<Value, String> {
        self.call(json!({"op": "status"}))
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        // Best effort: stop the helper and take our table down with us.
        let _ = self.call(json!({"op": "clear"}));
        let _ = self.call(json!({"op": "quit"}));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_foreign_or_dangerous_rules() {
        assert!(validate_rules("table inet iptables { }").is_err());
        assert!(validate_rules("flush ruleset").is_err());
        assert!(
            validate_rules("table inet aegis_kill { chain out { }").is_err(),
            "unbalanced"
        );
        assert!(validate_rules(&format!(
            "table inet {} {{ chain out {{ }} }}",
            aegis_core::contain::TABLE
        ))
        .is_ok());
    }

    #[test]
    fn rejects_forward_and_input_chains() {
        let bad = format!(
            "table inet {} {{ chain input {{ type filter hook input priority 0; }} }}",
            aegis_core::contain::TABLE
        );
        assert!(validate_rules(&bad).is_err());
    }

    #[test]
    fn helper_invocation_flag_parses() {
        // Just ensure it does not panic; real argv is not ours to set here.
        let _ = is_helper_invocation();
    }
}
