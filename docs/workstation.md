# Interactive Terminal Workstation (alpha.10)

Run systemrevive tui in an interactive terminal. The existing --config and --timeout options apply. --json is not supported for TUI. Device profiles are managed with the existing CLI commands; reload after editing. The interface is keyboard-driven with no automatic remote jobs.

| Key | Action |
| --- | --- |
| Up / Down | Select configured device |
| c | Check connection |
| d / Enter | Collect diagnostics |
| p | Generate non-executable advisory plan |
| r | Reload profiles |
| v | Verify a local backup directory |
| o | View a local JSON report |
| j | View a local JSONL recovery journal |
| s | Save displayed result to a new JSON file (report view) |
| Esc | Cancel running job, close prompt or return to devices |
| q | Quit from idle view |
| Ctrl-C | Cancel job or exit when idle |

Report view supports arrows, PageUp, PageDown and Home. Local path entry supports ordinary characters, backspace, Enter and Esc. The report renderer escapes terminal controls, limits displayed lines and preserves the full in-memory result for export. Local file viewers accept regular UTF-8 files up to 1 MiB in trusted local directories; the journal viewer supports at most 4096 records. They display untrusted historical records and do not authenticate them or query remote state. A journal with dispatching as its final event has an unknown outcome. Viewer cancellation can leave a bounded local read finishing; remote jobs are dropped and local subprocesses use kill-on-drop. No guarantee that a remote command stops on disconnect.

The TUI performs read-only remote checks and local verification/export only. Recovery apply, creating backups and editing profiles remain explicit CLI workflows. No automatic repair. No persistent session database, graphical file browser, mouse support or touchscreen-specific interface yet. Minimum layout 28 columns x 10 rows; larger screens or landscape recommended for key hints. Terminal restoration is attempted on normal exit/errors, not guaranteed on forced termination. If needed, use reset in the shell. Real-device Termux keyboard and layout compatibility are untested.

RC.2 accepts upper- or lowercase shortcut letters outside path entry and bounds report scrolling to estimated wrapped content. The minimum layout is now 28 columns x 12 rows.
