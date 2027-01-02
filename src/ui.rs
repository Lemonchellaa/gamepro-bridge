//! Окно программы: Material 3 Expressive, цвета берутся из подсветки геймпада.

use crate::widgets::{self as w, bold, c, mix, plain, wide, Icon, Motion, N};
use crate::{tray, window, Shared};
use eframe::egui::*;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
use stickmorph::config::{default_target, Config, Target};
use stickmorph::ds4::{Btn, Link};
use stickmorph::engine::{Motor, Status};
use stickmorph::hidhide;
use stickmorph::lang::{self, tr, trf, Lang};
use stickmorph::light::{clock, hue_color, hue_of, Effect, Now};
use stickmorph::model::Model;
use stickmorph::run::lock;
use stickmorph::setup::{Hiding, Item, Part, Step};
use stickmorph::shapes::{cookie, rounded, Radii, Spring, COLOR, FAST, SLOW};
use stickmorph::theme::Palette;
use stickmorph::update::{self, Phase, Release};

/// Размер окна в единицах макета и масштаб макета на экране.
pub const SIZE: Vec2 = vec2(960.0, 600.0);
const ZOOM: f32 = 0.87;

pub fn zoom() -> f32 {
    #[cfg(feature = "demo")]
    return ZOOM * crate::demo::scale();
    #[cfg(not(feature = "demo"))]
    ZOOM
}

const COLORS: [(&str, [u8; 3]); 12] = [
    ("Красный", [0xE5, 0x53, 0x4B]),
    ("Оранжевый", [0xEF, 0x7A, 0x3A]),
    ("Янтарный", [0xE0, 0x9A, 0x2B]),
    ("Жёлтый", [0xE8, 0xC9, 0x3A]),
    ("Салатовый", [0x9C, 0xCB, 0x3B]),
    ("Зелёный", [0x4F, 0xB3, 0x5A]),
    ("Бирюзовый", [0x22, 0xB8, 0xB0]),
    ("Голубой", [0x45, 0xB7, 0xF0]),
    ("Синий", [0x4D, 0x8D, 0xFF]),
    ("Фиолетовый", [0x9F, 0x5B, 0xF0]),
    ("Розовый", [0xD7, 0x65, 0xB4]),
    ("Белый", [0xF2, 0xF4, 0xF8]),
];

/// Окошко с подробными настройками.
#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Light,
    Touch,
    Pad,
    Drivers,
}

/// Левый верхний угол рисунка геймпада (520×318) в окне.
const PAD: Vec2 = vec2(48.0, 114.0);
const STAGE: Rect = Rect { min: pos2(16.0, 48.0), max: pos2(600.0, 440.0) };
const TARGET: Rect = Rect { min: pos2(226.0, 368.0), max: pos2(390.0, 414.0) };

/// Значок выбора языка в заголовке.
const LANG: Pos2 = pos2(796.0, 24.0);

/// Кнопка, подпись, место на рисунке (x, y, ширина, высота), скругление.
#[rustfmt::skip]
const KEYS: [(Btn, &str, [f32; 5]); 18] = [
    (Btn::L2, "L2", [96.0, 2.0, 82.0, 22.0, 11.0]),
    (Btn::R2, "R2", [342.0, 2.0, 82.0, 22.0, 11.0]),
    (Btn::L1, "L1", [96.0, 27.0, 82.0, 22.0, 11.0]),
    (Btn::R1, "R1", [342.0, 27.0, 82.0, 22.0, 11.0]),
    (Btn::Up, "Крестовина вверх", [119.0, 82.0, 26.0, 29.0, 10.0]),
    (Btn::Down, "Крестовина вниз", [119.0, 135.0, 26.0, 29.0, 10.0]),
    (Btn::Left, "Крестовина влево", [90.0, 110.0, 29.0, 26.0, 10.0]),
    (Btn::Right, "Крестовина вправо", [145.0, 110.0, 29.0, 26.0, 10.0]),
    (Btn::Triangle, "Треугольник", [371.0, 77.0, 34.0, 34.0, 17.0]),
    (Btn::Cross, "Крестик", [371.0, 135.0, 34.0, 34.0, 17.0]),
    (Btn::Square, "Квадрат", [342.0, 106.0, 34.0, 34.0, 17.0]),
    (Btn::Circle, "Круг", [400.0, 106.0, 34.0, 34.0, 17.0]),
    (Btn::Touch, "Тачпад", [206.0, 72.0, 108.0, 62.0, 18.0]),
    (Btn::Share, "Share", [184.0, 73.0, 12.0, 26.0, 6.0]),
    (Btn::Options, "Options", [324.0, 73.0, 12.0, 26.0, 6.0]),
    (Btn::L3, "Левый стик", [167.0, 155.0, 58.0, 58.0, 29.0]),
    (Btn::R3, "Правый стик", [295.0, 155.0, 58.0, 58.0, 29.0]),
    (Btn::Ps, "PS", [247.0, 172.0, 26.0, 26.0, 13.0]),
];

/// Контуры, посчитанные один раз.
struct Shapes {
    outline: Vec<Pos2>,
    /// Обычный и выбранный вид каждой кнопки из `KEYS`.
    keys: Vec<(Radii, Radii)>,
    big: Radii,
    dot: Radii,
    dot_on: Radii,
    motors: [Radii; 2],
}

impl Shapes {
    fn new() -> Self {
        let keys = KEYS.iter().map(|&(b, _, [_, _, w, h, r])| {
            let on = match b {
                Btn::L3 | Btn::R3 => cookie(N, 9, w / 2.0 + 4.0, 0.042),
                Btn::Triangle | Btn::Cross | Btn::Square | Btn::Circle | Btn::Ps => cookie(N, 8, w / 2.0 + 4.0, 0.055),
                Btn::Touch => rounded(N, w + 4.0, h + 4.0, 31.0),
                _ => rounded(N, w + 6.0, h + 6.0, if w < 16.0 { 9.0 } else { 7.0 }),
            };
            (rounded(N, w, h, r), on)
        });
        Self {
            outline: body_outline(),
            keys: keys.collect(),
            big: cookie(N, 12, 186.0, 0.028),
            dot: cookie(N, 8, 15.0, 0.0),
            dot_on: cookie(N, 8, 19.5, 0.055),
            motors: [cookie(N, 9, 22.0, 0.045), cookie(N, 7, 15.0, 0.065)],
        }
    }
}

pub struct App {
    shared: Shared,
    /// Открыто окошко «Что нового».
    show_notes: bool,
    panel: Option<Panel>,
    /// Для какого подключения и когда узнавали, скрыт ли геймпад; `None` — окошко драйверов закрыто.
    hiding_for: Option<(Option<Link>, Instant)>,
    /// Включают скрытие: запомнить это в настройках, когда получится.
    hiding_wanted: bool,
    /// Открыт выбор кнопки Xbox.
    choosing: bool,
    /// Открыт выбор языка.
    choosing_lang: bool,
    cfg: Config,
    unsaved: bool,
    autostart: bool,
    selected: Btn,
    /// Последний подключённый геймпад.
    model: Option<Model>,
    note: Option<String>,
    /// Мотор, который проверяют кнопкой, и когда проверка кончится.
    testing: Option<(Motor, Instant)>,
    shapes: Shapes,
    motion: Motion,
    pal: Palette,
    from: Palette,
    to: Palette,
    /// Ход смены палитры от 0 до 1.
    recolor: Spring,
    styled: bool,
    /// Сколько раз повернулась большая фигура.
    turns: u32,
    spin: [f32; 2],
    dark: bool,
    blurred: bool,
    last_frame: Instant,
    /// Пока окно живо, `watch` будит его при изменениях.
    _alive: Arc<()>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, shared: Shared, note: Option<String>) -> Self {
        let ctx = &cc.egui_ctx;
        w::fonts(ctx);
        ctx.set_zoom_factor(zoom());
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let cfg = lock(&shared.engine).config();
        cfg.apply_lang();
        let dark = cfg.dark.unwrap_or(ctx.system_theme() != Some(Theme::Light));
        let pal = Palette::new(cfg.color, dark);
        let alive = Arc::new(());
        #[cfg(not(feature = "demo"))]
        shared.setup.refresh();
        // Без USBip игры геймпад не увидят, поэтому сразу предлагаем установить.
        let panel = (!shared.setup.items()[0].installed).then_some(Panel::Drivers);
        watch(ctx.clone(), shared.clone(), Arc::downgrade(&alive));
        #[allow(unused_mut)]
        let mut app = Self {
            shared,
            show_notes: false,
            panel,
            hiding_for: None,
            hiding_wanted: false,
            choosing: false,
            choosing_lang: false,
            cfg,
            unsaved: false,
            autostart: window::autostart(),
            selected: Btn::Cross,
            model: None,
            note,
            testing: None,
            shapes: Shapes::new(),
            motion: Motion::new(window::animations()),
            pal,
            from: pal,
            to: pal,
            recolor: Spring::at(1.0),
            styled: false,
            turns: 0,
            spin: [0.0; 2],
            dark,
            blurred: window::backdrop(dark),
            last_frame: Instant::now(),
            _alive: alive,
        };
        #[cfg(feature = "demo")]
        app.demo();
        app
    }

    #[cfg(feature = "demo")]
    fn demo(&mut self) {
        use crate::demo::{button, get};
        self.selected = get("sel").map_or(Btn::Cross, |b| button(&b));
        self.choosing = get("open").as_deref() == Some("menu");
        self.choosing_lang = get("open").as_deref() == Some("lang");
        self.show_notes = get("open").as_deref() == Some("notes");
        self.panel = match get("open").as_deref() {
            Some("light") => Some(Panel::Light),
            Some("touch") => Some(Panel::Touch),
            Some("pad") => Some(Panel::Pad),
            Some("drivers") => Some(Panel::Drivers),
            _ => None,
        };
        self.autostart = get("auto").as_deref() != Some("0");
    }

    fn save(&mut self) {
        self.note = self.cfg.save(&Config::path()).err().map(|e| trf("Настройки не сохранились: {}", &[&e]));
        self.unsaved = false;
    }

    /// Плавно перекрашивает окно, когда сменились подсветка или тема.
    fn repaint_theme(&mut self, ctx: &Context) {
        let dark = self.cfg.dark.unwrap_or(ctx.system_theme() != Some(Theme::Light));
        if dark != self.dark {
            self.dark = dark;
            self.blurred = window::backdrop(dark);
        }
        let to = Palette::new(self.cfg.color, dark);
        if to != self.to {
            (self.from, self.to) = (self.pal, to);
            self.recolor = Spring::at(0.0);
        }
        if !self.motion.enabled {
            self.recolor = Spring::at(1.0);
        } else if self.recolor.x != 1.0 {
            self.motion.moving |= self.recolor.step(1.0, COLOR, self.motion.dt);
        }
        let pal = self.from.lerp(&self.to, self.recolor.x);
        if pal != self.pal || !self.styled {
            (self.pal, self.styled) = (pal, true);
            style(ctx, &pal);
        }
    }
}

