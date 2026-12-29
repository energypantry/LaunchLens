use crate::catalog;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::UNIX_EPOCH,
};

pub struct Context {
    pub uid: u32,
    pub agents: PathBuf,
    pub archive: PathBuf,
}
#[derive(Serialize, Default, Clone)]
pub struct Service {
    pub label: String,
    pub scope: String,
    pub path: String,
    pub executable: String,
    pub script: String,
    pub zh: String,
    pub en: String,
    pub created: Option<u64>,
    pub pid: Option<u32>,
    pub cpu: Option<f64>,
    pub memory: Option<u64>,
    pub last: Option<i32>,
    pub runs: Option<u64>,
    pub state: String,
    pub missing: String,
    pub interval: Option<u64>,
    pub calendar: Value,
    pub keep: bool,
    pub at_load: bool,
    pub loaded: bool,
    pub disabled: bool,
    pub manageable: bool,
    pub fingerprint: String,
    pub log: Option<String>,
}
pub fn ctl(args: &[&str]) -> Result<String, String> {
    let o = Command::new("/bin/launchctl")
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|_| "launchctl")?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
    }
    if String::from_utf8_lossy(&o.stderr).contains("Could not find service") {
        Err("absent".into())
    } else {
        Err("launchctl".into())
    }
}
pub fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 220
        && !s.starts_with(['-', '.'])
        && s.bytes()
            .all(|x| x.is_ascii_alphanumeric() || b".-_".contains(&x))
}
pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn plain(path: &Path) -> bool {
    path.canonicalize().is_ok_and(|p| p == path)
}
pub fn config(p: &Path) -> Option<(Value, String)> {
    let meta = fs::symlink_metadata(p).ok()?;
    if !meta.is_file() || meta.len() > 2_097_152 {
        return None;
    }
    let mut buf = Vec::new();
    File::open(p)
        .ok()?
        .take(2_097_153)
        .read_to_end(&mut buf)
        .ok()?;
    if buf.len() > 2_097_152 {
        return None;
    }
    let mut proc = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    {
        use std::io::Write;
        let _ = proc.stdin.take()?.write_all(&buf);
    }
    let out = proc.wait_with_output().ok()?;
    Some((serde_json::from_slice(&out.stdout).ok()?, digest(&buf)))
}
pub fn program(m: &Value) -> &str {
    m["Program"]
        .as_str()
        .or_else(|| m["ProgramArguments"][0].as_str())
        .unwrap_or("")
}
pub fn owned(p: &Path, uid: u32) -> bool {
    plain(p)
        && fs::symlink_metadata(p)
            .is_ok_and(|v| v.is_file() && v.uid() == uid && v.mode() & 0o022 == 0 && v.nlink() == 1)
}
pub fn field<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    s.lines()
        .filter_map(|x| x.strip_prefix('\t')?.split_once(" = "))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}
