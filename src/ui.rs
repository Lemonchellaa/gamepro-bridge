//! Окно программы.

use crate::{tray, window, Shared};
use eframe::egui::{self, *};
use gamepro_bridge::config::{default_target, Config, Target};
use gamepro_bridge::ds4::{Btn, Link};
use gamepro_bridge::engine::{Motor, Status};
use gamepro_bridge::run::lock;
use gamepro_bridge::update::{self, Phase, Release};
use std::sync::Arc;
use std::time::{Duration, Instant};

const BG: Color32 = Color32::from_rgb(0x1C, 0x20, 0x27);
const PANEL: Color32 = Color32::from_rgb(0x25, 0x2A, 0x33);
const LINE: Color32 = Color32::from_rgb(0x36, 0x3D, 0x49);
const INK: Color32 = Color32::from_rgb(0xE8, 0xEB, 0xF0);
const DIM: Color32 = Color32::from_rgb(0x9A, 0xA4, 0xB3);
const PAD: Color32 = Color32::from_rgb(0x2E, 0x34, 0x40);
const KEY: Color32 = Color32::from_rgb(0x40, 0x48, 0x57);
const KEY_HOVER: Color32 = Color32::from_rgb(0x4D, 0x57, 0x69);
const WARN: Color32 = Color32::from_rgb(0xF0, 0xA0, 0x5A);

const COLORS: [(&str, [u8; 3]); 6] = [
    ("Синий", [0x4D, 0x8D, 0xFF]),
    ("Бирюзовый", [0x22, 0xB8, 0xB0]),
    ("Зелёный", [0x4F, 0xB3, 0x5A]),
    ("Янтарный", [0xE0, 0x9A, 0x2B]),
    ("Красный", [0xE5, 0x53, 0x4B]),
    ("Розовый", [0xD7, 0x65, 0xB4]),
];

const VIEW: Vec2 = vec2(520.0, 318.0);

enum Shape_ {
    Round(f32, f32, f32),
    Box(f32, f32, f32, f32, f32),
}
use Shape_::{Box as Bx, Round};

#[rustfmt::skip]
const KEYS: [(Btn, &str, Shape_); 18] = [
    (Btn::L2, "L2", Bx(100.0, 4.0, 74.0, 20.0, 6.0)),
    (Btn::R2, "R2", Bx(346.0, 4.0, 74.0, 20.0, 6.0)),
    (Btn::L1, "L1", Bx(100.0, 29.0, 74.0, 20.0, 6.0)),
    (Btn::R1, "R1", Bx(346.0, 29.0, 74.0, 20.0, 6.0)),
    (Btn::Up, "Крестовина вверх", Bx(122.0, 86.0, 20.0, 26.0, 4.0)),
    (Btn::Down, "Крестовина вниз", Bx(122.0, 134.0, 20.0, 26.0, 4.0)),
    (Btn::Left, "Крестовина влево", Bx(95.0, 113.0, 26.0, 20.0, 4.0)),
    (Btn::Right, "Крестовина вправо", Bx(143.0, 113.0, 26.0, 20.0, 4.0)),
    (Btn::Triangle, "Треугольник", Round(388.0, 94.0, 14.0)),
    (Btn::Cross, "Крестик", Round(388.0, 152.0, 14.0)),
    (Btn::Square, "Квадрат", Round(359.0, 123.0, 14.0)),
    (Btn::Circle, "Круг", Round(417.0, 123.0, 14.0)),
    (Btn::Touch, "Тачпад", Bx(208.0, 68.0, 104.0, 66.0, 7.0)),
    (Btn::Share, "Share", Bx(186.0, 74.0, 9.0, 22.0, 4.0)),
    (Btn::Options, "Options", Bx(325.0, 74.0, 9.0, 22.0, 4.0)),
    (Btn::L3, "Левый стик", Round(196.0, 184.0, 29.0)),
    (Btn::R3, "Правый стик", Round(324.0, 184.0, 29.0)),
    (Btn::Ps, "PS", Round(260.0, 186.0, 11.0)),
];

