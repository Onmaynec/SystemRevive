# Recovery execution (alpha.9)

Only use on a device you own or administer with permission. The only executable recovery operation is Android force-stop for a third-party package installed for active user 0. This is not an app restart or repair guarantee. It can interrupt background tasks and lose unsaved work. Save work first. No root, elevation, uninstall, data clearing, service restart, reboot, or arbitrary command execution.

```sh
systemrevive recovery-preview phone com.example.app
# Review the device, package, risk and confirmation printed above.
systemrevive recovery-apply phone com.example.app --confirm CONFIRMATION_FROM_PREVIEW --journal recovery.jsonl
```

The preview does not mutate the target. It requires an authorized ADB profile, reported hardware serial, matching third-party inventory, package version and explicit user 0 stopped/installed state. Unsupported OEM formats and already-stopped apps are rejected. Confirmation is a deterministic SHA-256 fingerprint of operation and observed state, not a secret, signature, authentication method, one-time token or expiry mechanism. It can be reused if state is identical. ADB device identity is best-effort based on reported identifiers, not attestation. There is a residual race between preflight and dispatch. Only use on trusted devices and do not change the connection while executing.

The apply command repeats preflight, checks the exact confirmation, creates a new JSONL journal (0600 on Unix, subject to filesystem support), records approval and dispatch intent before invoking the fixed force-stop command, then verifies that the same reported device and app version now report stopped. Store the journal in a private trusted directory; no overwrite. An abrupt termination or cancellation after dispatch may leave only the dispatching record; outcome is unknown, inspect the device manually. Timeout/nonzero command exit is not proof that nothing happened. No automatic retries. No automatic rollback; reopen the app manually and verify the original problem. A verified stopped flag does not demonstrate repair success. Exit 0 for verified state, 2 for unknown/inconclusive dispatch outcome, 1 for runtime/preflight/journal errors, 130 for cancellation. A journal error after dispatch may mean the action happened. No remote operations are automatically executed from diagnostic plans. No Windows/Linux execution or file restore yet.

Real Android behavior remains unverified. Mock tests simulate the command rather than invoking a real device.