pub fn is_disabled(text: &str, label: &str) -> bool {
    text.lines().any(|l| {
        l.trim()
            .split_once(" => ")
            .is_some_and(|(k, v)| k.trim_matches('"') == label && v.trim() == "disabled")
    })
}
fn ps() -> HashMap<u32, (f64, u64)> {
    let Ok(o) = Command::new("/bin/ps")
        .args(["-A", "-o", "pid=,%cpu=,rss="])
        .env("LC_ALL", "C")
        .output()
    else {
        return HashMap::new();
    };
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| {
            let mut a = l.split_whitespace();
            Some((
                a.next()?.parse().ok()?,
                (a.next()?.parse().ok()?, a.next()?.parse().ok()?),
            ))
        })
        .collect()
}
fn born(path: &Path) -> Option<u64> {
    Some(
        path.metadata()
            .ok()?
            .created()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_secs(),
    )
}
fn file_name(s: &str) -> String {
    Path::new(s)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn script_path(m: &Value) -> Option<PathBuf> {
    let args = m["ProgramArguments"].as_array()?;
    let dir = m["WorkingDirectory"]
        .as_str()
        .filter(|p| p.starts_with('/'));
    for arg in args.iter().skip(1).filter_map(Value::as_str) {
        if arg.starts_with('-') || arg.contains("://") || arg.contains(['\n', '\r']) {
            continue;
        }
        let p = Path::new(arg);
        if matches!(
            p.extension().and_then(|s| s.to_str()),
            Some("sh" | "command" | "py" | "js" | "cjs" | "mjs" | "ts" | "rb" | "zsh" | "pl")
        ) {
            if p.is_absolute() {
                return Some(p.to_path_buf());
            }
            if let Some(cwd) = dir {
                return Some(Path::new(cwd).join(p));
            }
        }
    }
    None
}
impl Service {
    fn update(&mut self, live: &str) {
        self.loaded = true;
        self.pid = field(live, "pid").and_then(|s| s.parse().ok());
        self.runs = field(live, "runs").and_then(|s| s.parse().ok());
        self.last = field(live, "last exit code").and_then(|s| s.parse().ok());
    }
    fn classify(&self) -> &'static str {
        if self.scope == "archive" {
            "archive"
        } else if self.pid.is_some() {
            "running"
        } else if self.disabled {
            "disabled"
        } else if !self.missing.is_empty() {
            "missing"
        } else if !self.loaded {
            "unloaded"
        } else if self.last.is_some_and(|c| c != 0) {
            "failed"
        } else {
            "waiting"
        }
    }
}
impl Context {
    pub fn new(home: PathBuf, uid: u32) -> Self {
        Self {
            agents: home.join("Library/LaunchAgents"),
            archive: home.join("Library/Application Support/LaunchLens/Archive"),
            uid,
        }
    }
    pub fn gui(&self) -> String {
        format!("gui/{}", self.uid)
    }
    pub fn scan(&self) -> Value {
        let usage = ps();
        let mut services = vec![];
        let mut skipped = 0;
        let personal = self.gui();
        let disabled = ctl(&["print-disabled", &personal]);
        let machine = ctl(&["print-disabled", "system"]);
        for (scope, root) in [
            ("user", self.agents.as_path()),
            ("shared", Path::new("/Library/LaunchAgents")),
            ("system", Path::new("/Library/LaunchDaemons")),
            ("archive", self.archive.as_path()),
        ] {
            let Ok(entries) = fs::read_dir(root) else {
                if root.exists() {
                    skipped += 1
                }
                continue;
            };
            let (domain, off) = if scope == "system" {
                ("system", &machine)
            } else {
                (personal.as_str(), &disabled)
            };
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().is_none_or(|x| x != "plist") {
                    continue;
                }
                let Some((m, fingerprint)) = config(&p) else {
                    skipped += 1;
                    continue;
                };
                let Some(label) = m["Label"].as_str() else {
                    skipped += 1;
                    continue;
                };
                if !valid(label) || program(&m).is_empty() {
                    skipped += 1;
                    continue;
                }
                let prog = program(&m);
                let script = script_path(&m);
                let missing =
                    if prog.starts_with('/') && matches!(Path::new(prog).try_exists(), Ok(false)) {
                        file_name(prog)
                    } else if let Some(ref f) = script {
                        if matches!(f.try_exists(), Ok(false)) {
                            file_name(&f.to_string_lossy())
                        } else {
                            String::new()
                        }
                    } else {
                        String::new()
                    };
                let log = ["StandardErrorPath", "StandardOutPath"]
                    .iter()
                    .find_map(|k| {
                        m[*k]
                            .as_str()
                            .filter(|l| {
                                l.starts_with('/') && *l != "/dev/null" && Path::new(l).is_file()
                            })
                            .map(str::to_string)
                    });
                let mut s = Service {
                    scope: scope.into(),
                    label: label.into(),
                    path: p.to_string_lossy().into(),
                    executable: file_name(prog),
                    script: script
                        .as_ref()
                        .map_or(String::new(), |f| file_name(&f.to_string_lossy())),
                    missing,
                    created: born(&p),
                    fingerprint,
                    interval: m["StartInterval"].as_u64(),
                    calendar: m["StartCalendarInterval"].clone(),
                    keep: m["KeepAlive"] == true || m["KeepAlive"].is_object(),
                    at_load: m["RunAtLoad"] == true,
                    disabled: off.as_ref().is_ok_and(|s| is_disabled(s, label)),
                    log,
                    ..Default::default()
                };
                let mut verified = off.is_ok();
                if scope != "archive" {
                    match ctl(&["print", &format!("{domain}/{label}")]) {
                        Ok(r) => {
                            s.update(&r);
                            verified &= field(&r, "path") == p.to_str();
                        }
                        Err(e) if e == "absent" => (),
                        Err(_) => {
                            verified = false;
                            s.state = "unknown".into()
                        }
                    }
                }
                if let Some((cpu, mem)) = s.pid.and_then(|pid| usage.get(&pid)) {
                    s.cpu = Some(*cpu);
                    s.memory = Some(*mem);
                }
                s.manageable = matches!(scope, "user" | "archive")
                    && verified
                    && owned(&p, self.uid)
                    && !label.starts_with("com.apple.")
                    && file_name(p.to_str().unwrap_or("")) == format!("{label}.plist");
                if s.state.is_empty() {
                    s.state = s.classify().into()
                }
                (s.zh, s.en) = catalog::explain(&s);
                services.push(s);
            }
        }
        services.sort_by(|a, b| a.label.cmp(&b.label));
        json!({"items":services,"skipped":skipped})
    }
}
pub fn registrations(ctx: &Context) -> Result<Value, String> {
    // An authorization sheet can keep sfltool open. Drain stdout while waiting
    // and stop only this child if the user does not respond.
    let mut child = Command::new("/usr/bin/sfltool")
        .arg("dumpbtm")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "btm")?;
    let mut stdout = child.stdout.take().ok_or("btm")?;
    let reader = std::thread::spawn(move || {
        let mut data = vec![];
        stdout.read_to_end(&mut data).map(|_| data)
    });
    let start = std::time::Instant::now();
    loop {
        if child.try_wait().map_err(|_| "btm")?.is_some() {
            break;
        }
        if start.elapsed().as_secs() >= 45 {
            let _ = child.kill();
            let _ = child.wait();
            return Err("btm".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let out = reader.join().map_err(|_| "btm")?.map_err(|_| "btm")?;
    parse_registrations(ctx, &String::from_utf8_lossy(&out))
}
fn parse_registrations(ctx: &Context, s: &str) -> Result<Value, String> {
    if !s.contains("Records for UID") {
        return Err("btm".into());
    }
    let mut items = vec![];
    for part in s.split("Records for UID ").skip(1) {
        let uid = part.split_whitespace().next().unwrap_or("");
        if uid != "-2" && uid != ctx.uid.to_string() {
            continue;
        }
        for b in part.split("\n #").skip(1) {
            let find = |k: &str| {
                b.lines()
                    .filter_map(|l| l.trim().split_once(": "))
                    .find(|(a, _)| *a == k)
                    .map(|(_, v)| v)
                    .unwrap_or("")
            };
            let ty = find("Type").split(" (").next().unwrap_or_default();
            if !matches!(
                ty,
                "login item"
                    | "agent"
                    | "daemon"
                    | "background app refresh"
                    | "legacy agent"
                    | "legacy daemon"
            ) {
                continue;
            }
            let Some((_, label)) = find("Identifier").split_once('.') else {
                continue;
            };
            if !valid(label) {
                continue;
            }
            let name = find("Name");
            let p = find("URL")
                .strip_prefix("file://")
                .unwrap_or("")
                .replace("%20", " ");
            let mut row = Service {
                label: label.into(),
                scope: "registered".into(),
                executable: name.into(),
                state: "registered".into(),
                created: born(Path::new(&p)),
                path: p,
                ..Default::default()
            };
            (row.zh, row.en) = catalog::explain(&row);
            items.push(row)
        }
    }
    Ok(json!({"items":items,"skipped":0}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn btm_ignores_other_users_and_unrelated_extensions() {
        let c = Context::new(PathBuf::from("/tmp"), 502);
        let sample=" Records for UID 502 :\n #1:\n Name: Helper\n Type: login item (0x4)\n Identifier: 4.io.example.helper\n #2:\n Type: quicklook (0x1)\n Identifier: 4.io.example.preview\n Records for UID 503 :\n #1:\n Type: agent (0x8)\n Identifier: 8.io.example.other";
        let value = parse_registrations(&c, sample).unwrap();
        assert_eq!(value["items"].as_array().unwrap().len(), 1);
        assert_eq!(value["items"][0]["label"], "io.example.helper");
        assert_eq!(value["items"][0]["manageable"], false);
    }
    #[test]
    fn safe_labels() {
        for x in ["", "-option", "a/../../b", "abc;def", "a\nb", ".."] {
            assert!(!valid(x))
        }
        assert!(valid("org.sample.job-1"))
    }
    #[test]
    fn status_priority() {
        let mut s = Service {
            loaded: true,
            last: Some(1),
            ..Default::default()
        };
        assert_eq!(s.classify(), "failed");
        s.pid = Some(42);
        assert_eq!(s.classify(), "running");
        s.pid = None;
        s.last = Some(0);
        assert_eq!(s.classify(), "waiting")
    }
    #[test]
    fn no_nested_pid() {
        assert_eq!(field("\t\tpid = 48\n\tpid = 123", "pid"), Some("123"))
    }
    #[test]
    fn disabled_exact() {
        assert!(is_disabled("\t\"org.app\" => disabled", "org.app"));
        assert!(!is_disabled("\"org.app2\" => disabled", "org.app"))
    }
    #[test]
    fn relative() {
        let m =
            json!({"WorkingDirectory":"/tmp","ProgramArguments":["env","node","tools/backup.js"]});
        assert_eq!(script_path(&m).unwrap(), Path::new("/tmp/tools/backup.js"))
    }
}
