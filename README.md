# SystemRevive

<p align="center"><b>Диагностируй. Восстанавливай. Возвращай к жизни.</b></p>

[![Rust CI](https://github.com/Onmaynec/SystemRevive/actions/workflows/ci.yml/badge.svg)](https://github.com/Onmaynec/SystemRevive/actions/workflows/ci.yml) [![Аудит зависимостей](https://github.com/Onmaynec/SystemRevive/actions/workflows/dependency-audit.yml/badge.svg)](https://github.com/Onmaynec/SystemRevive/actions/workflows/dependency-audit.yml) [![Релизы](https://img.shields.io/github/v/release/Onmaynec/SystemRevive?include_prereleases)](https://github.com/Onmaynec/SystemRevive/releases)

**v0.1.0-rc.4 — Android Distribution & Final Acceptance** · карманная рабочая станция диагностики и восстановления на Android / Termux.

[Документация](docs/README.md) · [Релизы](https://github.com/Onmaynec/SystemRevive/releases) · [Дорожная карта](docs/roadmap.md) · [История изменений](CHANGELOG.md)

> Кандидат на выпуск, не стабильная версия. Управляйте только собственными или явно разрешёнными устройствами. Реальные удалённые сценарии ещё требуют приёмки.

## Что работает

- SSH для Windows и Linux, авторизованный ADB для Android, локальные TOML-профили.
- Диагностика ОС, памяти, накопителей, служб, батареи, приложений и журналов; единый каталог из десяти правил.
- Проверка полноты данных, JSON-отчёты и рекомендательные планы без автоматического ремонта.
- Спасение отдельных файлов Linux/Android с SHA-256 до и после передачи, локальная проверка манифеста.
- Ограниченное восстановление Android: force-stop стороннего приложения после предпросмотра, явного подтверждения и журналирования.
- Интерактивный TUI на Ratatui, установка для текущего пользователя, алиас srv.

## Быстрый запуск в Termux

```sh
pkg update
pkg install git rust openssh android-tools
git clone https://github.com/Onmaynec/SystemRevive.git
cd SystemRevive
cargo build --release --locked
./target/release/systemrevive doctor
./target/release/systemrevive tui
```

Для сохранения команды в PATH используйте [установщик](docs/installation.md). Для подключения создайте профиль с реальными разрешёнными адресами и настройте SSH/ADB заранее: [руководство](docs/termux.md). Пример профиля — [examples/devices.toml](examples/devices.toml).

## Основные команды

| Команда | Назначение |
|---|---|
| doctor / devices / discover-adb | Инструменты и известные устройства |
| profile add-ssh / add-adb / validate / remove | Локальные профили |
| check / diagnose / rules / plan | Диагностика, правила и рекомендации |
| android-packages / android-logs / android-app / android-app-plan / android-capabilities | Android |
| windows-events / windows-plan | Windows |
| linux-events / linux-packages / linux-plan | Linux |
| backup / backup-verify | Спасение и проверка файлов |
| recovery-preview / recovery-apply | Подтверждаемая остановка Android-приложения |
| tui | Терминальная рабочая станция |

## Проверки и выпуск

```sh
cargo test --workspace --locked
cargo build --release --locked
sh scripts/acceptance-local.sh
```

История предварительных выпусков восстанавливается по исходным коммитам. Новые версии публикуются автоматизированным workflow после проверок CI и RustSec точного коммита main. Исторические alpha и RC.1–RC.2 доступны как исходники, RC.3 — также Linux x86_64. С RC.4 предусмотрен отдельный Android ARM64 пакет; фактическое наличие проверяйте в Releases. [Политика релизов](docs/release-process.md) · [Матрица приёмки](docs/acceptance.md).

## Ограничения

USB OTG, Fastboot, загрузочная среда, восстановление файлов на удалённое устройство, рекурсивный backup и автоматическое устранение неисправностей Windows/Linux пока не реализованы. Отчёты могут содержать чувствительные данные. [Безопасность](SECURITY.md).

## Лицензия

MIT предложена, но ещё не утверждена владельцем. До появления LICENSE не следует считать проект распространяемым на условиях MIT.

[Участие в разработке](CONTRIBUTING.md) · [Документация](docs/README.md)

RC.3: интеграционные проверки Windows/Linux через mock SSH и проверка состава, версии, ELF-архитектуры и SHA-256 релизных архивов. [Описание выпуска](docs/releases/v0.1.0-rc.3.md). Исторические 12 предварительных релизов опубликованы; RC.3 публикуется после CI при наличии прав.

## Нативный пакет Android ARM64

RC.4 добавляет кросс-линковку Android NDK с целевым API 26 и отдельный релизный TAR.GZ для Android ARM64. Это предварительный CLI-бинарник, не APK. После успешной публикации загрузите пакет из Releases и следуйте [руководству](docs/android-distribution.md). Реальное исполнение на устройстве ещё требует приёмки.