pub struct App {
    shared: Shared,
    /// Открыто окошко «Что нового».
    show_notes: bool,
    cfg: Config,
    unsaved: bool,
    autostart: bool,
    selected: Btn,
    note: Option<String>,
    outline: Vec<Pos2>,
    last_frame: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, shared: Shared, note: Option<String>) -> Self {
        setup_style(&cc.egui_ctx);
        let cfg = lock(&shared.engine).config();
        Self {
            shared,
            show_notes: false,
            cfg,
            unsaved: false,
            autostart: window::autostart(),
            selected: Btn::Cross,
            note,
            outline: body_outline(),
            last_frame: Instant::now(),
        }
    }

    fn accent(&self) -> Color32 {
        let [r, g, b] = self.cfg.color;
        Color32::from_rgb(r, g, b)
    }

    fn save(&mut self) {
        self.note = self.cfg.save(&Config::path()).err().map(|e| format!("Настройки не сохранились: {e}"));
        self.unsaved = false;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        // Без vsync каждое движение мыши рисовало бы кадр, держим не больше 60 в секунду.
        std::thread::sleep(Duration::from_millis(16).saturating_sub(self.last_frame.elapsed()));
        self.last_frame = Instant::now();
        let status = lock(&self.shared.engine).status();
        let accent = self.accent();
        ctx.style_mut(|s| {
            s.visuals.selection.bg_fill = accent;
            s.visuals.selection.stroke = Stroke::new(2.0_f32, Color32::WHITE);
        });
        let before = self.cfg.clone();

        SidePanel::right("settings")
            .exact_width(300.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(PANEL).inner_margin(Margin { left: 20, right: 20, top: 18, bottom: 18 }))
            .show(ctx, |ui| self.settings(ui));
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin { left: 24, right: 24, top: 18, bottom: 18 }))
            .show(ctx, |ui| self.pad_view(ui, &status));
        if let (true, Some(r)) = (self.show_notes, self.shared.updater.available()) {
            self.notes_window(ctx, &r);
        }

        if self.cfg != before {
            lock(&self.shared.engine).set_config(&self.cfg);
            self.unsaved = true;
        }
        if self.unsaved && !ctx.input(|i| i.pointer.any_down()) {
            self.save();
        }
        // egui вычитает из задержки длительность кадра, выходит около 30 кадров/с.
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.unsaved {
            self.save();
        }
    }
}

