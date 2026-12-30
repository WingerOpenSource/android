//! Точка входа установщика Winger Dash Launcher (NativeActivity + eframe/egui).

mod app;
#[cfg(target_os = "android")]
mod platform;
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
        "Winger Dash Installer",
        options,
        Box::new(move |cc| Ok(Box::new(app::InstallerApp::new(cc, platform)))),
    );
    if let Err(e) = result {
        eprintln!("[wdps-installer] eframe::run_native: {e}");
    }
}
