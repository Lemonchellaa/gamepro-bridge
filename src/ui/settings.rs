//! Настройки: список разделов на главном экране и страница с самими настройками.

use super::*;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Section {
    Games,
    Light,
    Rumble,
    Sticks,
    Touch,
    Gyro,
    Check,
    Link,
    Pad,
    Drivers,
    App,
}

/// Пункт меню: значок, название и страницы. Если их несколько, они переключаются вкладками.
type Group = (Icon, &'static str, &'static [(Section, &'static str)]);

const MENU: [Group; 7] = [
    (Icon::Play, "Игры", &[(Section::Games, "Игры")]),
    (Icon::Sun, "Подсветка", &[(Section::Light, "Подсветка")]),
    (Icon::Pulse, "Вибрация", &[(Section::Rumble, "Вибрация")]),
    (Icon::Stick, "Стики и курки", &[(Section::Sticks, "Стики и курки")]),
    (Icon::Mouse, "Мышь", &[(Section::Touch, "Тачпад"), (Section::Gyro, "Гироскоп")]),
    (Icon::Pad, "Геймпад", &[(Section::Pad, "О геймпаде"), (Section::Check, "Проверка"), (Section::Link, "Связь")]),
    (Icon::Gear, "Программа", &[(Section::App, "Общее"), (Section::Drivers, "Драйверы")]),
];

impl Section {
    /// Пункт меню, в котором лежит страница.
    fn group(self) -> usize {
        MENU.iter().position(|g| g.2.iter().any(|t| t.0 == self)).unwrap_or(0)
    }

    /// Свои ли у каждой игры настройки этого раздела.
    fn per_game(self) -> bool {
        matches!(self, Section::Light | Section::Rumble | Section::Sticks | Section::Touch | Section::Gyro)
    }
}

/// Список разделов на странице настроек и карточка с содержимым.
const NAV: Rect = Rect { min: pos2(16.0, 48.0), max: pos2(240.0, 584.0) };
const PAGE: Rect = Rect { min: pos2(248.0, 48.0), max: pos2(944.0, 584.0) };

impl App {
    pub(super) fn open(&mut self, section: Section) {
        (self.page, self.last) = (Some(section), section);
        self.choosing = false;
        self.check = Default::default();
        self.profiles.leave();
    }

    /// Разделы настроек на главном экране, рядом с каждым — что выбрано сейчас.
    pub(super) fn sections(&mut self, ui: &mut Ui, st: &Status) {
        let pal = self.pal;
        let card = Rect::from_min_max(pos2(608.0, 144.0), pos2(944.0, 584.0));
        ui.painter().rect_filled(card, 28.0, self.card());
        let title = card.min + vec2(20.0, 26.0);
        ui.painter().text(title, Align2::LEFT_CENTER, tr("Настройки"), bold(16.0), c(pal.ink));
        for (i, (icon, name, pages)) in MENU.into_iter().enumerate() {
            let top = card.top() + 44.0 + 54.5 * i as f32;
            let rect = Rect::from_min_max(pos2(card.left() + 10.0, top), pos2(card.right() - 10.0, top + 51.0));
            let section = pages[0].0;
            let (about, name) = (self.about(section, st), tr(name));
            let label = w::info(&format!("{name}, {about}"));
            let r = w::hit(ui, rect, ("section", i), label, 18.0);
            let ink = c(pal.on_sec_box);
            let p = ui.painter();
            p.rect_filled(rect, 18.0, w::state(&mut self.motion, &r, c(pal.sec_box), ink));
            w::icon(p, pos2(rect.left() + 22.0, rect.center().y), 20.0, 1.8, ink, icon, 0.0);
            let y = rect.center().y;
            let t = p.text(pos2(rect.left() + 42.0, y), Align2::LEFT_CENTER, name, bold(14.5), ink);
            let mut job = text::LayoutJob::simple_singleline(about, plain(13.8), ink);
            job.wrap = text::TextWrapping::truncate_at_width(rect.right() - 30.0 - t.right() - 12.0);
            let g = p.layout_job(job);
            p.galley(pos2(rect.right() - 30.0 - g.size().x, y - g.size().y / 2.0), g, ink);
            w::icon(p, pos2(rect.right() - 16.0, y), 16.0, 1.8, ink, Icon::Next, 0.0);
            if r.clicked() {
                self.open(section);
            }
        }
    }

    /// Что выбрано в разделе, одной строкой.
    fn about(&self, section: Section, st: &Status) -> String {
        let cfg = &self.cfg;
        match section {
            Section::Games if cfg.games.is_empty() => tr("Нет профилей").into(),
            Section::Games => trf("Профилей: {}", &[&cfg.games.len()]),
            Section::Light => {
                let effect = Effect::ALL.iter().find(|e| e.0 == cfg.effect).map_or("", |e| tr(e.1));
                format!("{}, {}", self.color_name(), effect.to_lowercase())
            }
            Section::Rumble => format!("{}%", cfg.vibration),
            Section::Sticks => trf("Мёртвая зона {}%", &[&cfg.deadzone]),
            Section::Touch | Section::Gyro if cfg.touch_mouse => trf("Курсор {}%", &[&cfg.touch_speed]),
            Section::Touch | Section::Gyro if cfg.gyro_mouse => trf("Курсор {}%", &[&cfg.gyro_speed]),
            Section::Touch | Section::Gyro => tr("Выключен").into(),
            Section::Pad | Section::Check | Section::Link if st.pad.is_some() => {
                self.model.map_or(tr("Геймпад"), Model::name).into()
            }
            Section::Pad | Section::Check | Section::Link => tr("Не подключён").into(),
            Section::App | Section::Drivers => tr("Язык, тема, драйверы").into(),
        }
    }

    fn color_name(&self) -> &'static str {
        COLORS.iter().find(|x| x.1 == self.cfg.color).map_or(tr("Свой цвет"), |x| tr(x.0))
    }

    /// Страница настроек: слева разделы, справа выбранный.
    pub(super) fn settings(&mut self, ui: &mut Ui, st: &Status, page: Section) {
        let pal = self.pal;
        if !self.show_notes && !self.profiles.busy() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.page = None;
        }
        let back = Rect::from_min_size(NAV.min, vec2(NAV.width(), 48.0));
        let r = w::hit(ui, back, "back", w::info(tr("Назад")), 24.0);
        let ink = c(pal.on_sec_box);
        ui.painter().rect_filled(back, 24.0, w::state(&mut self.motion, &r, c(pal.sec_box), ink));
        w::icon(
            ui.painter(),
            pos2(back.left() + 26.0, back.center().y),
            20.0,
            2.0,
            ink,
            Icon::Next,
            std::f32::consts::PI,
        );
        let at = pos2(back.left() + 50.0, back.center().y);
        ui.painter().text(at, Align2::LEFT_CENTER, tr("Назад"), bold(14.5), ink);
        if r.clicked() {
            self.page = None;
        }
        for (i, (icon, name, pages)) in MENU.into_iter().enumerate() {
            let top = back.bottom() + 10.0 + 48.0 * i as f32;
            let rect = Rect::from_min_size(pos2(NAV.left(), top), vec2(NAV.width(), 45.0));
            let (on, name) = (i == page.group(), tr(name));
            let about = WidgetInfo::selected(WidgetType::RadioButton, true, on, name);
            let r = w::hit(ui, rect, ("nav", i), about, 24.0);
            let k = self.motion.on((r.id, "on"), on, FAST);
            let ink = mix(c(pal.ink), c(pal.on_pri), k);
            let fill = mix(self.card(), c(pal.pri), k);
            let p = ui.painter();
            p.rect_filled(rect, lerp(16.0..=24.0, k), w::state(&mut self.motion, &r, fill, ink));
            w::icon(p, pos2(rect.left() + 26.0, rect.center().y), 20.0, 2.0, ink, icon, 0.0);
            p.text(pos2(rect.left() + 50.0, rect.center().y), Align2::LEFT_CENTER, name, bold(14.5), ink);
            if r.clicked() && !on {
                self.open(pages[0].0);
            }
        }

        ui.painter().rect_filled(PAGE, 28.0, self.card());
        let r = PAGE.shrink2(vec2(28.0, 0.0));
        let (_, name, pages) = MENU[page.group()];
        let t = ui.painter().text(r.min + vec2(0.0, 38.0), Align2::LEFT_CENTER, tr(name), wide(24.0), c(pal.ink));
        let mut free = r.right();
        if pages.len() > 1 {
            let names: Vec<&str> = pages.iter().map(|p| tr(p.1)).collect();
            let long = |s: &&str| ui.painter().layout_no_wrap(s.to_string(), bold(14.5), ink).size().x + 34.0;
            free -= names.iter().map(long).sum::<f32>();
            let tabs = Rect::from_min_max(pos2(free, r.top() + 20.0), pos2(r.right(), r.top() + 56.0));
            let now = pages.iter().position(|p| p.0 == page).unwrap_or(0);
            if let Some(i) = self.choice(ui, tabs, "tabs", &names, now) {
                self.open(pages[i].0);
            }
        } else {
            // Справа от заголовка раздел пишет своё, например название цвета.
            free -= 130.0;
        }
        if let (true, Some(g)) = (page.per_game(), self.game()) {
            // Чьи настройки меняются, должно быть видно в каждом разделе.
            let ink = c(pal.on_ter_box);
            let mut job = text::LayoutJob::simple_singleline(g.name.clone(), bold(14.0), ink);
            job.wrap = text::TextWrapping::truncate_at_width(free - t.right() - 56.0);
            let g = ui.painter().layout_job(job);
            let chip = Rect::from_min_size(pos2(t.right() + 14.0, r.top() + 24.0), vec2(g.size().x + 28.0, 30.0));
            let hit = w::hit(ui, chip, "whose", w::info(tr("Игры")), 15.0).on_hover_text(tr("Выбрать профиль"));
            ui.painter().rect_filled(chip, 15.0, w::state(&mut self.motion, &hit, c(pal.ter_box), ink));
            ui.painter().galley(pos2(chip.left() + 14.0, chip.center().y - g.size().y / 2.0), g, ink);
            if hit.clicked() {
                self.open(Section::Games);
            }
        }
        if page != Section::Drivers {
            self.hiding_for = None;
        }
        // У каждого раздела свои номера: «Вибрация» есть и среди режимов подсветки.
        ui.push_id(("page", page as u8), |ui| match page {
            Section::Games => self.games(ui, r),
            Section::Light => self.light(ui, r),
            Section::Rumble => self.rumble(ui, r, st),
            Section::Sticks => self.sticks(ui, r, st),
            Section::Touch => self.touch(ui, r),
            Section::Gyro => self.gyro(ui, r, st),
            Section::Check => self.check(ui, r, st),
            Section::Link => self.link(ui, r),
            Section::Pad => self.pad(ui, r, st),
            Section::Drivers => self.drivers(ui, r, st),
            Section::App => self.program(ui, r),
        });
        if let Some(text) = self.note.clone() {
            let ink = c(pal.on_ter_box);
            let g = ui.painter().layout(text.clone(), bold(13.8), ink, PAGE.width() - 92.0);
            let rect = Rect::from_min_max(
                pos2(PAGE.left() + 14.0, PAGE.bottom() - g.size().y - 38.0),
                PAGE.max - vec2(14.0, 14.0),
            );
            ui.painter().rect_filled(rect, 18.0, c(pal.ter_box));
            ui.painter().galley(rect.min + vec2(16.0, 12.0), g, ink);
            w::icon(ui.painter(), pos2(rect.right() - 24.0, rect.center().y), 18.0, 1.7, ink, Icon::Close, 0.0);
            if w::hit(ui, rect, "note", w::info(&text), 18.0).on_hover_text(tr("Скрыть")).clicked() {
                self.note = None;
            }
        }
    }

    /// Подпись и выбор одного из нескольких. Возвращает номер нажатого.
    pub(super) fn choice(&mut self, ui: &mut Ui, rect: Rect, id: &str, names: &[&str], now: usize) -> Option<usize> {
        let pal = self.pal;
        let gap = 3.0;
        let long = |s: &str| ui.painter().layout_no_wrap(s.into(), bold(14.5), Color32::WHITE).size().x;
        let sizes: Vec<f32> = names.iter().map(|n| long(n)).collect();
        let count = names.len() as f32;
        // Ширина по надписи, выбранный круглее и ярче.
        let pad = (rect.width() - gap * (count - 1.0) - sizes.iter().sum::<f32>()) / count;
        let round = rect.height() / 2.0;
        let mut x = rect.left();
        let mut picked = None;
        ui.push_id(id, |ui| {
            for (i, name) in names.iter().enumerate() {
                let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(sizes[i] + pad, rect.height()));
                x = cell.right() + gap;
                let k = self.motion.on((id, i), i == now, FAST);
                let fill = mix(c(pal.sec_box), c(pal.pri), k);
                let ink = mix(c(pal.on_sec_box), c(pal.on_pri), k);
                let left = lerp(if i == 0 { round } else { 7.0 }..=round, k);
                let right = lerp(if i + 1 == names.len() { round } else { 7.0 }..=round, k);
                if w::pill(ui, &mut self.motion, cell, name, fill, ink, left, right).clicked() {
                    picked = Some(i);
                }
            }
        });
        picked
    }

    pub(super) fn label(&self, ui: &Ui, at: Pos2, text: &str) {
        ui.painter().text(at, Align2::LEFT_CENTER, text, bold(15.0), c(self.pal.ink));
    }

    fn light(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let name = self.color_name();
        ui.painter().text(pos2(r.right(), r.top() + 39.0), Align2::RIGHT_CENTER, name, plain(14.5), c(pal.dim));
        for (i, (name, rgb)) in COLORS.into_iter().enumerate() {
            let at = pos2(r.left() + 20.0 + (r.width() - 40.0) / 11.0 * i as f32, r.top() + 92.0);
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
        let now = Effect::ALL.iter().position(|e| e.0 == self.cfg.effect).unwrap_or(0);
        let row = Rect::from_min_size(r.min + vec2(0.0, 128.0), vec2(r.width(), 38.0));
        if let Some(i) = self.choice(ui, row, "effects", &Effect::ALL.map(|e| tr(e.1)), now) {
            self.cfg.effect = Effect::ALL[i].0;
        }

        let mut v = self.cfg.brightness as u32;
        self.slider(ui, half(r, 0, 188.0, 70.0), tr("Яркость"), &mut v, 0, 100);
        self.cfg.brightness = v as u8;
        let mut v = self.cfg.light_speed as u32;
        self.slider(ui, half(r, 1, 188.0, 70.0), tr("Скорость эффекта"), &mut v, 0, 100);
        self.cfg.light_speed = v as u8;

        let area = half(r, 0, 278.0, 70.0);
        self.label(ui, area.min + vec2(0.0, 10.0), tr("Свой оттенок"));
        let mut hue = hue_of(self.cfg.color);
        if w::hue(ui, &pal, area.with_min_y(area.top() + 26.0), tr("Свой оттенок"), &mut hue) {
            self.cfg.color = hue_color(hue);
        }
        let on = &mut self.cfg.low_battery_pulse;
        let tile = half(r, 1, 282.0, 64.0);
        w::tile(ui, &mut self.motion, &pal, tile, Icon::Pulse, tr("Пульсация"), tr("От 30% и ниже"), on);

        // Диоды вокруг стиков есть только у GPS13B.
        if self.model.is_some_and(|m| m != Model::Gps13b) {
            return;
        }
        let rows = [
            (tr("Options + вниз"), tr("тускнеют, в конце гаснут совсем")),
            (tr("Options + вверх"), tr("светят ярче")),
            (tr("Options + влево, вправо"), tr("меняют эффект")),
        ];
        let card = Rect::from_min_size(r.min + vec2(0.0, 372.0), vec2(r.width(), 138.0));
        self.help(ui, card, tr("Диоды вокруг стиков настраиваются на геймпаде"), &rows);
        ui.painter().text(
            card.min + vec2(18.0, 117.0),
            Align2::LEFT_CENTER,
            tr("Стрелки на крестовине. Нажатия увидит и игра."),
            plain(13.8),
            c(pal.on_sec_box),
        );
    }

    fn rumble(&mut self, ui: &mut Ui, r: Rect, st: &Status) {
        let pal = self.pal;
        let row = |y: f32, h: f32| Rect::from_min_size(r.min + vec2(0.0, y), vec2(r.width(), h));
        let power = st.motors.0.max(st.motors.1) as f32 / 255.0;
        let wave = if power > 0.0 { 0.35 + 0.65 * power } else { 0.0 };
        let mut v = self.cfg.vibration as u32;
        self.wavy(ui, row(78.0, 70.0), tr("Вибрация"), &mut v, 0, 150, wave);
        self.cfg.vibration = v as u16;

        if self.testing.is_some_and(|t| t.1 < Instant::now()) {
            self.testing = None;
        }
        let active = |x: Motor| self.testing.is_some_and(|t| t.0 == x);
        let m = &mut self.motion;
        let left = m.on("test left", active(Motor::Left), FAST);
        let right = m.on("test right", active(Motor::Right), FAST);
        let motors = row(166.0, 44.0);
        let split = motors.left() + (motors.width() - 4.0) * (1.0 + 0.3 * left) / (2.0 + 0.3 * (left + right));
        for (motor, text, rect, k, a, b) in [
            (Motor::Left, tr("Левый мотор"), motors.with_max_x(split), left, 22.0, lerp(8.0..=22.0, left)),
            (Motor::Right, tr("Правый мотор"), motors.with_min_x(split + 4.0), right, lerp(8.0..=22.0, right), 22.0),
        ] {
            let fill = mix(c(pal.sec_box), c(pal.pri), k);
            let ink = mix(c(pal.on_sec_box), c(pal.on_pri), k);
            if w::pill(ui, m, rect, text, fill, ink, a, b).clicked() {
                lock(&self.shared.engine).test_motor(motor);
                self.testing = Some((motor, Instant::now() + Duration::from_millis(900)));
            }
        }
    }

    fn touch(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let m = &mut self.motion;
        let (mouse, tap) = (&mut self.cfg.touch_mouse, &mut self.cfg.touch_tap);
        w::tile(ui, m, &pal, half(r, 0, 74.0, 64.0), Icon::Mouse, tr("Мышь"), tr("Тачпад двигает курсор"), mouse);
        w::tile(ui, m, &pal, half(r, 1, 74.0, 64.0), Icon::Tap, tr("Касание"), tr("Коснуться, чтобы щёлкнуть"), tap);

        let (min, max) = (*Config::TOUCH_SPEED.start() as u32, *Config::TOUCH_SPEED.end() as u32);
        let mut v = self.cfg.touch_speed as u32;
        self.slider(ui, half(r, 0, 162.0, 70.0), tr("Скорость курсора"), &mut v, min, max);
        self.cfg.touch_speed = v as u16;
        let mut v = self.cfg.touch_scroll as u32;
        self.slider(ui, half(r, 1, 162.0, 70.0), tr("Скорость прокрутки"), &mut v, min, max);
        self.cfg.touch_scroll = v as u16;

        let busy = self.cfg.target(Btn::Touch);
        let press = match busy {
            Target::None => tr("левая кнопка, можно перетаскивать").to_string(),
            t => trf("занято кнопкой {} в игре", &[&t.label()]),
        };
        let rows = [
            (tr("Один палец"), tr("двигает курсор")),
            (tr("Два пальца"), tr("прокручивают")),
            (tr("Нажать"), press.as_str()),
            (tr("Нажать двумя пальцами"), if busy == Target::None { tr("правая кнопка") } else { tr("то же самое") }),
            (tr("Коснуться двумя"), if self.cfg.touch_tap { tr("правая кнопка") } else { tr("выключено") }),
        ];
        let card = Rect::from_min_size(r.min + vec2(0.0, 256.0), vec2(r.width(), 160.0));
        self.help(ui, card, tr("Жесты"), &rows);
    }

    /// Что за геймпад подключён и насколько он проверен.
    fn pad(&mut self, ui: &mut Ui, r: Rect, st: &Status) {
        let pal = self.pal;
        let row = |y: f32, h: f32| Rect::from_min_size(r.min + vec2(0.0, y), vec2(r.width(), h));
        let top = if st.pad.is_some() { 392.0 } else { 124.0 };
        self.label(ui, row(top, 20.0).left_center(), tr("Выключать, если не трогают"));
        const TIMES: [u8; 5] = [0, 5, 10, 20, 30];
        let names = TIMES.map(|m| if m == 0 { tr("Никогда").to_string() } else { trf("{} мин", &[&m]) });
        let now = TIMES.iter().position(|t| *t == self.cfg.auto_off).unwrap_or(TIMES.len());
        if let Some(i) = self.choice(ui, row(top + 28.0, 40.0), "auto off", &names.each_ref().map(|n| n.as_str()), now)
        {
            self.cfg.auto_off = TIMES[i];
        }
        let text = tr("Бережёт заряд по Bluetooth. Геймпад в руках не выключится, даже если кнопки не нажимать. Включает его снова кнопка PS.");
        let g = ui.painter().layout(text.into(), plain(13.8), c(pal.dim), r.width());
        ui.painter().galley(row(top + 78.0, 0.0).min, g, c(pal.dim));
        let (Some(info), Some(shown)) = (&st.pad, self.model) else {
            let text = tr("Подключите геймпад, и здесь появятся сведения о нём.");
            ui.painter().text(r.min + vec2(0.0, 84.0), Align2::LEFT_CENTER, text, plain(14.5), c(pal.dim));
            return;
        };
        let mut y = r.top() + 74.0;
        if Model::ALIKE.contains(&info.model) {
            self.label(ui, pos2(r.left(), y + 8.0), tr("Как он называется"));
            let names = Model::ALIKE.map(|m| if m == Model::Other { tr("Другой") } else { m.name() });
            let now = Model::ALIKE.iter().position(|m| *m == shown).unwrap_or(0);
            let row = Rect::from_min_size(pos2(r.left(), y + 26.0), vec2(r.width(), 40.0));
            if let Some(i) = self.choice(ui, row, "model", &names, now) {
                let m = Model::ALIKE[i];
                self.cfg.model = (m != info.model).then_some(m);
            }
            let text = tr("Эти геймпады представляются компьютеру одинаково. Если название неверное, поправьте его.");
            let g = ui.painter().layout(text.into(), plain(14.0), c(pal.dim), r.width());
            ui.painter().galley(pos2(r.left(), y + 78.0), g, c(pal.dim));
            y += 136.0;
        }
        let (title, text) = if shown.tested() {
            (tr("Модель проверена"), tr("Программу делали и проверяли на этом геймпаде."))
        } else {
            (tr("Экспериментальная поддержка"), tr("На настоящем геймпаде этой модели программу ещё не проверяли. Попробуйте кнопки, вибрацию и подсветку и расскажите, что работает."))
        };
        let card = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 86.0));
        ui.painter().rect_filled(card, 20.0, c(pal.sec_box));
        let ink = c(pal.on_sec_box);
        ui.painter().text(
            card.min + vec2(18.0, 22.0),
            Align2::LEFT_CENTER,
            format!("{} · {title}", shown.name()),
            bold(15.0),
            ink,
        );
        let g = ui.painter().layout(text.into(), plain(14.0), ink, card.width() - 36.0);
        ui.painter().galley(card.min + vec2(18.0, 38.0), g, ink);

        let row = Rect::from_min_size(pos2(r.left(), card.bottom() + 16.0), vec2(r.width(), 42.0));
        let label = tr("Рассказать на GitHub");
        let width = ui.painter().layout_no_wrap(label.into(), bold(14.5), ink).size().x + 44.0;
        let button = row.with_min_x(row.right() - width);
        if w::pill(ui, &mut self.motion, button, label, c(pal.pri), c(pal.on_pri), 21.0, 21.0).clicked() {
            window::browse(&info.report_url(shown));
        }
        let text = tr("Откроется страница с формой. Отправите её вы сами.");
        let g = ui.painter().layout(text.into(), plain(13.8), c(pal.dim), button.left() - r.left() - 20.0);
        ui.painter().galley(pos2(r.left(), row.center().y - g.size().y / 2.0), g, c(pal.dim));
    }

    /// Драйверы: что установлено и установка недостающего.
    fn drivers(&mut self, ui: &mut Ui, r: Rect, st: &Status) {
        let items = self.shared.setup.items();
        // Сразу после установки HidHide ещё не работает, нужна перезагрузка.
        let ready = items[1].installed && items[1].step == Step::Idle;
        // Геймпад только подключился, и программа ещё прячет его: спросим снова.
        let late = st.link.is_some()
            && self.cfg.hide_pad
            && matches!(self.shared.setup.hiding(), Hiding::Known { on: false, .. });
        if late {
            ui.ctx().request_repaint_after(DRIVERS_EVERY);
        }
        let stale = |(link, at): (Option<Link>, Instant)| link != st.link || late && at.elapsed() >= DRIVERS_EVERY;
        if ready && self.hiding_for.is_none_or(stale) {
            self.hiding_for = Some((st.link, Instant::now()));
            #[cfg(not(feature = "demo"))]
            self.shared.setup.look_at_hiding();
        }
        let busy = items.iter().any(Item::busy);
        let mut y = r.top() + 74.0;
        for (part, item) in Part::ALL.into_iter().zip(&items) {
            self.driver(ui, Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 96.0)), part, item, busy);
            y += 104.0;
        }
        if ready {
            self.hiding(ui, Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 72.0)), st.link.is_some());
            y += 80.0;
        }
        let text = tr("Установщики скачиваются со страниц авторов на GitHub и сверяются по контрольной сумме. Перед установкой Windows спросит разрешение.");
        let dim = c(self.pal.dim);
        let g = ui.painter().layout(text.into(), plain(13.8), dim, r.width());
        ui.painter().galley(pos2(r.left(), y + 8.0), g, dim);
    }

    /// Сама программа: язык, тема, запуск, уведомления и сброс.
    fn program(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let row = |y: f32, h: f32| Rect::from_min_size(r.min + vec2(0.0, y), vec2(r.width(), h));
        self.label(ui, row(74.0, 20.0).left_center(), tr("Язык"));
        let now = Lang::ALL.iter().position(|l| l.0 == lang::get()).unwrap_or(0);
        if let Some(i) = self.choice(ui, row(102.0, 40.0), "lang", &Lang::ALL.map(|l| l.1), now) {
            self.cfg.lang = Some(Lang::ALL[i].0);
            self.cfg.apply_lang();
        }
        self.label(ui, row(160.0, 20.0).left_center(), tr("Тема"));
        let themes = [None, Some(false), Some(true)];
        let now = themes.iter().position(|t| *t == self.cfg.dark).unwrap_or(0);
        let names = [tr("Как в Windows"), tr("Светлая"), tr("Тёмная")];
        if let Some(i) = self.choice(ui, row(188.0, 40.0), "theme", &names, now) {
            self.cfg.dark = themes[i];
        }

        self.autostart_tile(ui, half(r, 0, 250.0, 64.0));
        let m = &mut self.motion;
        let tray = &mut self.cfg.close_to_tray;
        w::tile(ui, m, &pal, half(r, 1, 250.0, 64.0), Icon::Tray, tr("В трей"), tr("При закрытии"), tray);
        let about = tr("Когда геймпад подключился или отключился");
        w::tile(ui, m, &pal, half(r, 0, 326.0, 64.0), Icon::Bell, tr("Уведомления"), about, &mut self.cfg.notify);
        let (about, warn) = (tr("Предупредить при 15% и при 5%"), &mut self.cfg.warn_battery);
        w::tile(ui, m, &pal, half(r, 1, 326.0, 64.0), Icon::Battery, tr("Разрядка"), about, warn);

        let reset = tr("Сбросить всё");
        let width = ui.painter().layout_no_wrap(reset.into(), bold(14.5), Color32::WHITE).size().x + 44.0;
        let place = row(414.0, 44.0).with_max_x(r.left() + width);
        if w::pill(ui, m, place, reset, c(pal.sec_box), c(pal.on_sec_box), 22.0, 22.0).clicked() {
            let (dark, lang, model) = (self.cfg.dark, self.cfg.lang, self.cfg.model);
            let hide_pad = self.cfg.hide_pad;
            let games = std::mem::take(&mut self.cfg.games);
            self.cfg = Config { dark, lang, model, hide_pad, games, ..Config::default() };
            self.turns += 1;
        }
        let text = match self.game() {
            Some(g) => {
                trf("Вернёт к начальным настройки и кнопки профиля «{}». Общие и другие игры останутся.", &[&g.name])
            }
            None => {
                tr("Вернёт все разделы и кнопки к начальным. Язык, тема, автозапуск и профили игр останутся.").into()
            }
        };
        let g = ui.painter().layout(text, plain(13.8), c(pal.dim), r.width() - width - 20.0);
        let at = pos2(place.right() + 20.0, place.center().y - g.size().y / 2.0);
        ui.painter().galley(at, g, c(pal.dim));

        let mut x = r.left();
        for (i, name) in [tr("Сохранить в файл…"), tr("Загрузить из файла…")].into_iter().enumerate()
        {
            let width = ui.painter().layout_no_wrap(name.into(), bold(14.5), Color32::WHITE).size().x + 44.0;
            let place = Rect::from_min_size(pos2(x, r.top() + 470.0), vec2(width, 44.0));
            x = place.right() + 8.0;
            if w::pill(ui, &mut self.motion, place, name, c(pal.sec_box), c(pal.on_sec_box), 22.0, 22.0).clicked() {
                if i == 0 {
                    self.save_all(ui);
                } else {
                    self.ask_load(ui);
                }
            }
        }
        let text = tr("Все настройки и профили игр.");
        let g = ui.painter().layout(text.into(), plain(13.8), c(pal.dim), r.right() - x - 12.0);
        ui.painter().galley(pos2(x + 12.0, r.top() + 492.0 - g.size().y / 2.0), g, c(pal.dim));
    }

    pub(super) fn autostart_tile(&mut self, ui: &Ui, rect: Rect) {
        let (name, about, on) = (tr("Автозапуск"), tr("С Windows"), &mut self.autostart);
        if w::tile(ui, &mut self.motion, &self.pal, rect, Icon::Power, name, about, on) {
            if let Err(e) = window::set_autostart(self.autostart) {
                self.note = Some(trf("Автозапуск не изменился: {}", &[&e]));
                self.autostart = window::autostart();
            }
        }
    }

    /// Название и значение над ползунком.
    pub(super) fn slider(&mut self, ui: &Ui, area: Rect, name: &str, value: &mut u32, min: u32, max: u32) {
        self.wavy(ui, area, name, value, min, max, 0.0);
    }

    /// То же, `wave` — сила вибрации 0–1.
    #[allow(clippy::too_many_arguments)]
    fn wavy(&mut self, ui: &Ui, area: Rect, name: &str, value: &mut u32, min: u32, max: u32, wave: f32) {
        let shown = format!("{value}%");
        self.named(ui, area, name, &shown, value, min, max, wave);
    }

    /// То же, значение написано словами.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn named(
        &mut self,
        ui: &Ui,
        area: Rect,
        name: &str,
        shown: &str,
        value: &mut u32,
        min: u32,
        max: u32,
        wave: f32,
    ) {
        let pal = self.pal;
        let p = ui.painter();
        p.text(area.left_top() + vec2(0.0, 10.0), Align2::LEFT_CENTER, name, bold(15.0), c(pal.ink));
        p.text(area.right_top() + vec2(0.0, 10.0), Align2::RIGHT_CENTER, shown, wide(18.0), c(pal.ink));
        let mut v = value.saturating_sub(min);
        w::slider(ui, &mut self.motion, &pal, area.with_min_y(area.top() + 26.0), name, &mut v, max - min, wave);
        *value = v + min;
    }

    /// Справка на карточке: заголовок и строки «действие — что будет».
    pub(super) fn help(&self, ui: &Ui, rect: Rect, title: &str, rows: &[(&str, &str)]) {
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

    pub(super) fn driver(&mut self, ui: &mut Ui, card: Rect, part: Part, item: &Item, busy: bool) {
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
}

/// Половина ширины раздела: `col` 0 или 1, `y` от верха карточки.
pub(super) fn half(r: Rect, col: u8, y: f32, h: f32) -> Rect {
    let width = (r.width() - 24.0) / 2.0;
    Rect::from_min_size(r.min + vec2((width + 24.0) * col as f32, y), vec2(width, h))
}
