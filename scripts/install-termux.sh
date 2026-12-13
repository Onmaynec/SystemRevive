#!/bin/sh
# Explicit, unprivileged install into a dedicated user-owned Cargo root.
set -eu
umask 077
repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
root="$HOME/.local/share/systemrevive"
alias_path="$root/bin/srv"
if [ ! -f "$repo/Cargo.lock" ] || [ -L "$repo/Cargo.lock" ]; then
    printf '%s\n' 'Cargo.lock missing; refusing an unlocked installation.' >&2
    exit 1
fi
command -v cargo >/dev/null 2>&1 || { printf '%s\n' 'Install Rust first (pkg install rust).' >&2; exit 1; }
if [ -L "$root" ] || [ -L "$root/bin" ]; then
    printf '%s\n' 'Install root and bin must not be symlinks.' >&2
    exit 1
fi
if [ -e "$alias_path" ] || [ -L "$alias_path" ]; then
    if [ ! -L "$alias_path" ] || [ "$(readlink "$alias_path")" != systemrevive ]; then
        printf '%s\n' 'Existing srv path is not our alias; refusing to overwrite.' >&2
        exit 1
    fi
fi
mkdir -p "$root"
# Cargo tracks installed packages. Never pass --force or modify shell startup files.
CARGO_TARGET_DIR="$repo/target" cargo install --locked --path "$repo/crates/systemrevive" --root "$root"
if [ ! -L "$alias_path" ]; then ln -s systemrevive "$alias_path"; fi
"$root/bin/systemrevive" --version
printf '%s\n' 'Installed. Add to your current shell with:' 'export PATH="$HOME/.local/share/systemrevive/bin:$PATH"' 'Then run: srv --help'
