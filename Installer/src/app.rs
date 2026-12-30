//! Интерфейс установщика Winger Dash Launcher (Material Expressive 3, пошаговая установка).

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Id, LayerId, Layout, Margin, Order, Rect,
    RichText, Sense, TextureHandle,
};

use crate::platform::{
    Platform, INSTALL_STATUS_ABORTED, INSTALL_STATUS_BLOCKED, INSTALL_STATUS_NONE,
    INSTALL_STATUS_PENDING_USER_ACTION, INSTALL_STATUS_SUCCESS, LAUNCHER_PACKAGE,
};
use crate::theme;
use crate::ui;

pub const LAUNCHER_VERSION: &str = "1.0";
pub const INSTALLER_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Welcome,
    Permission,
    Installing,
    Done,
}

struct State {
    step: Step,
    can_install: bool,
    launcher_installed: bool,
    installing: bool,
    pending_install: bool,
    task_title: String,
    task_detail: String,
    fraction: Option<f32>,
    error: Option<String>,
}

pub struct InstallerApp {
    platform: Arc<Platform>,
    state: Arc<Mutex<State>>,
    avatar: Option<TextureHandle>,
    last_instant: Instant,
    started: Instant,
    first_frame: bool,
    content_t: f32,
    last_step: Step,
    check_t: f32,
    permission_auto_started: bool,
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

impl InstallerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, platform: Arc<Platform>) -> Self {
        install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(theme::visuals());
        let avatar = load_avatar(&cc.egui_ctx);

        let state = Arc::new(Mutex::new(State {
            step: Step::Welcome,
            can_install: platform.can_request_package_installs(),
            launcher_installed: platform.is_package_installed(LAUNCHER_PACKAGE),
            installing: false,
            pending_install: false,
            task_title: "Подготовка…".into(),
            task_detail: String::new(),
            fraction: None,
            error: None,
        }));

        // Поток мониторинга: разрешения, статус установки, появление лаунчера.
        let mon_platform = platform.clone();
        let mon_state = state.clone();
        let mon_ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(400));
            let can_install = mon_platform.can_request_package_installs();
            let installed = mon_platform.is_package_installed(LAUNCHER_PACKAGE);
            let status = mon_platform.install_status();
            let mut changed = false;
            {
                let mut s = mon_state.lock().unwrap();
                if s.can_install != can_install {
                    s.can_install = can_install;
                    changed = true;
                }
                if s.launcher_installed != installed {
                    s.launcher_installed = installed;
                    changed = true;
                }
                if s.pending_install && status != INSTALL_STATUS_NONE {
                    if status == INSTALL_STATUS_SUCCESS {
                        s.pending_install = false;
                        s.installing = false;
                        s.step = Step::Done;
                        s.launcher_installed = true;
                        s.error = None;
                        changed = true;
                    } else if status != INSTALL_STATUS_PENDING_USER_ACTION {
                        s.pending_install = false;
                        s.installing = false;
                        s.error = Some(match status {
                            INSTALL_STATUS_ABORTED => "Установка отменена пользователем".to_owned(),
                            INSTALL_STATUS_BLOCKED => {
                                "Установка заблокирована: разрешите установку неизвестных приложений"
                                    .to_owned()
                            }
                            other => format!("Система отклонила установку (код {other})"),
                        });
                        changed = true;
                    }
                }
            }
            if changed {
                mon_ctx.request_repaint();
            }
        });

        Self {
            platform,
            state,
            avatar,
            last_instant: Instant::now(),
            started: Instant::now(),
            first_frame: true,
            content_t: 0.0,
            last_step: Step::Welcome,
            check_t: 0.0,
            permission_auto_started: false,
        }
    }

    /// Запускает установку: распаковка встроенного APK лаунчера и передача системе.
    fn begin_install(&self, ctx: egui::Context) {
        {
            let mut s = self.state.lock().unwrap();
            if s.installing || s.pending_install {
                return;
            }
            s.step = Step::Installing;
            s.installing = true;
            s.error = None;
            s.task_title = "Подготовка установщика…".into();
            s.task_detail = "Распаковываем встроенный APK лаунчера".into();
            s.fraction = Some(0.0);
        }

        let platform = self.platform.clone();
        let state = self.state.clone();
        std::thread::spawn(move || {
            let outcome: Result<(), String> = (|| {
                let bytes = platform.read_launcher_apk()?;
                let dir = platform.files_dir().join("installer");
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("не удалось создать папку установщика: {e}"))?;
                let apk = dir.join("launcher.apk");
                {
                    let mut f = std::fs::File::create(&apk)
                        .map_err(|e| format!("не удалось создать файл APK: {e}"))?;
                    let total = bytes.len().max(1);
                    let chunk = 1024 * 1024;
                    let mut done = 0usize;
                    while done < bytes.len() {
                        let end = (done + chunk).min(bytes.len());
                        f.write_all(&bytes[done..end])
                            .map_err(|e| format!("ошибка записи APK: {e}"))?;
                        done = end;
                        let frac = 0.05 + 0.35 * (done as f32 / total as f32);
                        let mut s = state.lock().unwrap();
                        s.fraction = Some(frac);
                        s.task_detail = "Распаковываем встроенный APK лаунчера".into();
                        drop(s);
                        ctx.request_repaint();
                    }
                    let _ = f.flush();
                }
                {
                    let mut s = state.lock().unwrap();
                    s.task_title = "Установка лаунчера…".into();
                    s.task_detail = "Подтвердите установку в системном окне".into();
                    s.fraction = Some(0.45);
                }
                ctx.request_repaint();
                platform.reset_install_status();
                platform.install_apk(&apk)?;
                {
                    let mut s = state.lock().unwrap();
                    s.pending_install = true;
                    s.fraction = None;
                }
                ctx.request_repaint();
                Ok(())
            })();

            if let Err(e) = outcome {
                let mut s = state.lock().unwrap();
                s.installing = false;
                s.pending_install = false;
                s.error = Some(e);
                s.step = Step::Installing;
                drop(s);
                ctx.request_repaint();
            }
        });
    }
}

