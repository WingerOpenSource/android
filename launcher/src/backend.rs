//! Фоновые задачи: загрузка игры с Google Drive, подготовка и установка APK,
//! запуск/остановка игры, удаление, проверка и установка обновлений лаунчера.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::apksign;
use crate::consts::*;
use crate::platform::{
    Platform, INSTALL_STATUS_NONE, INSTALL_STATUS_PENDING_USER_ACTION, INSTALL_STATUS_SUCCESS,
};
use crate::state::*;

pub struct Backend {
    pub platform: Arc<Platform>,
    pub shared: Arc<Mutex<Shared>>,
    pub ctx: egui::Context,
}

enum WorkerAbort {
    Cancelled,
    Failed(AppError),
}

fn fail(code: &str, detail: impl Into<String>) -> WorkerAbort {
    WorkerAbort::Failed(AppError::new(code, detail))
}

fn update_task(shared: &Arc<Mutex<Shared>>, ctx: &egui::Context, f: impl FnOnce(&mut Task)) {
    {
        let mut s = shared.lock().unwrap();
        if let Some(t) = s.task.as_mut() {
            f(t);
        }
    }
    ctx.request_repaint();
}

pub fn format_bytes(bytes: u64) -> String {
    let units = if crate::i18n::is_english() {
        ["B", "KB", "MB", "GB", "TB"]
    } else {
        ["Б", "КБ", "МБ", "ГБ", "ТБ"]
    };
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < units.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        trf!("{bytes} Б", "{bytes} B")
    } else {
        format!("{value:.1} {}", units[unit])
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn extract_input_value(html: &str, name: &str) -> Option<String> {
    let needle = format!("name=\"{name}\"");
    let pos = html.find(&needle)?;
    let tag_start = html[..pos].rfind('<').unwrap_or(0);
    let tag_end = html[pos..].find('>').map(|i| pos + i).unwrap_or(html.len());
    let tag = &html[tag_start..tag_end];
    let vpos = tag.find("value=\"")? + "value=\"".len();
    let rest = &tag[vpos..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

fn build_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(format!("WingerDashLauncher/{LAUNCHER_VERSION} (Android)"))
        .connect_timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|e| trf!("HTTP клиент: {e}", "HTTP client: {e}"))
}

impl Backend {
    pub fn new(platform: Arc<Platform>, ctx: egui::Context) -> Arc<Self> {
        let shared = Arc::new(Mutex::new(Shared::new(
            platform.is_game_installed(),
            platform.can_request_package_installs(),
        )));
        let backend = Arc::new(Self {
            platform,
            shared,
            ctx,
        });
        backend.clone().start_monitor();
        backend
    }

    // ------------------------------------------------------------------
    // Мониторинг состояния (установленность игры, результаты установки)
    // ------------------------------------------------------------------
    fn start_monitor(self: Arc<Self>) {
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(600));
            let installed = self.platform.is_game_installed();
            let status = self.platform.install_status();
            let can_install = self.platform.can_request_package_installs();
            let mut changed = false;
            let mut check_running = false;
            {
                let mut s = self.shared.lock().unwrap();
                if s.installed != installed {
                    s.installed = installed;
                    changed = true;
                }
                if s.can_install != can_install {
                    s.can_install = can_install;
                    changed = true;
                }
                // Пользователь нажал жёлтую «Остановить» во время ожидания системного диалога.
                let cancel_wait = s
                    .task
                    .as_ref()
                    .map(|t| {
                        matches!(t.kind, TaskKind::Install | TaskKind::UpdateInstall)
                            && t.cancel.load(Ordering::Relaxed)
                    })
                    .unwrap_or(false);
                if cancel_wait {
                    s.task = None;
                    s.pending_install = false;
                    s.pending_update = false;
                    s.auto_launch_at = None;
                    s.show_toast(tr!("Установка остановлена", "Installation stopped"), ToastKind::Info);
                    changed = true;
                }

                if s.pending_install {
                    if status == INSTALL_STATUS_SUCCESS {
                        s.pending_install = false;
                        s.task = None;
                        s.installed = true;
                        s.auto_launch_at = Some(Instant::now());
                        s.show_toast(tr!("Игра установлена", "The game is installed"), ToastKind::Success);
                        changed = true;
                    } else if status != INSTALL_STATUS_NONE
                        && status != INSTALL_STATUS_PENDING_USER_ACTION
                    {
                        s.pending_install = false;
                        s.task = None;
                        match status {
                            3 => s.show_toast(tr!(
                                "Установка отменена",
                                "Installation cancelled"
                            ), ToastKind::Info),
                            2 => {
                                s.show_toast(
                                    tr!(
                                        "Разрешите установку неизвестных приложений",
                                        "Allow installing unknown apps"
                                    ),
                                    ToastKind::Error,
                                );
                                drop(s);
                                self.platform.open_install_permission_settings();
                                changed = true;
                                continue;
                            }
                            other => {
                                s.error = Some(AppError::new(
                                    errors::INVALID_SERVER,
                                    trf!("Система отклонила APK игры (код {other})", "The system rejected the game APK (code {other})"),
                                ));
                            }
                        }
                        changed = true;
                    }
                }

                if s.pending_update && status != INSTALL_STATUS_NONE {
                    if status == INSTALL_STATUS_SUCCESS {
                        s.pending_update = false;
                        s.task = None;
                        s.show_toast(tr!("Обновление установлено", "Update installed"), ToastKind::Success);
                        changed = true;
                    } else if status != INSTALL_STATUS_PENDING_USER_ACTION {
                        s.pending_update = false;
                        s.task = None;
                        if status != 3 {
                            s.error = Some(AppError::new(
                                errors::CONNECT_ERR,
                                trf!("Не удалось установить обновление (код {status})", "Could not install the update (code {status})"),
                            ));
                        }
                        changed = true;
                    }
                }

                if s.pending_uninstall && !s.installed {
                    s.pending_uninstall = false;
                    s.show_toast(tr!("Игра удалена", "The game was deleted"), ToastKind::Success);
                    changed = true;
                }

                if s.auto_launch_at.is_some() && s.running {
                    s.auto_launch_at = None;
                }
                if s.running {
                    check_running = true;
                }
            }
            if check_running {
                if !self.platform.is_game_process_running() {
                    let mut s = self.shared.lock().unwrap();
                    if s.running {
                        s.running = false;
                        changed = true;
                    }
                }
            }
            if changed {
                self.ctx.request_repaint();
            }
        });
    }

    /// Вызывается, когда окно лаунчера снова получает фокус (возврат из игры / установщика).
    pub fn on_resume(self: &Arc<Self>) {
        let installed = self.platform.is_game_installed();
        let can_install = self.platform.can_request_package_installs();
        let mut auto_launch = false;
        {
            let mut s = self.shared.lock().unwrap();
            s.installed = installed;
            s.can_install = can_install;
            if s.running && !self.platform.is_game_process_running() {
                s.running = false;
            }
            if let Some(at) = s.auto_launch_at {
                if at.elapsed() < Duration::from_secs(20)
                    && s.installed
                    && !s.running
                    && s.task.is_none()
                    && !s.pending_install
                {
                    auto_launch = true;
                }
                s.auto_launch_at = None;
            }
        }
        if auto_launch {
            self.start_play();
        }
        self.ctx.request_repaint();
    }

    // ------------------------------------------------------------------
    // Установка игры
    // ------------------------------------------------------------------
    pub fn start_install(self: &Arc<Self>) {
        let cancel = {
            let mut s = self.shared.lock().unwrap();
            if s.busy() || s.installed {
                return;
            }
            if !s.can_install {
                drop(s);
                self.platform.open_install_permission_settings();
                let mut s = self.shared.lock().unwrap();
                s.show_toast(tr!(
                    "Разрешите установку неизвестных приложений",
                    "Allow installing unknown apps"
                ), ToastKind::Info);
                drop(s);
                self.ctx.request_repaint();
                return;
            }
            s.error = None;
            s.pending_uninstall = false;
            let cancel = Arc::new(AtomicBool::new(false));
            s.task = Some(Task {
                kind: TaskKind::Download,
                title: tr!("Загрузка игры…", "Downloading the game…").into(),
                detail: tr!("Подключение к серверу…", "Connecting to the server…").into(),
                fraction: None,
                cancel: cancel.clone(),
                session_id: None,
            });
            cancel
        };
        self.ctx.request_repaint();
        let this = self.clone();
        std::thread::spawn(move || {
            let work = this.platform.work_dir().join("wdps");
            this.install_worker(work, cancel);
        });
    }

    fn install_worker(self: Arc<Self>, work: PathBuf, cancel: Arc<AtomicBool>) {
        let outcome: Result<(), WorkerAbort> = (|| {
            let _ = std::fs::remove_dir_all(&work);
            std::fs::create_dir_all(&work).map_err(|e| {
                fail(
                    errors::DEL_ERR,
                    trf!("Не удалось подготовить папку для загрузки: {e}", "Could not prepare the download folder: {e}"),
                )
            })?;
            let src = work.join("game.apk");
            self.download_to(GAME_DOWNLOAD_URL, &src, &cancel, TaskKind::Download)?;

            if cancel.load(Ordering::Relaxed) {
                return Err(WorkerAbort::Cancelled);
            }
            update_task(&self.shared, &self.ctx, |t| {
                t.kind = TaskKind::Prepare;
                t.title = tr!("Подготовка игры…", "Preparing the game…").into();
                t.detail = tr!(
                    "Скрываем иконку с рабочего стола и подписываем APK",
                    "Hiding the home screen icon and signing the APK"
                ).into();
                t.fraction = None;
            });
            let signed = work.join("game-signed.apk");
            let to_install = match apksign::hide_from_home_screen(&src, &signed) {
                Ok(_) => signed,
                Err(e) => {
                    // Запасной вариант: устанавливаем исходный APK как есть.
                    eprintln!("[wdps] перепаковка не удалась: {e}");
                    src
                }
            };
            if cancel.load(Ordering::Relaxed) {
                return Err(WorkerAbort::Cancelled);
            }
            update_task(&self.shared, &self.ctx, |t| {
                t.kind = TaskKind::Install;
                t.title = tr!("Установка игры…", "Installing the game…").into();
                t.detail = tr!(
                    "Подтвердите установку в системном окне",
                    "Confirm the installation in the system dialog"
                ).into();
                t.fraction = None;
            });
            self.platform
                .install_apk(&to_install)
                .map_err(|e| fail(errors::CONNECT_ERR, e))?;
            {
                let mut s = self.shared.lock().unwrap();
                s.pending_install = true;
                if let Some(t) = s.task.as_mut() {
                    t.kind = TaskKind::Install;
                    t.title = tr!("Установка игры…", "Installing the game…").into();
                    t.detail = tr!(
                        "Подтвердите установку в системном окне",
                        "Confirm the installation in the system dialog"
                    ).into();
                    t.fraction = None;
                }
            }
            self.ctx.request_repaint();
            Ok(())
        })();

        match outcome {
            Ok(()) => {}
            Err(WorkerAbort::Cancelled) => {
                let _ = std::fs::remove_dir_all(&work);
                let mut s = self.shared.lock().unwrap();
                s.task = None;
                s.show_toast(tr!("Загрузка остановлена", "Download stopped"), ToastKind::Info);
                drop(s);
                self.ctx.request_repaint();
            }
            Err(WorkerAbort::Failed(e)) => {
                let _ = std::fs::remove_dir_all(&work);
                let mut s = self.shared.lock().unwrap();
                s.task = None;
                s.error = Some(e);
                drop(s);
                self.ctx.request_repaint();
            }
        }
    }

    /// Скачивает файл по ссылке (с обработкой страницы подтверждения Google Drive).
    fn download_to(
        &self,
        url: &str,
        dest: &Path,
        cancel: &AtomicBool,
        kind: TaskKind,
    ) -> Result<(), WorkerAbort> {
        let client = build_client().map_err(|e| fail(errors::INVALID_SERVER, e))?;
        let mut resp = client
            .get(url)
            .send()
            .map_err(|e| fail(errors::INVALID_SERVER, trf!("Нет связи с сервером: {e}", "Cannot reach the server: {e}")))?;
        if !resp.status().is_success() {
            return Err(fail(
                errors::INVALID_SERVER,
                trf!("Сервер ответил кодом {}", "The server responded with code {}", resp.status().as_u16()),
            ));
        }
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        if content_type.contains("text/html") {
            let body = resp.text().unwrap_or_default();
            let confirm = extract_input_value(&body, "confirm").unwrap_or_default();
            let uuid = extract_input_value(&body, "uuid").unwrap_or_default();
            if confirm.is_empty() {
                return Err(fail(
                    errors::INVALID_SERVER,
                    tr!(
                        "Сервер вернул страницу вместо файла игры",
                        "The server returned a page instead of the game file"
                    ),
                ));
            }
            let sep = if url.contains('?') { '&' } else { '?' };
            let mut retry = format!("{url}{sep}confirm={}", url_encode(&confirm));
            if !uuid.is_empty() {
                retry.push_str(&format!("&uuid={}", url_encode(&uuid)));
            }
            resp = client
                .get(&retry)
                .send()
                .map_err(|e| fail(errors::INVALID_SERVER, trf!("Нет связи с сервером: {e}", "Cannot reach the server: {e}")))?;
            if !resp.status().is_success() {
                return Err(fail(
                    errors::INVALID_SERVER,
                    trf!("Сервер ответил кодом {}", "The server responded with code {}", resp.status().as_u16()),
                ));
            }
        }

        let total = resp.content_length().unwrap_or(0);
        let mut file = std::fs::File::create(dest).map_err(|e| {
            fail(
                errors::DEL_ERR,
                trf!("Не удалось создать файл {}: {e}", "Could not create the file {}: {e}", dest.display()),
            )
        })?;
        let mut buf = vec![0u8; 128 * 1024];
        let mut done: u64 = 0;
        let started = Instant::now();
        let mut last_ui = Instant::now();
        let title = if kind == TaskKind::UpdateDownload {
            tr!("Загрузка обновления…", "Downloading the update…")
        } else {
            tr!("Загрузка игры…", "Downloading the game…")
        };
        loop {
            if cancel.load(Ordering::Relaxed) {
                drop(file);
                return Err(WorkerAbort::Cancelled);
            }
            match resp.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    file.write_all(&buf[..n]).map_err(|e| {
                        fail(errors::DEL_ERR, trf!("Ошибка записи файла: {e}", "File write error: {e}"))
                    })?;
                    done += n as u64;
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    return Err(fail(
                        errors::INVALID_SERVER,
                        trf!("Загрузка прервалась: {e}", "The download was interrupted: {e}"),
                    ))
                }
            }
            if last_ui.elapsed() >= Duration::from_millis(90) {
                let frac = if total > 0 {
                    Some((done as f32 / total as f32).clamp(0.0, 1.0))
                } else {
                    None
                };
                let speed = done as f64 / started.elapsed().as_secs_f64().max(0.001);
                let detail = if total > 0 {
                    trf!(
                        "{} из {} · {}/с", "{} of {} · {}/s",
                        format_bytes(done),
                        format_bytes(total),
                        format_bytes(speed as u64)
                    )
                } else {
                    trf!("{} · {}/с", "{} · {}/s", format_bytes(done), format_bytes(speed as u64))
                };
                update_task(&self.shared, &self.ctx, |t| {
                    t.kind = kind;
                    t.title = title.to_owned();
                    t.detail = detail;
                    t.fraction = frac;
                });
                last_ui = Instant::now();
            }
        }
        let _ = file.flush();
        drop(file);

        if total > 0 && done < total {
            return Err(fail(
                errors::INVALID_SERVER,
                trf!(
                    "Загрузка прервалась: получено {} из {}",
                    "The download was interrupted: received {} of {}",
                    format_bytes(done),
                    format_bytes(total)
                ),
            ));
        }
        // Проверяем сигнатуру ZIP/APK.
        let mut head = [0u8; 4];
        let ok = std::fs::File::open(dest)
            .and_then(|mut f| f.read_exact(&mut head))
            .is_ok()
            && &head == b"PK\x03\x04";
        if !ok {
            return Err(fail(
                errors::INVALID_SERVER,
                tr!(
                    "Сервер вернул не APK игры (повреждённый ответ)",
                    "The server did not return a game APK (corrupted response)"
                ),
            ));
        }
        Ok(())
    }

    /// Жёлтая «Остановить»: отменяет загрузку или ожидание установки.
    pub fn cancel_task(&self) {
        let mut s = self.shared.lock().unwrap();
        if let Some(t) = s.task.as_ref() {
            t.cancel.store(true, Ordering::Relaxed);
        }
        drop(s);
        self.ctx.request_repaint();
    }

    // ------------------------------------------------------------------
    // Запуск / остановка игры
    // ------------------------------------------------------------------
    pub fn start_play(&self) {
        {
            let s = self.shared.lock().unwrap();
            if s.running {
                return;
            }
        }
        match self.platform.launch_game() {
            Ok(()) => {
                let mut s = self.shared.lock().unwrap();
                s.error = None;
                s.running = true;
                s.auto_launch_at = None;
                s.show_toast(tr!("Игра запущена", "The game is running"), ToastKind::Success);
            }
            Err(e) => {
                let mut s = self.shared.lock().unwrap();
                s.error = Some(AppError {
                    code: "LAUNCH_ERR".into(),
                    desc: tr!("Не удалось запустить игру", "Could not start the game").into(),
                    detail: e,
                });
            }
        }
        self.ctx.request_repaint();
    }

    pub fn start_stop_game(&self) {
        let _ = self.platform.stop_game();
        let mut s = self.shared.lock().unwrap();
        s.running = false;
        s.show_toast(tr!("Игра остановлена", "The game was stopped"), ToastKind::Info);
        drop(s);
        self.ctx.request_repaint();
    }

    // ------------------------------------------------------------------
    // Удаление игры (одна кнопка в настройках)
    // ------------------------------------------------------------------
    pub fn start_delete(self: &Arc<Self>) {
        {
            let mut s = self.shared.lock().unwrap();
            if s.task.is_some() {
                return;
            }
            s.error = None;
            s.running = false;
            s.auto_launch_at = None;
        }
        // Локальные файлы игры (недокачанное, временные APK).
        let work = self.platform.work_dir().join("wdps");
        if work.exists() {
            if let Err(e) = std::fs::remove_dir_all(&work) {
                let mut s = self.shared.lock().unwrap();
                s.error = Some(AppError::new(
                    errors::DEL_ERR,
                    trf!("Не удалось удалить {}: {e}", "Could not delete {}: {e}", work.display()),
                ));
                drop(s);
                self.ctx.request_repaint();
                return;
            }
        }
        let installed = self.shared.lock().unwrap().installed;
        if !installed {
            let mut s = self.shared.lock().unwrap();
            s.show_toast(tr!("Игра удалена", "The game was deleted"), ToastKind::Success);
            drop(s);
            self.ctx.request_repaint();
            return;
        }
        let _ = self.platform.stop_game();
        match self.platform.uninstall_game() {
            Ok(()) => {
                let mut s = self.shared.lock().unwrap();
                s.pending_uninstall = true;
            }
            Err(e) => {
                let mut s = self.shared.lock().unwrap();
                s.error = Some(AppError::new(errors::DEL_ERR, e));
            }
        }
        self.ctx.request_repaint();
    }

    // ------------------------------------------------------------------
    // Обновления лаунчера
    // ------------------------------------------------------------------
    pub fn check_updates(self: &Arc<Self>) {
        {
            let mut s = self.shared.lock().unwrap();
            if matches!(s.update, UpdateState::Checking) {
                return;
            }
            s.update = UpdateState::Checking;
        }
        self.ctx.request_repaint();
        let this = self.clone();
        std::thread::spawn(move || {
            let state = fetch_latest_release();
            {
                let mut s = this.shared.lock().unwrap();
                s.update = state;
            }
            this.ctx.request_repaint();
        });
    }

    /// Жёлтая «Обновить»: скачивает APK новой версии лаунчера и устанавливает его.
    pub fn start_update(self: &Arc<Self>, apk_url: String, version: String) {
        let cancel = {
            let mut s = self.shared.lock().unwrap();
            if s.busy() {
                return;
            }
            if !s.can_install {
                drop(s);
                self.platform.open_install_permission_settings();
                let mut s = self.shared.lock().unwrap();
                s.show_toast(tr!(
                    "Разрешите установку неизвестных приложений",
                    "Allow installing unknown apps"
                ), ToastKind::Info);
                drop(s);
                self.ctx.request_repaint();
                return;
            }
            s.error = None;
            let cancel = Arc::new(AtomicBool::new(false));
            s.task = Some(Task {
                kind: TaskKind::UpdateDownload,
                title: trf!("Обновление до {version}…", "Updating to {version}…"),
                detail: tr!("Загрузка обновления лаунчера", "Downloading the launcher update").into(),
                fraction: None,
                cancel: cancel.clone(),
                session_id: None,
            });
            cancel
        };
        self.ctx.request_repaint();
        let this = self.clone();
        std::thread::spawn(move || {
            this.update_worker(&apk_url, cancel);
        });
    }

    fn update_worker(self: Arc<Self>, apk_url: &str, cancel: Arc<AtomicBool>) {
        let dir = self.platform.files_dir().join("update");
        let outcome: Result<(), WorkerAbort> = (|| {
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).map_err(|e| {
                fail(
                    errors::DEL_ERR,
                    trf!("Не удалось подготовить папку обновления: {e}", "Could not prepare the update folder: {e}"),
                )
            })?;
            let apk = dir.join("update.apk");
            self.download_to(apk_url, &apk, &cancel, TaskKind::UpdateDownload)?;
            if cancel.load(Ordering::Relaxed) {
                return Err(WorkerAbort::Cancelled);
            }
            update_task(&self.shared, &self.ctx, |t| {
                t.kind = TaskKind::UpdateInstall;
                t.title = tr!("Установка обновления…", "Installing the update…").into();
                t.detail = tr!(
                    "Подтвердите установку в системном окне",
                    "Confirm the installation in the system dialog"
                ).into();
                t.fraction = None;
            });
            self.platform
                .install_apk(&apk)
                .map_err(|e| fail(errors::CONNECT_ERR, e))?;
            {
                let mut s = self.shared.lock().unwrap();
                s.pending_update = true;
                if let Some(t) = s.task.as_mut() {
                    t.kind = TaskKind::UpdateInstall;
                    t.title = tr!("Установка обновления…", "Installing the update…").into();
                    t.detail = tr!(
                        "Подтвердите установку в системном окне",
                        "Confirm the installation in the system dialog"
                    ).into();
                    t.fraction = None;
                }
            }
            self.ctx.request_repaint();
            Ok(())
        })();

        match outcome {
            Ok(()) => {}
            Err(WorkerAbort::Cancelled) => {
                let _ = std::fs::remove_dir_all(&dir);
                let mut s = self.shared.lock().unwrap();
                s.task = None;
                s.show_toast(tr!(
                    "Загрузка обновления остановлена",
                    "Update download stopped"
                ), ToastKind::Info);
                drop(s);
                self.ctx.request_repaint();
            }
            Err(WorkerAbort::Failed(e)) => {
                let _ = std::fs::remove_dir_all(&dir);
                let mut s = self.shared.lock().unwrap();
                s.task = None;
                s.error = Some(e);
                drop(s);
                self.ctx.request_repaint();
            }
        }
    }
}

