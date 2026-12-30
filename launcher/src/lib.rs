//! Точка входа Winger Dash Launcher для Android (NativeActivity + eframe/egui).

mod apksign;
mod app;
mod backend;
mod consts;
#[cfg(target_os = "android")]
mod platform;
mod state;
mod theme;
mod ui;

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let platform = platform::Platform::new(app.clone());
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Winger Dash",
        options,
        Box::new(move |cc| Ok(Box::new(app::LauncherApp::new(cc, platform)))),
    );
    if let Err(e) = result {
        eprintln!("[wdps] eframe::run_native: {e}");
    }
}
