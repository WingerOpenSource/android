//! Векторные иконки, градиенты и виджеты в стиле Material Expressive 3.

use egui::epaint::Shadow;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, TextureId, Ui,
};

use crate::theme;

pub fn font(size: f32, weight: &str) -> FontId {
    match weight {
        "medium" => FontId::new(size, FontFamily::Name("golos-medium".into())),
        "semibold" => FontId::new(size, FontFamily::Name("golos-semibold".into())),
        "bold" => FontId::new(size, FontFamily::Name("golos-bold".into())),
        "black" => FontId::new(size, FontFamily::Name("golos-black".into())),
        "mono" => FontId::new(size, FontFamily::Monospace),
        _ => FontId::new(size, FontFamily::Proportional),
    }
}

// ---------------------------------------------------------------------------
// Иконки
// ---------------------------------------------------------------------------

pub fn icon_play(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let pts = vec![
        c + vec2(-s * 0.30, -s * 0.42),
        c + vec2(s * 0.46, 0.0),
        c + vec2(-s * 0.30, s * 0.42),
    ];
    p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn icon_stop(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let r = Rect::from_center_size(c, vec2(s * 0.64, s * 0.64));
    p.rect_filled(r, CornerRadius::same(4), color);
}

pub fn icon_download(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let st = Stroke::new(s * 0.12, color);
    p.line_segment([c + vec2(0.0, -s * 0.44), c + vec2(0.0, s * 0.16)], st);
    p.line_segment(
        [c + vec2(-s * 0.27, -s * 0.10), c + vec2(0.0, s * 0.19)],
        st,
    );
    p.line_segment(
        [c + vec2(s * 0.27, -s * 0.10), c + vec2(0.0, s * 0.19)],
        st,
    );
    p.line_segment(
        [c + vec2(-s * 0.38, s * 0.42), c + vec2(s * 0.38, s * 0.42)],
        st,
    );
}

pub fn icon_update(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let st = Stroke::new(s * 0.12, color);
    let r = s * 0.34;
    let start = -0.5f32;
    let sweep = 4.9f32;
    let mut pts = Vec::new();
    let n = 28;
    for i in 0..=n {
        let a = start + sweep * (i as f32 / n as f32);
        pts.push(c + vec2(a.cos() * r, a.sin() * r));
    }
    let tip = *pts.last().unwrap();
    p.add(Shape::line(pts, st));
    let a = start + sweep;
    let radial = vec2(a.cos(), a.sin());
    let tangent = vec2(-a.sin(), a.cos());
    let head = vec![
        tip + radial * s * 0.17,
        tip - tangent * s * 0.17 - radial * s * 0.10,
        tip + tangent * s * 0.17 - radial * s * 0.10,
    ];
    p.add(Shape::convex_polygon(head, color, Stroke::NONE));
}

pub fn icon_gear(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let r = s * 0.27;
    p.circle_stroke(c, r, Stroke::new(s * 0.11, color));
    p.circle_filled(c, r * 0.36, color);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let d = vec2(a.cos(), a.sin());
        p.line_segment(
            [c + d * (r * 0.95), c + d * (s * 0.44)],
            Stroke::new(s * 0.12, color),
        );
    }
}

pub fn icon_discord(p: &Painter, c: Pos2, s: f32, color: Color32) {
    // Стилизованный «геймпад-облачко» Discord.
    let body = Rect::from_center_size(c, vec2(s * 0.92, s * 0.66));
    p.rect_filled(body, CornerRadius::same((s * 0.28) as u8), color);
    let tail = vec![
        c + vec2(-s * 0.30, s * 0.26),
        c + vec2(-s * 0.40, s * 0.46),
        c + vec2(-s * 0.08, s * 0.31),
    ];
    p.add(Shape::convex_polygon(tail, color, Stroke::NONE));
    // «глаза» — вырезы цвета фона кнопки (рисуются цветом on-color не получится,
    // поэтому используем два кружка цвета, контрастного к кнопке).
    let hole = if color.r() as u32 + color.g() as u32 + color.b() as u32 > 380 {
        theme::DISCORD_BLURPLE
    } else {
        Color32::WHITE
    };
    p.circle_filled(c + vec2(-s * 0.17, -s * 0.02), s * 0.085, hole);
    p.circle_filled(c + vec2(s * 0.17, -s * 0.02), s * 0.085, hole);
}

