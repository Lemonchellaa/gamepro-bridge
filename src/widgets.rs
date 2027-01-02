//! Рисование деталей Material 3 Expressive: фигуры, значки, пружины, ползунок, плитка.

use eframe::egui::{self, *};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Arc;
use stickmorph::light::hue_color;
use stickmorph::shapes::{self, Kind, Spring};
use stickmorph::theme::{Palette, Rgb};

/// Точек в контуре каждой фигуры.
pub const N: usize = 96;

pub fn c(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Широкое начертание для заголовка и чисел.
pub fn wide(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("wide".into()))
}

pub fn plain(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let mut add = |name: &str, data: FontData| f.font_data.insert(name.into(), Arc::new(data));
    add("regular", FontData::from_static(include_bytes!("../assets/fonts/RobotoFlex-Regular.ttf")));
    add("bold", FontData::from_static(include_bytes!("../assets/fonts/RobotoFlex-Bold.ttf")));
    add("wide", FontData::from_static(include_bytes!("../assets/fonts/RobotoFlex-Wide.ttf")));
    // Знаки, которых нет в наших начертаниях, например в описании версии.
    let system = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf").map(|d| add("system", FontData::from_owned(d))).is_ok();
    for (family, own) in [
        (FontFamily::Proportional, "regular"),
        (FontFamily::Monospace, "regular"),
        (FontFamily::Name("bold".into()), "bold"),
        (FontFamily::Name("wide".into()), "wide"),
    ] {
        let mut list = vec![own.to_string()];
        list.extend(system.then(|| "system".to_string()));
        f.families.insert(family, list);
    }
    ctx.set_fonts(f);
}

/// Пружины всех деталей окна.
pub struct Motion {
    springs: HashMap<Id, Spring>,
    pub dt: f32,
    /// Хотя бы одна деталь ещё движется, нужен следующий кадр.
    pub moving: bool,
    pub enabled: bool,
}

impl Motion {
    pub fn new(enabled: bool) -> Self {
        Self { springs: HashMap::new(), dt: 0.0, moving: false, enabled }
    }

    pub fn to(&mut self, id: impl std::hash::Hash, target: f32, kind: Kind) -> f32 {
        let s = self.springs.entry(Id::new(id)).or_insert(Spring::at(target));
        if self.enabled {
            self.moving |= s.step(target, kind, self.dt);
        } else {
            *s = Spring::at(target);
        }
        s.x
    }

    /// Ставит деталь в заданное положение, дальше она пойдёт оттуда.
    pub fn put(&mut self, id: impl std::hash::Hash, x: f32) {
        self.springs.insert(Id::new(id), Spring::at(x));
    }

    pub fn on(&mut self, id: impl std::hash::Hash, on: bool, kind: Kind) -> f32 {
        self.to(id, on as u8 as f32, kind)
    }
}

/// Заливка фигуры, все точки которой видны из центра, со сглаженным краем.
pub fn blob(p: &Painter, at: Pos2, radii: impl Iterator<Item = f32>, turn: f32, fill: Color32) {
    blob_in(p, at, radii, turn, Vec2::splat(1.0), fill);
}

/// То же, сплющенное или вытянутое в `scale` раз.
pub fn blob_in(p: &Painter, at: Pos2, radii: impl Iterator<Item = f32>, turn: f32, scale: Vec2, fill: Color32) {
    let half = 0.5 / p.ctx().pixels_per_point();
    let mut m = Mesh::default();
    m.colored_vertex(at, fill);
    for (i, r) in radii.enumerate() {
        for (r, color) in [(r - half, fill), (r + half, Color32::TRANSPARENT)] {
            let (x, y) = shapes::point(i, N, r.max(0.0), turn);
            m.colored_vertex(at + vec2(x, y) * scale, color);
        }
    }
    let n = (m.vertices.len() as u32 - 1) / 2;
    for i in 0..n {
        let (a, b) = (1 + 2 * i, 1 + 2 * ((i + 1) % n));
        m.add_triangle(0, a, b);
        m.add_triangle(a, a + 1, b + 1);
        m.add_triangle(a, b + 1, b);
    }
    p.add(m);
}

