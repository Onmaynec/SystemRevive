# История изменений SystemRevive

## v0.1.0-rc.4 — Android Distribution & Final Acceptance

- Кросс-линковка нативного ARM64 Android бинарника через Android NDK (API 26); проверка ELF AArch64 и Android linker64.
- Отдельный Android ARM64 архив, проверка состава и SHA-256 при сборке и публикации, локальный сценарий приёмки с явным путём к бинарнику.
- Русскоязычное руководство запуска готового пакета; без заявления о подтверждённом исполнении в Termux.
- RC.3 CI, RustSec и публикация пройдены, все 13 предыдущих релизов доступны.
- [Описание выпуска](docs/releases/v0.1.0-rc.4.md).

## v0.1.0-rc.3 — Release Readiness

- Сквозные mock SSH сценарии Windows/Linux: диагностика, планы, события, отказ host key, повреждённые данные памяти, отсутствие утечки текста journal.
- Отклонение повторных записей служб, интерфейсов и failed units; регрессия Windows reboot marker.
- Проверка содержимого и SHA-256 пакетов, ELF x86_64, версии исходников и запуск упакованного Linux бинарника в CI.
- Проверка уже опубликованных исторических тегов без зависимости от повторных запусков старых CI. Cargo.lock синхронизирован без изменения сторонних версий.
- [Описание выпуска](docs/releases/v0.1.0-rc.3.md).

Все версии до Foundation Release являются предварительными. История сохранена по исходным коммитам; статус публикации проверяйте в [GitHub Releases](https://github.com/Onmaynec/SystemRevive/releases).

## v0.1.0-rc.2 — Quality & Compatibility

- Cargo.lock на 112 пакетов, locked CI, Android ARM64 cargo check, lifecycle установки, RustSec, обработка пустых ADB-ответов, исправления recovery и TUI.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/49052600246); CI и RustSec прошли; Android cross-check не равен запуску в Termux. Реальная приёмка и лицензия не завершены.
- [Описание выпуска](docs/releases/v0.1.0-rc.2.md).

## v0.1.0-rc.1 — Foundation Stabilization

- Ограничения SSH, проверка файлов профилей, исправления TUI и журналирования, install/uninstall, srv, приёмка, генерация lockfile в CI.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/49051811340); 39 тестов пройдены; в исходном коммите lockfile отсутствует, установка заблокирована.
- [Описание выпуска](docs/releases/v0.1.0-rc.1.md).

## v0.1.0-alpha.10 — Interactive Terminal Workstation

- Ratatui/Crossterm: выбор целей, отменяемая диагностика, планы, отчёты, журнал и проверка backup, экспорт без перезаписи.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/49051267327); Изменения профилей, создание backup и apply остаются CLI-only; реальный TUI не испытан.
- [Описание выпуска](docs/releases/v0.1.0-alpha.10.md).

## v0.1.0-alpha.9 — Recovery Execution Engine

- Preview и подтверждение force-stop стороннего Android-приложения, повторная проверка, JSONL-журнал, проверка stopped, mock ADB.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/49051012844); Только user 0; риск потери несохранённого, нет автоматического отката, подтверждение не одноразовое.
- [Описание выпуска](docs/releases/v0.1.0-alpha.9.md).

## v0.1.0-alpha.8 — Data Rescue Foundation

- Потоковое копирование отдельного файла Linux/Android, SHA-256 до/после и локальное чтение, манифест, backup-verify, mock SSH.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/49050817589); Нет Windows transfer, каталогов, resume, restore, шифрования; реальные передачи не проверены.
- [Описание выпуска](docs/releases/v0.1.0-alpha.8.md).

## v0.1.0-alpha.7 — Unified Diagnostic Engine

- Общий типизированный каталог десяти правил, покрытие probes, состояния правил, rules и универсальный plan.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/48776478910); Внешних rule packs нет; exit 2 включает неполные доказательства; предупреждение само по себе не ошибка.
- [Описание выпуска](docs/releases/v0.1.0-alpha.7.md).

## v0.1.0-alpha.6 — Linux Rescue Foundation

- Linux: ядро, дистрибутив, память, нагрузка, блоки/inode, uptime, число интерфейсов, systemd failed units, journal metadata и обнаружение пакетных менеджеров.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/48775842667); Целостность пакетов и доступность сети не проверяются; реальная цель не испытана.
- [Описание выпуска](docs/releases/v0.1.0-alpha.6.md).

## v0.1.0-alpha.5 — Windows Rescue Foundation

- Windows: структурированные OS/build, RAM, системный диск, пять служб, признаки перезагрузки; до 50 событий за сутки, правила и план.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/48522614092); Только чтение; совместимость Windows PowerShell и реальный SSH ещё не испытаны.
- [Описание выпуска](docs/releases/v0.1.0-alpha.5.md).

## v0.1.0-alpha.4 — Android Application & Recovery Toolkit

- Исправление компиляции alpha.3, анализ версии и объявленных разрешений приложения, проверка возможностей и рекомендательные планы восстановления.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/48522083147); Фактические grants не определяются; план не выполняет ремонт.
- [Описание выпуска](docs/releases/v0.1.0-alpha.4.md).

## v0.1.0-alpha.3 — Android Rescue Foundation

- Диагностика аккумулятора, памяти, Verified Boot; правила низкого заряда, температуры и заполнения /data; списки приложений и crash logs; изменения PowerShell.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/48506946126); CI завершился ошибкой компиляции E0762. Архив только для истории, не рекомендуется устанавливать; исправление в alpha.4.
- [Описание выпуска](docs/releases/v0.1.0-alpha.3.md).

## v0.1.0-alpha.2 — Transport & Diagnostics Hardening

- Типизированные ошибки SSH/ADB, таймаут на процесс, discover-adb, управление профилями с блокировкой, расширенные probes и экспорт JSON без перезаписи.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/48419327330); Классификация ошибок эвристическая; реальные SSH/ADB-сессии не проверены.
- [Описание выпуска](docs/releases/v0.1.0-alpha.2.md).

## v0.1.0-alpha.1 — Foundation

- Каркас Rust CLI, TOML-профили, SSH/ADB с явным выбором цели, doctor/check/diagnose, ограничение вывода и времени, JSON и 7 модульных тестов.
- Проверки: [CI](https://github.com/Onmaynec/SystemRevive/actions/runs/48416072411); Локальная сборка и 7 тестов на ARM64 Termux пройдены; удалённые цели не проверены.
- [Описание выпуска](docs/releases/v0.1.0-alpha.1.md).
