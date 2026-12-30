# VEYRA для Android

Тестовый APK для ARM64, Android 8.0 и новее, OpenGL ES 3.0. Точка входа — `ANativeActivity_onCreate` в `libveyra.so`. Игра использует обычное разрешение VIBRATE; чувствительных runtime-разрешений не запрашивает.

## Сборка

Понадобятся Linux или macOS, Bash, Rust с Cargo, JDK 17 или 21, `zip`, Android SDK Platform 35, Build Tools 35.0.0 и NDK r27d или r28b. Задайте `ANDROID_HOME` для SDK и `ANDROID_NDK_HOME` для NDK. Из корня проекта выполните

```sh
rustup target add aarch64-linux-android
./tools/android.sh
```

Если библиотека уже собрана под API 26, можно пропустить сборку Rust и использовать системный `readelf` либо указать путь к `llvm-readelf` через переменную `READELF`.

```sh
./tools/android.sh target/aarch64-linux-android/release/libveyra.so
```

Скрипт проверяет архитектуру, точку входа и выравнивание сегментов ELF, упаковывает библиотеку без сжатия, выравнивает архив по 16 КиБ и проверяет подпись. Для локальных тестов он повторно использует автоматически созданный ключ в `~/.config/veyra/debug.p12` или `$XDG_CONFIG_HOME/veyra/debug.p12`. Ключ с тестовым паролем нельзя использовать для публикации. Для обновления уже установленного приложения понадобится тот же ключ.

## Установка и запуск по USB

При наличии Android Platform Tools и включённой отладки по USB выполните

```sh
adb install -r target/android/veyra-arm64.apk
adb shell am start -W -n kz.veyra.drive.alpha/android.app.NativeActivity
```

Проверка пакета во время сборки не проверяет запуск на устройстве. Отдельно проверьте выход из фона, смену ориентации между двумя горизонтальными положениями, вырез экрана и одновременные касания.

## Установка рядом со старой альфой

Если старый тестовый сертификат недоступен, не удаляйте рабочую игру ради тестирования. Для отдельного пакета \`kz.veyra.drive.preview.v041\` с тем же содержимым:

\`\`\`sh
VEYRA_SIDE_BY_SIDE=1 ./tools/android.sh target/aarch64-linux-android/release/libveyra.so
\`\`\`

Результат: \`target/android/veyra-preview-arm64.apk\`. На телефоне появится отдельное приложение VEYRA 0.4.1 Preview. Это тестовый APK; он не заменяет производственную схему подписи.
