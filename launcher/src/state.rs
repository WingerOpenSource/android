//! Общее состояние лаунчера (разделяется между UI-потоком и фоновыми задачами).

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use crate::consts::errors;

#[derive(Clone, Debug)]
pub struct AppError {
    pub code: String,
    pub desc: String,
    pub detail: String,
}

impl AppError {
    pub fn new(code: &str, detail: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            desc: errors::describe(code).to_owned(),
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub at: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    /// Скачивание APK игры с Google Drive.
    Download,
    /// Перепаковка и подпись APK (скрытие иконки с рабочего стола).
    Prepare,
    /// Передача APK системе (PackageInstaller) и ожидание подтверждения.
    Install,
    /// Скачивание обновления лаунчера.
    UpdateDownload,
    /// Установка обновления лаунчера.
    UpdateInstall,
}

#[derive(Clone, Debug)]
pub struct Task {
    pub kind: TaskKind,
    pub title: String,
    pub detail: String,
    pub fraction: Option<f32>,
    pub cancel: Arc<AtomicBool>,
    pub session_id: Option<i32>,
}

#[derive(Clone, Debug)]
pub enum UpdateState {
    Idle,
    Checking,
    Latest(String),
    Newer { version: String, apk_url: String },
    Failed,
}

pub struct Shared {
    pub task: Option<Task>,
    pub error: Option<AppError>,
    pub toast: Option<Toast>,
    pub update: UpdateState,
    /// Игра установлена (пакет найден).
    pub installed: bool,
    /// Игра запущена (по данным лаунчера / списка процессов).
    pub running: bool,
    /// Ждём результат системной установки игры.
    pub pending_install: bool,
    /// Ждём результат удаления игры.
    pub pending_uninstall: bool,
    /// Ждём результат установки обновления лаунчера.
    pub pending_update: bool,
    /// Момент успешной установки игры: при возврате в лаунчер игру нужно запустить автоматически.
    pub auto_launch_at: Option<Instant>,
    /// Разрешение «Установка неизвестных приложений» выдано.
    pub can_install: bool,
    toast_seq: u64,
}

impl Shared {
    pub fn new(installed: bool, can_install: bool) -> Self {
        Self {
            task: None,
            error: None,
            toast: None,
            update: UpdateState::Idle,
            installed,
            running: false,
            pending_install: false,
            pending_uninstall: false,
            pending_update: false,
            auto_launch_at: None,
            can_install,
            toast_seq: 0,
        }
    }

    pub fn show_toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast_seq = self.toast_seq.wrapping_add(1);
        self.toast = Some(Toast {
            text: text.into(),
            kind,
            at: Instant::now(),
        });
    }

    pub fn busy(&self) -> bool {
        self.task.is_some() || self.pending_install || self.pending_update
    }
}
