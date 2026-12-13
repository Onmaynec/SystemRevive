# Termux installation (RC)

Install dependencies manually: pkg install git rust openssh android-tools. Clone the repository to private Termux home, review the scripts, and run:

```sh
sh scripts/install-termux.sh
export PATH="$HOME/.local/share/systemrevive/bin:$PATH"
srv --version
srv tui
```

The installer requires a committed Cargo.lock and builds with cargo install --locked. It uses a dedicated Cargo root under HOME, creates the srv symlink without overwriting unrelated paths, and does not edit shell startup files or install packages. Use a trusted private HOME; concurrent modifications are not supported. If an existing installation conflicts, inspect it instead of forcing overwrite. The profile path still defaults to devices.toml in the current directory; use --config to select a profile explicitly. No configuration is automatically created.

Uninstall with sh scripts/uninstall-termux.sh. Cargo removes its tracked binary and the script removes only the expected srv symlink. It does not delete user data or shell configuration. If Cargo is unavailable or the installation is damaged, inspect the dedicated root manually; never recursively delete arbitrary paths.

This is a release candidate; actual Termux installation and TUI behavior require acceptance.

RC.2 includes the workspace lockfile and CI exercises the actual installation/uninstallation scripts in an isolated Linux HOME. The installer uses the workspace target directory to reuse build artifacts. This does not establish Termux device compatibility; manual installation acceptance remains required.
