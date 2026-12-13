# Foundation RC acceptance

Record the exact commit, Rust version, Android version, architecture, Termux version and sanitized output. Do not publish reports containing private paths, IDs or logs.

## Local controller (no remote operations)
- cargo build --release --locked and cargo test --workspace --locked
- sh scripts/acceptance-local.sh (requires ssh and adb installed)
- Install and uninstall using scripts, verify srv alias and preservation of existing profiles/data.
- Launch tui, test compact portrait/landscape, arrows, path prompts, cancellation, and terminal restoration. Verify non-interactive invocation is rejected.

## Authorized real targets (manual, explicit)
- SSH Windows and Linux: verify independently obtained host keys, configure key authentication, check and diagnose, then events and advisory plans. Try deliberately unreachable target and untrusted key separately.
- Android: authorized wireless ADB, check, diagnose, package inventory, app metadata and opt-in crash logs. Check offline/unauthorized behavior.
- Data rescue: copy a small non-sensitive binary file from Linux and Android, verify locally, compare SHA-256 independently, check no overwrite and deliberate corruption using a disposable copy.
- Recovery: use a disposable third-party test app with no unsaved work. Review preview, verify invalid confirmation causes no action, apply with a new journal, verify stopped state and reopen manually. Never test against a critical app.
- Confirm all commands preserve intended boundaries; record any unknown outcomes, do not retry blindly.

## Release gates
- All automated checks green on exact candidate commit with Cargo.lock committed.
- Local ARM64 acceptance and actual target tests documented.
- Review license selection with owner, safety limitations, dependency advisories, compatibility and release notes.
- No stable tag or published release before gates are met. Unsupported functions remain explicitly out of scope.

## RC.2 automated gates

- Locked metadata, tests and release build with no Cargo.lock changes.
- Isolated Linux installer lifecycle (alias collision, actual installation, version, uninstall, preserved data).
- aarch64-linux-android cargo check: cross-target type checking only, not Android linking or execution.
- RustSec dependency audit: review findings before stable release; a successful audit is not a complete security review.
