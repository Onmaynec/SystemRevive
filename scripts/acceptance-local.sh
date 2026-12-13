#!/bin/sh
# Safe local checks; never connects to any configured remote target.
set -eu
umask 077
repo=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
bin="${1:-$repo/target/release/systemrevive}"
case "$bin" in /*) ;; *) bin="$PWD/$bin";; esac
[ -x "$bin" ] || { printf '%s\n' 'Build the release binary first.' >&2; exit 1; }
tmp=$(mktemp -d)
trap 'rm -f -- "$tmp/devices.toml" "$tmp/devices.toml.lock" "$tmp/devices.toml.lock.tmp"; rmdir -- "$tmp"' EXIT
"$bin" --version
"$bin" --help
"$bin" doctor --json
"$bin" rules --json
"$bin" --config "$tmp/devices.toml" profile add-adb example mock-serial
"$bin" --config "$tmp/devices.toml" profile add-ssh pc linux example.invalid operator
"$bin" --config "$tmp/devices.toml" profile validate
"$bin" --config "$tmp/devices.toml" devices --json
if "$bin" --config "$tmp/devices.toml" profile add-adb example other; then echo 'Duplicate accepted unexpectedly' >&2; exit 1; fi
"$bin" --config "$tmp/devices.toml" profile remove example
"$bin" --config "$tmp/devices.toml" profile remove pc
if "$bin" backup-verify "$tmp/nonexistent"; then echo 'Missing backup accepted unexpectedly' >&2; exit 1; fi
printf '%s\n' 'Local acceptance PASS. No live target operations performed.'
