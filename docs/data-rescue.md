# Data Rescue Foundation (alpha.8)

Only copy files you own or are authorized to access. The controller requires an existing authenticated Linux SSH or authorized Android ADB profile. SSH host verification stays enabled. Android uses shell -T (no PTY), and targets need test, cat and sha256sum. No root, elevation, writes or deletion on the target.

```sh
systemrevive backup linux /home/operator/document.pdf rescued-linux --timeout 120
systemrevive backup phone '/sdcard/Documents/my file.txt' rescued-phone --max-mib 128 --timeout 120
systemrevive backup-verify rescued-linux --json
```

Destination must be a new directory in a trusted private local parent. On Unix permissions are 0700 for the directory and 0600 for files, subject to filesystem behavior. Do not use shared external storage or untrusted concurrently modified paths. A backup contains payload.bin and manifest.json. The manifest records the source path, device ID, transport, size, SHA-256, pre/post remote checksums and completion time. It is not signed or encrypted. It may contain sensitive information. Verify compares the payload to the manifest locally, without connecting or requiring a profile. It does not authenticate an altered manifest or prove current remote contents.

The source path must be absolute POSIX ASCII with simple names, spaces and parentheses; no traversal, shell metacharacters or leaf symlink. Parent symlinks can resolve normally. Source is required to be a regular file at each command's check; remote changes between checks are not prevented. Matching hashes detect ordinary transfer corruption and most concurrent file changes, not adversarial targets or atomic filesystem snapshots. No directory copy, Windows transfer, sparse-file preservation, metadata preservation, restore, resume or encryption yet. The size limit applies to received bytes; remote hashing can read the source independently and each command has its own timeout. On failure/cancellation cleanup is best effort; abrupt termination can leave an incomplete directory, which must never be treated as a verified backup. No existing destination is overwritten. Verify assumes local files are not being concurrently replaced; a manifest is a completion marker, not a transaction journal.

Exit 0 on success; runtime failures return 1 with an error message (JSON if requested). Ctrl-C returns 130. Remote file access depends on the authenticated account and target Android restrictions.
