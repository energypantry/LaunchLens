<p align="center"><img src="assets/Icon.png" width="124" height="124" alt="LaunchLens icon"></p>
<h1 align="center">LaunchLens</h1>
<p align="center">A plain-language guide to the services running on your Mac.</p>
<p align="center">Rust engine · Native SwiftUI · English / 简体中文 · MIT</p>

[简体中文使用说明](README.zh-CN.md)

Five entries called `bash`. Which one runs your backups? Which one keeps a tunnel open?
LaunchLens shows the job behind the executable, its schedule, and its last known outcome.
You can give each job a memorable local name without changing what macOS launches.

## What you see

| Program | Example explanation | State | What it means |
| --- | --- | --- | --- |
| bash | Checks a website every five minutes. | Waiting | Loaded, currently between runs. |
| python3 | Saves a local inventory every morning. | Failed | The previous run returned a nonzero exit code. |
| node | Starts a project preview server. | Missing file | A referenced local script or executable is missing. |

These are illustrative examples. LaunchLens uses local rules and optional descriptions, not an online classifier.
Unknown jobs keep their executable, script name when available, and original launchd label.
An explanation is a hint, not a trust or security assessment.

- Search labels, paths, script names and descriptions. Review **Needs attention** first.
- Inspect file creation dates, triggers, PID, CPU, resident memory, launch count and last exit code where available.
- Reveal the definition or a configured log file in Finder. Log bodies are not collected.
- Switch languages without relaunching. Add your own aliases with the pencil button.
- Refresh manually or every 30 seconds while the window is active. No LaunchLens daemon or local web server.

## Build and launch

Requires macOS 14 or newer, a current Xcode installation with Swift 5.9 or later, and a recent stable Rust toolchain with Cargo. The reference build was tested on Apple silicon. The build targets the current machine's architecture.

```sh
git clone https://github.com/energypantry/LaunchLens.git
cd LaunchLens
./build.sh
open build/LaunchLens.app
```

The script builds the Rust helper, assembles the icon, compiles the native UI and signs the local bundle ad hoc.
It does not install a privileged helper. This is a source build, not an Apple-notarized distribution.
To keep the app, move it to your Applications folder. No Codex account is needed for the service browser.

## Why counts differ from System Settings

The default scan reads individual property lists in `~/Library/LaunchAgents`, `/Library/LaunchAgents` and
`/Library/LaunchDaemons`. It matches launchd state by label and domain rather than by the order of rows.
Empty placeholders, symlinked files, unsupported plists and files without usable labels are skipped.
The optional **App registrations** button asks macOS for supplementary background items via `sfltool dumpbtm`.
macOS may ask for administrator authentication. These extra records are view-only, refreshed on request,
and deduplicated by label. They may be stale. The app does not enumerate every process or Apple system job.

**Waiting** is normal for a scheduled job. **Running** means a PID was reported, not that the service is healthy.
CPU and memory refer to the main process only. A file's birth date can change after copying or an update;
it is not proof of an installation date. Calendar and missing-script detection are best effort.

## Controls and recovery

Only eligible, current-user LaunchAgents can be changed. System daemons, shared agents, Apple labels and
unverified entries are view-only. The UI confirms actions. The Rust helper re-reads the file and checks ownership,
path, label, fingerprint, PID, loaded state and disable override before acting. No shell command is assembled from a label.

| Action | Effect |
| --- | --- |
| Pause | Unload this job for the current login. Does not freeze a process in memory. |
| Disable | Record a launchd disable override and unload the job. |
| Enable & load | Remove the override if present and load the definition. The job follows its original triggers. |
| Run now / Restart | Request a run or terminate and restart the selected job. Can trigger real work. |
| Archive | Move an unloaded definition out of LaunchAgents. Does not uninstall software or delete data. |
| Restore | Return the definition without replacing an existing file. Enable separately if previously disabled. |

Archive location: `~/Library/Application Support/LaunchLens/Archive/`. Moves require the same volume.
**Restore archived jobs before removing the support folder.** Vendor apps can recreate jobs. An archive contains
the original plist, which might include private configuration. Never publish it.
A job can exit between inspection and control; refresh after any error instead of repeatedly starting it.

## Personal descriptions

Save a UTF-8 JSON dictionary at `~/Library/Application Support/LaunchLens/Descriptions.json` and reopen the app.
Keys are exact launchd labels. Keep this file outside the repository.

```json
{
  "org.example.inventory": {
    "en": "Saves a local inventory every morning.",
    "zh": "每天早上保存一份本地清单。"
  }
}
```

## Optional Codex assistance

**Ask Codex** previews a small summary: job label, scope, state, last exit, a missing-file flag and schedule.
Labels can identify private projects. Nothing is sent automatically. **Send to Codex** invokes a locally installed,
signed-in Codex CLI with a temporary working directory, ephemeral session, read-only sandbox and user config ignored.
It requests advice, not automatic changes. The CLI may use a network service and your account quota.
No plist body, full command line, raw log or environment dump is attached by LaunchLens.

For a hands-on repair, **Copy repair request & open Codex** copies a request using the same summary and opens the
registered Codex app if available. Review and paste it into a conversation. The request asks for approval before edits.
You can use this route without the embedded CLI. Review sensitive labels before sharing.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
./build.sh
```

Run tests as a regular user in a logged-in macOS session. The integration test uses a temporary home directory
and an unloaded sample plist; lifecycle tests simulate launchctl. No test starts a real job.
The Rust CLI emits JSON over standard output; SwiftUI calls the bundled helper directly.
See [Apple's background-task overview](https://support.apple.com/guide/deployment/depdca572563/web)
for the system model. Output formats of macOS command-line tools can change between releases.

[MIT license](LICENSE)
