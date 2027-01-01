//! Графический интерфейс лаунчера Winger Dash (Material Expressive 3, тёмная тема).

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Id, LayerId, Layout, Margin, Order, Rect,
    RichText, Sense, TextureHandle,
};

use crate::i18n::{self, Lang};
use crate::backend::Backend;
use crate::consts::*;
use crate::platform::Platform;
use crate::state::{AppError, Task, TaskKind, Toast, ToastKind, UpdateState};
use crate::theme;
use crate::ui;

struct Snapshot {
    task: Option<Task>,
    error: Option<AppError>,
    toast: Option<Toast>,
    update: UpdateState,
    installed: bool,
    running: bool,
    pending_install: bool,
    pending_uninstall: bool,
    pending_update: bool,
    can_install: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnState {
    Install,
    CancelInstall,
    Play,
    StopGame,
    Update,
    CancelUpdate,
}

pub struct LauncherApp {
    backend: Arc<Backend>,
    platform: Arc<Platform>,
    avatar: Option<TextureHandle>,
    last_instant: Instant,
    started: Instant,
    first_frame: bool,
    content_t: f32,
    settings_open: bool,
    settings_t: f32,
    confirm_delete: bool,
    confirm_t: f32,
    error_t: f32,
    last_error: Option<AppError>,
    btn_bg: Color32,
    btn_inited: bool,
    update_checked: bool,
    storage_permission_checked: bool,
}

fn approach(cur: f32, target: f32, dt: f32, speed: f32) -> f32 {
    let d = target - cur;
    if d.abs() < 0.002 {
        target
    } else {
        cur + d * (1.0 - (-speed * dt).exp())
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let add = |fonts: &mut egui::FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    };
    add(
        &mut fonts,
        "golos",
        include_bytes!("../assets/fonts/GolosText-Regular.ttf"),
    );
    add(
        &mut fonts,
        "golos-medium",
        include_bytes!("../assets/fonts/GolosText-Medium.ttf"),
    );
    add(
        &mut fonts,
        "golos-semibold",
        include_bytes!("../assets/fonts/GolosText-SemiBold.ttf"),
    );
    add(
        &mut fonts,
        "golos-bold",
        include_bytes!("../assets/fonts/GolosText-Bold.ttf"),
    );
    add(
        &mut fonts,
        "golos-black",
        include_bytes!("../assets/fonts/GolosText-Black.ttf"),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "golos".to_owned());
    fonts.families.insert(
        egui::FontFamily::Name("golos-medium".into()),
        vec!["golos-medium".to_owned(), "golos".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name("golos-semibold".into()),
        vec!["golos-semibold".to_owned(), "golos".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name("golos-bold".into()),
        vec!["golos-bold".to_owned(), "golos".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name("golos-black".into()),
        vec!["golos-black".to_owned(), "golos".to_owned()],
    );
    ctx.set_fonts(fonts);
}

fn load_avatar(ctx: &egui::Context) -> Option<TextureHandle> {
    let bytes = include_bytes!("../../wingerdash.jpg");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(
        "avatar",
        color_image,
        egui::TextureOptions::LINEAR,
    ))
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Arc<Platform>) -> Self {
        install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(theme::visuals());
        let avatar = load_avatar(&cc.egui_ctx);
        let backend = Backend::new(platform.clone(), cc.egui_ctx.clone());
        Self {
            backend,
            platform,
            avatar,
            last_instant: Instant::now(),
            started: Instant::now(),
            first_frame: true,
            content_t: 0.0,
            settings_open: false,
            settings_t: 0.0,
            confirm_delete: false,
            confirm_t: 0.0,
            error_t: 0.0,
            last_error: None,
            btn_bg: theme::BLUE,
            btn_inited: false,
            update_checked: false,
            storage_permission_checked: false,
        }
    }

    fn snapshot(&self) -> Snapshot {
        let s = self.backend.shared.lock().unwrap();
        Snapshot {
            task: s.task.clone(),
            error: s.error.clone(),
            toast: s.toast.clone(),
            update: s.update.clone(),
            installed: s.installed,
            running: s.running,
            pending_install: s.pending_install,
            pending_uninstall: s.pending_uninstall,
            pending_update: s.pending_update,
            can_install: s.can_install,
        }
    }
}

fn button_state(s: &Snapshot) -> BtnState {
    if let Some(t) = &s.task {
        return match t.kind {
            TaskKind::Download | TaskKind::Prepare | TaskKind::Install => BtnState::CancelInstall,
            TaskKind::UpdateDownload | TaskKind::UpdateInstall => BtnState::CancelUpdate,
        };
    }
    if matches!(s.update, UpdateState::Newer { .. }) {
        return BtnState::Update;
    }
    if s.running {
        BtnState::StopGame
    } else if s.installed {
        BtnState::Play
    } else {
        BtnState::Install
    }
}

fn button_style(state: BtnState) -> (&'static str, ui::IconFn, Color32, Color32) {
    match state {
        BtnState::Install => (
            tr!("Установить", "Install"),
            ui::icon_download as ui::IconFn,
            theme::BLUE,
            theme::ON_BLUE,
        ),
        BtnState::CancelInstall | BtnState::CancelUpdate => (
            tr!("Остановить", "Stop"),
            ui::icon_stop as ui::IconFn,
            theme::YELLOW,
            theme::ON_YELLOW,
        ),
        BtnState::Play => (
            tr!("Играть", "Play"),
            ui::icon_play as ui::IconFn,
            theme::GREEN,
            theme::ON_GREEN,
        ),
        BtnState::StopGame => (
            tr!("Остановить", "Stop"),
            ui::icon_stop as ui::IconFn,
            theme::RED,
            theme::ON_RED,
        ),
        BtnState::Update => (
            tr!("Обновить", "Update"),
            ui::icon_update as ui::IconFn,
            theme::YELLOW,
            theme::ON_YELLOW,
        ),
    }
}

impl eframe::App for LauncherApp {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx: egui::Context = root_ui.ctx().clone();
        let now = Instant::now();
        let gap = now.duration_since(self.last_instant);
        let dt = gap.as_secs_f32().clamp(0.0, 0.1);
        self.last_instant = now;
        let time = self.started.elapsed().as_secs_f32();

        let focused = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
        });
        if self.first_frame || gap > Duration::from_millis(1200) || focused {
            self.backend.on_resume();
        }
        if self.first_frame {
            self.first_frame = false;
        }
        if !self.storage_permission_checked {
            self.storage_permission_checked = true;
            self.platform.ensure_storage_permission();
        }
        if !self.update_checked && time > 1.0 {
            self.update_checked = true;
            self.backend.check_updates();
        }

