//! Общие константы лаунчера Winger Dash для Android.

pub const APP_NAME: &str = "Winger Dash";
pub const LAUNCHER_VERSION: &str = "1.3";
pub const LAUNCHER_VERSION_FULL: &str = env!("CARGO_PKG_VERSION");

/// Страница игры на Google Drive.
pub const GAME_PAGE_URL: &str =
    "https://drive.google.com/file/d/1NXwFf9N-Kqt-Aidp1WtbQOLEhJ-M7Sae/view?usp=sharing";
/// Прямая ссылка для скачивания APK игры.
pub const GAME_DOWNLOAD_URL: &str =
    "https://drive.usercontent.google.com/download?id=1NXwFf9N-Kqt-Aidp1WtbQOLEhJ-M7Sae&export=download&confirm=t";
pub const GAME_FILE_ID: &str = "1NXwFf9N-Kqt-Aidp1WtbQOLEhJ-M7Sae";
/// Имя файла, которое отдаёт Google Drive.
pub const GAME_ARCHIVE_NAME: &str = "Winger Dash-Android-2.2.apk";

/// Пакет и главная активность игры (нужны для запуска без иконки на рабочем столе).
pub const GAME_PACKAGE: &str = "com.mathieu.winger000000";
pub const GAME_ACTIVITY: &str = "com.mathieu.winger000000.GeometryJump";

pub const DISCORD_URL: &str = "https://dsc.gg/wdps";
pub const REPO_URL: &str = "https://github.com/WingerOpenSource/android";
pub const RELEASES_URL: &str = "https://github.com/WingerOpenSource/android/releases";
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/WingerOpenSource/android/releases?per_page=10";
/// Имя APK-ассета лаунчера в GitHub Release (используется для самообновления).
pub const UPDATE_APK_ASSET: &str = "WingerDashLauncher.apk";

/// Коды ошибок, которые показываются пользователю (написание сохранено как в ТЗ).
pub mod errors {
    pub const INVALID_SERVER: &str = "IVALID_SERVER";
    pub const DEL_ERR: &str = "DEL_ERR";
    pub const CONNECT_ERR: &str = "CONNECT_ERR";

    pub fn describe(code: &str) -> &'static str {
        match code {
            INVALID_SERVER => tr!(
                "Не удалось связаться с сервером и установить игру",
                "Could not reach the server and install the game"
            ),
            DEL_ERR => tr!("Не удалось удалить игру", "Could not delete the game"),
            CONNECT_ERR => tr!("Не удалось связаться с localhost", "Could not connect to localhost"),
            _ => tr!("Неизвестная ошибка", "Unknown error"),
        }
    }
}
