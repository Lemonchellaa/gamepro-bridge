//! Раздел «Проверка», вкладка «Связь»: когда геймпад пропадал и с каким зарядом.

use super::*;
use stickmorph::history::{local, now, Entry, Kind};

impl App {
    pub(super) fn link(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let (list, week) = lock(&self.shared.engine).history();
        let card = Rect::from_min_size(r.min + vec2(0.0, 74.0), vec2(r.width(), 88.0));
        let (title, text) = match week.drops {
            0 if list.is_empty() => (
                tr("Записей пока нет").to_string(),
                tr("Здесь появятся подключения и обрывы связи. Записи хранятся только на этом компьютере."),
            ),
            0 => (
                tr("За неделю связь не обрывалась").into(),
                tr("Обрыв — это когда геймпад пропал сам и вернулся меньше чем за минуту."),
            ),
            n => (
                trf("Обрывов за неделю: {}", &[&n]),
                if week.weak * 2 >= n {
                    tr("Чаще всего аккумулятор был почти пуст. Зарядите геймпад и посмотрите, повторится ли.")
                } else {
                    tr("Заряда хватало. Подвиньте адаптер Bluetooth ближе к геймпаду, подальше от роутера и устройств USB 3.0.")
                },
            ),
        };
        let (fill, ink) = if week.drops > 0 { (pal.ter_box, pal.on_ter_box) } else { (pal.sec_box, pal.on_sec_box) };
        let (fill, ink) = (c(fill), c(ink));
        ui.painter().rect_filled(card, 20.0, fill);
        ui.painter().text(card.min + vec2(18.0, 23.0), Align2::LEFT_CENTER, title, bold(15.0), ink);
        let g = ui.painter().layout(text.into(), plain(14.0), ink, card.width() - 36.0);
        ui.painter().galley(card.min + vec2(18.0, 38.0), g, ink);

        let area = Rect::from_min_max(pos2(r.left(), card.bottom() + 12.0), pos2(r.right() + 6.0, r.bottom() - 18.0));
        let today = local(now());
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.set_clip_rect(area);
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().auto_shrink(false).show_rows(ui, 38.0, list.len(), |ui, rows| {
                for i in rows {
                    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 38.0), Sense::hover());
                    // Новые сверху.
                    self.event(ui, row, &list[list.len() - 1 - i], today);
                }
            });
        });
    }

    fn event(&self, ui: &Ui, row: Rect, e: &Entry, today: Option<[u16; 4]>) {
        let pal = self.pal;
        let p = ui.painter();
        let y = row.center().y;
        let (icon, tone) = match e.kind {
            _ if e.dropped() => (Icon::Close, pal.err),
            Kind::On if e.usb => (Icon::Usb, pal.pri),
            Kind::On => (Icon::Bluetooth, pal.pri),
            Kind::Slept => (Icon::Power, pal.dim),
            Kind::Lost => (Icon::Close, pal.dim),
        };
        w::icon(p, pos2(row.left() + 12.0, y), 18.0, 2.0, c(tone), icon, 0.0);
        p.text(pos2(row.left() + 34.0, y), Align2::LEFT_CENTER, when(e.at, today), plain(14.0), c(pal.dim));
        let what = match e.kind {
            _ if e.dropped() => trf("Связь пропала на {} с", &[&format!("{:.1}", e.ms as f32 / 1000.0)]),
            Kind::On => tr("Подключён").into(),
            Kind::Slept => tr("Выключен: лежал без дела").into(),
            Kind::Lost if e.usb => tr("Кабель отключён").into(),
            Kind::Lost => tr("Отключён").into(),
        };
        p.text(pos2(row.left() + 170.0, y), Align2::LEFT_CENTER, what, bold(14.5), c(pal.ink));
        if let Some(b) = e.charge {
            let ink = if b <= 15 { c(pal.err) } else { c(pal.dim) };
            p.text(pos2(row.right() - 4.0, y), Align2::RIGHT_CENTER, trf("заряд {}%", &[&b]), plain(14.0), ink);
        }
        p.hline(row.x_range(), row.bottom(), Stroke::new(1.0_f32, c(pal.track)));
    }
}

/// Время события: сегодня без числа, раньше — с числом и месяцем.
fn when(at: u64, today: Option<[u16; 4]>) -> String {
    let Some([month, day, hour, minute]) = local(at) else {
        return String::new();
    };
    let old = now().saturating_sub(at) > 48 * 3600 * 1000;
    if !old && today.is_some_and(|t| t[..2] == [month, day]) {
        return trf("сегодня {}", &[&format!("{hour:02}:{minute:02}")]);
    }
    let date = if lang::get() == Lang::En { format!("{month:02}/{day:02}") } else { format!("{day:02}.{month:02}") };
    format!("{date} {hour:02}:{minute:02}")
}