        let snap = self.snapshot();
        if let Some(err) = &snap.error {
            if self.last_error.as_ref().map(|e| (&e.code, &e.detail)) != Some((&err.code, &err.detail)) {
                self.last_error = Some(err.clone());
            }
        }

        // Кнопка «Назад» на Android / Escape закрывает верхний слой.
        let back_pressed = ctx.input(|i| {
            i.key_pressed(egui::Key::BrowserBack) || i.key_pressed(egui::Key::Escape)
        });
        if back_pressed {
            if self.confirm_delete {
                self.confirm_delete = false;
            } else if self.settings_open {
                self.settings_open = false;
            } else if snap.error.is_some() {
                self.backend.shared.lock().unwrap().error = None;
            }
        }

        // Анимации.
        self.content_t = approach(self.content_t, 1.0, dt, 3.2);
        self.settings_t = approach(
            self.settings_t,
            if self.settings_open { 1.0 } else { 0.0 },
            dt,
            13.0,
        );
        self.confirm_t = approach(
            self.confirm_t,
            if self.confirm_delete { 1.0 } else { 0.0 },
            dt,
            16.0,
        );
        self.error_t = approach(
            self.error_t,
            if snap.error.is_some() { 1.0 } else { 0.0 },
            dt,
            13.0,
        );

        let state = button_state(&snap);
        let (label, icon, target_bg, target_fg) = button_style(state);
        if !self.btn_inited {
            self.btn_bg = target_bg;
            self.btn_inited = true;
        }
        self.btn_bg = theme::lerp_color(self.btn_bg, target_bg, 1.0 - (-dt * 11.0).exp());
        let btn_bg = self.btn_bg;

