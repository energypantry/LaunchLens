//! A file-only round trip against a temporary HOME. No job is bootstrapped.
#![cfg(target_os = "macos")]
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    os::unix::fs::symlink,
    process::{Command, Stdio},
};
#[test]
fn reversible_and_stale_safe() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let dir = home.join("Library/LaunchAgents");
    fs::create_dir_all(&dir).unwrap();
    let label = format!("org.example.launchlens-test-{}", std::process::id());
    let file = dir.join(format!("{label}.plist"));
    let xml = format!(
        r#"<plist version="1.0"><dict><key>Label</key><string>{label}</string><key>ProgramArguments</key><array><string>/usr/bin/true</string></array></dict></plist>"#
    );
    fs::write(&file, &xml).unwrap();
    let cmd = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_launchlens"));
        c.env("HOME", &home);
        c
    };
    let query = || {
        let o = cmd().arg("scan").output().unwrap();
        let v: Value = serde_json::from_slice(&o.stdout).unwrap();
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["label"] == label)
            .cloned()
    };
    let send = |a: &str| {
        let mut child = cmd()
            .arg("manage")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let body = json!({"label":label,"loaded":false,"disabled":false,"action":a,"fingerprint":format!("{:x}",Sha256::digest(xml.as_bytes()))});
        child
            .stdin
            .take()
            .unwrap()
            .write_all(body.to_string().as_bytes())
            .unwrap();
        let o = child.wait_with_output().unwrap();
        String::from_utf8_lossy(&o.stderr).trim().to_owned()
    };
    let agent = query().unwrap();
    assert_eq!(agent["scope"], "user");
    assert_eq!(agent["manageable"], true);
    fs::write(&file, format!("{}\n", xml)).unwrap();
    assert_eq!(send("archive"), "stale");
    assert!(file.exists());
    fs::write(&file, &xml).unwrap();
    assert_eq!(send("archive"), "");
    assert!(!file.exists());
    assert_eq!(query().unwrap()["scope"], "archive");
    assert_eq!(send("restore"), "");
    assert_eq!(fs::read_to_string(&file).unwrap(), xml);
    let outside = home.join("elsewhere");
    fs::rename(&file, &outside).unwrap();
    symlink(&outside, &file).unwrap();
    assert_eq!(send("archive"), "protected");
    assert_eq!(fs::read_to_string(outside).unwrap(), xml);
}