/// Фигура между `a` (t = 0) и `b` (t = 1).
pub fn morph<'a>(a: &'a [f32], b: &'a [f32], t: f32, scale: f32) -> impl Iterator<Item = f32> + 'a {
    a.iter().zip(b).map(move |(a, b)| (a + (b - a) * t) * scale)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Sun,
    Minimize,
    Close,
    Refresh,
    Check,
    Undo,
    Bluetooth,
    Usb,
    Pulse,
    Power,
    Tray,
    Mouse,
    Tap,
    Hidden,
    Bell,
    Gear,
    Pad,
    Play,
    Stick,
    Gyro,
    /// Стрелки вверх и вниз.
    Flip,
    Battery,
    Plus,
    Trash,
    Pencil,
    /// Стрелка вправо; повёрнутая на пол-оборота — назад.
    Next,
}

/// Значок на сетке 24×24.
pub fn icon(p: &Painter, at: Pos2, size: f32, width: f32, color: Color32, which: Icon, turn: f32) {
    let k = size / 24.0;
    let rot = emath::Rot2::from_angle(turn);
    let line = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|(x, y)| at + rot * (vec2(x - 12.0, y - 12.0) * k)).collect();
        for end in [v[0], v[v.len() - 1]] {
            p.circle_filled(end, width * 0.4, color);
        }
        p.add(egui::Shape::line(v, Stroke::new(width, color)));
    };
    let arc = |cx: f32, cy: f32, r: f32, a: f32, b: f32| -> Vec<(f32, f32)> {
        (0..=24)
            .map(|i| {
                let t = (a + (b - a) * i as f32 / 24.0).to_radians();
                (cx + r * t.cos(), cy + r * t.sin())
            })
            .collect()
    };
    match which {
        Icon::Sun => {
            line(&arc(12.0, 12.0, 4.0, 0.0, 360.0));
            for i in 0..8 {
                let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
                line(&[(12.0 + 8.0 * c, 12.0 + 8.0 * s), (12.0 + 10.5 * c, 12.0 + 10.5 * s)]);
            }
        }
        Icon::Minimize => line(&[(6.5, 12.0), (17.5, 12.0)]),
        Icon::Close => {
            line(&[(6.5, 6.5), (17.5, 17.5)]);
            line(&[(17.5, 6.5), (6.5, 17.5)]);
        }
        Icon::Refresh => {
            line(&arc(12.0, 12.0, 7.5, -20.0, -320.0));
            line(&[(19.6, 4.6), (19.0, 9.4), (14.2, 8.8)]);
        }
        Icon::Check => line(&[(5.0, 12.5), (10.0, 17.5), (19.5, 7.5)]),
        Icon::Undo => {
            line(&[(8.5, 4.5), (4.5, 8.5), (8.5, 12.5)]);
            let mut v = vec![(4.5, 8.5), (14.0, 8.5)];
            v.extend(arc(14.0, 13.75, 5.25, -90.0, 90.0));
            v.push((9.0, 19.0));
            line(&v);
        }
        Icon::Bluetooth => line(&[(6.0, 7.0), (18.0, 17.0), (12.0, 22.0), (12.0, 2.0), (18.0, 7.0), (6.0, 17.0)]),
        Icon::Usb => {
            line(&[(12.0, 21.0), (12.0, 3.0)]);
            line(&[(9.0, 6.0), (12.0, 3.0), (15.0, 6.0)]);
            line(&[(12.0, 18.0), (6.5, 14.5), (6.5, 11.0)]);
            line(&[(12.0, 15.5), (17.5, 12.5), (17.5, 9.0)]);
        }
        Icon::Pulse => line(&[(2.0, 12.0), (6.0, 12.0), (9.0, 5.0), (14.0, 19.0), (17.0, 12.0), (22.0, 12.0)]),
        Icon::Power => {
            line(&[(12.0, 3.0), (12.0, 11.0)]);
            line(&arc(12.0, 12.5, 8.0, -51.0, 231.0));
        }
        Icon::Mouse => {
            let mut v = arc(12.0, 9.0, 6.0, 180.0, 360.0);
            v.extend(arc(12.0, 15.0, 6.0, 0.0, 180.0));
            v.push(v[0]);
            line(&v);
            line(&[(12.0, 7.0), (12.0, 10.5)]);
        }
        Icon::Tap => {
            line(&arc(12.0, 12.0, 3.0, 0.0, 360.0));
            line(&arc(12.0, 12.0, 8.5, -60.0, 60.0));
            line(&arc(12.0, 12.0, 8.5, 120.0, 240.0));
        }
        Icon::Hidden => {
            // Перечёркнутый глаз.
            let mut v = arc(12.0, 18.0, 11.0, 215.0, 325.0);
            v.extend(arc(12.0, 5.5, 11.0, 35.0, 145.0));
            v.push(v[0]);
            line(&v);
            line(&arc(12.0, 11.8, 2.6, 0.0, 360.0));
            line(&[(4.5, 3.5), (19.5, 20.0)]);
        }
        Icon::Bell => {
            let mut v = vec![(4.5, 17.0), (6.5, 14.5)];
            v.extend(arc(12.0, 9.5, 5.5, 180.0, 360.0));
            v.extend([(17.5, 14.5), (19.5, 17.0), (4.5, 17.0)]);
            line(&v);
            line(&arc(12.0, 18.5, 2.4, 25.0, 155.0));
        }
        Icon::Gear => {
            let teeth = (0..=96).map(|i| {
                let t = i as f32 * TAU / 96.0;
                let r = 8.3 + 1.7 * ((t * 8.0).cos() * 3.0).clamp(-1.0, 1.0);
                (12.0 + r * t.cos(), 12.0 + r * t.sin())
            });
            line(&teeth.collect::<Vec<_>>());
            line(&arc(12.0, 12.0, 3.2, 0.0, 360.0));
        }
        Icon::Pad => {
            let mut v = arc(7.5, 11.0, 5.0, 180.0, 270.0);
            v.extend(arc(16.5, 11.0, 5.0, 270.0, 360.0));
            v.extend([(22.0, 16.5), (19.5, 18.5), (15.5, 14.5), (8.5, 14.5), (4.5, 18.5), (2.0, 16.5), (2.5, 11.0)]);
            line(&v);
            line(&[(6.0, 10.5), (10.0, 10.5)]);
            line(&[(8.0, 8.5), (8.0, 12.5)]);
            line(&arc(16.0, 10.5, 1.0, 0.0, 360.0));
        }
        Icon::Play => {
            line(&arc(12.0, 12.0, 9.5, 0.0, 360.0));
            line(&[(10.0, 8.0), (16.0, 12.0), (10.0, 16.0), (10.0, 8.0)]);
        }
        Icon::Stick => {
            line(&arc(12.0, 12.0, 9.5, 0.0, 360.0));
            line(&arc(12.0, 12.0, 4.5, 0.0, 360.0));
        }
        Icon::Gyro => {
            line(&arc(12.0, 12.0, 2.5, 0.0, 360.0));
            line(&arc(12.0, 12.0, 9.0, 200.0, 340.0));
            line(&arc(12.0, 12.0, 9.0, 20.0, 160.0));
            line(&[(20.8, 4.5), (20.5, 8.9), (16.2, 8.2)]);
            line(&[(3.2, 19.5), (3.5, 15.1), (7.8, 15.8)]);
        }
        Icon::Flip => {
            line(&[(8.0, 20.0), (8.0, 4.5)]);
            line(&[(4.5, 8.0), (8.0, 4.5), (11.5, 8.0)]);
            line(&[(16.0, 4.0), (16.0, 19.5)]);
            line(&[(12.5, 16.0), (16.0, 19.5), (19.5, 16.0)]);
        }
        Icon::Battery => {
            line(&[(3.0, 7.5), (18.5, 7.5), (18.5, 16.5), (3.0, 16.5), (3.0, 7.5)]);
            line(&[(21.5, 10.5), (21.5, 13.5)]);
            line(&[(6.5, 10.5), (6.5, 13.5)]);
        }
        Icon::Plus => {
            line(&[(12.0, 5.0), (12.0, 19.0)]);
            line(&[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Trash => {
            line(&[(4.5, 6.5), (19.5, 6.5)]);
            line(&[(9.0, 6.0), (9.5, 3.5), (14.5, 3.5), (15.0, 6.0)]);
            line(&[(6.5, 6.5), (7.5, 20.5), (16.5, 20.5), (17.5, 6.5)]);
        }
        Icon::Pencil => {
            line(&[(4.5, 19.5), (5.5, 15.0), (16.0, 4.5), (19.5, 8.0), (9.0, 18.5), (4.5, 19.5)]);
            line(&[(13.5, 7.0), (17.0, 10.5)]);
        }
        Icon::Next => line(&[(9.0, 5.5), (15.5, 12.0), (9.0, 18.5)]),
        Icon::Tray => {
            line(&[(12.0, 3.0), (12.0, 13.0)]);
            line(&[(8.0, 9.5), (12.0, 13.5), (16.0, 9.5)]);
            let mut v = vec![(3.0, 14.0)];
            v.extend(arc(6.0, 18.0, 3.0, 180.0, 90.0));
            v.extend(arc(18.0, 18.0, 3.0, 90.0, 0.0));
            v.push((21.0, 14.0));
            line(&v);
        }
    }
}

/// Область нажатия с подписью для программ чтения с экрана и рамкой при выборе с клавиатуры.
pub fn hit(ui: &Ui, rect: Rect, id: impl std::hash::Hash, info: WidgetInfo, corner: f32) -> Response {
    let r = ui.interact(rect, ui.id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(|| info.clone());
    if r.has_focus() {
        let ink = ui.visuals().text_color();
        ui.painter().rect_stroke(rect, corner, Stroke::new(2.0_f32, ink), StrokeKind::Outside);
    }
    r
}

pub fn info(text: &str) -> WidgetInfo {
    WidgetInfo::labeled(WidgetType::Button, true, text)
}

/// Подсветка под курсором и при нажатии.
pub fn state(m: &mut Motion, r: &Response, fill: Color32, ink: Color32) -> Color32 {
    let over = if r.is_pointer_button_down_on() {
        0.14
    } else if r.hovered() {
        0.08
    } else {
        0.0
    };
    mix(fill, ink, m.to((r.id, "state"), over, shapes::COLOR))
}

/// Кнопка-таблетка; `left` и `right` задают скругление сторон.
#[allow(clippy::too_many_arguments)]
pub fn pill(
    ui: &Ui,
    m: &mut Motion,
    rect: Rect,
    text: &str,
    fill: Color32,
    ink: Color32,
    left: f32,
    right: f32,
) -> Response {
    let r = hit(ui, rect, text, info(text), left.max(right));
    let press = m.on((r.id, "press"), r.is_pointer_button_down_on(), shapes::FAST);
    let q = |v: f32| lerp(v..=12.0, press).max(0.0) as u8;
    let corner = CornerRadius { nw: q(left), sw: q(left), ne: q(right), se: q(right) };
    let p = ui.painter();
    p.rect_filled(rect, corner, state(m, &r, fill, ink));
    p.text(rect.center(), Align2::CENTER_CENTER, text, bold(14.5), ink);
    r
}

/// Плитка-переключатель: выключенная круглая и бледная, включённая угловатая и яркая.
#[allow(clippy::too_many_arguments)]
pub fn tile(
    ui: &Ui,
    m: &mut Motion,
    pal: &Palette,
    rect: Rect,
    which: Icon,
    name: &str,
    about: &str,
    on: &mut bool,
) -> bool {
    let label = format!("{name}, {about}");
    let r = hit(ui, rect, name, WidgetInfo::selected(WidgetType::Checkbox, true, *on, label), 24.0);
    if r.clicked() {
        *on = !*on;
    }
    let k = m.on((r.id, "on"), *on, shapes::COLOR);
    let corner = lerp(32.0..=20.0, m.on((r.id, "corner"), *on, shapes::FAST));
    let press = m.on((r.id, "press"), r.is_pointer_button_down_on(), shapes::FAST);
    let ink = mix(c(pal.on_sec_box), c(pal.on_pri), k);
    let fill = state(m, &r, mix(c(pal.sec_box), c(pal.pri), k), ink);
    let rect = rect.shrink2(rect.size() * 0.02 * press);
    let p = ui.painter();
    p.rect_filled(rect, corner, fill);
    icon(p, pos2(rect.left() + 28.0, rect.center().y), 24.0, 2.0, ink, which, 0.0);
    let x = rect.left() + 52.0;
    // Короткая подпись — одна строка, длинная (ошибка) переносится, но не вылезает за край.
    let mut job = egui::text::LayoutJob::simple(about.into(), plain(13.8), ink, rect.right() - 12.0 - x);
    job.wrap.max_rows = 2;
    let about = ui.fonts(|f| f.layout_job(job));
    let up = if about.rows.len() > 1 { 8.0 } else { 0.0 };
    p.text(pos2(x, rect.center().y - 9.0 - up), Align2::LEFT_CENTER, name, bold(14.5), ink);
    let top = rect.center().y + 10.0 - up - about.rows[0].rect.height() / 2.0;
    p.galley(pos2(x, top), about, ink);
    r.clicked()
}

/// Круглая кнопка со значком.
pub fn icon_button(ui: &Ui, m: &mut Motion, pal: &Palette, at: Pos2, which: Icon, name: &str, turn: f32) -> Response {
    let rect = Rect::from_center_size(at, vec2(44.0, 36.0));
    let r = hit(ui, rect, name, info(name), 18.0);
    let over = m.on((r.id, "over"), r.hovered() || r.is_pointer_button_down_on(), shapes::COLOR);
    ui.painter().rect_filled(rect, 18.0, c(pal.high).gamma_multiply(over));
    let size = if matches!(which, Icon::Minimize | Icon::Close) { 22.0 } else { 20.0 };
    icon(ui.painter(), at, size, 1.7, c(pal.dim), which, turn);
    r
}

/// Ползунок с толстой дорожкой. `wave` — сила вибрации 0–1: заполненная часть идёт волной.
#[allow(clippy::too_many_arguments)]
pub fn slider(ui: &Ui, m: &mut Motion, pal: &Palette, rect: Rect, name: &str, value: &mut u32, max: u32, wave: f32) {
    let id = ui.id().with(name);
    let r = ui
        .interact(rect.expand2(vec2(6.0, 0.0)), id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let span = rect.width() - 4.0;
    if let (true, Some(at)) = (r.is_pointer_button_down_on() || r.clicked(), r.interact_pointer_pos()) {
        *value = (((at.x - rect.left() - 2.0) / span).clamp(0.0, 1.0) * max as f32).round() as u32;
    }
    if r.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { horizontal_arrows: true, ..Default::default() }));
        let (up, down) = ui.input(|i| (i.num_presses(Key::ArrowRight) as u32, i.num_presses(Key::ArrowLeft) as u32));
        *value = (*value + up).saturating_sub(down).min(max);
    }
    let v = *value;
    r.widget_info(|| WidgetInfo::slider(true, v as f64, name));

    let at = rect.left() + span * m.to((id, "at"), v as f32 / max as f32, shapes::COLOR);
    let cy = rect.center().y;
    let (pri, track) = (c(pal.pri), c(pal.track));
    let p = ui.painter();
    let filled = Rect::from_x_y_ranges(rect.left()..=at - 6.0, rect.y_range());
    if filled.width() > 1.0 {
        let k = m.to((id, "wave"), wave, shapes::FAST).max(0.0);
        if k < 0.02 {
            let bar = Rect::from_x_y_ranges(filled.x_range(), cy - 8.0..=cy + 8.0);
            p.rect_filled(bar, CornerRadius { nw: 8, sw: 8, ne: 2, se: 2 }, pri);
        } else {
            let time = if m.enabled { ui.input(|i| i.time) as f32 } else { 0.0 };
            let width = lerp(16.0..=7.0, (k * 4.0).min(1.0));
            let pts = (0..=(filled.width() / 2.0) as usize + 8)
                .map(|i| {
                    let x = filled.left() - 8.0 + i as f32 * 2.0;
                    pos2(x, cy + 10.0 * k * ((x / 24.0 + time * 3.0) * TAU).sin())
                })
                .collect();
            p.with_clip_rect(filled.intersect(p.clip_rect())).add(egui::Shape::line(pts, Stroke::new(width, pri)));
        }
    }
    let rest = Rect::from_x_y_ranges(at + 10.0..=rect.right(), cy - 8.0..=cy + 8.0);
    if rest.width() > 1.0 {
        p.rect_filled(rest, CornerRadius { nw: 2, sw: 2, ne: 8, se: 8 }, track);
    }
    let grip = lerp(4.0..=2.0, m.on((id, "grip"), r.is_pointer_button_down_on(), shapes::COLOR));
    let handle = Rect::from_center_size(pos2(at + 2.0, cy), vec2(grip, 44.0));
    p.rect_filled(handle, 2.0, pri);
    if r.has_focus() {
        p.rect_stroke(handle, 2.0, Stroke::new(2.0_f32, c(pal.ink)), StrokeKind::Outside);
    }
}

/// Полоса всех оттенков, 0–359. `true` — оттенок сменили.
pub fn hue(ui: &Ui, pal: &Palette, rect: Rect, name: &str, value: &mut u32) -> bool {
    let id = ui.id().with(name);
    let r = ui
        .interact(rect.expand2(vec2(6.0, 0.0)), id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let old = *value;
    if let (true, Some(at)) = (r.is_pointer_button_down_on() || r.clicked(), r.interact_pointer_pos()) {
        *value = (((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0) * 359.0).round() as u32;
    }
    if r.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { horizontal_arrows: true, ..Default::default() }));
        let (up, down) = ui.input(|i| (i.num_presses(Key::ArrowRight) as u32, i.num_presses(Key::ArrowLeft) as u32));
        *value = (*value + up * 3).saturating_sub(down * 3).min(359);
    }
    let v = *value;
    r.widget_info(|| WidgetInfo::slider(true, v as f64, name));

    let p = ui.painter();
    let shade = |deg: u32| {
        let [r, g, b] = hue_color(deg);
        Color32::from_rgb(r, g, b)
    };
    let bar = Rect::from_center_size(rect.center(), vec2(rect.width(), 16.0));
    p.rect_filled(bar, 8.0, shade(0));
    let mut mesh = Mesh::default();
    for i in 0..=36u32 {
        let x = lerp(bar.left() + 8.0..=bar.right() - 8.0, i as f32 / 36.0);
        mesh.colored_vertex(pos2(x, bar.top()), shade((i * 10).min(359)));
        mesh.colored_vertex(pos2(x, bar.bottom()), shade((i * 10).min(359)));
        if i > 0 {
            let n = i * 2;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(mesh);
    let at = pos2(lerp(bar.left() + 8.0..=bar.right() - 8.0, v as f32 / 359.0), bar.center().y);
    p.circle_filled(at, 14.0, c(pal.ink));
    p.circle_filled(at, 11.0, shade(v));
    if r.has_focus() {
        p.circle_stroke(at, 17.0, Stroke::new(2.0_f32, c(pal.ink)));
    }
    v != old
}