impl App {
    fn settings(&mut self, ui: &mut Ui) {
        ui.spacing_mut().slider_width = ui.available_width();
        heading(ui, "Вибрация", &format!("{}%", self.cfg.vibration));
        ui.add(Slider::new(&mut self.cfg.vibration, 0..=150).show_value(false).trailing_fill(true));
        ui.add_space(4.0);
        ui.columns(2, |c| {
            for (ui, (text, motor)) in c.iter_mut().zip([("Левый мотор", Motor::Left), ("Правый мотор", Motor::Right)])
            {
                if wide_button(ui, text).clicked() {
                    lock(&self.shared.engine).test_motor(motor);
                }
            }
        });

        ui.add_space(18.0);
        heading(ui, "Мёртвая зона стиков", &format!("{}%", self.cfg.deadzone));
        ui.add(Slider::new(&mut self.cfg.deadzone, 0..=30).show_value(false).trailing_fill(true));

        ui.add_space(18.0);
        heading(ui, "Подсветка", "");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            for (name, c) in COLORS {
                let (rect, r) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, self.cfg.color == c, name));
                let p = ui.painter();
                p.circle_filled(rect.center(), 13.0, Color32::from_rgb(c[0], c[1], c[2]));
                if self.cfg.color == c || r.has_focus() {
                    p.circle_stroke(rect.center(), 16.5, Stroke::new(2.0_f32, INK));
                }
                if r.on_hover_text(name).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.cfg.color = c;
                }
            }
        });

        ui.add_space(8.0);
        ui.checkbox(&mut self.cfg.low_battery_pulse, "Пульсация от 30% и ниже");

        ui.add_space(18.0);
        heading(ui, "Запуск", "");
        if ui.checkbox(&mut self.autostart, "Вместе с Windows").changed() {
            if let Err(e) = window::set_autostart(self.autostart) {
                self.note = Some(format!("Автозапуск не изменился: {e}"));
                self.autostart = window::autostart();
            }
        }
        ui.checkbox(&mut self.cfg.close_to_tray, "Сворачивать в трей");

        ui.add_space(18.0);
        if wide_button(ui, "Сбросить настройки").clicked() {
            self.cfg = Config::default();
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| self.version_row(ui));
    }

    fn pad_view(&mut self, ui: &mut Ui, st: &Status) {
        let on = st.link.is_some();
        let left = match st.link {
            None => "Нажмите PS, чтобы подключить".to_string(),
            Some(l) => {
                let mut s = if l == Link::Usb { "USB" } else { "Bluetooth" }.to_string();
                if let Some(b) = st.state.battery {
                    s += &format!(", заряд {b}%");
                }
                if st.state.charging {
                    s += ", заряжается";
                }
                s
            }
        };
        let right = match (on, st.xbox) {
            (true, true) => "Игры видят геймпад",
            (true, false) if st.error.is_some() => "Не подключён",
            (true, false) => "Подключается…",
            _ => "Ждёт геймпад",
        };
        self.route(ui, &left, right, on && st.xbox);

        let message = st.error.as_ref().or(self.note.as_ref());
        let phase = self.shared.updater.phase();
        let strip = !matches!(phase, Phase::Idle | Phase::Checking | Phase::UpToDate | Phase::Failed(_, None));
        let below = 44.0 + if strip { 52.0 } else { 0.0 };
        let (area, _) = ui.allocate_exact_size(ui.available_size() - vec2(0.0, below), Sense::hover());
        let mut top = area.top() + 8.0;
        if let Some(m) = message {
            let g = ui.painter().layout(m.clone(), FontId::proportional(13.0), WARN, area.width());
            top += g.size().y + 4.0;
            ui.painter().galley(pos2(area.left(), area.top() + 4.0), g, WARN);
        }
        let k = ((area.bottom() - top) / VIEW.y).min(area.width() / VIEW.x);
        let org = pos2(area.center().x - VIEW.x * k / 2.0, top);
        self.draw_pad(ui, st, on, org, k);

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let name = KEYS.iter().find(|x| x.0 == self.selected).map_or("", |x| x.1);
            ui.label(name);
            arrow(ui);
            let mut t = self.cfg.target(self.selected);
            ComboBox::from_id_salt("target").width(140.0).height(420.0).selected_text(t.label()).show_ui(ui, |ui| {
                for x in Target::ALL {
                    ui.selectable_value(&mut t, x, x.label());
                }
            });
            self.cfg.set_target(self.selected, t);
            if t != default_target(self.selected) && ui.button("Вернуть").clicked() {
                self.cfg.set_target(self.selected, default_target(self.selected));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Нажмите кнопку на схеме, чтобы переназначить").size(13.0).color(DIM));
            });
        });
        if strip {
            self.update_strip(ui, &phase);
        }
    }

    /// Полоса внизу, когда есть новая версия.
    fn update_strip(&mut self, ui: &mut Ui, phase: &Phase) {
        ui.add_space(8.0);
        Frame::new().fill(PANEL).corner_radius(6).inner_margin(Margin::symmetric(12, 5)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let text = match phase {
                    Phase::Available(r) => format!("Вышла версия {}", r.version),
                    Phase::Downloading(r) => format!("Скачиваю версию {}…", r.version),
                    Phase::Restarting => "Перезапускаюсь…".into(),
                    Phase::Failed(e, _) => e.clone(),
                    _ => String::new(),
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.shared.updater.available().is_some() {
                        if ui.button("Обновить").clicked() {
                            self.install();
                        }
                        if ui.button("Что нового").clicked() {
                            self.show_notes = true;
                        }
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(text).truncate()));
                });
            });
        });
    }

    fn install(&mut self) {
        self.show_notes = false;
        self.shared.updater.install_async(false, || {
            tray::quit();
        });
    }

    fn notes_window(&mut self, ctx: &Context, r: &Release) {
        let mut open = true;
        egui::Window::new(format!("Версия {}", r.version))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .fixed_size([460.0, 320.0])
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ScrollArea::vertical().max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.label(update::plain_notes(&r.notes));
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Геймпад отключится на несколько секунд. Лучше обновляться не во время игры.")
                        .size(13.0)
                        .color(DIM),
                );
                ui.add_space(4.0);
                if ui.button("Обновить").clicked() {
                    self.install();
                }
            });
        self.show_notes &= open;
    }

    fn version_row(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let text = match self.shared.updater.phase() {
                Phase::Checking => "Проверяю обновления…".to_string(),
                Phase::UpToDate => format!("Версия {}, последняя", update::version()),
                Phase::Failed(e, None) => {
                    ui.add(Label::new(RichText::new("Не удалось проверить").size(13.0).color(WARN))).on_hover_text(e);
                    String::new()
                }
                _ => format!("Версия {}", update::version()),
            };
            ui.label(RichText::new(text).size(13.0).color(DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let r = ui.add(Button::new(RichText::new("Проверить").size(13.0)));
                if r.on_hover_text("Проверить обновления").clicked() {
                    self.shared.updater.check_async();
                }
            });
        });
    }

    fn route(&self, ui: &mut Ui, left: &str, right: &str, linked: bool) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        let p = ui.painter();
        let big = FontId::proportional(22.0);
        let small = FontId::proportional(13.0);
        p.text(rect.left_top(), Align2::LEFT_TOP, "GPS13B", big.clone(), INK);
        let a = p.text(rect.left_bottom(), Align2::LEFT_BOTTOM, left, small.clone(), DIM);
        p.text(rect.right_top(), Align2::RIGHT_TOP, "Xbox 360", big, INK);
        let b = p.text(rect.right_bottom(), Align2::RIGHT_BOTTOM, right, small, DIM);
        let ends = [pos2(a.right() + 14.0, rect.center().y), pos2(b.left() - 14.0, rect.center().y)];
        if linked {
            p.line_segment(ends, Stroke::new(3.0_f32, self.accent()));
        } else {
            p.extend(egui::Shape::dashed_line(&ends, Stroke::new(3.0_f32, LINE), 8.0, 6.0));
        }
    }

    fn draw_pad(&mut self, ui: &mut Ui, st: &Status, on: bool, org: Pos2, k: f32) {
        let accent = self.accent();
        let fade = |c: Color32| if on { c } else { BG.lerp_to_gamma(c, 0.45) };
        let at = |x: f32, y: f32| org + vec2(x, y) * k;
        let p = ui.painter().clone();

        let glow = self.cfg.pulse(st.state.battery, st.state.charging, ui.input(|i| i.time) as f32);

        // Корпус: вертикальные полоски между верхней и нижней границами контура.
        let mut mesh = Mesh::default();
        let mut x = 42.0;
        while x <= 478.0 {
            let ys = crossings(&self.outline, x);
            if let Some((a, b)) = ys {
                let i = mesh.vertices.len() as u32;
                mesh.colored_vertex(at(x, a), fade(PAD));
                mesh.colored_vertex(at(x, b), fade(PAD));
                if i >= 2 {
                    mesh.add_triangle(i - 2, i - 1, i);
                    mesh.add_triangle(i - 1, i, i + 1);
                }
            }
            x += 1.0;
        }
        p.add(mesh);
        let edge = self.outline.iter().map(|q| at(q.x, q.y)).collect();
        p.add(egui::Shape::closed_line(edge, Stroke::new(1.5_f32, fade(LINE))));

        // Моторы: кольцо светится и дрожит, пока мотор работает.
        let time = ui.input(|i| i.time);
        for (cx, r, power) in [(82.0, 23.0, st.motors.0), (438.0, 15.0, st.motors.1)] {
            let power = if on { power } else { 0 };
            let shift = if power > 0 { (time * 90.0).sin() as f32 * 1.5 } else { 0.0 };
            let (w, c) = if power > 0 { (2.0 + power as f32 / 60.0, accent) } else { (2.0, fade(LINE)) };
            p.circle_stroke(at(cx + shift, 246.0), r * k, Stroke::new(w, c));
        }
        if st.motors != (0, 0) {
            ui.ctx().request_repaint();
        }

        for (b, name, shape) in &KEYS {
            let rect = match *shape {
                Round(x, y, r) => Rect::from_center_size(at(x, y), Vec2::splat(r * 2.0 * k)),
                Bx(x, y, w, h, _) => Rect::from_min_size(at(x, y), vec2(w, h) * k),
            };
            // Узкие кнопки Share и Options трудно поймать мышью, расширяем область нажатия.
            let hit = rect.expand2(vec2((22.0 - rect.width()).max(0.0) / 2.0, 0.0));
            let r = ui.interact(hit, ui.id().with(b), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let selected = self.selected == *b;
            r.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, *name));
            if r.clicked() {
                self.selected = *b;
            }
            let v = st.state.value(*b);
            let base = fade(if r.hovered() { KEY_HOVER } else { KEY });
            let fill = if v > 0 { base.lerp_to_gamma(accent, 0.35 + v as f32 / 255.0 * 0.65) } else { base };
            let ring = if selected || r.has_focus() { Stroke::new(2.5_f32, fade(INK)) } else { Stroke::NONE };
            match *shape {
                Round(_, _, rad) => {
                    p.circle(rect.center(), rad * k, fill, ring);
                }
                Bx(_, _, _, _, rad) => {
                    p.rect(rect, CornerRadius::same((rad * k) as u8), fill, ring, StrokeKind::Middle);
                }
            }
            let ink = Stroke::new(1.6_f32, fade(INK));
            let (c, s) = (rect.center(), 5.0 * k);
            match b {
                Btn::Cross => {
                    p.line_segment([c - vec2(s, s), c + vec2(s, s)], ink);
                    p.line_segment([c + vec2(-s, s), c + vec2(s, -s)], ink);
                }
                Btn::Circle => {
                    p.circle_stroke(c, s * 1.1, ink);
                }
                Btn::Square => {
                    p.rect_stroke(Rect::from_center_size(c, Vec2::splat(s * 1.9)), 0, ink, StrokeKind::Middle);
                }
                Btn::Triangle => {
                    let tri = vec![c + vec2(0.0, -s * 1.25), c + vec2(s * 1.15, s * 0.8), c + vec2(-s * 1.15, s * 0.8)];
                    p.add(egui::Shape::closed_line(tri, ink));
                }
                Btn::L1 | Btn::R1 | Btn::L2 | Btn::R2 => {
                    p.text(c, Align2::CENTER_CENTER, name, FontId::proportional(13.0 * k), fade(INK));
                }
                Btn::Ps => {
                    p.text(c, Align2::CENTER_CENTER, name, FontId::proportional(10.0 * k), fade(INK));
                }
                Btn::L3 | Btn::R3 => {
                    let (x, y) = if *b == Btn::L3 { (st.state.lx, st.state.ly) } else { (st.state.rx, st.state.ry) };
                    let d = (vec2(x as f32, y as f32) - Vec2::splat(127.5)) / 127.5;
                    p.circle_filled(c + d * 10.0 * k, 19.0 * k, fade(PAD));
                }
                _ => {}
            }
        }
        p.rect_filled(
            Rect::from_min_size(at(212.0, 60.0), vec2(96.0, 4.0) * k),
            2,
            fade(BG.lerp_to_gamma(accent, glow)),
        );
    }
}

