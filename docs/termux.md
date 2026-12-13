# Руководство по Termux

[Документация](README.md) · [Установка](installation.md)

Основной контроллер — Android ARM64 с Termux. Используйте поддерживаемый источник Termux и приватный домашний каталог. Удалённые устройства должны быть доступны и разрешены владельцем.

```sh
pkg update
pkg install git rust openssh android-tools
git clone https://github.com/Onmaynec/SystemRevive.git
cd SystemRevive
cargo build --release --locked
./target/release/systemrevive doctor
```

Далее systemrevive означает путь к собранному или установленному бинарнику. Создайте профиль с настоящими значениями вместо примеров:

```sh
systemrevive profile add-ssh linux linux 192.168.1.10 operator
systemrevive profile add-ssh windows windows 192.168.1.20 operator
systemrevive discover-adb
systemrevive profile add-adb phone SERIAL
systemrevive profile validate
systemrevive devices
```

SSH требует заранее настроенный ключ/агент и независимо проверенный отпечаток ключа хоста в known_hosts. Конфигурационные файлы SSH игнорируются, пароль не запрашивается, поддерживаются простые имена хостов и IPv4. ADB: сопрягите устройства через штатный интерфейс беспроводной отладки и adb; укажите точный serial из adb devices. discover-adb не сканирует сеть и не выполняет pairing. По умолчанию профиль — devices.toml в текущем каталоге, другой путь задаётся --config. Изменения профиля переписывают TOML без комментариев; дубликаты запрещены, используется соседний lock. При аварийном завершении удаляйте оставшийся lock вручную только после проверки отсутствия писателя.

## Диагностика и платформы

```sh
systemrevive check linux
systemrevive diagnose phone --json
systemrevive diagnose windows --output windows.json
systemrevive rules
systemrevive plan linux
systemrevive android-packages phone
systemrevive android-logs phone --output crash.json
systemrevive android-app phone com.example.app
systemrevive android-app-plan phone com.example.app
systemrevive android-capabilities phone
systemrevive windows-events windows
systemrevive windows-plan windows
systemrevive linux-events linux
systemrevive linux-packages linux
systemrevive linux-plan linux
```

- Android: батарея, температура, память, Verified Boot, /data, версия и модель; сторонние пакеты, до 100 строк/записей crash-buffer, объявленные разрешения (не grants). Пустой успешный список или буфер допустим. Журналы собираются явно; лимит потока 64 КиБ.
- Windows: PowerShell 5.1/CIM, версия, системный диск, память, пять служб, два признака ожидающей перезагрузки, до 50 критических/ошибочных событий за 24 часа без текстов сообщений. Остановленная служба не обязательно неисправна. Повышения прав нет.
- Linux: /proc, /etc/os-release, df, inode, число интерфейсов (не связность сети), failed units только при PID 1 systemd, до 50 доступных journal-событий приоритетов 0–3 за сутки без текстов; наличие менеджеров пакетов не означает их исправность.

Планы не исполняют команды. Ошибки SSH/ADB классифицируются эвристически по английскому выводу; неизвестные ошибки имеют общий код. --timeout действует на каждый subprocess (1–120 с), не на всю сессию. --output создаёт новый файл, не перезаписывает существующий; храните отчёты приватно. JSON schema v1 экспериментальна, --json не покрывает ошибки синтаксиса clap и отмену.

| Код | Значение |
|---|---|
| 0 | Запрошенные проверки завершены; не гарантия здоровья |
| 1 | Ошибка конфигурации, выполнения или локальной операции |
| 2 | Неполные данные/неопределённый итог, также ошибки аргументов clap |
| 130 | Отмена Ctrl-C |

См. [диагностический движок](diagnostic-engine.md), [спасение данных](data-rescue.md), [восстановление](recovery.md), [TUI](workstation.md). Ручная приёмка после alpha.1 отложена.
