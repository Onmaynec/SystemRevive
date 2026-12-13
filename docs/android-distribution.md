# Нативный пакет Android ARM64

Предварительная сборка для Android ARM64 с целевым API 26 (Android 8.0). Поддержка конкретной версии ОС и Termux ещё требует запуска на устройстве. Это исполняемый CLI, не APK и не Linux x86_64 бинарник. Root не требуется. Нужны штатно установленные openssh и android-tools для диагностики; Rust для запуска готового файла не требуется.

## Получение и проверка

Откройте https://github.com/Onmaynec/SystemRevive/releases и скачайте для одной версии systemrevive-VERSION-android-arm64.tar.gz и SHA256SUMS. Если версия ещё не опубликована, не используйте неподтверждённые сторонние архивы.

Переместите файлы в приватный каталог Termux. Сравните результат sha256sum архива с соответствующей строкой SHA256SUMS из того же официального релиза. SHA-256 проверяет целостность, не подлинность издателя. Распакуйте только после совпадения. Пример для RC.4 из каталога, где находятся загруженные файлы:

```sh
sha256sum systemrevive-0.1.0-rc.4-android-arm64.tar.gz
grep 'systemrevive-0.1.0-rc.4-android-arm64.tar.gz$' SHA256SUMS
```

После ручной проверки совпадения:

```sh
mkdir "$HOME/systemrevive-rc4"
tar -xzf systemrevive-0.1.0-rc.4-android-arm64.tar.gz -C "$HOME/systemrevive-rc4"
cd "$HOME/systemrevive-rc4"
./systemrevive --version
./systemrevive doctor
sh acceptance-local.sh ./systemrevive
./systemrevive tui
```

Если каталог уже существует, используйте новый каталог, не перезаписывайте старый. Не запускайте файл из общей памяти Android (noexec и ограничения прав). Для проверки нужны ssh и adb: pkg install openssh android-tools. Сценарий приёмки не подключается к удалённым целям и использует временный профиль. При ошибке сохраните обезличенный вывод и не заявляйте совместимость. Удаление готового пакета — вручную удалите только скачанные/распакованные файлы, не профили или backup.

## Разработка

На Linux x86_64 с установленным Android NDK, Rust stable и ANDROID_NDK_HOME (или ANDROID_NDK_LATEST_HOME) выполните sh scripts/build-android.sh. Cargo использует зафиксированный lockfile, NDK clang API 26 и aarch64-linux-android. CI проверяет AArch64 ELF и /system/bin/linker64, контрольные суммы и структуру архивов. Это не тест на реальном Android; успешная линковка не гарантирует работу всех функций.