fn fetch_latest_release() -> UpdateState {
    let client = match reqwest::blocking::Client::builder()
        .user_agent(format!("WingerDashLauncher/{LAUNCHER_VERSION} (Android)"))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(25))
        .build()
    {
        Ok(c) => c,
        Err(_) => return UpdateState::Failed,
    };
    let resp = match client
        .get(RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
    {
        Ok(r) => r,
        Err(_) => return UpdateState::Failed,
    };
    if !resp.status().is_success() {
        return UpdateState::Failed;
    }
    let text = match resp.text() {
        Ok(t) => t,
        Err(_) => return UpdateState::Failed,
    };
    let json: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return UpdateState::Failed,
    };
    let Some(arr) = json.as_array() else {
        return UpdateState::Failed;
    };
    let rel = arr
        .iter()
        .find(|r| {
            r.get("draft").and_then(|v| v.as_bool()) != Some(true)
                && r.get("prerelease").and_then(|v| v.as_bool()) != Some(true)
        })
        .or_else(|| arr.first());
    let Some(rel) = rel else {
        return UpdateState::Latest(LAUNCHER_VERSION.to_owned());
    };
    let tag = rel
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches('v')
        .to_owned();
    if tag.is_empty() {
        return UpdateState::Failed;
    }
    if !version_newer(&tag, LAUNCHER_VERSION) {
        return UpdateState::Latest(tag);
    }
    let apk_url = rel
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                let name = a.get("name").and_then(|n| n.as_str()).unwrap_or("");
                let url = a.get("browser_download_url").and_then(|u| u.as_str())?;
                if name == UPDATE_APK_ASSET || (name.contains("Launcher") && name.ends_with(".apk"))
                {
                    Some(url.to_owned())
                } else {
                    None
                }
            })
        });
    match apk_url {
        Some(apk_url) => UpdateState::Newer {
            version: tag,
            apk_url,
        },
        None => UpdateState::Failed,
    }
}

pub fn version_newer(candidate: &str, current: &str) -> bool {
    fn parts(v: &str) -> Vec<u64> {
        v.split(|c: char| c == '.' || c == '-' || c == '+' || c == '_')
            .take_while(|p| p.chars().all(|c| c.is_ascii_digit()))
            .filter_map(|p| p.parse::<u64>().ok())
            .collect()
    }
    let (a, b) = (parts(candidate), parts(current));
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}
