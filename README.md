<p align="center">
  <img src="wingerdash.jpg" alt="Winger Dash" width="200" style="border-radius: 28px;">
</p>

<h1 align="center">Winger Dash Launcher — Android</h1>

<p align="center">
  Официальный лаунчер для <b>Android 11+</b> в стиле <b>Material Expressive 3</b>: тёмная тема, плавные анимации,
  установка игры в один клик и запуск только через лаунчер.
</p>

<p align="center">
  <a href="https://github.com/WingerOpenSource/android/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/WingerOpenSource/android?style=for-the-badge&label=release&color=5CDDB4"></a>
  <a href="https://github.com/WingerOpenSource/android/actions/workflows/build.yml"><img alt="Build" src="https://img.shields.io/github/actions/workflow/status/WingerOpenSource/android/build.yml?style=for-the-badge&label=build"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/github/license/WingerOpenSource/android?style=for-the-badge&color=5CDDB4"></a>
  <a href="https://dsc.gg/wdps"><img alt="Discord" src="https://img.shields.io/badge/Discord-dsc.gg%2Fwdps-5865F2?style=for-the-badge&logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://github.com/WingerOpenSource/android/releases/latest"><b>Скачать APK</b></a>
  &nbsp;·&nbsp;
  <a href="https://dsc.gg/wdps"><b>Discord-сервер</b></a>
  &nbsp;·&nbsp;
  <a href="https://drive.google.com/file/d/1NXwFf9N-Kqt-Aidp1WtbQOLEhJ-M7Sae/view?usp=sharing"><b>APK игры</b></a>
</p>

---

> **Язык / Language:** интерфейс доступен на русском и английском. По умолчанию используется язык системы, переключатель — в настройках.
> The interface is available in Russian and English. It follows the system language and can be switched in the settings.

## Возможности

| | |
|---|---|
| **Один APK** | Лаунчер и установщик игры — в одном приложении, отдельный установщик не нужен |
| **Кнопка состояния игры** | Одна большая кнопка внизу сама меняет цвет, надпись и действие |
| **Установка в один клик** | Игра скачивается с Google Drive, подготавливается и сразу открывается системный установщик |
| **Без иконки на рабочем столе** | После установки игра не появляется среди приложений — запуск только через лаунчер |
| **Автозапуск игры** | Сразу после установки лаунчер сам открывает игру |
| **Удаление игры** | Одна кнопка **«Удалить игру»** в настройках |
| **Автообновления** | Если вышла новая версия, вместо «Играть» / «Установить» появляется жёлтая кнопка **«Обновить»** |
| **Настройки** | Версия лаунчера `1.3`, проверка обновлений, удаление игры, ссылки на Discord, Google Drive и GitHub |
| **Доступ к хранилищу** | На Android 11+ при запуске запрашивается разрешение доступа к хранилищу — чтобы после загрузки APK открывался установщик |
| **Discord-сервер** | Длинная кнопка слева от кнопки настроек |
| **Android 11+** | Минимальная версия — Android 11 (API 30), собрано под `arm64-v8a` |

### Кнопка состояния

| Цвет | Надпись | Когда показывается | Действие |
|:---:|---|---|---|
| Синяя | **Установить** | Игра ещё не скачана | Скачивает игру, подготавливает APK и открывает системный установщик |
| Жёлтая | **Остановить** | Игра скачивается / подготавливается / устанавливается | Останавливает загрузку и удаляет недокачанное |
| Зелёная | **Играть** | Игра установлена, но не запущена | Запускает игру (только через лаунчер) |
| Красная | **Остановить** | Игра запущена | Закрывает игру |
| Жёлтая | **Обновить** | Доступна новая версия лаунчера | Скачивает обновление, устанавливает его и переоткрывает приложение |

Во время загрузки над кнопкой показываются этап, процент, объём и скорость.

## Установка