        let screen = ctx.content_rect();
        let backend = self.backend.clone();
        let platform = self.platform.clone();

        // Фон рисуем в слое корневого Ui ДО панелей. Отдельный слой с Order::Background
        // и другим Id сортируется по Id выше корневого слоя и перекрывал бы весь интерфейс.
        let bg_painter = root_ui.painter().clone();
        ui::draw_background(&bg_painter, screen, time);

        let mut action: Option<BtnState> = None;
        let mut open_settings = false;
        let mut open_confirm_delete = false;

        // ------------------------------------------------------------------
        // Нижняя панель: прогресс + кнопка состояния игры
        // ------------------------------------------------------------------
        egui::Panel::bottom("state_bar")
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 20,
                        right: 20,
                        top: 0,
                        bottom: 20,
                    }),
            )
            .show_separator_line(false)
            .show(root_ui, |ui| {
                if let Some(task) = &snap.task {
                    let w = ui.available_width();
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 92.0), Sense::hover());
                    let r = Rect::from_min_size(rect.min, vec2(w, 84.0));
                    let p = ui.painter();
                    p.rect_filled(r, CornerRadius::same(26), theme::SURFACE_3);
                    p.text(
                        pos2(r.left() + 18.0, r.top() + 22.0),
                        Align2::LEFT_CENTER,
                        &task.title,
                        ui::font(15.0, "semibold"),
                        theme::TEXT,
                    );
                    p.text(
                        pos2(r.left() + 18.0, r.top() + 43.0),
                        Align2::LEFT_CENTER,
                        &task.detail,
                        ui::font(12.5, "regular"),
                        theme::TEXT_DIM,
                    );
                    let bar = Rect::from_min_max(
                        pos2(r.left() + 18.0, r.bottom() - 22.0),
                        pos2(r.right() - 18.0, r.bottom() - 14.0),
                    );
                    let color = match task.kind {
                        TaskKind::UpdateDownload | TaskKind::UpdateInstall => theme::YELLOW,
                        TaskKind::Prepare => theme::PRIMARY,
                        _ => theme::BLUE,
                    };
                    ui::progress_bar(p, bar, task.fraction, color, time);
                    if let Some(f) = task.fraction {
                        let pct = format!("{}%", (f * 100.0).round() as i32);
                        p.text(
                            pos2(r.right() - 18.0, r.top() + 22.0),
                            Align2::RIGHT_CENTER,
                            pct,
                            ui::font(14.0, "bold"),
                            color,
                        );
                    }
                    ui.add_space(8.0);
                }

                let click = ui::pill_button(
                    ui,
                    "state_btn",
                    vec2(ui.available_width(), 66.0),
                    btn_bg,
                    target_fg,
                    label,
                    Some(icon),
                    ui::font(19.0, "bold"),
                    true,
                );
                if click.clicked() {
                    action = Some(state);
                }
            });

        // ------------------------------------------------------------------
        // Центральная часть
        // ------------------------------------------------------------------
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT))
            .show(root_ui, |ui| {
                // Верхняя строка: длинная кнопка Discord слева от настроек.
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let gear = ui::round_icon_button(
                            ui,
                            "gear",
                            48.0,
                            theme::SURFACE_3,
                            ui::icon_gear,
                            theme::TEXT,
                            25.0,
                        );
                        if gear.clicked() {
                            open_settings = true;
                        }
                        ui.add_space(10.0);
                        let discord_w = (ui.available_width() - 12.0).clamp(150.0, 240.0);
                        let discord = ui::pill_button(
                            ui,
                            "discord_btn",
                            vec2(discord_w, 48.0),
                            theme::DISCORD_BLURPLE,
                            Color32::WHITE,
                            "Discord",
                            Some(ui::icon_discord),
                            ui::font(15.0, "semibold"),
                            true,
                        );
                        if discord.clicked() {
                            platform.open_url(DISCORD_URL);
                        }
                    });
                });

                ui.add_space(8.0);

                // Контент по центру, с плавным появлением при старте.
                let appear = theme::ease_out_back(self.content_t);
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    let avatar_size = (screen.width() * 0.44).clamp(140.0, 208.0);
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(avatar_size + 40.0, avatar_size + 36.0),
                        Sense::hover(),
                    );
                    let breathe = 1.0 + 0.014 * (time * 1.7).sin();
                    let s = avatar_size * (0.86 + 0.14 * appear) * breathe;
                    let r = Rect::from_center_size(rect.center(), vec2(s, s));
                    if let Some(tex) = &self.avatar {
                        ui::draw_avatar(
                            ui.painter(),
                            r,
                            tex.id(),
                            theme::PRIMARY,
                            (s * 0.24) as u8,
                            2.5,
                        );
                    } else {
                        ui.painter()
                            .rect_filled(r, CornerRadius::same((s * 0.24) as u8), theme::SURFACE_3);
                    }

                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("WINGER DASH")
                            .font(ui::font(30.0, "black"))
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(tr!("Лаунчер для Android", "Launcher for Android"))
                            .font(ui::font(14.0, "medium"))
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(12.0);

                    // Чип состояния.
                    let pulse = 0.5 + 0.5 * (time * 3.0).sin();
                    let (chip_text, chip_fg, chip_bg) = if let Some(task) = &snap.task {
                        (
                            task.title.clone(),
                            theme::YELLOW,
                            Color32::from_rgba_unmultiplied(0xFF, 0xC8, 0x45, 40),
                        )
                    } else if let UpdateState::Newer { version, .. } = &snap.update {
                        (
                            trf!("Доступно обновление {version}", "Update {version} is available"),
                            theme::YELLOW,
                            Color32::from_rgba_unmultiplied(0xFF, 0xC8, 0x45, 40),
                        )
                    } else if snap.installed && snap.running {
                        (
                            tr!("Игра запущена", "The game is running").to_owned(),
                            theme::RED,
                            Color32::from_rgba_unmultiplied(0xFF, 0x62, 0x58, 40),
                        )
                    } else if snap.installed {
                        (
                            tr!("Игра установлена", "The game is installed").to_owned(),
                            theme::GREEN,
                            Color32::from_rgba_unmultiplied(0x4B, 0xD8, 0x87, 38),
                        )
                    } else {
                        (
                            tr!("Игра не установлена", "The game is not installed").to_owned(),
                            theme::BLUE,
                            Color32::from_rgba_unmultiplied(0x4C, 0x8D, 0xFF, 38),
                        )
                    };
                    ui::chip(ui, &chip_text, chip_fg, chip_bg, 0.6 + 0.4 * pulse);

                    ui.add_space(16.0);

                    // Карточка «как это работает».
                    let card_w = (screen.width() - 56.0).clamp(260.0, 420.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(0x17, 0x21, 0x1E, 220))
                        .stroke(egui::Stroke::new(1.0, theme::OUTLINE_VARIANT))
                        .corner_radius(CornerRadius::same(26))
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_width(card_w - 32.0);
                            let rows: [(&str, ui::IconFn, &str); 3] = [
                                (
                                    tr!("Установка в один клик", "One-tap install"),
                                    ui::icon_download,
                                    tr!(
                                        "Игра скачивается с Google Drive и сразу открывается установщик",
                                        "The game is downloaded from Google Drive and the installer opens right away"
                                    ),
                                ),
                                (
                                    tr!("Только через лаунчер", "Only through the launcher"),
                                    ui::icon_play,
                                    tr!(
                                        "После установки иконка игры не появляется на рабочем столе",
                                        "The game icon does not appear on the home screen after installation"
                                    ),
                                ),
                                (
                                    tr!("Автообновления", "Automatic updates"),
                                    ui::icon_update,
                                    tr!(
                                        "Новая версия лаунчера скачивается по жёлтой кнопке «Обновить»",
                                        "The yellow “Update” button downloads the new launcher version"
                                    ),
                                ),
                            ];
                            for (i, (title, icon, desc)) in rows.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    let (irect, _) =
                                        ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
                                    let ir = Rect::from_center_size(irect.center(), vec2(36.0, 36.0));
                                    ui.painter().rect_filled(
                                        ir,
                                        CornerRadius::same(13),
                                        Color32::from_rgba_unmultiplied(0x5C, 0xDD, 0xB4, 30),
                                    );
                                    icon(ui.painter(), ir.center(), 20.0, theme::PRIMARY);
                                    ui.add_space(4.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(*title)
                                                .font(ui::font(14.5, "semibold"))
                                                .color(theme::TEXT),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(*desc)
                                                    .font(ui::font(12.0, "regular"))
                                                    .color(theme::TEXT_DIM),
                                            )
                                            .wrap(),
                                        );
                                    });
                                });
                                if i < rows.len() - 1 {
                                    ui.add_space(8.0);
                                }
                            }
                        });

                    ui.add_space(10.0);
                    if !snap.can_install && !snap.installed {
                        let perm = ui::pill_button(
                            ui,
                            "perm_hint",
                            vec2(card_w, 44.0),
                            theme::SURFACE_4,
                            theme::YELLOW,
                            tr!("Разрешить установку приложений", "Allow app installation"),
                            Some(ui::icon_info),
                            ui::font(14.0, "semibold"),
                            true,
                        );
                        if perm.clicked() {
                            platform.open_install_permission_settings();
                        }
                    }
                });
            });

        // ------------------------------------------------------------------
        // Тосты (всплывающие сообщения снизу)
        // ------------------------------------------------------------------
        if let Some(toast) = &snap.toast {
            let age = toast.at.elapsed().as_secs_f32();
            if age < 2.8 {
                let alpha = if age < 0.2 {
                    age / 0.2
                } else if age > 2.3 {
                    ((2.8 - age) / 0.5).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let (fg, bg) = match toast.kind {
                    ToastKind::Info => (theme::TEXT, theme::SURFACE_5),
                    ToastKind::Success => (theme::ON_PRIMARY_CONTAINER, theme::PRIMARY_CONTAINER),
                    ToastKind::Error => (theme::ON_ERROR_CONTAINER, theme::ERROR_CONTAINER),
                };
                let a = (alpha * 255.0) as u8;
                egui::Area::new(Id::new("toast_area"))
                    .order(Order::Tooltip)
                    .anchor(Align2::CENTER_BOTTOM, [0.0, -118.0])
                    .interactable(false)
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), a))
                            .corner_radius(CornerRadius::same(20))
                            .inner_margin(Margin::symmetric(18, 12))
                            .shadow(egui::epaint::Shadow {
                                offset: [0, 6],
                                blur: 24,
                                spread: 0,
                                color: Color32::from_black_alpha((120.0 * alpha) as u8),
                            })
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&toast.text)
                                        .font(ui::font(14.0, "semibold"))
                                        .color(Color32::from_rgba_unmultiplied(
                                            fg.r(),
                                            fg.g(),
                                            fg.b(),
                                            a,
                                        )),
                                );
                            });
                    });
            }
        }

        // ------------------------------------------------------------------
        // Панель настроек (выезжает снизу)
        // ------------------------------------------------------------------
        if self.settings_t > 0.001 {
            let t = theme::ease_out(self.settings_t);
            let dim = ctx.layer_painter(LayerId::new(Order::Middle, Id::new("sheet_dim")));
            dim.rect_filled(screen, 0.0, Color32::from_black_alpha((150.0 * t) as u8));
            if ctx.input(|i| i.pointer.any_click()) {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    let sheet_top = screen.bottom() - (screen.height() * 0.86).min(680.0) * t;
                    if pos.y < sheet_top - 8.0 {
                        self.settings_open = false;
                    }
                }
            }
            let sheet_h = (screen.height() * 0.86).min(680.0);
            let y = screen.bottom() - sheet_h * t;
            let update_text = match &snap.update {
                UpdateState::Idle => tr!("Нажмите, чтобы проверить", "Tap to check").to_owned(),
                UpdateState::Checking => tr!("Проверка…", "Checking…").to_owned(),
                UpdateState::Latest(v) => trf!("Установлена последняя версия ({v})", "The latest version is installed ({v})"),
                UpdateState::Newer { version, .. } => trf!("Доступно обновление {version}", "Update {version} is available"),
                UpdateState::Failed => tr!(
                    "Не удалось проверить обновления",
                    "Could not check for updates"
                ).to_owned(),
            };
            let newer = match &snap.update {
                UpdateState::Newer { version, apk_url } => Some((version.clone(), apk_url.clone())),
                _ => None,
            };
            let installed = snap.installed;
            let can_delete = snap.task.is_none() && !snap.pending_uninstall;
            let mut close_settings = false;
            let mut start_update: Option<(String, String)> = None;
            let mut do_check_update = false;

            egui::Area::new(Id::new("settings_sheet"))
                .order(Order::Foreground)
                .fixed_pos(pos2(screen.left(), y))
                .show(&ctx, |ui| {
                    egui::Frame::new()
                        .fill(theme::SURFACE_2)
                        .corner_radius(CornerRadius {
                            nw: 32,
                            ne: 32,
                            sw: 0,
                            se: 0,
                        })
                        .inner_margin(Margin {
                            left: 20,
                            right: 20,
                            top: 10,
                            bottom: 18,
                        })
                        .show(ui, |ui| {
                            ui.set_width(screen.width() - 40.0);
                            ui.set_min_height(sheet_h - 30.0);
                            let (hr, _) = ui.allocate_exact_size(
                                vec2(screen.width() - 40.0, 16.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                Rect::from_center_size(hr.center(), vec2(40.0, 4.5)),
                                CornerRadius::same(3),
                                theme::OUTLINE,
                            );
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(tr!("Настройки", "Settings"))
                                        .font(ui::font(22.0, "bold"))
                                        .color(theme::TEXT),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui::round_icon_button(
                                        ui,
                                        "sheet_close",
                                        40.0,
                                        theme::SURFACE_4,
                                        ui::icon_close,
                                        theme::TEXT,
                                        18.0,
                                    )
                                    .clicked()
                                    {
                                        close_settings = true;
                                    }
                                });
                            });
                            ui.add_space(8.0);

                            // Версия лаунчера.
                            let _ = ui::settings_row(
                                ui,
                                "row_version",
                                ui::icon_info,
                                tr!("Версия лаунчера", "Launcher version"),
                                "Winger Dash Launcher · Android 11+",
                                Some(LAUNCHER_VERSION),
                                false,
                                true,
                                false,
                            );
                            ui.add_space(6.0);

                            // Язык интерфейса: нажатие переключает русский и английский.
                            let (lang_name, other_lang) = match i18n::current() {
                                Lang::Russian => ("Русский", Lang::English),
                                Lang::English => ("English", Lang::Russian),
                            };
                            if ui::settings_row(
                                ui,
                                "row_language",
                                ui::icon_info,
                                "Язык / Language",
                                "Русский / English",
                                Some(lang_name),
                                false,
                                true,
                                false,
                            )
                            .clicked()
                            {
                                i18n::set(other_lang);
                                platform.save_language(other_lang);
                            }
                            ui.add_space(6.0);

                            // Проверка обновлений.
                            if ui::settings_row(
                                ui,
                                "row_update",
                                ui::icon_update,
                                tr!("Проверить обновления", "Check for updates"),
                                &update_text,
                                None,
                                false,
                                true,
                                true,
                            )
                            .clicked()
                            {
                                if let Some((version, apk_url)) = &newer {
                                    start_update = Some((version.clone(), apk_url.clone()));
                                } else {
                                    do_check_update = true;
                                }
                            }
                            ui.add_space(6.0);

                            // Удаление игры — одной кнопкой.
                            if ui::settings_row(
                                ui,
                                "row_delete",
                                ui::icon_trash,
                                tr!("Удалить игру", "Delete game"),
                                if installed {
                                    tr!("Удалить игру с устройства", "Delete the game from this device")
                                } else {
                                    tr!("Игра не установлена", "The game is not installed")
                                },
                                None,
                                true,
                                can_delete,
                                can_delete,
                            )
                            .clicked()
                            {
                                open_confirm_delete = true;
                            }
                            ui.add_space(6.0);

                            // Discord-сервер.
                            if ui::settings_row(
                                ui,
                                "row_discord",
                                ui::icon_discord,
                                tr!("Discord-сервер", "Discord server"),
                                "dsc.gg/wdps",
                                None,
                                false,
                                true,
                                true,
                            )
                            .clicked()
                            {
                                platform.open_url(DISCORD_URL);
                            }
                            ui.add_space(6.0);

                            // Страница игры на Google Drive.
                            if ui::settings_row(
                                ui,
                                "row_drive",
                                ui::icon_link,
                                tr!("Страница игры", "Game page"),
                                "Google Drive · Winger Dash-Android-2.2.apk",
                                None,
                                false,
                                true,
                                true,
                            )
                            .clicked()
                            {
                                platform.open_url(GAME_PAGE_URL);
                            }
                            ui.add_space(6.0);

                            if ui::settings_row(
                                ui,
                                "row_repo",
                                ui::icon_link,
                                tr!("Исходный код", "Source code"),
                                "github.com/WingerOpenSource/android",
                                None,
                                false,
                                true,
                                true,
                            )
                            .clicked()
                            {
                                platform.open_url(REPO_URL);
                            }

                            ui.add_space(10.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Winger Dash Launcher {LAUNCHER_VERSION} · WingerOpenSource"
                                    ))
                                    .font(ui::font(11.5, "medium"))
                                    .color(theme::TEXT_FAINT),
                                );
                            });
                        });
                });

            if close_settings {
                self.settings_open = false;
            }
            if let Some((version, apk_url)) = start_update {
                self.settings_open = false;
                backend.start_update(apk_url, version);
            }
            if do_check_update {
                backend.check_updates();
            }
        }

        // ------------------------------------------------------------------
        // Подтверждение удаления игры
        // ------------------------------------------------------------------
        if self.confirm_t > 0.001 {
            let t = theme::ease_out(self.confirm_t);
            let dim = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("confirm_dim")));
            dim.rect_filled(screen, 0.0, Color32::from_black_alpha((120.0 * t) as u8));
            let mut close_confirm = false;
            let mut do_delete = false;
            egui::Area::new(Id::new("confirm_dialog"))
                .order(Order::Tooltip)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    let w = (screen.width() - 56.0).clamp(260.0, 380.0);
                    egui::Frame::new()
                        .fill(theme::SURFACE_3)
                        .corner_radius(CornerRadius::same(30))
                        .inner_margin(Margin::same(22))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 10],
                            blur: 40,
                            spread: 0,
                            color: Color32::from_black_alpha((160.0 * t) as u8),
                        })
                        .show(ui, |ui| {
                            ui.set_width(w - 44.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(tr!("Удалить игру?", "Delete the game?"))
                                        .font(ui::font(20.0, "bold"))
                                        .color(theme::TEXT),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            tr!(
                                                "Игра будет удалена с устройства вместе с локальными файлами лаунчера.",
                                                "The game will be deleted from this device together with the launcher's local files."
                                            ),
                                        )
                                        .font(ui::font(13.5, "regular"))
                                        .color(theme::TEXT_DIM),
                                    )
                                    .wrap(),
                                );
                            });
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                let bw = (ui.available_width() - 10.0) * 0.5;
                                if ui::pill_button(
                                    ui,
                                    "confirm_cancel",
                                    vec2(bw, 50.0),
                                    theme::SURFACE_5,
                                    theme::TEXT,
                                    tr!("Отмена", "Cancel"),
                                    None,
                                    ui::font(15.5, "semibold"),
                                    true,
                                )
                                .clicked()
                                {
                                    close_confirm = true;
                                }
                                if ui::pill_button(
                                    ui,
                                    "confirm_delete",
                                    vec2(bw, 50.0),
                                    theme::RED,
                                    theme::ON_RED,
                                    tr!("Удалить", "Delete"),
                                    Some(ui::icon_trash),
                                    ui::font(15.5, "bold"),
                                    true,
                                )
                                .clicked()
                                {
                                    do_delete = true;
                                }
                            });
                        });
                });
            if close_confirm {
                self.confirm_delete = false;
            }
            if do_delete {
                self.confirm_delete = false;
                self.settings_open = false;
                backend.start_delete();
            }
        }

        // ------------------------------------------------------------------
        // Диалог ошибки: код, описание, подробности
        // ------------------------------------------------------------------
        if self.error_t > 0.001 {
            if let Some(err) = self.last_error.clone() {
                let t = theme::ease_out(self.error_t);
                let dim = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("error_dim")));
                dim.rect_filled(screen, 0.0, Color32::from_black_alpha((150.0 * t) as u8));
                let retry = err.code == errors::INVALID_SERVER && !snap.installed && snap.task.is_none();
                let mut close_error = false;
                let mut do_retry = false;
                egui::Area::new(Id::new("error_dialog"))
                    .order(Order::Tooltip)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(&ctx, |ui| {
                        let w = (screen.width() - 48.0).clamp(270.0, 400.0);
                        egui::Frame::new()
                            .fill(theme::SURFACE_3)
                            .corner_radius(CornerRadius::same(30))
                            .inner_margin(Margin::same(22))
                            .shadow(egui::epaint::Shadow {
                                offset: [0, 10],
                                blur: 40,
                                spread: 0,
                                color: Color32::from_black_alpha((170.0 * t) as u8),
                            })
                            .show(ui, |ui| {
                                ui.set_width(w - 44.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new(tr!("Ошибка", "Error"))
                                            .font(ui::font(21.0, "bold"))
                                            .color(theme::TEXT),
                                    );
                                    ui.add_space(6.0);
                                    egui::Frame::new()
                                        .fill(theme::ERROR_CONTAINER)
                                        .corner_radius(CornerRadius::same(12))
                                        .inner_margin(Margin::symmetric(14, 7))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(&err.code)
                                                    .font(ui::font(14.0, "mono"))
                                                    .color(theme::ON_ERROR_CONTAINER),
                                            );
                                        });
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(&err.desc)
                                            .font(ui::font(16.0, "semibold"))
                                            .color(theme::TEXT),
                                    );
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&err.detail)
                                                .font(ui::font(12.5, "regular"))
                                                .color(theme::TEXT_DIM),
                                        )
                                        .wrap(),
                                    );
                                });
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    let bw = if retry {
                                        (ui.available_width() - 10.0) * 0.5
                                    } else {
                                        ui.available_width()
                                    };
                                    if retry {
                                        if ui::pill_button(
                                            ui,
                                            "err_retry",
                                            vec2(bw, 50.0),
                                            theme::PRIMARY,
                                            theme::ON_PRIMARY,
                                            tr!("Повторить", "Retry"),
                                            Some(ui::icon_update),
                                            ui::font(15.5, "bold"),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            do_retry = true;
                                        }
                                    }
                                    if ui::pill_button(
                                        ui,
                                        "err_close",
                                        vec2(bw, 50.0),
                                        theme::SURFACE_5,
                                        theme::TEXT,
                                        tr!("Закрыть", "Close"),
                                        None,
                                        ui::font(15.5, "semibold"),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        close_error = true;
                                    }
                                });
                            });
                    });
                if close_error {
                    backend.shared.lock().unwrap().error = None;
                }
                if do_retry {
                    backend.shared.lock().unwrap().error = None;
                    backend.start_install();
                }
            }
        }

        // ------------------------------------------------------------------
        // Обработка нажатий на кнопку состояния и настроек
        // ------------------------------------------------------------------
        if open_settings {
            if matches!(snap.update, UpdateState::Idle | UpdateState::Failed) {
                backend.check_updates();
            }
            self.settings_open = true;
        }
        if open_confirm_delete {
            self.confirm_delete = true;
        }
        if let Some(act) = action {
            match act {
                BtnState::Install => backend.start_install(),
                BtnState::CancelInstall | BtnState::CancelUpdate => backend.cancel_task(),
                BtnState::Play => backend.start_play(),
                BtnState::StopGame => backend.start_stop_game(),
                BtnState::Update => {
                    if let UpdateState::Newer { version, apk_url } = &snap.update {
                        backend.start_update(apk_url.clone(), version.clone());
                    }
                }
            }
        }

        // Частота перерисовки: анимации/прогресс — 60 к/с, простой — реже.
        let animating = (self.content_t - 1.0).abs() > 0.001
            || self.settings_t > 0.001 && self.settings_t < 0.999
            || self.confirm_t > 0.001 && self.confirm_t < 0.999
            || self.error_t > 0.001 && self.error_t < 0.999
            || snap.task.is_some()
            || snap.toast.as_ref().map(|t| t.at.elapsed() < Duration::from_secs(3)).unwrap_or(false)
            || snap.running;
        ctx.request_repaint_after(if animating {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(200)
        });
    }
}
