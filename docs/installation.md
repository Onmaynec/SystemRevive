# Установка и удаление в Termux

[Документация](README.md)

Установите зависимости вручную: pkg install git rust openssh android-tools. Клонируйте репозиторий в приватный HOME и изучите скрипты.

```sh
sh scripts/install-termux.sh
export PATH="$HOME/.local/share/systemrevive/bin:$PATH"
srv --version
srv tui
```

Установщик требует Cargo.lock, запускает cargo install --locked, использует выделенный Cargo root в HOME и target проекта, создаёт srv без перезаписи чужого пути. Не редактирует shell startup, не устанавливает пакеты. Доверенный HOME, без конкурентных изменений; при конфликте разберитесь, не применяйте --force. devices.toml остаётся в текущем каталоге, другой путь задаётся --config; профили автоматически не создаются.

Удаление: sh scripts/uninstall-termux.sh. Cargo удаляет отслеживаемый бинарник, скрипт — только ожидаемую ссылку srv. Профили, отчёты, копии, shell-конфигурация сохраняются. При повреждении установки проверяйте выделенный root вручную. Linux CI проверил жизненный цикл RC.2; реальная установка Termux ещё требует приёмки.