/// Как часто смотреть, не поставили ли драйверы без нас.
const DRIVERS_EVERY: Duration = Duration::from_secs(3);

/// Перерисовывает окно, только когда на нём что-то изменилось: само по себе оно не тратит процессор.
fn watch(ctx: Context, shared: Shared, alive: Weak<()>) {
    std::thread::spawn(move || {
        let look =
            || (lock(&shared.engine).status(), shared.updater.phase(), (shared.setup.items(), shared.setup.hiding()));
        let mut last = look();
        #[cfg_attr(feature = "demo", allow(unused_mut))]
        let mut checked = Instant::now();
        while alive.strong_count() > 0 {
            std::thread::sleep(Duration::from_millis(33));
            if cfg!(not(feature = "demo")) && checked.elapsed() > DRIVERS_EVERY {
                shared.setup.refresh();
                checked = Instant::now();
            }
            let new = look();
            if (new.1 != last.1 || new.2 != last.2 || new.0.differs(&last.0)) && !window::minimized() {
                last = new;
                ctx.request_repaint();
            }
        }
    });
}

impl eframe::App for App {
    /// Нажатия из `click=x,y;x,y` (в единицах макета) по одному каждые 0,35 с.
    #[cfg(feature = "demo")]
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        crate::demo::clicks(ctx.input(|i| i.time), raw);
    }

    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        let a = match (self.blurred, self.dark) {
            (false, _) => 1.0,
            (_, true) => 0.55,
            (_, false) => 0.5,
        };
        c(self.pal.bg).gamma_multiply(a).to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        // Без vsync каждое движение мыши рисовало бы кадр, держим не больше 60 в секунду.
        std::thread::sleep(Duration::from_millis(16).saturating_sub(self.last_frame.elapsed()));
        self.motion.dt = self.last_frame.elapsed().as_secs_f32();
        self.motion.moving = false;
        self.last_frame = Instant::now();
        let status = lock(&self.shared.engine).status();
        let before = self.cfg.clone();
        self.repaint_theme(ctx);
        if let Some(p) = &status.pad {
            self.model = Some(self.cfg.shown_model(p.model));
        }

        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            self.title_bar(ui);
            self.stage(ui, &status);
            self.light(ui);
            self.battery(ui, &status);
            self.settings(ui, &status);
        });
        self.target_menu(ctx);
        self.lang_menu(ctx);
        match self.panel {
            Some(Panel::Light) => self.light_panel(ctx),
            Some(Panel::Touch) => self.touch_panel(ctx),
            Some(Panel::Pad) => self.pad_panel(ctx, &status),
            Some(Panel::Drivers) => self.drivers_panel(ctx, &status),
            None => {}
        }
        if self.hiding_wanted {
            match self.shared.setup.hiding() {
                Hiding::Busy(_) => {}
                h => {
                    self.hiding_wanted = false;
                    self.cfg.hide_pad = matches!(h, Hiding::Known { on: true, .. });
                }
            }
        }
        if let (true, Some(r)) = (self.show_notes, self.shared.updater.available()) {
            self.notes_window(ctx, &r);
        }

        if self.cfg != before {
            lock(&self.shared.engine).set_config(&self.cfg);
            self.unsaved = true;
        }
        #[cfg(feature = "demo")]
        {
            self.unsaved = false;
            ctx.request_repaint();
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = shot {
                if crate::demo::save(&img, &self.cfg) {
                    std::process::exit(0);
                }
            }
            if crate::demo::due(ctx.input(|i| i.time)) {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        if self.unsaved && !ctx.input(|i| i.pointer.any_down()) {
            self.save();
        }
        let light = status.link.and(self.cfg.light_frame(status.state.battery, status.state.charging));
        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            return; // свёрнутое окно никто не видит, Windows попросит кадр сама
        }
        if self.motion.moving || (status.motors != (0, 0) && self.motion.enabled) {
            ctx.request_repaint();
        } else if let Some(t) = light.or(self.testing.map(|_| Duration::from_millis(50))) {
            ctx.request_repaint_after(t);
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        // Окно закрыли, пока HidHide ещё работал: выбор не теряем, движок доведёт его до конца.
        if self.hiding_wanted && !matches!(self.shared.setup.hiding(), Hiding::Failed(_)) {
            self.cfg.hide_pad = true;
            lock(&self.shared.engine).set_config(&self.cfg);
            self.unsaved = true;
        }
        if self.unsaved {
            self.save();
        }
    }
}

impl App {
    fn title_bar(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let bar = Rect::from_min_size(Pos2::ZERO, vec2(SIZE.x, 48.0));
        if ui.interact(bar, ui.id().with("bar"), Sense::DRAG).drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let title = format!("{} {}", crate::TITLE, update::version());
        let t = ui.painter().text(pos2(24.0, 24.0), Align2::LEFT_CENTER, title, plain(14.5), c(pal.dim));

        let phase = self.shared.updater.phase();
        let checking = matches!(phase, Phase::Checking);
        let m = &mut self.motion;
        let time = ui.input(|i| i.time) as f32;
        let turn = if checking && m.enabled { time * 5.0 } else { 0.0 };
        m.moving |= checking;
        let managed = matches!(phase, Phase::Winget);
        let at = pos2(t.right() + if managed { -10.0 } else { 28.0 }, 24.0);
        if !managed
            && w::icon_button(ui, m, &pal, at, Icon::Refresh, tr("Проверить обновления"), turn)
                .on_hover_text(tr("Проверить обновления"))
                .clicked()
            && !checking
        {
            self.shared.updater.check_async();
        }
        let short = match &phase {
            Phase::Checking => tr("Проверяю обновления…"),
            Phase::UpToDate => tr("Последняя версия"),
            Phase::Winget => tr("Обновляется через winget"),
            Phase::Failed(_, None) => tr("Не удалось проверить"),
            _ => "",
        };
        let g = ui.painter().layout_no_wrap(short.into(), plain(14.0), c(pal.dim));
        let place = Rect::from_min_size(pos2(at.x + 26.0, 24.0 - g.size().y / 2.0), g.size());
        ui.painter().galley(place.min, g, c(pal.dim));
        if let Phase::Failed(e, None) = &phase {
            ui.interact(place, ui.id().with("why"), Sense::hover()).on_hover_text(e);
        }

        for (x, icon, name) in [
            (LANG.x, Icon::Globe, tr("Язык")),
            (
                840.0,
                if self.dark { Icon::Sun } else { Icon::Moon },
                if self.dark { tr("Светлая тема") } else { tr("Тёмная тема") },
            ),
            (884.0, Icon::Minimize, tr("Свернуть")),
            (928.0, Icon::Close, tr("Закрыть")),
        ] {
            if w::icon_button(ui, &mut self.motion, &pal, pos2(x, 24.0), icon, name, 0.0).on_hover_text(name).clicked()
            {
                match icon {
                    Icon::Minimize => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                    Icon::Close => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                    Icon::Globe => self.choosing_lang = true,
                    _ => self.cfg.dark = Some(!self.dark),
                }
            }
        }
        self.update_strip(ui, &phase, at.x + 26.0, 766.0);
    }

