//! Local CLI companion. No listener, command strings, AppleScript or elevated helper.
mod catalog;
mod control;
mod inspect;
use serde_json::json;
use std::{
    env,
    io::{self, Read},
    path::PathBuf,
    process::ExitCode,
};

fn execute() -> Result<serde_json::Value, String> {
    let uid = unsafe { libc::getuid() };
    if uid == 0 || uid != unsafe { libc::geteuid() } {
        return Err("wrong_user".into());
    }
    let home = PathBuf::from(env::var_os("HOME").ok_or("no_home")?);
    if !home.is_absolute() {
        return Err("no_home".into());
    }
    let ctx = inspect::Context::new(home, uid);
    match env::args().nth(1).as_deref() {
        Some("scan") => Ok(ctx.scan()),
        Some("registrations") => inspect::registrations(&ctx),
        Some("manage") => {
            let mut input = String::new();
            io::stdin()
                .take(16384)
                .read_to_string(&mut input)
                .map_err(|_| "input")?;
            let req: control::Request = serde_json::from_str(&input).map_err(|_| "input")?;
            control::apply(&ctx, &req)?;
            Ok(json!({"ok":true}))
        }
        _ => Err("usage: launchlens scan | registrations | manage (JSON on stdin)".into()),
    }
}
fn main() -> ExitCode {
    match execute() {
        Ok(result) => {
            println!("{}", result);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", e);
            ExitCode::FAILURE
        }
    }
}
