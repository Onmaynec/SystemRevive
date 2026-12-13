#!/bin/sh
# CI only: real Cargo install/uninstall using an isolated temporary HOME.
set -eu
umask 077
repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
if [ -z "${CARGO_HOME:-}" ]; then CARGO_HOME="$HOME/.cargo"; fi
if [ -z "${RUSTUP_HOME:-}" ]; then RUSTUP_HOME="$HOME/.rustup"; fi
export CARGO_HOME RUSTUP_HOME
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
HOME="$tmp"
export HOME
root="$HOME/.local/share/systemrevive"
mkdir -p "$root/bin"
printf '%s\n' 'unrelated file' > "$root/bin/srv"
if sh "$repo/scripts/install-termux.sh"; then
    echo 'Installer overwrote unrelated alias unexpectedly' >&2
    exit 1
fi
test "$(cat "$root/bin/srv")" = 'unrelated file'
rm -- "$root/bin/srv"
sh "$repo/scripts/install-termux.sh"
test -L "$root/bin/srv"
test "$("$root/bin/srv" --version)" = "$("$repo/target/release/systemrevive" --version)"
printf '%s\n' '[devices]' > "$HOME/devices.toml"
mkdir "$HOME/backup"
printf '%s\n' 'preserve' > "$HOME/backup/payload"
sh "$repo/scripts/uninstall-termux.sh"
test ! -e "$root/bin/systemrevive"
test ! -L "$root/bin/srv"
test "$(cat "$HOME/devices.toml")" = '[devices]'
test "$(cat "$HOME/backup/payload")" = 'preserve'
echo 'Installer lifecycle PASS'