    /// Полоса в заголовке, когда есть новая версия.
    fn update_strip(&mut self, ui: &mut Ui, phase: &Phase, left: f32, right: f32) {
        let pal = self.pal;
        let text = match phase {
            Phase::Available(r) => trf("Вышла версия {}", &[&r.version]),
            Phase::Downloading(r) => trf("Скачиваю версию {}…", &[&r.version]),
            Phase::Restarting => tr("Перезапускаюсь…").into(),
            Phase::Failed(e, Some(_)) => e.clone(),
            _ => return,
        };
        let buttons = if self.shared.updater.available().is_some() { 206.0 } else { 0.0 };
        let mut job = text::LayoutJob::simple_singleline(text.clone(), bold(14.0), c(pal.on_ter_box));
        job.wrap = text::TextWrapping::truncate_at_width(right - left - buttons - 32.0);
        let g = ui.painter().layout_job(job);
        let width = g.size().x + buttons + 32.0;
        let rect = Rect::from_min_max(pos2(right - width, 6.0), pos2(right, 42.0));
        ui.painter().rect_filled(rect, 18.0, c(pal.ter_box));
        ui.interact(rect, ui.id().with("news"), Sense::hover()).on_hover_text(text);
        ui.painter().galley(pos2(rect.left() + 16.0, 24.0 - g.size().y / 2.0), g, c(pal.on_ter_box));
        if buttons == 0.0 {
            return;
        }
        let b = |x0: f32, x1: f32| Rect::from_min_max(pos2(right - x0, 9.0), pos2(right - x1, 39.0));
        let m = &mut self.motion;
        if w::pill(ui, m, b(206.0, 104.0), tr("Что нового"), c(pal.ter_box), c(pal.on_ter_box), 15.0, 15.0).clicked()
        {
            self.show_notes = true;
        }
        if w::pill(ui, m, b(100.0, 3.0), tr("Обновить"), c(pal.pri), c(pal.on_pri), 15.0, 15.0).clicked() {
            self.install();
        }
    }

    fn stage(&mut self, ui: &mut Ui, st: &Status) {
        let pal = self.pal;
        let on = st.link.is_some();
        ui.painter().rect_filled(STAGE, 36.0, self.card());
        let turn = self.motion.to("turn", self.turns as f32 * 30f32.to_radians(), SLOW);
        let live = self.motion.on("live", on, COLOR);
        let big = mix(c(pal.body), c(pal.pri_box), live);
        let p = ui.painter().with_clip_rect(STAGE);
        w::blob(&p, pos2(308.0, 248.0), self.shapes.big.iter().copied(), turn, big);

        let missing = !self.shared.setup.items()[0].installed;
        let message = st.error.clone().map(|e| (e, true)).or_else(|| self.note.clone().map(|n| (n, false)));
        if missing {
            self.driver_strip(ui);
        } else if let Some((text, bad)) = message {
            let (fill, ink) =
                if bad { (c(pal.err_box), c(pal.on_err_box)) } else { (c(pal.sec_box), c(pal.on_sec_box)) };
            let g =
                ui.painter().layout(text.clone(), bold(14.0), ink, STAGE.width() - 56.0 - if bad { 0.0 } else { 36.0 });
            let rect = Rect::from_min_size(pos2(28.0, 58.0), vec2(STAGE.width() - 24.0, g.size().y.max(20.0) + 16.0));
            ui.painter().rect_filled(rect, 18.0, fill);
            ui.painter().galley(pos2(rect.left() + 16.0, rect.center().y - g.size().y / 2.0), g, ink);
            if !bad {
                let r = w::hit(ui, rect, "note", w::info(&text), 18.0).on_hover_text(tr("Скрыть"));
                w::icon(ui.painter(), pos2(rect.right() - 22.0, rect.center().y), 18.0, 1.7, ink, Icon::Close, 0.0);
                if r.clicked() {
                    self.note = None;
                }
            }
        } else {
            let name = self.model.map_or(tr("Геймпад"), Model::name);
            let t = ui.painter().text(pos2(40.0, 84.0), Align2::LEFT_CENTER, name, wide(30.0), c(pal.ink));
            if st.pad.is_some() {
                let a = pos2(t.right() + 16.0, 86.0);
                let tri = vec![a + vec2(-6.0, -3.0), a + vec2(6.0, -3.0), a + vec2(0.0, 3.5)];
                ui.painter().add(Shape::convex_polygon(tri, c(pal.dim), Stroke::NONE));
                let area = Rect::from_min_max(pos2(30.0, 64.0), pos2(a.x + 14.0, 104.0));
                let about = w::info(tr("О геймпаде"));
                if w::hit(ui, area, "pad", about, 18.0).on_hover_text(tr("О геймпаде")).clicked() {
                    self.panel = Some(Panel::Pad);
                }
            }
            let (text, icon, fill, ink) = match (on, st.xbox) {
                (true, true) => ("Xbox 360", Some(Icon::Check), pal.ter_box, pal.on_ter_box),
                (true, false) => (tr("Подключаю Xbox 360…"), None, pal.sec_box, pal.on_sec_box),
                _ => (tr("Не подключён"), None, pal.sec_box, pal.on_sec_box),
            };
            let g = ui.painter().layout_no_wrap(text.into(), bold(14.5), c(ink));
            let lead = if icon.is_some() { 38.0 } else { 16.0 };
            let rect = Rect::from_min_max(pos2(580.0 - g.size().x - lead - 16.0, 66.0), pos2(580.0, 102.0));
            let about = WidgetInfo::labeled(WidgetType::Button, true, format!("{text}, {}", tr("Драйверы")));
            let r = w::hit(ui, rect, "drivers", about, 18.0).on_hover_text(tr("Драйверы"));
            if r.clicked() {
                self.panel = Some(Panel::Drivers);
            }
            ui.painter().rect_filled(rect, 18.0, w::state(&mut self.motion, &r, c(fill), c(ink)));
            ui.painter().galley(pos2(rect.left() + lead, 84.0 - g.size().y / 2.0), g, c(ink));
            if let Some(i) = icon {
                w::icon(ui.painter(), pos2(rect.left() + 21.0, 84.0), 18.0, 2.0, c(ink), i, 0.0);
            }
        }

        self.draw_pad(ui, st, live);

        let name = KEYS.iter().find(|x| x.0 == self.selected).map_or("", |x| tr(x.1));
        let ink = mix(c(pal.ink), c(pal.on_pri_box), live);
        ui.painter().text(pos2(308.0, 354.0), Align2::CENTER_CENTER, trf("{} в игре", &[&name]), bold(14.0), ink);
        let t = self.cfg.target(self.selected);
        let about = WidgetInfo::labeled(WidgetType::ComboBox, true, trf("{} в игре: {}", &[&name, &t.label()]));
        let r = w::hit(ui, TARGET, "target", about, 23.0);
        let fill = w::state(&mut self.motion, &r, c(pal.pri), c(pal.on_pri));
        ui.painter().rect_filled(TARGET, 23.0, fill);
        let text = if t == Target::None { tr("Ничего") } else { t.label() };
        ui.painter().text(TARGET.center(), Align2::CENTER_CENTER, text, bold(17.0), c(pal.on_pri));
        let a = pos2(TARGET.right() - 24.0, TARGET.center().y);
        let tri = vec![a + vec2(-6.0, -3.0), a + vec2(6.0, -3.0), a + vec2(0.0, 3.5)];
        ui.painter().add(Shape::convex_polygon(tri, c(pal.on_pri), Stroke::NONE));
        if r.clicked() {
            self.choosing = !self.choosing;
        }
        if t != default_target(self.selected) {
            let at = pos2(TARGET.right() + 26.0, TARGET.center().y);
            ui.painter().circle_filled(at, 18.0, c(pal.sec_box));
            if w::icon_button(ui, &mut self.motion, &pal, at, Icon::Undo, tr("Вернуть"), 0.0)
                .on_hover_text(tr("Вернуть как было"))
                .clicked()
            {
                self.cfg.set_target(self.selected, default_target(self.selected));
            }
        }
    }

    /// Фон карточек: пропускает размытый рабочий стол, если он есть.
    fn card(&self) -> Color32 {
        c(self.pal.card).gamma_multiply(if self.blurred { 0.6 } else { 1.0 })
    }