impl eframe::App for InstallerApp {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx: egui::Context = root_ui.ctx().clone();
        let now = Instant::now();
        let gap = now.duration_since(self.last_instant);
        let dt = gap.as_secs_f32().clamp(0.0, 0.1);
        self.last_instant = now;
        let time = self.started.elapsed().as_secs_f32();
        if self.first_frame || gap > Duration::from_millis(1200) {
            let can_install = self.platform.can_request_package_installs();
            let installed = self.platform.is_package_installed(LAUNCHER_PACKAGE);
            let mut s = self.state.lock().unwrap();
            s.can_install = can_install;
            s.launcher_installed = installed;
        }
        self.first_frame = false;

        let snap = {
            let s = self.state.lock().unwrap();
            (
                s.step,
                s.can_install,
                s.launcher_installed,
                s.installing,
                s.pending_install,
                s.task_title.clone(),
                s.task_detail.clone(),
                s.fraction,
                s.error.clone(),
            )
        };
        let (
            step,
            can_install,
            launcher_installed,
            installing,
            pending_install,
            task_title,
            task_detail,
            fraction,
            error,
        ) = snap;

        // Переходы между шагами.
        if step != self.last_step {
            self.content_t = 0.0;
            self.last_step = step;
        }
        self.content_t = approach(self.content_t, 1.0, dt, 6.0);
        let check_target = if step == Step::Done { 1.0 } else { 0.0 };
        self.check_t = approach(self.check_t, check_target, dt, 3.2);

        // Из шага разрешения автоматически продолжаем, когда разрешение выдано.
        let mut auto_begin = false;
        if step == Step::Permission && can_install && !self.permission_auto_started {
            self.permission_auto_started = true;
            auto_begin = true;
        }
        if step == Step::Welcome {
            self.permission_auto_started = false;
        }

        let screen = ctx.content_rect();
        let bg = ctx.layer_painter(LayerId::new(Order::Background, Id::new("wdps_installer_bg")));
        ui::draw_background(&bg, screen, time);

