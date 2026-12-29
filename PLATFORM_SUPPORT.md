# Платформы Veyra 0.3.1

## Windows x64

MSVC release. GUI работает с обычными правами. Для TUN создаётся отдельный процесс с UAC. Среда установки содержит Wintun и адаптер AmneziaWG. При установке нет автоматического подключения. Хранилище DPAPI находится в %LOCALAPPDATA%/Veyra/vault.v1. ZIP оставляет его на том же месте.

## Linux x86_64

Отладочная сборка для glibc 2.35 и новее. Для хранилища нужен secret-tool и разблокированный Secret Service. Для TUN требуются /dev/net/tun, Polkit с pkexec, iproute2 и системный помощник /usr/libexec/veyra-helper. Запрос Polkit выполняется при запуске TUN. Системный прокси поддерживает GNOME через gsettings. Для других окружений доступен локальный режим. Потребуется графическая среда с поддержкой wgpu.

```sh
cargo zigbuild --target x86_64-unknown-linux-gnu.2.35 --workspace --locked
GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -C vendor/amneziawg-go -trimpath -ldflags "-s -w" -o ../../target/x86_64-unknown-linux-gnu/debug/veyra-awg ./cmd/veyra
python3 packaging/linux/archive.py debug
nfpm package -f packaging/linux/nfpm.yaml -p deb -t dist/Veyra-linux-amd64.deb
nfpm package -f packaging/linux/nfpm.yaml -p rpm -t dist/Veyra-linux-x86_64.rpm
```

В установочные пакеты входят три исполняемых файла, значок, ярлык и лицензии. Для сборки переносимого AppImage на Linux есть packaging/linux/appimage.sh и требуется appimagetool. Кросс-сборка на Windows использует упаковщик packaging/linux/image с проверкой SHA-256 загрузчика и чтением файлов SquashFS после записи. Перед запуском AppImage на Linux выдайте файлу право исполнения. Помощник с повышенными правами всегда берётся из /usr/libexec. В переносном режиме без системного пакета доступны прокси.

## Android

Android 9 и новее, ARM64. Требуются SDK 36, NDK 27.2.12479018, Rust aarch64-linux-android, Go 1.25+, Gradle 8.11.1 и JDK 17 или 21. Android Studio открывает проект android. Для подготовки нативных библиотек и сборок на Windows запустите в отдельном процессе PowerShell команду `pwsh -File android/build.ps1`. При необходимости передайте путь к gradle.bat через -Gradle. Gradle собирает APK и Android App Bundle задачами :app:assembleDebug и :app:bundleDebug. APK подписан отладочным ключом. Полученный AAB не подписан. Для публикации нужен отдельный ключ.

VpnService работает в foreground, предоставляет TUN и исключает сам клиент из перехвата. Защита сокетов выполняется через VpnService.protect. Ключ хранилища создаётся в Android Keystore. Импорт и экспорт используют системный выбор документов. Плитка реализована через TileService с системным разрешением BIND_QUICK_SETTINGS_TILE. Для Android 13+ предусмотрена кнопка запроса добавления плитки. В более ранних версиях используйте редактор быстрых настроек.

Физические устройства, UAC, Polkit, пакеты после установки и реальные соединения в этой итерации не проверялись.

## Повторная сборка AppImage

Для сборки вне Linux нужен [type2-runtime](https://github.com/AppImage/type2-runtime/releases/tag/continuous) для x86_64, идентификатор ресурса GitHub 657374641 и SHA-256 617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46. Архив привязан к этой ревизии загрузчика. Выполните из корня проекта после кросс-сборки Linux команду `cargo run --locked --manifest-path packaging/linux/image/Cargo.toml --target-dir target/image -- .research/runtime-x86_64`. Исполняется только локальный упаковщик. Лицензия загрузчика включена в образ.

Android 0.3.1 получает отступы системных панелей, клавиатуры и вырезов экрана через WindowInsets на Android 11 и новее. На Android 9 и 10 используется стандартное размещение окна. Режимы выбора приложений используют addAllowedApplication и addDisallowedApplication в VpnService.Builder. При пустом списке разрешённых приложений запуск блокируется.