pub fn icon_trash(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let st = Stroke::new(s * 0.10, color);
    p.line_segment(
        [c + vec2(-s * 0.36, -s * 0.28), c + vec2(s * 0.36, -s * 0.28)],
        st,
    );
    p.line_segment(
        [c + vec2(-s * 0.14, -s * 0.40), c + vec2(s * 0.14, -s * 0.40)],
        st,
    );
    p.line_segment(
        [c + vec2(-s * 0.26, -s * 0.28), c + vec2(-s * 0.20, s * 0.40)],
        st,
    );
    p.line_segment(
        [c + vec2(s * 0.26, -s * 0.28), c + vec2(s * 0.20, s * 0.40)],
        st,
    );
    p.line_segment(
        [c + vec2(-s * 0.20, s * 0.40), c + vec2(s * 0.20, s * 0.40)],
        st,
    );
    p.line_segment(
        [c + vec2(0.0, -s * 0.12), c + vec2(0.0, s * 0.24)],
        Stroke::new(s * 0.07, color),
    );
}

pub fn icon_close(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let st = Stroke::new(s * 0.12, color);
    p.line_segment(
        [c + vec2(-s * 0.30, -s * 0.30), c + vec2(s * 0.30, s * 0.30)],
        st,
    );
    p.line_segment(
        [c + vec2(s * 0.30, -s * 0.30), c + vec2(-s * 0.30, s * 0.30)],
        st,
    );
}

pub fn icon_check(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let st = Stroke::new(s * 0.12, color);
    p.line_segment(
        [c + vec2(-s * 0.34, 0.0), c + vec2(-s * 0.08, s * 0.26)],
        st,
    );
    p.line_segment(
        [c + vec2(-s * 0.08, s * 0.26), c + vec2(s * 0.36, -s * 0.26)],
        st,
    );
}

pub fn icon_chevron(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let st = Stroke::new(s * 0.11, color);
    p.line_segment(
        [c + vec2(-s * 0.16, -s * 0.28), c + vec2(s * 0.18, 0.0)],
        st,
    );
    p.line_segment(
        [c + vec2(s * 0.18, 0.0), c + vec2(-s * 0.16, s * 0.28)],
        st,
    );
}

pub fn icon_link(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let st = Stroke::new(s * 0.10, color);
    // Стрелка «наружу» из квадрата.
    p.line_segment(
        [c + vec2(-s * 0.20, -s * 0.30), c + vec2(s * 0.30, -s * 0.30)],
        st,
    );
    p.line_segment(
        [c + vec2(s * 0.30, -s * 0.30), c + vec2(s * 0.30, s * 0.20)],
        st,
    );
    p.line_segment(
        [c + vec2(s * 0.28, -s * 0.28), c + vec2(-s * 0.10, s * 0.10)],
        st,
    );
    p.line_segment(
        [c + vec2(-s * 0.34, -s * 0.06), c + vec2(-s * 0.34, s * 0.34)],
        st,
    );
    p.line_segment(
        [c + vec2(-s * 0.34, s * 0.34), c + vec2(s * 0.06, s * 0.34)],
        st,
    );
}

pub fn icon_info(p: &Painter, c: Pos2, s: f32, color: Color32) {
    p.circle_stroke(c, s * 0.40, Stroke::new(s * 0.10, color));
    p.circle_filled(c + vec2(0.0, -s * 0.18), s * 0.06, color);
    p.line_segment(
        [c + vec2(0.0, -s * 0.04), c + vec2(0.0, s * 0.22)],
        Stroke::new(s * 0.10, color),
    );
}

