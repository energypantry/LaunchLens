#[cfg(not(test))]
use crate::inspect::ctl;
use crate::inspect::{config, field, is_disabled, owned, plain, program, valid, Context};
use serde::Deserialize;
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::Path,
};
#[cfg(test)]
use tests::fake_ctl as ctl;
#[derive(Deserialize, PartialEq, Debug, Copy, Clone)]
#[serde(rename_all = "lowercase")]
enum Action {
    Start,
    Restart,
    Pause,
    Disable,
    Archive,
    Restore,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    action: Action,
    label: String,
    fingerprint: String,
    loaded: bool,
    disabled: bool,
    pid: Option<u32>,
}
fn check_move(src: &Path, dst: &Path) -> Result<(), String> {
    // Same-volume only. hard_link fails if the destination exists, even for broken symlinks.
    fs::hard_link(src, dst).map_err(|_| "collision")?;
    if fs::remove_file(src).is_err() {
        return Err("partial".into());
    }
    Ok(())
}
fn ready(dir: &Path, uid: u32) -> bool {
    plain(dir)
        && dir
            .metadata()
            .is_ok_and(|m| m.is_dir() && m.uid() == uid && m.mode() & 0o022 == 0)
}
fn wait_for(target: &str, loaded: bool) -> Result<(), String> {
    for _ in 0..30 {
        let got = ctl(&["print", target]);
        if (loaded && got.is_ok()) || (!loaded && matches!(got,Err(ref e) if e=="absent")) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err("verify".into())
}
fn label_ok(label: &str) -> bool {
    valid(label) && !label.starts_with("com.apple.")
}
pub fn apply(ctx: &Context, r: &Request) -> Result<(), String> {
    use Action::*;
    if !label_ok(&r.label) || !ready(&ctx.agents, ctx.uid) {
        return Err("protected".into());
    }
    let gui = ctx.gui();
    let target = format!("{gui}/{}", r.label);
    let file = ctx.agents.join(format!("{}.plist", r.label));
    let saved = ctx.archive.join(file.file_name().unwrap());
    let src = if r.action == Restore { &saved } else { &file };
    if !owned(src, ctx.uid) {
        return Err("protected".into());
    }
    let (m, hash) = config(src).ok_or("stale")?;
    if hash != r.fingerprint || m["Label"] != r.label || program(&m).is_empty() {
        return Err("stale".into());
    }
    let status = ctl(&["print", &target]);
    if let Ok(live) = &status {
        if field(live, "path") != file.to_str()
            || r.pid != field(live, "pid").and_then(|s| s.parse().ok())
        {
            return Err("stale".into());
        }
    } else if status.as_ref().unwrap_err() != "absent" {
        return Err("launchctl".into());
    }
    let loaded = status.is_ok();
    let disabled = is_disabled(&ctl(&["print-disabled", &gui])?, &r.label);
    if loaded != r.loaded || disabled != r.disabled {
        return Err("stale".into());
    }
    match r.action {
        Archive | Restore => {
            if loaded {
                return Err("pause_first".into());
            }
            if r.action == Archive && !ctx.archive.exists() {
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(&ctx.archive)
                    .map_err(|_| "archive")?;
            }
            if !ready(&ctx.archive, ctx.uid) {
                return Err("protected".into());
            }
            if r.action == Archive {
                check_move(&file, &saved)
            } else {
                check_move(&saved, &file)
            }
        }
        Pause => {
            if !loaded {
                return Err("stale".into());
            }
            ctl(&["bootout", &target])?;
            wait_for(&target, false)
        }
        Disable => {
            if !disabled {
                ctl(&["disable", &target])?;
            }
            if loaded && ctl(&["bootout", &target]).is_err() {
                if !disabled {
                    ctl(&["enable", &target]).map_err(|_| "partial")?;
                }
                return Err("launchctl".into());
            }
            wait_for(&target, false)?;
            if !is_disabled(&ctl(&["print-disabled", &gui])?, &r.label) {
                return Err("verify".into());
            }
            Ok(())
        }
        Start | Restart => {
            if r.action == Restart && (!loaded || disabled) {
                return Err("stale".into());
            }
            if disabled {
                ctl(&["enable", &target])?;
            }
            if !loaded {
                if ctl(&["bootstrap", &gui, file.to_str().ok_or("protected")?]).is_err() {
                    if disabled {
                        ctl(&["disable", &target]).map_err(|_| "partial")?;
                    }
                    return Err("launchctl".into());
                }
                // Bootstrap honors RunAtLoad and schedules. Never immediately double-run a batch job.
                return wait_for(&target, true);
            }
            if r.action == Restart {
                ctl(&["kickstart", "-k", &target])?;
            } else {
                ctl(&["kickstart", &target])?;
            }
            wait_for(&target, true)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Mock {
        loaded: bool,
        disabled: bool,
        path: String,
        calls: Vec<String>,
        reject: String,
    }
    thread_local! {static MOCK:RefCell<Mock>=RefCell::new(Mock::default());}
    pub(super) fn fake_ctl(args: &[&str]) -> Result<String, String> {
        MOCK.with(|cell| {
            let mut m = cell.borrow_mut();
            let cmd = args[0];
            m.calls.push(args.join(" "));
            if m.reject == cmd {
                return Err("launchctl".into());
            }
            match cmd {
                "print" if m.loaded => return Ok(format!("\tpath = {}\n\tpid = 314\n", m.path)),
                "print" => return Err("absent".into()),
                "print-disabled" if m.disabled => {
                    return Ok("\t\"org.example.job\" => disabled".into())
                }
                "print-disabled" | "kickstart" => (),
                "disable" => m.disabled = true,
                "enable" => m.disabled = false,
                "bootout" => m.loaded = false,
                "bootstrap" => m.loaded = true,
                _ => panic!("unexpected launchctl verb"),
            }
            Ok(String::new())
        })
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn controlled_lifecycle_and_compensation() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = Context::new(dir.path().canonicalize().unwrap(), unsafe {
            libc::getuid()
        });
        fs::create_dir_all(&ctx.agents).unwrap();
        let p = ctx.agents.join("org.example.job.plist");
        let xml = r#"<plist version="1.0"><dict><key>Label</key><string>org.example.job</string><key>Program</key><string>/usr/bin/true</string></dict></plist>"#;
        fs::write(&p, xml).unwrap();
        MOCK.with(|c| {
            *c.borrow_mut() = Mock {
                path: p.to_str().unwrap().into(),
                ..Mock::default()
            }
        });
        let mut r = Request {
            action: Action::Start,
            label: "org.example.job".into(),
            fingerprint: crate::inspect::digest(xml.as_bytes()),
            loaded: false,
            disabled: false,
            pid: None,
        };
        apply(&ctx, &r).unwrap();
        MOCK.with(|c| assert!(!c.borrow().calls.iter().any(|s| s.starts_with("kickstart"))));
        r.loaded = true;
        r.pid = Some(313);
        r.action = Action::Restart;
        assert_eq!(apply(&ctx, &r).unwrap_err(), "stale");
        r.pid = Some(314);
        apply(&ctx, &r).unwrap();
        MOCK.with(|c| {
            assert!(c
                .borrow()
                .calls
                .iter()
                .any(|s| s.starts_with("kickstart -k ")))
        });
        r.action = Action::Pause;
        apply(&ctx, &r).unwrap();
        r.loaded = false;
        r.pid = None;
        r.action = Action::Start;
        apply(&ctx, &r).unwrap();
        r.loaded = true;
        r.pid = Some(314);
        r.action = Action::Disable;
        MOCK.with(|c| c.borrow_mut().reject = "bootout".into());
        assert_eq!(apply(&ctx, &r).unwrap_err(), "launchctl");
        MOCK.with(|c| {
            assert!(!c.borrow().disabled);
            c.borrow_mut().reject.clear()
        });
        apply(&ctx, &r).unwrap();
        r.loaded = false;
        r.pid = None;
        r.disabled = true;
        r.action = Action::Start;
        MOCK.with(|c| c.borrow_mut().reject = "bootstrap".into());
        assert!(apply(&ctx, &r).is_err());
        MOCK.with(|c| assert!(c.borrow().disabled));
    }

    #[test]
    fn never_claim_apple_services() {
        assert!(!label_ok("com.apple.audio"));
        assert!(!label_ok("../com.test"));
        assert!(label_ok("org.sample.backup"))
    }
    #[test]
    fn archive_restore() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        fs::write(&a, b"config").unwrap();
        check_move(&a, &b).unwrap();
        assert!(!a.exists());
        check_move(&b, &a).unwrap();
        assert_eq!(fs::read(a).unwrap(), b"config")
    }
    #[test]
    fn no_clobber() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        fs::write(&a, b"one").unwrap();
        fs::write(&b, b"two").unwrap();
        assert!(check_move(&a, &b).is_err());
        assert_eq!(fs::read(a).unwrap(), b"one");
        assert_eq!(fs::read(b).unwrap(), b"two")
    }
    #[test]
    fn rejects_custom_program() {
        assert!(serde_json::from_str::<Request>(r#"{"action":"start","label":"x","fingerprint":"y","loaded":false,"disabled":false,"program":"/tmp/tool"}"#).is_err())
    }
}
