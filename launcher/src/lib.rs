//! Точка входа Winger Dash Launcher для Android (NativeActivity + eframe/egui).

#[macro_use]
mod i18n;

mod apksign;
mod app;
mod backend;
mod consts;
#[cfg(target_os = "android")]
mod platform;
mod state;
mod theme;
mod ui;

/// Пишет строку в `Android/data/com.wingerdash.launcher/files/wdps-diag.log`,
/// чтобы можно было понять, на каком шаге завершился запуск.
#[cfg(target_os = "android")]
fn diag(app: &winit::platform::android::activity::AndroidApp, line: &str, truncate: bool) {
    use std::io::Write;
    if let Some(dir) = app
        .external_data_path()
        .or_else(|| app.internal_data_path())
    {
        let path = dir.join("wdps-diag.log");
        if truncate {
            let _ = std::fs::write(&path, "");
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = writeln!(f, "{line}");
        }
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    diag(&app, "android_main: start", true);
    let platform = platform::Platform::new(app.clone());
    diag(&app, "android_main: platform ready", false);
    i18n::set(platform.saved_language());
    let options = eframe::NativeOptions {
        android_app: Some(app.clone()),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Winger Dash",
        options,
        Box::new(move |cc| Ok(Box::new(app::LauncherApp::new(cc, platform)))),
    );
    match &result {
        Ok(()) => diag(&app, "android_main: run_native finished", false),
        Err(e) => diag(&app, &format!("android_main: run_native error: {e}"), false),
    }
}