// ---------------------------------------------------------------------------
// Фон и градиенты
// ---------------------------------------------------------------------------

/// Мягкое радиальное свечение (треугольный веер с прозрачным краем).
pub fn radial_glow(p: &Painter, center: Pos2, radius: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let n = 40u32;
    mesh.colored_vertex(center, color);
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            center + vec2(a.cos() * radius, a.sin() * radius),
            Color32::from_rgba_unmultiplied(0, 0, 0, 0),
        );
    }
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 2 + i);
    }
    p.add(Shape::mesh(mesh));
}

/// Фон экрана: тёмная база и плавно «дышащие» цветные пятна.
pub fn draw_background(p: &Painter, rect: Rect, time: f32) {
    p.rect_filled(rect, 0.0, theme::BG);
    let w = rect.width();
    let h = rect.height();
    let drift = (time * 0.35).sin() * 0.5 + 0.5;
    let glow1 = rect.left_top() + vec2(w * (0.18 + 0.06 * drift), h * 0.16);
    radial_glow(
        p,
        glow1,
        w * 0.95,
        Color32::from_rgba_unmultiplied(0x5C, 0xDD, 0xB4, 26),
    );
    let glow2 = rect.right_bottom() + vec2(-w * 0.10, -h * (0.18 + 0.05 * drift));
    radial_glow(
        p,
        glow2,
        w * 0.9,
        Color32::from_rgba_unmultiplied(0x4C, 0x8D, 0xFF, 20),
    );
}

/// Аватар в скруглённой рамке со свечением.
pub fn draw_avatar(
    p: &Painter,
    rect: Rect,
    tex: TextureId,
    glow: Color32,
    radius: u8,
    ring: f32,
) {
    // Свечение позади.
    radial_glow(
        p,
        rect.center(),
        rect.width() * 0.86,
        Color32::from_rgba_unmultiplied(glow.r(), glow.g(), glow.b(), 46),
    );
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let shape = egui::epaint::RectShape::filled(rect, CornerRadius::same(radius), Color32::WHITE)
        .with_texture(tex, uv);
    p.add(shape);
    p.rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(ring, Color32::from_rgba_unmultiplied(glow.r(), glow.g(), glow.b(), 180)),
        StrokeKind::Inside,
    );
}