        let mut go_welcome = false;
        let mut go_permission = false;
        let mut start_install = false;
        let mut open_settings = false;
        let mut open_launcher = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin {
                left: 24,
                right: 24,
                top: 18,
                bottom: 24,
            }))
            .show(root_ui, |ui| {
                // Шапка: название и версия.
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Winger Dash")
                                .font(ui::font(19.0, "black"))
                                .color(theme::TEXT),
                        );
                        ui.label(
                            RichText::new("Установщик лаунчера")
                                .font(ui::font(12.0, "medium"))
                                .color(theme::TEXT_DIM),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(theme::SURFACE_3)
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("v{LAUNCHER_VERSION}"))
                                        .font(ui::font(13.0, "bold"))
                                        .color(theme::PRIMARY),
                                );
                            });
                    });
                });

                ui.add_space(14.0);

                // Индикатор шагов: Старт → Установка → Готово.
                let step_index = match step {
                    Step::Welcome => 0usize,
                    Step::Permission | Step::Installing => 1,
                    Step::Done => 2,
                };
                let labels = ["Старт", "Установка", "Готово"];
                let bar_w = ui.available_width();
                let (bar_rect, _) = ui.allocate_exact_size(vec2(bar_w, 58.0), Sense::hover());
                let p = ui.painter();
                let xs = [
                    bar_rect.left() + 26.0,
                    bar_rect.center().x,
                    bar_rect.right() - 26.0,
                ];
                let cy = bar_rect.top() + 16.0;
                // Линии между шагами.
                p.line_segment([pos2(xs[0], cy), pos2(xs[1], cy)], egui::Stroke::new(3.0, theme::SURFACE_5));
                p.line_segment([pos2(xs[1], cy), pos2(xs[2], cy)], egui::Stroke::new(3.0, theme::SURFACE_5));
                if step_index >= 1 {
                    p.line_segment([pos2(xs[0], cy), pos2(xs[1], cy)], egui::Stroke::new(3.0, theme::PRIMARY));
                }
                if step_index >= 2 {
                    p.line_segment([pos2(xs[1], cy), pos2(xs[2], cy)], egui::Stroke::new(3.0, theme::PRIMARY));
                }
                for i in 0..3 {
                    let active = i == step_index;
                    let done = i < step_index || step == Step::Done && i == 2;
                    let c = pos2(xs[i], cy);
                    if active {
                        let pulse = 0.5 + 0.5 * (time * 3.0).sin();
                        p.circle_filled(
                            c,
                            19.0 + pulse * 2.0,
                            Color32::from_rgba_unmultiplied(0x5C, 0xDD, 0xB4, 36),
                        );
                    }
                    let fill = if active || done {
                        theme::PRIMARY
                    } else {
                        theme::SURFACE_4
                    };
                    p.circle_filled(c, 14.0, fill);
                    if done {
                        ui::icon_check(p, c, 13.0, theme::ON_PRIMARY);
                    } else {
                        p.text(
                            c,
                            Align2::CENTER_CENTER,
                            format!("{}", i + 1),
                            ui::font(12.5, "bold"),
                            if active { theme::ON_PRIMARY } else { theme::TEXT_DIM },
                        );
                    }
                    p.text(
                        pos2(xs[i], cy + 29.0),
                        Align2::CENTER_CENTER,
                        labels[i],
                        ui::font(12.0, if active { "semibold" } else { "regular" }),
                        if active { theme::TEXT } else { theme::TEXT_FAINT },
                    );
                }

                ui.add_space(16.0);

                let appear = theme::ease_out(self.content_t);
                let card_w = (screen.width() - 48.0).clamp(260.0, 440.0);

                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    match step {
                        Step::Welcome => {
                            let avatar_size = (screen.width() * 0.42).clamp(130.0, 190.0);
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(avatar_size + 30.0, avatar_size + 26.0),
                                Sense::hover(),
                            );
                            let breathe = 1.0 + 0.014 * (time * 1.7).sin();
                            let s = avatar_size * (0.88 + 0.12 * appear) * breathe;
                            let r = Rect::from_center_size(rect.center(), vec2(s, s));
                            if let Some(tex) = &self.avatar {
                                ui::draw_avatar(ui.painter(), r, tex.id(), theme::PRIMARY, (s * 0.24) as u8, 2.5);
                            }
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Winger Dash Launcher")
                                    .font(ui::font(24.0, "black"))
                                    .color(theme::TEXT),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format!("Версия {LAUNCHER_VERSION} · Android 11 и новее"))
                                    .font(ui::font(13.5, "medium"))
                                    .color(theme::TEXT_DIM),
                            );
                            ui.add_space(16.0);
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(0x17, 0x21, 0x1E, 220))
                                .stroke(egui::Stroke::new(1.0, theme::OUTLINE_VARIANT))
                                .corner_radius(CornerRadius::same(26))
                                .inner_margin(Margin::same(18))
                                .show(ui, |ui| {
                                    ui.set_width(card_w - 36.0);
                                    let rows: [(&str, ui::IconFn); 3] = [
                                        ("Тёмная тема Material Expressive 3", ui::icon_gear),
                                        ("Установка игры из лаунчера в один клик", ui::icon_download),
                                        ("Автоматические обновления лаунчера", ui::icon_update),
                                    ];
                                    for (i, (text, icon)) in rows.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            let (ir, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                                            let rr = Rect::from_center_size(ir.center(), vec2(32.0, 32.0));
                                            ui.painter().rect_filled(
                                                rr,
                                                CornerRadius::same(11),
                                                Color32::from_rgba_unmultiplied(0x5C, 0xDD, 0xB4, 30),
                                            );
                                            icon(ui.painter(), rr.center(), 18.0, theme::PRIMARY);
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(*text)
                                                    .font(ui::font(14.0, "medium"))
                                                    .color(theme::TEXT),
                                            );
                                        });
                                        if i < rows.len() - 1 {
                                            ui.add_space(8.0);
                                        }
                                    }
                                });
                            ui.add_space(18.0);
                            if ui::pill_button(
                                ui,
                                "welcome_start",
                                vec2(card_w, 62.0),
                                theme::PRIMARY,
                                theme::ON_PRIMARY,
                                "Начать установку",
                                Some(ui::icon_download),
                                ui::font(18.0, "bold"),
                                true,
                            )
                            .clicked()
                            {
                                if can_install {
                                    start_install = true;
                                } else {
                                    go_permission = true;
                                }
                            }
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(if launcher_installed {
                                    "Лаунчер уже установлен — можно обновить"
                                } else {
                                    "Будет установлен Winger Dash Launcher"
                                })
                                .font(ui::font(12.0, "regular"))
                                .color(theme::TEXT_FAINT),
                            );
                        }
                        Step::Permission => {
                            ui.add_space(8.0);
                            egui::Frame::new()
                                .fill(theme::SURFACE_3)
                                .corner_radius(CornerRadius::same(30))
                                .inner_margin(Margin::same(22))
                                .show(ui, |ui| {
                                    ui.set_width(card_w - 44.0);
                                    ui.vertical_centered(|ui| {
                                        let (ir, _) = ui.allocate_exact_size(vec2(74.0, 74.0), Sense::hover());
                                        ui.painter().circle_filled(
                                            ir.center(),
                                            36.0,
                                            Color32::from_rgba_unmultiplied(0xFF, 0xC8, 0x45, 36),
                                        );
                                        ui::icon_info(ui.painter(), ir.center(), 38.0, theme::YELLOW);
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new("Разрешите установку")
                                                .font(ui::font(21.0, "bold"))
                                                .color(theme::TEXT),
                                        );
                                        ui.add_space(4.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(
                                                    "Android требует разрешить установку приложений из этого установщика. Откройте настройки и включите переключатель — установка продолжится автоматически.",
                                                )
                                                .font(ui::font(13.5, "regular"))
                                                .color(theme::TEXT_DIM),
                                            )
                                            .wrap(),
                                        );
                                    });
                                    ui.add_space(16.0);
                                    if ui::pill_button(
                                        ui,
                                        "perm_open",
                                        vec2(ui.available_width(), 56.0),
                                        theme::YELLOW,
                                        theme::ON_YELLOW,
                                        "Открыть настройки",
                                        Some(ui::icon_link),
                                        ui::font(16.5, "bold"),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        open_settings = true;
                                    }
                                    ui.add_space(8.0);
                                    if ui::pill_button(
                                        ui,
                                        "perm_back",
                                        vec2(ui.available_width(), 48.0),
                                        theme::SURFACE_5,
                                        theme::TEXT,
                                        "Назад",
                                        None,
                                        ui::font(15.0, "semibold"),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        go_welcome = true;
                                    }
                                });
                        }
                        Step::Installing => {
                            ui.add_space(8.0);
                            let (rect, _) = ui.allocate_exact_size(vec2(card_w, 250.0), Sense::hover());
                            let p = ui.painter();
                            p.rect_filled(rect, CornerRadius::same(30), theme::SURFACE_3);
                            let cx = rect.center().x;
                            let top = rect.top();
                            // Иконка-индикатор.
                            let icon_c = pos2(cx, top + 62.0);
                            p.circle_filled(
                                icon_c,
                                36.0,
                                Color32::from_rgba_unmultiplied(0x4C, 0x8D, 0xFF, 34),
                            );
                            if error.is_some() {
                                ui::icon_close(p, icon_c, 34.0, theme::RED);
                            } else {
                                ui::icon_download(p, icon_c, 34.0, theme::BLUE);
                            }
                            p.text(
                                pos2(cx, top + 122.0),
                                Align2::CENTER_CENTER,
                                &task_title,
                                ui::font(18.0, "bold"),
                                theme::TEXT,
                            );
                            let detail = if let Some(e) = &error {
                                e.clone()
                            } else {
                                task_detail.clone()
                            };
                            p.text(
                                pos2(cx, top + 148.0),
                                Align2::CENTER_CENTER,
                                &detail,
                                ui::font(13.0, "regular"),
                                if error.is_some() { theme::ERROR } else { theme::TEXT_DIM },
                            );
                            let bar = Rect::from_min_max(
                                pos2(rect.left() + 22.0, top + 176.0),
                                pos2(rect.right() - 22.0, top + 186.0),
                            );
                            if error.is_none() {
                                ui::progress_bar(
                                    p,
                                    bar,
                                    fraction,
                                    theme::BLUE,
                                    time,
                                );
                            }
                            let bottom_note = if pending_install {
                                "Ожидаем подтверждение в системном окне…"
                            } else if error.is_some() {
                                "Установка не завершена"
                            } else if installing {
                                "Не закрывайте установщик"
                            } else {
                                ""
                            };
                            p.text(
                                pos2(cx, top + 214.0),
                                Align2::CENTER_CENTER,
                                bottom_note,
                                ui::font(12.5, "medium"),
                                theme::TEXT_FAINT,
                            );
                            ui.add_space(16.0);
                            if error.is_some() {
                                if ui::pill_button(
                                    ui,
                                    "retry_install",
                                    vec2(card_w, 56.0),
                                    theme::PRIMARY,
                                    theme::ON_PRIMARY,
                                    if can_install {
                                        "Повторить"
                                    } else {
                                        "Разрешить и повторить"
                                    },
                                    Some(ui::icon_update),
                                    ui::font(16.5, "bold"),
                                    true,
                                )
                                .clicked()
                                {
                                    if can_install {
                                        start_install = true;
                                    } else {
                                        open_settings = true;
                                        go_permission = true;
                                    }
                                }
                            }
                        }
                        Step::Done => {
                            ui.add_space(14.0);
                            let (rect, _) = ui.allocate_exact_size(vec2(card_w, 260.0), Sense::hover());
                            let p = ui.painter();
                            let cx = rect.center().x;
                            let c = pos2(cx, rect.top() + 68.0);
                            let t = theme::ease_out(self.check_t);
                            p.circle_filled(
                                c,
                                44.0 * (0.7 + 0.3 * t),
                                Color32::from_rgba_unmultiplied(0x4B, 0xD8, 0x87, 40),
                            );
                            p.circle_filled(c, 34.0 * (0.7 + 0.3 * t), theme::GREEN);
                            ui::icon_check(p, c, 34.0 * t, theme::ON_GREEN);
                            p.text(
                                pos2(cx, rect.top() + 140.0),
                                Align2::CENTER_CENTER,
                                "Лаунчер установлен!",
                                ui::font(22.0, "black"),
                                theme::TEXT,
                            );
                            p.text(
                                pos2(cx, rect.top() + 168.0),
                                Align2::CENTER_CENTER,
                                format!("Winger Dash Launcher {LAUNCHER_VERSION} готов к работе"),
                                ui::font(13.5, "regular"),
                                theme::TEXT_DIM,
                            );
                            ui.add_space(16.0);
                            if ui::pill_button(
                                ui,
                                "open_launcher",
                                vec2(card_w, 60.0),
                                theme::PRIMARY,
                                theme::ON_PRIMARY,
                                "Открыть лаунчер",
                                Some(ui::icon_play),
                                ui::font(17.5, "bold"),
                                launcher_installed,
                            )
                            .clicked()
                            {
                                open_launcher = true;
                            }
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new("Установщик можно закрыть")
                                    .font(ui::font(12.0, "regular"))
                                    .color(theme::TEXT_FAINT),
                            );
                        }
                    }
                });
            });

        // Действия после отрисовки.
        if go_welcome {
            self.state.lock().unwrap().step = Step::Welcome;
        }
        if go_permission {
            self.state.lock().unwrap().step = Step::Permission;
        }
        if open_settings {
            self.platform.open_install_permission_settings();
        }
        if start_install || auto_begin {
            self.permission_auto_started = true;
            self.begin_install(ctx.clone());
        }
        if open_launcher {
            let _ = self.platform.launch_package(LAUNCHER_PACKAGE);
        }

        let animating = self.content_t < 0.999
            || self.check_t > 0.001 && self.check_t < 0.999
            || installing
            || pending_install
            || step == Step::Installing;
        let _ = dt;
        ctx.request_repaint_after(if animating {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(150)
        });
    }
}
