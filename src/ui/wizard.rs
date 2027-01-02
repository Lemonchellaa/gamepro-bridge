//! Помощник первого запуска: язык, драйверы, перезагрузка, подключение геймпада.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Hello,
    Drivers,
    Restart,
    Pad,
    Ready,
}

impl Page {
    const ALL: [(Page, Icon); 5] = [
        (Page::Hello, Icon::Sun),
        (Page::Drivers, Icon::Tray),
        (Page::Restart, Icon::Refresh),
        (Page::Pad, Icon::Bluetooth),
        (Page::Ready, Icon::Check),
    ];

    /// С чего начать: после перезагрузки драйверы уже стоят, остаётся геймпад.
    pub fn first(drivers: bool, again: bool) -> Self {
        if drivers && again {
            Page::Pad
        } else {
            Page::Hello
        }
    }

    /// Соседняя страница. Перезагрузка нужна, только если драйвер поставили сейчас.
    fn step(self, by: isize, restart: bool) -> Option<Self> {
        let mut i = Page::ALL.iter().position(|p| p.0 == self)?;
        loop {
            i = i.checked_add_signed(by)?;
            let next = Page::ALL.get(i)?.0;
            if next != Page::Restart || restart {
                return Some(next);
            }
        }
    }
}

const SIDE: Rect = Rect { min: pos2(16.0, 48.0), max: pos2(336.0, 584.0) };
const CARD: Rect = Rect { min: pos2(344.0, 48.0), max: pos2(944.0, 584.0) };