fn heading(ui: &mut Ui, text: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(text).size(16.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(value).color(DIM)));
    });
    ui.add_space(4.0);
}

fn wide_button(ui: &mut Ui, text: &str) -> Response {
    ui.add_sized([ui.available_width(), 33.0], Button::new(RichText::new(text).size(14.0)))
        .on_hover_cursor(CursorIcon::PointingHand)
}

fn arrow(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    ui.painter().arrow(r.left_center(), vec2(14.0, 0.0), Stroke::new(1.5_f32, DIM));
}

/// Контур корпуса из макета, развёрнутый в ломаную.
fn body_outline() -> Vec<Pos2> {
    #[rustfmt::skip]
    const CURVES: [[f32; 6]; 12] = [
        [150.0, 48.0, 190.0, 50.0, 205.0, 56.0], [205.0, 56.0, 315.0, 56.0, 315.0, 56.0],
        [330.0, 50.0, 370.0, 48.0, 400.0, 60.0], [440.0, 72.0, 462.0, 150.0, 476.0, 230.0],
        [484.0, 282.0, 462.0, 306.0, 436.0, 300.0], [412.0, 294.0, 396.0, 262.0, 380.0, 234.0],
        [372.0, 224.0, 360.0, 222.0, 345.0, 222.0], [345.0, 222.0, 175.0, 222.0, 175.0, 222.0],
        [160.0, 222.0, 148.0, 224.0, 140.0, 234.0], [124.0, 262.0, 108.0, 294.0, 84.0, 300.0],
        [58.0, 306.0, 36.0, 282.0, 44.0, 230.0], [58.0, 150.0, 80.0, 72.0, 120.0, 60.0],
    ];
    let mut at = pos2(120.0, 60.0);
    let mut out = vec![at];
    for c in &CURVES {
        let (a, b, e) = (pos2(c[0], c[1]), pos2(c[2], c[3]), pos2(c[4], c[5]));
        for i in 1..=16 {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            let v = at.to_vec2() * u * u * u
                + a.to_vec2() * 3.0 * u * u * t
                + b.to_vec2() * 3.0 * u * t * t
                + e.to_vec2() * t * t * t;
            out.push(v.to_pos2());
        }
        at = e;
    }
    out.dedup();
    out.pop(); // контур замкнут, последняя точка совпадает с первой
    out
}