    fn light(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let card = Rect::from_min_max(pos2(16.0, 448.0), pos2(600.0, 584.0));
        ui.painter().rect_filled(card, 28.0, self.card());
        let t = ui.painter().text(pos2(40.0, 474.0), Align2::LEFT_CENTER, tr("Подсветка"), bold(16.0), c(pal.ink));
        let name = COLORS.iter().find(|x| x.1 == self.cfg.color).map_or(tr("Свой цвет"), |x| tr(x.0));
        ui.painter().text(pos2(t.right() + 10.0, 474.5), Align2::LEFT_CENTER, name, plain(14.5), c(pal.dim));
        let width = ui.painter().layout_no_wrap(tr("Настроить").into(), bold(14.5), Color32::WHITE).size().x + 34.0;
        let more = Rect::from_min_max(pos2(584.0 - width.max(110.0), 458.0), pos2(584.0, 490.0));
        if w::pill(ui, &mut self.motion, more, tr("Настроить"), c(pal.sec_box), c(pal.on_sec_box), 16.0, 16.0).clicked()
        {
            self.panel = Some(Panel::Light);
        }
        for (i, (name, rgb)) in COLORS.into_iter().enumerate() {
            let at = pos2(54.0 + 46.2 * i as f32, 513.0);
            let on = self.cfg.color == rgb;
            let about = WidgetInfo::selected(WidgetType::RadioButton, true, on, tr(name));
            let r =
                w::hit(ui, Rect::from_center_size(at, Vec2::splat(42.0)), name, about, 21.0).on_hover_text(tr(name));
            if r.clicked() && !on {
                self.cfg.color = rgb;
                self.turns += 1;
            }
            let m = &mut self.motion;
            let k = m.on((r.id, "on"), on, FAST);
            let grow = 1.0 + 0.08 * m.on((r.id, "over"), r.hovered(), FAST);
            let p = ui.painter();
            if name == "Белый" && !self.dark {
                // Тонкий ободок, иначе белый теряется на светлой карточке.
                w::blob(p, at, w::morph(&self.shapes.dot, &self.shapes.dot_on, k, grow * 1.08), 0.0, c(pal.track));
            }
            w::blob(p, at, w::morph(&self.shapes.dot, &self.shapes.dot_on, k, grow), 0.0, c(rgb));
            if on {
                w::icon(p, at, 20.0, 2.8, Color32::from_rgb(0x11, 0x13, 0x18), Icon::Check, 0.0);
            }
        }

        // Режимы одной строкой: ширина по надписи, выбранный круглее и ярче.
        let gap = 3.0;
        let (x0, x1) = (32.0, 584.0);
        let sizes =
            Effect::ALL.map(|e| ui.painter().layout_no_wrap(tr(e.1).into(), bold(14.5), Color32::WHITE).size().x);
        let pad = (x1 - x0 - gap * 5.0 - sizes.iter().sum::<f32>()) / 6.0;
        // Свои номера, потому что «Вибрация» есть и среди ползунков.
        ui.push_id("effects", |ui| {
            let mut x = x0;
            for (i, (effect, name)) in Effect::ALL.into_iter().enumerate() {
                let rect = Rect::from_min_size(pos2(x, 541.0), vec2(sizes[i] + pad, 34.0));
                x = rect.right() + gap;
                let on = self.cfg.effect == effect;
                let k = self.motion.on(("effect", i), on, FAST);
                let fill = mix(c(pal.sec_box), c(pal.pri), k);
                let ink = mix(c(pal.on_sec_box), c(pal.on_pri), k);
                let left = lerp(if i == 0 { 17.0 } else { 7.0 }..=17.0, k);
                let right = lerp(if i == 5 { 17.0 } else { 7.0 }..=17.0, k);
                if w::pill(ui, &mut self.motion, rect, tr(name), fill, ink, left, right).clicked() {
                    self.cfg.effect = effect;
                }
            }
        });
    }