impl App {
    pub(super) fn wizard(&mut self, ui: &mut Ui, st: &Status, page: Page) {
        let pal = self.pal;
        let items = self.shared.setup.items();
        let restart = items.iter().any(|i| i.step == Step::Done);
        let busy = items.iter().any(Item::busy);

        ui.painter().rect_filled(SIDE, 36.0, self.card());
        let now = Page::ALL.iter().position(|p| p.0 == page).unwrap_or(0);
        let turn = self.motion.to("wizard", now as f32 * 40f32.to_radians(), SLOW);
        let o = pos2(SIDE.center().x, SIDE.center().y - 24.0);
        let shape = self.shapes.big.iter().map(|r| r * 0.62);
        w::blob(&ui.painter().with_clip_rect(SIDE), o, shape, turn, c(pal.pri_box));
        w::icon(ui.painter(), o, 92.0, 6.0, c(pal.on_pri_box), Page::ALL[now].1, 0.0);
        // Точки внизу: пройденные шаги и текущий.
        let pages: Vec<Page> = Page::ALL.iter().map(|p| p.0).filter(|p| *p != Page::Restart || restart).collect();
        let mut x = SIDE.center().x - (pages.len() as f32 * 18.0 + 14.0) / 2.0;
        for p in pages {
            let k = self.motion.on(("step", p as u8), p == page, FAST);
            let dot = Rect::from_min_size(pos2(x, SIDE.bottom() - 40.0), vec2(10.0 + 22.0 * k, 10.0));
            let rest = if (p as u8) < page as u8 { c(pal.pri) } else { c(pal.track) };
            ui.painter().rect_filled(dot, 5.0, mix(rest, c(pal.pri), k));
            x = dot.right() + 8.0;
        }

        ui.painter().rect_filled(CARD, 28.0, self.card());
        let r = CARD.shrink2(vec2(32.0, 0.0));
        let (title, text) = match page {
            Page::Hello => (
                tr("Привет!"),
                tr("Stickmorph показывает играм геймпад PlayStation как Xbox 360. Сейчас всё настроим, это займёт пару минут."),
            ),
            Page::Drivers => (
                tr("Драйверы"),
                tr("Программе нужен USBip, без него игры не увидят геймпад. HidHide ставьте, если игра видит сразу два геймпада."),
            ),
            Page::Restart => (
                tr("Перезагрузка"),
                tr("Новый драйвер заработает после перезагрузки. Программа сама откроется и продолжит отсюда."),
            ),
            Page::Pad => (tr("Подключите геймпад"), tr("Кабелем USB или по Bluetooth, как удобнее.")),
            Page::Ready => (
                tr("Всё готово"),
                tr("Можно запускать игру. Закрытое окно прячется в трей, геймпад продолжает работать."),
            ),
        };
        ui.painter().text(r.min + vec2(0.0, 48.0), Align2::LEFT_CENTER, title, wide(28.0), c(pal.ink));
        let g = ui.painter().layout(text.into(), plain(15.0), c(pal.dim), r.width());
        let top = r.top() + 78.0 + g.size().y + 22.0;
        ui.painter().galley(r.min + vec2(0.0, 78.0), g, c(pal.dim));
        let body = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), r.bottom() - 84.0));
        ui.push_id(("wizard", page as u8), |ui| match page {
            Page::Hello => self.hello(ui, body),
            Page::Drivers => {
                for (i, (part, item)) in Part::ALL.into_iter().zip(&items).enumerate() {
                    let at = body.min + vec2(0.0, 108.0 * i as f32);
                    self.driver(ui, Rect::from_min_size(at, vec2(body.width(), 100.0)), part, item, busy);
                }
            }
            Page::Restart => self.restart(ui, body),
            Page::Pad => self.connect(ui, body, st),
            Page::Ready => self.ready(ui, body),
        });

        let row = Rect::from_min_max(pos2(r.left(), r.bottom() - 66.0), pos2(r.right(), r.bottom() - 22.0));
        let wide = |s: &str| ui.painter().layout_no_wrap(s.into(), bold(14.5), Color32::WHITE).size().x + 52.0;
        let next = page.step(1, restart);
        let label = if next.is_some() { tr("Дальше") } else { tr("Начать") };
        let place = row.with_min_x(row.right() - wide(label));
        // Пока драйвер ставится, уходить рано.
        let k = if busy { 0.4 } else { 1.0 };
        let (fill, ink) = (c(pal.pri).gamma_multiply(k), c(pal.on_pri).gamma_multiply(k));
        if w::pill(ui, &mut self.motion, place, label, fill, ink, 22.0, 22.0).clicked() && !busy {
            self.wizard = next;
            self.cfg.first_run = next.is_some();
            // После перезагрузки по этому файлу видно, что начало уже пройдено.
            self.unsaved = true;
        }
        if let Some(back) = page.step(-1, restart) {
            let place = Rect::from_min_size(
                pos2(place.left() - 8.0 - wide(tr("Назад")), row.top()),
                vec2(wide(tr("Назад")), row.height()),
            );
            if w::pill(ui, &mut self.motion, place, tr("Назад"), c(pal.sec_box), c(pal.on_sec_box), 22.0, 22.0)
                .clicked()
                && !busy
            {
                self.wizard = Some(back);
            }
        }
        if next.is_some() {
            let label = tr("Пропустить");
            let (place, fill) = (row.with_max_x(row.left() + wide(label)), self.card());
            if w::pill(ui, &mut self.motion, place, label, fill, c(pal.dim), 22.0, 22.0).clicked() {
                (self.wizard, self.cfg.first_run) = (None, false);
                self.unsaved = true;
            }
        }
    }

    fn hello(&mut self, ui: &mut Ui, r: Rect) {
        let row = |y: f32| Rect::from_min_size(r.min + vec2(0.0, y), vec2(r.width(), 44.0));
        self.label(ui, row(0.0).left_top() + vec2(0.0, 10.0), tr("Язык"));
        let now = Lang::ALL.iter().position(|l| l.0 == lang::get()).unwrap_or(0);
        if let Some(i) = self.choice(ui, row(28.0), "lang", &Lang::ALL.map(|l| l.1), now) {
            self.cfg.lang = Some(Lang::ALL[i].0);
            self.cfg.apply_lang();
        }
        self.label(ui, row(94.0).left_top() + vec2(0.0, 10.0), tr("Тема"));
        let themes = [None, Some(false), Some(true)];
        let now = themes.iter().position(|t| *t == self.cfg.dark).unwrap_or(0);
        let names = [tr("Как в Windows"), tr("Светлая"), tr("Тёмная")];
        if let Some(i) = self.choice(ui, row(122.0), "theme", &names, now) {
            self.cfg.dark = themes[i];
        }
    }

    fn restart(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let text = tr("Сначала сохраните открытые документы: компьютер перезагрузится сразу после нажатия.");
        let card = Rect::from_min_size(r.min, vec2(r.width(), 70.0));
        ui.painter().rect_filled(card, 20.0, c(pal.ter_box));
        let g = ui.painter().layout(text.into(), bold(14.5), c(pal.on_ter_box), card.width() - 40.0);
        ui.painter().galley(pos2(card.left() + 20.0, card.center().y - g.size().y / 2.0), g, c(pal.on_ter_box));
        let label = tr("Перезагрузить сейчас");
        let width = ui.painter().layout_no_wrap(label.into(), bold(14.5), Color32::WHITE).size().x + 52.0;
        let place = Rect::from_min_size(card.left_bottom() + vec2(0.0, 16.0), vec2(width, 44.0));
        if w::pill(ui, &mut self.motion, place, label, c(pal.ter), c(pal.on_ter), 22.0, 22.0).clicked() {
            #[cfg(not(feature = "demo"))]
            {
                self.save();
                if let Err(e) = window::reboot() {
                    self.note = Some(trf("Не вышло: {}", &[&e]));
                }
            }
        }
        if let Some(note) = &self.note {
            let at = place.left_bottom() + vec2(0.0, 24.0);
            ui.painter().text(at, Align2::LEFT_CENTER, note, plain(14.0), c(pal.err));
        }
    }

    fn connect(&mut self, ui: &mut Ui, r: Rect, st: &Status) {
        let pal = self.pal;
        let card = Rect::from_min_size(r.min, vec2(r.width(), 76.0));
        let (name, about, fill, ink) = match (&st.pad, st.link, &st.error) {
            (_, _, Some(e)) => (tr("Не получается"), e.clone(), pal.err_box, pal.on_err_box),
            (Some(_), Some(link), _) => {
                let way = if link == Link::Usb { "USB" } else { "Bluetooth" };
                let about = if st.xbox {
                    trf("Подключён, {}", &[&way])
                } else {
                    tr("Подключаю Xbox 360…").into()
                };
                (self.model.map_or(tr("Геймпад"), Model::name), about, pal.pri, pal.on_pri)
            }
            _ => (tr("Жду геймпад…"), tr("Он появится здесь сам").into(), pal.sec_box, pal.on_sec_box),
        };
        let (fill, ink) = (c(fill), c(ink));
        ui.painter().rect_filled(card, 24.0, fill);
        ui.painter().text(card.min + vec2(20.0, 26.0), Align2::LEFT_CENTER, name, bold(16.0), ink);
        let mut job = text::LayoutJob::simple_singleline(about, plain(14.5), ink);
        job.wrap = text::TextWrapping::truncate_at_width(card.width() - 80.0);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(card.min + vec2(20.0, 50.0 - g.size().y / 2.0), g, ink);
        if st.link.is_some() && st.xbox {
            w::icon(ui.painter(), pos2(card.right() - 34.0, card.center().y), 26.0, 2.6, ink, Icon::Check, 0.0);
        }
        // Второй столбец справки начинается с 222.
        let help = Rect::from_min_size(card.left_bottom() + vec2(0.0, 12.0), vec2(r.width(), 114.0));
        let rows = [
            (tr("DualShock 4, GPS13B"), tr("держите Share и PS, пока не замигает")),
            (tr("DualSense"), tr("держите Create и PS, пока не замигает")),
            (tr("В Windows"), tr("добавьте устройство Bluetooth")),
        ];
        self.help(ui, help, tr("Первый раз по Bluetooth"), &rows);
        let label = tr("Открыть Bluetooth в Windows");
        let width = ui.painter().layout_no_wrap(label.into(), bold(14.5), Color32::WHITE).size().x + 44.0;
        let place = Rect::from_min_size(help.left_bottom() + vec2(0.0, 12.0), vec2(width, 40.0));
        if w::pill(ui, &mut self.motion, place, label, c(pal.sec_box), c(pal.on_sec_box), 20.0, 20.0).clicked() {
            window::browse("ms-settings:bluetooth");
        }
    }

    fn ready(&mut self, ui: &mut Ui, r: Rect) {
        let row = |y: f32| Rect::from_min_size(r.min + vec2(0.0, y), vec2(r.width(), 66.0));
        self.autostart_tile(ui, row(0.0));
        let pal = self.pal;
        let (about, on) = (tr("Когда геймпад подключился или отключился"), &mut self.cfg.notify);
        w::tile(ui, &mut self.motion, &pal, row(74.0), Icon::Bell, tr("Уведомления"), about, on);
        let (name, about) = (tr("Беречь заряд"), tr("Выключать геймпад, если его не трогают 10 минут"));
        let mut on = self.cfg.auto_off > 0;
        if w::tile(ui, &mut self.motion, &pal, row(148.0), Icon::Battery, name, about, &mut on) {
            self.cfg.auto_off = if on { 10 } else { 0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_is_offered_only_when_needed() {
        assert_eq!(Page::Drivers.step(1, true), Some(Page::Restart));
        assert_eq!(Page::Drivers.step(1, false), Some(Page::Pad));
        assert_eq!(Page::Pad.step(-1, false), Some(Page::Drivers));
        assert_eq!((Page::Hello.step(-1, true), Page::Ready.step(1, true)), (None, None));
    }

    #[test]
    fn wizard_continues_after_restart() {
        assert_eq!(Page::first(true, true), Page::Pad);
        assert_eq!(Page::first(true, false), Page::Hello);
        assert_eq!(Page::first(false, true), Page::Hello);
    }
}