/// Верхняя и нижняя границы контура на вертикали `x`.
fn crossings(poly: &[Pos2], x: f32) -> Option<(f32, f32)> {
    let mut span: Option<(f32, f32)> = None;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if (a.x <= x) != (b.x <= x) {
            let y = a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x);
            span = Some(span.map_or((y, y), |(lo, hi)| (lo.min(y), hi.max(y))));
        }
    }
    span
}

fn setup_style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let list = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    for (i, f) in ["bahnschrift.ttf", "segoeui.ttf"].into_iter().enumerate() {
        if let Ok(data) = std::fs::read(format!(r"C:\Windows\Fonts\{f}")) {
            // Bahnschrift сидит в строке выше середины, сдвигаем вниз.
            let tweak = FontTweak { y_offset_factor: if i == 0 { 0.1 } else { 0.0 }, ..Default::default() };
            fonts.font_data.insert(f.into(), Arc::new(FontData::from_owned(data).tweak(tweak)));
            list.insert(i.min(list.len()), f.into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Dark);
    ctx.send_viewport_cmd(ViewportCommand::SetTheme(SystemTheme::Dark));
    ctx.all_styles_mut(|s| {
        for (style, size) in [(TextStyle::Body, 15.0), (TextStyle::Button, 15.0)] {
            s.text_styles.insert(style, FontId::proportional(size));
        }
        s.interaction.selectable_labels = false;
        s.spacing.button_padding = vec2(12.0, 7.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.icon_width = 18.0;
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0_f32, LINE);
        v.extreme_bg_color = BG;
        v.slider_trailing_fill = true;
        let w = &mut v.widgets;
        for (x, fill) in
            [(&mut w.inactive, KEY), (&mut w.hovered, KEY_HOVER), (&mut w.active, KEY_HOVER), (&mut w.open, KEY)]
        {
            x.bg_fill = fill;
            x.weak_bg_fill = fill;
            x.bg_stroke = Stroke::NONE;
            x.fg_stroke = Stroke::new(1.5_f32, INK);
            x.corner_radius = CornerRadius::same(5);
            x.expansion = 0.0;
        }
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);
    });
}