    /// Окошко поверх программы. `false` — его закрыли.
    fn dialog(&mut self, ctx: &Context, title: &str, size: Vec2, body: impl FnOnce(&mut Self, &mut Ui, Rect)) -> bool {
        let pal = self.pal;
        let rect = Rect::from_center_size((SIZE / 2.0).to_pos2(), size);
        let mut open = true;
        Area::new(Id::new("dialog")).order(Order::Foreground).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
            let (all, back) = ui.allocate_exact_size(SIZE, Sense::click());
            ui.painter().rect_filled(all, 0.0, Color32::from_black_alpha(120));
            ui.interact(rect, ui.id().with("card"), Sense::click());
            ui.painter().rect_filled(rect, 28.0, c(pal.menu));
            ui.painter().text(rect.min + vec2(28.0, 38.0), Align2::LEFT_CENTER, title, wide(24.0), c(pal.ink));
            let at = pos2(rect.right() - 40.0, rect.top() + 38.0);
            let close = w::icon_button(ui, &mut self.motion, &pal, at, Icon::Close, tr("Готово"), 0.0);
            open = !(back.clicked() || close.clicked() || ui.input(|i| i.key_pressed(Key::Escape)));
            body(self, ui, rect.shrink2(vec2(28.0, 0.0)));
        });
        open
    }

    /// Название и значение над ползунком.
    fn slider(&mut self, ui: &Ui, area: Rect, name: &str, value: &mut u32, min: u32, max: u32) {
        let pal = self.pal;
        let p = ui.painter();
        p.text(area.left_top() + vec2(0.0, 10.0), Align2::LEFT_CENTER, name, bold(15.0), c(pal.ink));
        p.text(area.right_top() + vec2(0.0, 10.0), Align2::RIGHT_CENTER, format!("{value}%"), wide(18.0), c(pal.ink));
        let mut v = value.saturating_sub(min);
        w::slider(ui, &mut self.motion, &pal, area.with_min_y(area.top() + 26.0), name, &mut v, max - min, 0.0);
        *value = v + min;
    }

    /// Справка на карточке: заголовок и строки «действие — что будет».
    fn help(&self, ui: &Ui, rect: Rect, title: &str, rows: &[(&str, &str)]) {
        let pal = self.pal;
        let p = ui.painter();
        p.rect_filled(rect, 20.0, c(pal.sec_box));
        let ink = c(pal.on_sec_box);
        p.text(rect.min + vec2(18.0, 22.0), Align2::LEFT_CENTER, title, bold(15.0), ink);
        for (i, (what, does)) in rows.iter().enumerate() {
            let y = 48.0 + 23.0 * i as f32;
            p.text(rect.min + vec2(18.0, y), Align2::LEFT_CENTER, what, bold(14.0), ink);
            p.text(rect.min + vec2(222.0, y), Align2::LEFT_CENTER, does, plain(14.0), ink);
        }
    }

    fn light_panel(&mut self, ctx: &Context) {
        // Диоды вокруг стиков есть только у GPS13B.
        let sticks = self.model.is_none_or(|m| m == Model::Gps13b);
        let size = vec2(576.0, if sticks { 416.0 } else { 262.0 });
        let open = self.dialog(ctx, tr("Подсветка"), size, |me, ui, r| {
            let pal = me.pal;
            let half = (r.width() - 24.0) / 2.0;
            let cell = |col: f32, y: f32, h: f32| {
                Rect::from_min_size(pos2(r.left() + (half + 24.0) * col, r.top() + y), vec2(half, h))
            };
            let mut v = me.cfg.brightness as u32;
            me.slider(ui, cell(0.0, 74.0, 70.0), tr("Яркость"), &mut v, 0, 100);
            me.cfg.brightness = v as u8;
            let mut v = me.cfg.light_speed as u32;
            me.slider(ui, cell(1.0, 74.0, 70.0), tr("Скорость эффекта"), &mut v, 0, 100);
            me.cfg.light_speed = v as u8;

            let area = cell(0.0, 164.0, 70.0);
            let name = area.left_top() + vec2(0.0, 10.0);
            ui.painter().text(name, Align2::LEFT_CENTER, tr("Свой оттенок"), bold(15.0), c(pal.ink));
            let mut hue = hue_of(me.cfg.color);
            if w::hue(ui, &pal, area.with_min_y(area.top() + 26.0), tr("Свой оттенок"), &mut hue) {
                me.cfg.color = hue_color(hue);
            }
            let on = &mut me.cfg.low_battery_pulse;
            w::tile(
                ui,
                &mut me.motion,
                &pal,
                cell(1.0, 168.0, 64.0),
                Icon::Pulse,
                tr("Пульсация"),
                tr("От 30% и ниже"),
                on,
            );

            if !sticks {
                return;
            }
            let rows = [
                (tr("Options + вниз"), tr("тускнеют, в конце гаснут совсем")),
                (tr("Options + вверх"), tr("светят ярче")),
                (tr("Options + влево, вправо"), tr("меняют эффект")),
            ];
            let card = Rect::from_min_max(pos2(r.left(), r.top() + 254.0), pos2(r.right(), r.bottom() - 24.0));
            me.help(ui, card, tr("Диоды вокруг стиков настраиваются на геймпаде"), &rows);
            ui.painter().text(
                card.min + vec2(18.0, 117.0),
                Align2::LEFT_CENTER,
                tr("Стрелки на крестовине. Нажатия увидит и игра."),
                plain(13.8),
                c(pal.on_sec_box),
            );
        });
        if !open {
            self.panel = None;
        }
    }

    /// Что за геймпад подключён и насколько он проверен.
    fn pad_panel(&mut self, ctx: &Context, st: &Status) {
        let (Some(info), Some(shown)) = (&st.pad, self.model) else {
            self.panel = None;
            return;
        };
        let alike = Model::ALIKE.contains(&info.model);
        let size = vec2(576.0, if alike { 462.0 } else { 326.0 });
        let open = self.dialog(ctx, shown.name(), size, |me, ui, r| {
            let pal = me.pal;
            let mut y = r.top() + 74.0;
            if alike {
                let p = ui.painter();
                p.text(pos2(r.left(), y + 8.0), Align2::LEFT_CENTER, tr("Как он называется"), bold(15.0), c(pal.ink));
                let wide = (r.width() - 6.0) / 3.0;
                for (i, m) in Model::ALIKE.into_iter().enumerate() {
                    let cell = Rect::from_min_size(pos2(r.left() + (wide + 3.0) * i as f32, y + 26.0), vec2(wide, 40.0));
                    let on = m == shown;
                    let k = me.motion.on(("model", i), on, FAST);
                    let fill = mix(c(pal.sec_box), c(pal.pri), k);
                    let ink = mix(c(pal.on_sec_box), c(pal.on_pri), k);
                    let left = lerp(if i == 0 { 20.0 } else { 7.0 }..=20.0, k);
                    let right = lerp(if i == 2 { 20.0 } else { 7.0 }..=20.0, k);
                    let name = if m == Model::Other { tr("Другой") } else { m.name() };
                    if w::pill(ui, &mut me.motion, cell, name, fill, ink, left, right).clicked() {
                        me.cfg.model = (m != info.model).then_some(m);
                    }
                }
                let text =
                    tr("Эти геймпады представляются компьютеру одинаково. Если название неверное, поправьте его.");
                let g = ui.painter().layout(text.into(), plain(14.0), c(pal.dim), r.width());
                ui.painter().galley(pos2(r.left(), y + 78.0), g, c(pal.dim));
                y += 136.0;
            }
            let (title, text) = if shown.tested() {
                (tr("Модель проверена"), tr("Программу делали и проверяли на этом геймпаде."))
            } else {
                (tr("Экспериментальная поддержка"), tr("На настоящем геймпаде этой модели программу ещё не проверяли. Попробуйте кнопки, вибрацию и подсветку и расскажите, что работает."))
            };
            let card = Rect::from_min_max(pos2(r.left(), y), pos2(r.right(), y + 86.0));
            ui.painter().rect_filled(card, 20.0, c(pal.sec_box));
            let ink = c(pal.on_sec_box);
            ui.painter().text(card.min + vec2(18.0, 22.0), Align2::LEFT_CENTER, title, bold(15.0), ink);
            let g = ui.painter().layout(text.into(), plain(14.0), ink, card.width() - 36.0);
            ui.painter().galley(card.min + vec2(18.0, 38.0), g, ink);

            let tile = Rect::from_min_max(pos2(r.left(), y + 98.0), pos2(r.right(), y + 162.0));
            let about = tr("Когда геймпад подключился или отключился");
            let on = &mut me.cfg.notify;
            w::tile(ui, &mut me.motion, &pal, tile, Icon::Bell, tr("Уведомления"), about, on);

            let row = Rect::from_min_max(pos2(r.left(), r.bottom() - 66.0), pos2(r.right(), r.bottom() - 24.0));
            let label = tr("Рассказать на GitHub");
            let width = ui.painter().layout_no_wrap(label.into(), bold(14.5), ink).size().x + 44.0;
            let button = row.with_min_x(row.right() - width);
            if w::pill(ui, &mut me.motion, button, label, c(pal.pri), c(pal.on_pri), 21.0, 21.0).clicked() {
                window::browse(&info.report_url(shown));
            }
            let text = tr("Откроется страница с формой. Отправите её вы сами.");
            let g = ui.painter().layout(text.into(), plain(13.8), c(pal.dim), button.left() - r.left() - 20.0);
            ui.painter().galley(pos2(r.left(), row.center().y - g.size().y / 2.0), g, c(pal.dim));
        });
        if !open {
            self.panel = None;
        }
    }

    /// Вместо названия геймпада, пока нет USBip: что случилось и кнопка установки.
    fn driver_strip(&mut self, ui: &Ui) {
        let pal = self.pal;
        let rect = Rect::from_min_max(pos2(28.0, 58.0), pos2(588.0, 110.0));
        ui.painter().rect_filled(rect, 22.0, c(pal.err_box));
        let label = tr("Установить");
        let width = ui.painter().layout_no_wrap(label.into(), bold(14.5), Color32::WHITE).size().x + 40.0;
        let button = Rect::from_min_max(rect.max - vec2(width + 8.0, 44.0), rect.max - vec2(8.0, 8.0));
        let text = tr("Нужен драйвер USBip: без него игры не увидят геймпад.");
        let ink = c(pal.on_err_box);
        let g = ui.painter().layout(text.into(), bold(14.0), ink, button.left() - rect.left() - 36.0);
        ui.painter().galley(pos2(rect.left() + 20.0, rect.center().y - g.size().y / 2.0), g, ink);
        if w::pill(ui, &mut self.motion, button, label, c(pal.err), c(pal.on_err), 18.0, 18.0).clicked() {
            self.panel = Some(Panel::Drivers);
        }
    }

    /// Драйверы: что установлено и установка недостающего.
    fn drivers_panel(&mut self, ctx: &Context, st: &Status) {
        let items = self.shared.setup.items();
        // Сразу после установки HidHide ещё не работает, нужна перезагрузка.
        let ready = items[1].installed && items[1].step == Step::Idle;
        // Геймпад только подключился, и программа ещё прячет его: спросим снова.
        let late = st.link.is_some()
            && self.cfg.hide_pad
            && matches!(self.shared.setup.hiding(), Hiding::Known { on: false, .. });
        if late {
            ctx.request_repaint_after(DRIVERS_EVERY);
        }
        let stale = |(link, at): (Option<Link>, Instant)| link != st.link || late && at.elapsed() >= DRIVERS_EVERY;
        if ready && self.hiding_for.is_none_or(stale) {
            self.hiding_for = Some((st.link, Instant::now()));
            #[cfg(not(feature = "demo"))]
            self.shared.setup.look_at_hiding();
        }
        let size = vec2(576.0, if ready { 432.0 } else { 352.0 });
        let open = self.dialog(ctx, tr("Драйверы"), size, |me, ui, r| {
            let busy = items.iter().any(Item::busy);
            for (i, (part, item)) in Part::ALL.into_iter().zip(&items).enumerate() {
                let top = r.top() + 74.0 + 104.0 * i as f32;
                let card = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), top + 96.0));
                me.driver(ui, card, part, item, busy);
            }
            let text = tr("Установщики скачиваются со страниц авторов на GitHub и сверяются по контрольной сумме. Перед установкой Windows спросит разрешение.");
            let dim = c(me.pal.dim);
            let g = ui.painter().layout(text.into(), plain(13.8), dim, r.width());
            ui.painter().galley(pos2(r.left(), r.bottom() - 64.0), g, dim);
            if ready {
                let top = r.top() + 282.0;
                let rect = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), top + 72.0));
                me.hiding(ui, rect, st.link.is_some());
            }
        });
        if !open {
            self.panel = None;
            self.hiding_for = None;
        }
    }

    /// Переключатель «Скрывать настоящий геймпад».
    fn hiding(&mut self, ui: &Ui, rect: Rect, connected: bool) {
        let pal = self.pal;
        let state = self.shared.setup.hiding();
        let (mut on, about) = match &state {
            Hiding::Unknown => (self.cfg.hide_pad, tr("Проверяю…").to_string()),
            Hiding::Busy(on) => (*on, tr("Меняю настройку HidHide…").into()),
            Hiding::Failed(e) => (false, trf("Не вышло: {}", &[e])),
            Hiding::Known { on, fresh } => {
                // Без геймпада прятать нечего, но при подключении он будет скрыт.
                let on = *on || self.cfg.hide_pad && !connected;
                let text = match (on, fresh) {
                    (true, true) => tr("Готово. Если игра уже открыта, перезапустите её."),
                    (true, false) => tr("Игры видят только Xbox 360. Без программы геймпад им не виден."),
                    (false, true) => tr("Готово. Геймпад снова виден всем программам."),
                    (false, false) => tr("Сейчас игры могут видеть сразу два геймпада."),
                };
                (on, text.into())
            }
        };
        let name = tr("Скрывать настоящий геймпад от игр");
        if !w::tile(ui, &mut self.motion, &pal, rect, Icon::Hidden, name, &about, &mut on)
            || matches!(state, Hiding::Unknown | Hiding::Busy(_))
        {
            return;
        }
        self.shared.setup.set_hiding(on);
        self.hiding_wanted = on;
        if !on {
            // Сразу, иначе движок спрячет геймпад снова.
            self.cfg.hide_pad = false;
        }
    }

    fn driver(&mut self, ui: &mut Ui, card: Rect, part: Part, item: &Item, busy: bool) {
        let pal = self.pal;
        let failed = matches!(item.step, Step::Failed(_));
        let (fill, ink) = if failed { (pal.err_box, pal.on_err_box) } else { (pal.sec_box, pal.on_sec_box) };
        let (fill, ink) = (c(fill), c(ink));
        ui.painter().rect_filled(card, 24.0, fill);
        if let Step::Downloading(percent) = item.step {
            // Карточка заполняется по мере загрузки.
            let k = self.motion.to(("download", part.name()), percent as f32 / 100.0, COLOR).clamp(0.0, 1.0);
            let done = card.with_max_x(card.left() + card.width() * k);
            ui.painter().with_clip_rect(done).rect_filled(card, 24.0, mix(fill, c(pal.pri), 0.3));
        }

        let text = match (&item.step, part) {
            (Step::Downloading(p), _) => trf("Скачиваю: {}%", &[p]),
            (Step::Installing, _) => tr("Устанавливаю. Если Windows спросит разрешение, нажмите «Да».").into(),
            (Step::Done, _) => tr("Установлен. Перезагрузите компьютер, чтобы драйвер заработал.").into(),
            (Step::Failed(e), _) => trf("Не установился: {}.", &[e]),
            (Step::Idle, Part::Usbip) => tr("Создаёт виртуальный Xbox 360. Без него игры не увидят геймпад.").into(),
            (Step::Idle, Part::HidHide) => {
                tr("Прячет настоящий геймпад, чтобы игры не видели сразу два. Ставить не обязательно.").into()
            }
        };
        let (label, ready) = match (item.installed, failed) {
            (true, _) if part == Part::HidHide && item.step == Step::Idle => (tr("Настроить"), true),
            (true, _) => (tr("Установлен"), false),
            (_, true) => (tr("Повторить"), true),
            _ => (tr("Установить"), true),
        };
        let width = ui.painter().layout_no_wrap(label.into(), bold(14.5), ink).size().x + 40.0;
        let place = Rect::from_center_size(pos2(card.right() - 18.0 - width / 2.0, card.center().y), vec2(width, 40.0));
        // Место под кнопку остаётся, чтобы текст не прыгал.
        let room = place.left() - card.left() - 40.0;
        let g = ui.painter().layout(text, plain(14.0), ink, room);
        let top = card.center().y - (g.size().y + 24.0) / 2.0;
        ui.painter().text(pos2(card.left() + 20.0, top + 9.0), Align2::LEFT_CENTER, part.name(), bold(16.0), ink);
        ui.painter().galley(pos2(card.left() + 20.0, top + 24.0), g, ink);
        if item.busy() {
            return;
        }
        if !ready {
            let at = pos2(place.left() + 8.0, place.center().y);
            w::icon(ui.painter(), at, 20.0, 2.2, ink, Icon::Check, 0.0);
            ui.painter().text(at + vec2(16.0, 0.0), Align2::LEFT_CENTER, label, bold(14.5), ink);
            return;
        }
        let (fill, on) = if failed { (pal.err, pal.on_err) } else { (pal.pri, pal.on_pri) };
        // Одинаковые надписи на двух карточках: номера кнопок нужны свои.
        let clicked = ui.push_id(part.name(), |ui| {
            // Пока ставится один драйвер, второй ждёт.
            let k = if busy && !item.installed { 0.4 } else { 1.0 };
            let (fill, on) = (c(fill).gamma_multiply(k), c(on).gamma_multiply(k));
            w::pill(ui, &mut self.motion, place, label, fill, on, 20.0, 20.0).clicked()
        });
        if clicked.inner {
            if !item.installed {
                self.shared.setup.install_async(part, window::handle());
            } else if let Some(exe) = hidhide::client() {
                window::browse(&exe.to_string_lossy());
            }
        }
    }

    fn touch_panel(&mut self, ctx: &Context) {
        let open = self.dialog(ctx, tr("Тачпад"), vec2(576.0, 416.0), |me, ui, r| {
            let pal = me.pal;
            let half = (r.width() - 12.0) / 2.0;
            let cell =
                |col: f32| Rect::from_min_size(pos2(r.left() + (half + 12.0) * col, r.top() + 74.0), vec2(half, 64.0));
            let m = &mut me.motion;
            w::tile(
                ui,
                m,
                &pal,
                cell(0.0),
                Icon::Mouse,
                tr("Мышь"),
                tr("Тачпад двигает курсор"),
                &mut me.cfg.touch_mouse,
            );
            w::tile(
                ui,
                m,
                &pal,
                cell(1.0),
                Icon::Tap,
                tr("Касание"),
                tr("Коснуться, чтобы щёлкнуть"),
                &mut me.cfg.touch_tap,
            );
            let half = (r.width() - 24.0) / 2.0;
            let cell =
                |col: f32| Rect::from_min_size(pos2(r.left() + (half + 24.0) * col, r.top() + 158.0), vec2(half, 70.0));
            let (min, max) = (*Config::TOUCH_SPEED.start() as u32, *Config::TOUCH_SPEED.end() as u32);
            let mut v = me.cfg.touch_speed as u32;
            me.slider(ui, cell(0.0), tr("Скорость курсора"), &mut v, min, max);
            me.cfg.touch_speed = v as u16;
            let mut v = me.cfg.touch_scroll as u32;
            me.slider(ui, cell(1.0), tr("Скорость прокрутки"), &mut v, min, max);
            me.cfg.touch_scroll = v as u16;

            let busy = me.cfg.target(Btn::Touch);
            let press = match busy {
                Target::None => tr("левая кнопка, можно перетаскивать").to_string(),
                t => trf("занято кнопкой {} в игре", &[&t.label()]),
            };
            let rows = [
                (tr("Один палец"), tr("двигает курсор")),
                (tr("Два пальца"), tr("прокручивают")),
                (tr("Нажать"), press.as_str()),
                (
                    tr("Нажать двумя пальцами"),
                    if busy == Target::None { tr("правая кнопка") } else { tr("то же самое") },
                ),
                (tr("Коснуться двумя"), if me.cfg.touch_tap { tr("правая кнопка") } else { tr("выключено") }),
            ];
            let card = Rect::from_min_max(pos2(r.left(), r.top() + 238.0), pos2(r.right(), r.bottom() - 20.0));
            me.help(ui, card, tr("Жесты"), &rows);
        });
        if !open {
            self.panel = None;
        }
    }

    fn battery(&mut self, ui: &mut Ui, st: &Status) {
        let pal = self.pal;
        let card = Rect::from_min_max(pos2(608.0, 48.0), pos2(944.0, 136.0));
        let mid = card.center().y;
        let p = ui.painter();
        let (box_fill, box_ink) = (c(pal.sec_box), c(pal.on_sec_box));
        let Some(link) = st.link else {
            p.rect_filled(card, 44.0, box_fill);
            p.text(pos2(card.center().x, mid - 11.0), Align2::CENTER_CENTER, tr("Нажмите PS"), bold(18.0), box_ink);
            p.text(
                pos2(card.center().x, mid + 13.0),
                Align2::CENTER_CENTER,
                tr("чтобы подключить геймпад"),
                plain(14.5),
                box_ink,
            );
            return;
        };
        let (name, sign) = if link == Link::Usb { ("USB", Icon::Usb) } else { ("Bluetooth", Icon::Bluetooth) };
        let label = |x: f32, ink: Color32| {
            w::icon(p, pos2(x + 10.0, mid), 20.0, 2.0, ink, sign, 0.0);
            let dy = if st.state.charging { 10.0 } else { 0.0 };
            p.text(pos2(x + 26.0, mid - dy), Align2::LEFT_CENTER, name, bold(14.5), ink);
            if st.state.charging {
                p.text(pos2(x + 26.0, mid + dy), Align2::LEFT_CENTER, tr("заряжается"), plain(13.8), ink);
            }
        };
        let Some(b) = st.state.battery else {
            p.rect_filled(card, 44.0, box_fill);
            label(card.center().x - 50.0, box_ink);
            return;
        };
        let level = self.motion.to("battery", b.min(100) as f32 / 100.0, COLOR).clamp(0.0, 1.0);
        let low = b <= 30 && !st.state.charging;
        let (fill, ink) = if low { (c(pal.err), c(pal.on_err)) } else { (c(pal.pri), c(pal.on_pri)) };
        let cut = card.left() + card.width() * level;
        let percent = |x: f32, ink: Color32| {
            let tank = Rect::from_center_size(pos2(x + 9.0, mid + 2.0), vec2(18.0, 28.0));
            p.rect_filled(
                Rect::from_center_size(pos2(x + 9.0, mid - 14.0), vec2(7.0, 5.0)),
                1.5,
                ink.gamma_multiply(0.4),
            );
            p.rect_filled(tank, 4.0, ink.gamma_multiply(0.4));
            let mut full = tank;
            full.min.y = tank.bottom() - tank.height() * level;
            p.with_clip_rect(full).rect_filled(tank, 4.0, ink);
            p.text(pos2(x + 30.0, mid), Align2::LEFT_CENTER, format!("{b}%"), wide(31.0), ink)
        };
        // Надписи целиком стоят на одной из частей, даже когда заряд почти полный или почти пустой.
        let (left, right) = (cut - card.left(), card.right() - cut);
        let long = |s: &str, f: FontId| p.layout_no_wrap(s.into(), f, ink).size().x;
        let state = if st.state.charging { long(tr("заряжается"), plain(13.8)) } else { 0.0 };
        let label_width = 26.0 + long(name, bold(14.5)).max(state);
        if right < label_width + 22.0 {
            p.rect_filled(card, 44.0, box_fill);
            p.with_clip_rect(Rect::from_min_max(card.min, pos2(cut, card.bottom()))).rect_filled(card, 44.0, fill);
            let t = percent(card.left() + 16.0, ink);
            if t.right() + 12.0 + label_width + 4.0 < cut {
                label(t.right() + 12.0, ink);
            } else {
                let (x, dy) = (cut + right / 2.0 - 4.0, if st.state.charging { 12.0 } else { 0.0 });
                w::icon(p, pos2(x, mid - dy), 20.0, 2.0, box_ink, sign, 0.0);
                if st.state.charging {
                    p.text(pos2(x, mid + dy), Align2::CENTER_CENTER, tr("заряжается"), plain(13.8), box_ink);
                }
            }
        } else if left < 160.0 {
            p.rect_filled(card, 44.0, box_fill);
            p.with_clip_rect(Rect::from_min_max(card.min, pos2(cut, card.bottom()))).rect_filled(card, 44.0, fill);
            let t = percent(cut.max(card.left() + 14.0) + 12.0, box_ink);
            if right > 250.0 {
                label(t.right() + 14.0, box_ink);
            } else {
                w::icon(p, pos2(t.right() + 26.0, mid), 20.0, 2.0, box_ink, sign, 0.0);
            }
        } else {
            let a = Rect::from_min_max(card.min, pos2(cut - 2.0, card.bottom()));
            let z = Rect::from_min_max(pos2(cut + 2.0, card.top()), card.max);
            p.rect_filled(a, CornerRadius { nw: 44, sw: 44, ne: 12, se: 12 }, fill);
            p.rect_filled(z, CornerRadius { nw: 12, sw: 12, ne: 44, se: 44 }, box_fill);
            percent(a.left() + 26.0, ink);
            label(z.left() + 12.0, box_ink);
        }
    }

    fn settings(&mut self, ui: &mut Ui, st: &Status) {
        let pal = self.pal;
        let card = self.card();
        let (x0, x1) = (608.0, 944.0);
        let area = |y0: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
        let head = |ui: &Ui, y: f32, name: &str, value: u32| {
            ui.painter().text(pos2(x0 + 20.0, y), Align2::LEFT_CENTER, name, bold(16.0), c(pal.ink));
            ui.painter().text(pos2(x1 - 20.0, y), Align2::RIGHT_CENTER, format!("{value}%"), wide(21.0), c(pal.ink));
        };
        let track = |y: f32| Rect::from_center_size(pos2((x0 + x1) / 2.0, y), vec2(296.0, 44.0));
        let m = &mut self.motion;

        ui.painter().rect_filled(area(144.0, 336.0), CornerRadius { nw: 28, ne: 28, sw: 6, se: 6 }, card);
        head(ui, 168.0, tr("Вибрация"), self.cfg.vibration as u32);
        let power = st.motors.0.max(st.motors.1) as f32 / 255.0;
        let wave = if power > 0.0 { 0.35 + 0.65 * power } else { 0.0 };
        let mut v = self.cfg.vibration as u32;
        w::slider(ui, m, &pal, track(224.0), tr("Вибрация"), &mut v, 150, wave);
        self.cfg.vibration = v as u16;
        if self.testing.is_some_and(|t| t.1 < Instant::now()) {
            self.testing = None;
        }
        let active = |x: Motor| self.testing.is_some_and(|t| t.0 == x);
        let l = m.on("test left", active(Motor::Left), FAST);
        let r = m.on("test right", active(Motor::Right), FAST);
        let split = x0 + 20.0 + 292.0 * (1.0 + 0.3 * l) / (2.0 + 0.3 * (l + r));
        let row = area(278.0, 320.0);
        for (motor, text, rect, k, left, right) in [
            (Motor::Left, tr("Левый мотор"), row.with_min_x(x0 + 20.0).with_max_x(split), l, 22.0, lerp(8.0..=22.0, l)),
            (
                Motor::Right,
                tr("Правый мотор"),
                row.with_min_x(split + 4.0).with_max_x(x1 - 20.0),
                r,
                lerp(8.0..=22.0, r),
                22.0,
            ),
        ] {
            let fill = mix(c(pal.sec_box), c(pal.pri), k);
            let ink = mix(c(pal.on_sec_box), c(pal.on_pri), k);
            if w::pill(ui, m, rect, text, fill, ink, left, right).clicked() {
                lock(&self.shared.engine).test_motor(motor);
                self.testing = Some((motor, Instant::now() + Duration::from_millis(900)));
            }
        }

        ui.painter().rect_filled(area(339.0, 440.0), CornerRadius { nw: 6, ne: 6, sw: 28, se: 28 }, card);
        head(ui, 363.0, tr("Мёртвая зона"), self.cfg.deadzone as u32);
        let mut v = self.cfg.deadzone as u32;
        w::slider(ui, m, &pal, track(406.0), tr("Мёртвая зона"), &mut v, 30, 0.0);
        self.cfg.deadzone = v as u8;

        let half = area(448.0, 512.0);
        let (a, b) = (half.with_max_x(772.0), half.with_min_x(780.0));
        if w::tile(ui, m, &pal, a, Icon::Power, tr("Автозапуск"), tr("С Windows"), &mut self.autostart) {
            if let Err(e) = window::set_autostart(self.autostart) {
                self.note = Some(trf("Автозапуск не изменился: {}", &[&e]));
                self.autostart = window::autostart();
            }
        }
        w::tile(ui, m, &pal, b, Icon::Tray, tr("В трей"), tr("При закрытии"), &mut self.cfg.close_to_tray);
        let half = area(520.0, 584.0);
        let (a, b) = (half.with_max_x(772.0), half.with_min_x(780.0));
        let mut on = self.cfg.touch_mouse;
        let about = if on { trf("Курсор {}%", &[&self.cfg.touch_speed]) } else { tr("Выключен").into() };
        if w::tile(ui, m, &pal, a, Icon::Mouse, tr("Тачпад"), &about, &mut on) {
            self.panel = Some(Panel::Touch);
        }
        if w::pill(ui, m, b, tr("Сбросить всё"), c(pal.sec_box), c(pal.on_sec_box), 32.0, 32.0).clicked() {
            let (dark, lang, model) = (self.cfg.dark, self.cfg.lang, self.cfg.model);
            let hide_pad = self.cfg.hide_pad;
            self.cfg = Config { dark, lang, model, hide_pad, ..Config::default() };
            self.turns += 1;
        }
    }

    /// Выбор кнопки Xbox: сетка над кнопкой выбора.
    fn target_menu(&mut self, ctx: &Context) {
        let k = self.motion.on("menu", self.choosing, COLOR);
        if !self.choosing {
            return;
        }
        let pal = self.pal;
        let size = vec2(332.0, 256.0);
        let rect =
            Rect::from_min_size(pos2(308.0 - size.x / 2.0, TARGET.top() - 3.0 - size.y + 14.0 * (1.0 - k)), size);
        let current = self.cfg.target(self.selected);
        let area = Area::new(Id::new("targets")).order(Order::Foreground).fixed_pos(Pos2::ZERO);
        area.show(ctx, |ui| {
            let (_, back) = ui.allocate_exact_size(SIZE, Sense::click());
            if back.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.choosing = false;
            }
            ui.set_opacity(k);
            ui.interact(rect, ui.id().with("menu"), Sense::click());
            let shadow = epaint::Shadow { offset: [0, 6], blur: 28, spread: 0, color: Color32::from_black_alpha(110) };
            ui.painter().add(shadow.as_shape(rect, 24.0));
            ui.painter().rect_filled(rect, 24.0, c(pal.menu));
            for (i, t) in Target::ALL.into_iter().enumerate() {
                let (col, row) = ((i % 3) as f32, (i / 3) as f32);
                let cell =
                    Rect::from_min_size(rect.min + vec2(10.0 + 105.0 * col, 10.0 + 40.0 * row), vec2(102.0, 36.0));
                let text = if t == Target::None { tr("Ничего") } else { t.label() };
                let on = t == current;
                let (fill, ink) = if on { (pal.pri, pal.on_pri) } else { (pal.sec_box, pal.on_sec_box) };
                let q = if on { 18.0 } else { 10.0 };
                if w::pill(ui, &mut self.motion, cell, text, c(fill), c(ink), q, q).clicked() {
                    self.cfg.set_target(self.selected, t);
                    self.choosing = false;
                }
            }
        });
    }

    /// Выбор языка под значком в заголовке.
    fn lang_menu(&mut self, ctx: &Context) {
        let k = self.motion.on("languages", self.choosing_lang, COLOR);
        if !self.choosing_lang {
            return;
        }
        let pal = self.pal;
        let top = LANG + vec2(-74.0, 22.0 - 10.0 * (1.0 - k));
        let rect = Rect::from_min_size(top, vec2(148.0, 136.0));
        let area = Area::new(Id::new("languages")).order(Order::Foreground).fixed_pos(Pos2::ZERO);
        area.show(ctx, |ui| {
            let (_, back) = ui.allocate_exact_size(SIZE, Sense::click());
            if back.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.choosing_lang = false;
            }
            ui.set_opacity(k);
            ui.interact(rect, ui.id().with("menu"), Sense::click());
            let shadow = epaint::Shadow { offset: [0, 6], blur: 28, spread: 0, color: Color32::from_black_alpha(110) };
            ui.painter().add(shadow.as_shape(rect, 24.0));
            ui.painter().rect_filled(rect, 24.0, c(pal.menu));
            for (i, (l, name)) in Lang::ALL.into_iter().enumerate() {
                let cell = Rect::from_min_size(rect.min + vec2(10.0, 10.0 + 40.0 * i as f32), vec2(128.0, 36.0));
                let on = l == lang::get();
                let (fill, ink) = if on { (pal.pri, pal.on_pri) } else { (pal.sec_box, pal.on_sec_box) };
                let q = if on { 18.0 } else { 10.0 };
                if w::pill(ui, &mut self.motion, cell, name, c(fill), c(ink), q, q).clicked() {
                    self.cfg.lang = Some(l);
                    self.cfg.apply_lang();
                    self.choosing_lang = false;
                }
            }
        });
    }

    fn install(&mut self) {
        self.show_notes = false;
        self.shared.updater.install_async(false, || {
            tray::quit();
        });
    }

    fn notes_window(&mut self, ctx: &Context, r: &Release) {
        let pal = self.pal;
        let rect = Rect::from_center_size((SIZE / 2.0).to_pos2(), vec2(560.0, 400.0));
        Area::new(Id::new("notes")).order(Order::Foreground).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
            let (all, back) = ui.allocate_exact_size(SIZE, Sense::click());
            ui.painter().rect_filled(all, 0.0, Color32::from_black_alpha(120));
            if back.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.show_notes = false;
            }
            ui.interact(rect, ui.id().with("card"), Sense::click());
            ui.painter().rect_filled(rect, 28.0, c(pal.menu));
            let title = trf("Версия {}", &[&r.version]);
            ui.painter().text(rect.min + vec2(28.0, 38.0), Align2::LEFT_CENTER, title, wide(24.0), c(pal.ink));
            let inner = Rect::from_min_max(rect.min + vec2(28.0, 66.0), rect.max - vec2(20.0, 124.0));
            ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.label(
                        RichText::new(update::plain_notes(&update::notes_in(&r.notes, lang::get())))
                            .size(15.0)
                            .color(c(pal.ink)),
                    );
                });
            });
            let warn = tr("Геймпад отключится на несколько секунд. Лучше обновляться не во время игры.");
            let g = ui.painter().layout(warn.into(), plain(14.0), c(pal.dim), rect.width() - 56.0);
            ui.painter().galley(pos2(rect.left() + 28.0, rect.bottom() - 112.0), g, c(pal.dim));
            let b = |x0: f32, x1: f32| Rect::from_min_max(rect.max - vec2(x0, 64.0), rect.max - vec2(x1, 20.0));
            let m = &mut self.motion;
            if w::pill(ui, m, b(272.0, 152.0), tr("Позже"), c(pal.menu), c(pal.on_sec_box), 22.0, 22.0).clicked() {
                self.show_notes = false;
            }
            if w::pill(ui, m, b(144.0, 24.0), tr("Обновить"), c(pal.pri), c(pal.on_pri), 22.0, 22.0).clicked() {
                self.install();
            }
        });
    }

    /// Геймпад; `live` — от 0 (не подключён, бледный) до 1.
    fn draw_pad(&mut self, ui: &mut Ui, st: &Status, live: f32) {
        let pal = self.pal;
        let base = c(pal.card);
        let fade = |x: Color32| mix(base, x, 0.45 + 0.55 * live);
        let at = |x: f32, y: f32| pos2(x, y) + PAD;
        let p = ui.painter().clone();

        // Корпус: вертикальные полоски между верхней и нижней границами контура.
        let body = fade(c(pal.body));
        let mut mesh = Mesh::default();
        for x in 43..478 {
            if let Some((a, b)) = crossings(&self.shapes.outline, x as f32) {
                let i = mesh.vertices.len() as u32;
                mesh.colored_vertex(at(x as f32, a), body);
                mesh.colored_vertex(at(x as f32, b), body);
                if i >= 2 {
                    mesh.add_triangle(i - 2, i - 1, i);
                    mesh.add_triangle(i - 1, i, i + 1);
                }
            }
        }
        p.add(mesh);
        let edge = self.shapes.outline.iter().map(|q| *q + PAD).collect();
        p.add(Shape::closed_line(edge, Stroke::new(1.5_f32, body)));

        // Моторы растут и крутятся, пока работают.
        for (i, (x, power, grow)) in [(82.0, st.motors.0, 0.36), (438.0, st.motors.1, 0.5)].into_iter().enumerate() {
            let k = self.motion.to(("motor", i), if live > 0.0 { power as f32 / 255.0 } else { 0.0 }, FAST);
            if power > 0 && self.motion.enabled {
                self.spin[i] = (self.spin[i] + self.motion.dt * 7.0) % std::f32::consts::TAU;
            }
            let radii = &self.shapes.motors[i];
            let fill = mix(fade(c(pal.motor)), c(pal.pri), k * 2.0);
            w::blob(&p, at(x, 248.0), w::morph(radii, radii, 0.0, 1.0 + grow * k), self.spin[i], fill);
        }

        // Полоска подсветки геймпада, светит вместе с настоящей.
        let power = st.motors.0.max(st.motors.1);
        let now = Now { battery: st.state.battery, charging: st.state.charging, power, time: clock() };
        let ([r, g, b], glow) = self.cfg.light(now);
        let bar = Rect::from_min_size(at(212.0, 60.0), vec2(96.0, 5.0));
        p.rect_filled(bar, 2.5, mix(body, fade(Color32::from_rgb(r, g, b)), glow));

        // Выбранная кнопка рисуется последней, поверх соседних.
        let mut order: Vec<usize> = (0..KEYS.len()).collect();
        order.sort_by_key(|&i| KEYS[i].0 == self.selected);
        for i in order {
            let (b, name, [x, y, w_, h, corner]) = KEYS[i];
            let rect = Rect::from_min_size(at(x, y), vec2(w_, h));
            // Узкие кнопки Share и Options трудно поймать мышью, расширяем область нажатия.
            let area = rect.expand2(vec2((22.0 - w_).max(0.0) / 2.0, 0.0));
            let chosen = self.selected == b;
            let r = w::hit(ui, area, b, WidgetInfo::selected(WidgetType::Button, true, chosen, tr(name)), corner);
            if r.clicked() && !chosen {
                self.selected = b;
                self.turns += 1;
            }
            let v = st.state.value(b) as f32 / 255.0;
            let m = &mut self.motion;
            let sel = m.on((b, "sel"), chosen, FAST);
            let press = m.to((b, "press"), v, FAST);
            let stick = matches!(b, Btn::L3 | Btn::R3);
            let face = matches!(b, Btn::Triangle | Btn::Cross | Btn::Square | Btn::Circle);
            let (fill, ink) = match (stick, face) {
                (true, _) => (pal.stick, pal.on_key),
                (_, true) => (pal.face, pal.on_face),
                _ => (pal.key, pal.on_key),
            };
            let shade = |rest: Color32, picked: [u8; 3], down: [u8; 3]| {
                mix(mix(fade(rest), fade(c(picked)), sel), c(down), press)
            };
            let fill = shade(w::state(m, &r, c(fill), c(ink)), pal.pri, pal.ter);
            let ink = shade(c(ink), pal.on_pri, pal.on_ter);
            let (off, on) = &self.shapes.keys[i];
            let shape = w::morph(off, on, sel.max(press), 1.0 + 0.06 * press);
            let o = rect.center();
            w::blob(&p, o, shape, 0.0, fill);

            let pen = Stroke::new(2.2_f32, ink);
            match b {
                Btn::Cross => {
                    p.line_segment([o - vec2(5.0, 5.0), o + vec2(5.0, 5.0)], pen);
                    p.line_segment([o + vec2(-5.0, 5.0), o + vec2(5.0, -5.0)], pen);
                }
                Btn::Circle => {
                    p.circle_stroke(o, 6.0, pen);
                }
                Btn::Square => {
                    p.rect_stroke(Rect::from_center_size(o, Vec2::splat(10.0)), 1.0, pen, StrokeKind::Middle);
                }
                Btn::Triangle => {
                    let tri = vec![o + vec2(0.0, -6.5), o + vec2(6.3, 4.5), o + vec2(-6.3, 4.5)];
                    p.add(Shape::closed_line(tri, pen));
                }
                Btn::L1 | Btn::R1 | Btn::L2 | Btn::R2 | Btn::Ps => {
                    p.text(o, Align2::CENTER_CENTER, name, bold(12.5), ink);
                }
                Btn::L3 | Btn::R3 => {
                    let (x, y) = if b == Btn::L3 { (st.state.lx, st.state.ly) } else { (st.state.rx, st.state.ry) };
                    let d = (vec2(x as f32, y as f32) - Vec2::splat(127.5)) / 127.5;
                    let cap = shade(c(pal.cap), pal.on_pri, pal.on_ter);
                    p.circle_filled(o + d * 10.0 * live, 18.0, cap);
                }
                Btn::Touch => {
                    let bottom = st.pad.as_ref().map_or(Model::Gps13b, |p| p.model).touch_bottom() as f32;
                    for f in st.state.touch.iter().flatten() {
                        let k = vec2(f.x as f32 / 1919.0, f.y as f32 / bottom) - Vec2::splat(0.5);
                        p.circle_filled(o + k * (rect.size() - Vec2::splat(20.0)), 7.0, ink);
                    }
                }
                _ => {}
            }
        }
    }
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

/// Стиль готовых деталей egui: подсказки, прокрутка, текст.
fn style(ctx: &Context, pal: &Palette) {
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.spacing.scroll = style::ScrollStyle::solid();
        let v = &mut s.visuals;
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = c(pal.menu);
        v.window_stroke = Stroke::NONE;
        v.menu_corner_radius = CornerRadius::same(10);
        v.override_text_color = Some(c(pal.ink));
        v.extreme_bg_color = c(pal.card);
        for x in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive]
        {
            x.bg_fill = c(pal.track);
            x.fg_stroke.color = c(pal.ink);
            x.bg_stroke = Stroke::NONE;
        }
    });
}