/// Линейный прогресс-бар (определённый или «бегущий» индикатор).
pub fn progress_bar(
    p: &Painter,
    rect: Rect,
    fraction: Option<f32>,
    color: Color32,
    time: f32,
) {
    let radius = CornerRadius::same((rect.height() * 0.5) as u8);
    p.rect_filled(rect, radius, theme::SURFACE_4);
    let r = rect.shrink(2.0);
    let r_radius = CornerRadius::same((r.height() * 0.5) as u8);
    match fraction {
        Some(f) => {
            let f = f.clamp(0.0, 1.0);
            if f > 0.002 {
                let w = (r.width() * f).max(r.height());
                let fr = Rect::from_min_size(r.min, vec2(w.min(r.width()), r.height()));
                p.rect_filled(fr, r_radius, color);
            }
        }
        None => {
            // Неопределённый прогресс: плавно скользящий сегмент.
            let seg_w = (r.width() * 0.34).max(r.height() * 2.0);
            let span = r.width() + seg_w;
            let phase = (time * 0.55).fract();
            let x = r.left() - seg_w + span * phase;
            let fr = Rect::from_min_max(
                pos2(x.max(r.left()), r.top()),
                pos2((x + seg_w).min(r.right()), r.bottom()),
            );
            if fr.width() > 1.0 {
                p.rect_filled(fr, r_radius, color);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Кнопки
// ---------------------------------------------------------------------------

pub type IconFn = fn(&Painter, Pos2, f32, Color32);

fn lighten(c: Color32, amount: f32) -> Color32 {
    let mix = |x: u8| -> u8 {
        let target = 255.0;
        (x as f32 + (target - x as f32) * amount).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(mix(c.r()), mix(c.g()), mix(c.b()), c.a())
}

fn darken(c: Color32, amount: f32) -> Color32 {
    let mix = |x: u8| -> u8 { (x as f32 * (1.0 - amount)).round().clamp(0.0, 255.0) as u8 };
    Color32::from_rgba_unmultiplied(mix(c.r()), mix(c.g()), mix(c.b()), c.a())
}

/// Большая капсульная кнопка (Material Expressive 3).
#[allow(clippy::too_many_arguments)]
pub fn pill_button(
    ui: &mut Ui,
    id_salt: &str,
    size: egui::Vec2,
    fill: Color32,
    fg: Color32,
    label: &str,
    icon: Option<IconFn>,
    font_id: FontId,
    enabled: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        size,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let pressed = enabled && response.is_pointer_button_down_on();
    let hovered = enabled && response.hovered();
    let t = ui.ctx().animate_bool_with_time(
        ui.id().with((id_salt, "pressed")),
        pressed,
        0.09,
    );
    let scale = 1.0 - 0.035 * t + if hovered { 0.008 } else { 0.0 };
    let r = Rect::from_center_size(rect.center(), rect.size() * scale);
    let radius = CornerRadius::same((r.height() * 0.5).min(250.0) as u8);
    let p = ui.painter();

    if enabled {
        let shadow = Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(90),
        };
        p.add(shadow.as_shape(r, radius));
    }
    let base = if enabled {
        if pressed {
            darken(fill, 0.10)
        } else if hovered {
            lighten(fill, 0.08)
        } else {
            fill
        }
    } else {
        darken(fill, 0.55)
    };
    p.rect_filled(r, radius, base);
    // Мягкий блик сверху.
    if enabled {
        let highlight = Rect::from_min_max(
            pos2(r.left() + 10.0, r.top() + 2.0),
            pos2(r.right() - 10.0, r.top() + r.height() * 0.45),
        );
        p.rect_filled(
            highlight,
            CornerRadius::same((highlight.height() * 0.5) as u8),
            Color32::from_white_alpha(18),
        );
    }

    let fg_use = if enabled { fg } else { darken(fg, 0.45) };
    let icon_size = (r.height() * 0.42).clamp(18.0, 30.0);
    let galley = p.layout_no_wrap(label.to_owned(), font_id, fg_use);
    let gap = if icon.is_some() { icon_size * 0.55 } else { 0.0 };
    let total_w = galley.size().x + if icon.is_some() { icon_size + gap } else { 0.0 };
    let start_x = r.center().x - total_w * 0.5;
    if let Some(draw_icon) = icon {
        let c = pos2(start_x + icon_size * 0.5, r.center().y);
        draw_icon(p, c, icon_size, fg_use);
    }
    let text_x = start_x + if icon.is_some() { icon_size + gap } else { 0.0 };
    p.galley(
        pos2(text_x, r.center().y - galley.size().y * 0.5),
        galley,
        fg_use,
    );

    if enabled && response.clicked() {
        response
    } else {
        response
    }
}

/// Строка настроек: иконка, заголовок, подпись, шеврон справа.
#[allow(clippy::too_many_arguments)]
pub fn settings_row(
    ui: &mut Ui,
    id_salt: &str,
    icon: IconFn,
    title: &str,
    subtitle: &str,
    trailing: Option<&str>,
    danger: bool,
    enabled: bool,
    chevron: bool,
) -> Response {
    let width = ui.available_width();
    let height = if subtitle.is_empty() { 58.0 } else { 70.0 };
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, height),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let pressed = enabled && response.is_pointer_button_down_on();
    let hovered = enabled && response.hovered();
    let t = ui.ctx().animate_bool_with_time(ui.id().with((id_salt, "row")), pressed, 0.1);
    let r = rect.shrink2(vec2(0.0, 3.0));
    let scale = 1.0 - 0.015 * t;
    let r = Rect::from_center_size(r.center(), r.size() * scale);
    let radius = CornerRadius::same(22);
    let p = ui.painter();
    let fill = if !enabled {
        theme::SURFACE_2
    } else if pressed {
        theme::SURFACE_5
    } else if hovered {
        theme::SURFACE_4
    } else {
        theme::SURFACE_3
    };
    p.rect_filled(r, radius, fill);

    let accent = if danger { theme::RED } else { theme::PRIMARY };
    let accent_bg = if danger {
        Color32::from_rgba_unmultiplied(0xFF, 0x62, 0x58, 34)
    } else {
        Color32::from_rgba_unmultiplied(0x5C, 0xDD, 0xB4, 30)
    };
    let icon_rect = Rect::from_center_size(
        pos2(r.left() + 34.0, r.center().y),
        vec2(38.0, 38.0),
    );
    p.rect_filled(icon_rect, CornerRadius::same(14), accent_bg);
    let icon_color = if enabled { accent } else { theme::TEXT_FAINT };
    icon(p, icon_rect.center(), 22.0, icon_color);

    let text_color = if !enabled {
        theme::TEXT_FAINT
    } else if danger {
        theme::ERROR
    } else {
        theme::TEXT
    };
    let text_x = r.left() + 64.0;
    if subtitle.is_empty() {
        p.text(
            pos2(text_x, r.center().y),
            Align2::LEFT_CENTER,
            title,
            font(16.0, "semibold"),
            text_color,
        );
    } else {
        p.text(
            pos2(text_x, r.center().y - 11.0),
            Align2::LEFT_CENTER,
            title,
            font(16.0, "semibold"),
            text_color,
        );
        p.text(
            pos2(text_x, r.center().y + 12.0),
            Align2::LEFT_CENTER,
            subtitle,
            font(12.5, "regular"),
            theme::TEXT_DIM,
        );
    }
    if let Some(tr) = trailing {
        let g = p.layout_no_wrap(tr.to_owned(), font(13.5, "medium"), theme::TEXT_DIM);
        let pos = pos2(r.right() - 42.0 - g.size().x, r.center().y - g.size().y * 0.5);
        p.galley(pos, g, theme::TEXT_DIM);
    }
    if chevron {
        icon_chevron(
            p,
            pos2(r.right() - 24.0, r.center().y),
            16.0,
            theme::TEXT_FAINT,
        );
    }
    response
}

/// Круглая иконка-кнопка (шестерёнка настроек, закрытие).
pub fn round_icon_button(
    ui: &mut Ui,
    id_salt: &str,
    diameter: f32,
    fill: Color32,
    icon: IconFn,
    icon_color: Color32,
    icon_size: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(diameter, diameter), Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let hovered = response.hovered();
    let t = ui.ctx().animate_bool_with_time(ui.id().with((id_salt, "press")), pressed, 0.09);
    let r = Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.05 * t));
    let p = ui.painter();
    let base = if pressed {
        darken(fill, 0.12)
    } else if hovered {
        lighten(fill, 0.08)
    } else {
        fill
    };
    p.circle_filled(r.center(), r.width() * 0.5, base);
    icon(p, r.center(), icon_size, icon_color);
    response
}

/// Небольшая «чипса»-плашка со статусом.
pub fn chip(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, pulse: f32) {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font(13.0, "medium"), fg);
    let w = g.size().x + 34.0;
    let h = 32.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter();
    let bg_a = bg.a() as f32 * (0.75 + 0.25 * pulse);
    let fill = Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), bg_a.clamp(0.0, 255.0) as u8);
    p.rect_filled(rect, CornerRadius::same(16), fill);
    p.circle_filled(
        pos2(rect.left() + 16.0, rect.center().y),
        4.0,
        Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 255),
    );
    p.galley(
        pos2(rect.left() + 26.0, rect.center().y - g.size().y * 0.5),
        g,
        fg,
    );
}