1. Скачайте **`WingerDashLauncher.apk`** со страницы [релизов](https://github.com/WingerOpenSource/android/releases/latest).
2. Откройте файл и установите лаунчер (Android попросит разрешить установку из этого источника).
3. Запустите **Winger Dash** — игра ставится прямо из лаунчера синей кнопкой **«Установить»**.

> При первой установке игры Android попросит разрешить лаунчеру «Установку неизвестных приложений».
> Лаунчер сам откроет нужный экран настроек и продолжит установку после выдачи разрешения.

## Как это работает

- **Загрузка:** APK игры размером ~154 МБ скачивается с Google Drive (`Winger Dash-Android-2.2.apk`) с отображением прогресса и скорости.
- **Подготовка:** лаунчер убирает из манифеста игры категорию `LAUNCHER` (иконка не появляется на рабочем столе), сохраняет выравнивание ZIP и подписывает APK по схеме **APK Signature Scheme v2**.
- **Установка:** APK передаётся системному `PackageInstaller`; при подтверждении игра устанавливается и сразу запускается.
- **Запуск:** игра открывается явным компонентом `com.mathieu.winger000000/com.mathieu.winger000000.GeometryJump`.

## Настройки

Открываются кнопкой-шестерёнкой в правом верхнем углу (слева от неё — кнопка Discord).

- **Версия лаунчера** — `1.3`
- **Проверить обновления** — проверка GitHub Releases; при наличии новой версии — установка по кнопке
- **Удалить игру** — одной кнопкой: удаляет игру с устройства и локальные файлы лаунчера
- **Discord-сервер** — https://dsc.gg/wdps
- **Страница игры** — Google Drive
- **Исходный код** — GitHub

## Ошибки

| Код | Описание | Что делать |
|---|---|---|
| `IVALID_SERVER` | Не удалось связаться с сервером и установить игру | Проверить интернет и повторить установку |
| `DEL_ERR` | Не удалось удалить игру | Закрыть игру и повторить удаление |
| `CONNECT_ERR` | Не удалось связаться с localhost | Перезапустить лаунчер (ошибка локального сервиса установки) |

## Сборка из исходников

Проект написан на **Rust** (eframe/egui + OpenGL ES):

```
.
├─ launcher/      лаунчер (Rust + eframe/egui), java/ — приёмник результата установки
├─ keystore/      ключ подписи APK
├─ scripts/       package_apk.sh — classes.dex, патч hasCode, zipalign, apksigner
│                 patch_manifest.py — включает android:hasCode="true"
└─ .github/workflows/build.yml   сборка и релиз через GitHub Actions
```

Все сборки выполняются в **GitHub Actions** (`ubuntu-latest`, workflow `Build`):

- push в `main` — сборка и загрузка артефакта `WingerDashLauncher.apk`;
- тег вида `v1.1` — дополнительно публикуется GitHub Release с `WingerDashLauncher.apk`.

Сборка вручную (нужны Android SDK, NDK 26 и Java 17):

```bash
cargo install cargo-apk --version 0.10.0 --locked
export ANDROID_HOME=... ANDROID_NDK_HOME=$ANDROID_HOME/ndk/26.3.11579264
export CARGO_APK_RELEASE_KEYSTORE=$PWD/keystore/release.p12 CARGO_APK_RELEASE_KEYSTORE_PASSWORD=wingerdash
cargo apk build --release -p winger-dash-launcher
bash scripts/package_apk.sh target/release/apk/*/WingerDashLauncher*.apk launcher/java dist/WingerDashLauncher.apk
```

## Ссылки

- **APK игры (Google Drive):** https://drive.google.com/file/d/1NXwFf9N-Kqt-Aidp1WtbQOLEhJ-M7Sae/view?usp=sharing
- **Discord:** https://dsc.gg/wdps
- **Релизы:** https://github.com/WingerOpenSource/android/releases
- **Исходники:** https://github.com/WingerOpenSource/android

## История версий

- **v1.3** — обновлена ссылка на APK игры; на Android 11+ при запуске запрашивается разрешение доступа к хранилищу устройства.
- **v1.2** — исправлен пустой экран: фон рисовался в отдельном слое поверх интерфейса; теперь фон рисуется под панелями.
- **v1.1** — исправлено падение при запуске на Android 11 (JNI-исключение при загрузке класса приёмника установки и `hasCode="false"` в манифесте); оставлен один APK — лаунчер, отдельный установщик удалён.
- **v1.0** — первый релиз для Android: лаунчер в стиле Material Expressive 3 (тёмная тема, кнопка состояния игры, Discord, настройки, удаление игры, автообновление) и установщик. Поддержка Android 11+.

## Лицензия

Проект распространяется по лицензии [GNU GPL v3](LICENSE).
