#!/bin/sh
set -eu
root="$HOME/.local/share/systemrevive"
alias_path="$root/bin/srv"
if [ -L "$root" ] || [ -L "$root/bin" ]; then
    printf '%s\n' 'Unexpected symlink at install root; refusing.' >&2
    exit 1
fi
if [ ! -d "$root" ]; then printf '%s\n' 'Install root not found.'; exit 0; fi
cargo uninstall --root "$root" systemrevive
if [ -L "$alias_path" ] && [ "$(readlink "$alias_path")" = systemrevive ]; then rm -- "$alias_path"; fi
printf '%s\n' 'Uninstalled executable. Profiles, backups, reports and journals were not removed.'
