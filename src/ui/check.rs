//! Раздел «Проверка»: нажатия, положение стиков, курки и дрейф.

use super::*;
use std::collections::BTreeSet;
use stickmorph::drift;

/// Сколько длится замер дрейфа.
const MEASURE: Duration = Duration::from_secs(3);

/// Ход проверки; начинается заново при каждом открытии раздела.
#[derive(Default)]
pub struct Check {
    /// Кнопки, которые уже нажимали.
    pressed: BTreeSet<Btn>,
    /// Когда начат замер и точки обоих стиков.
    started: Option<Instant>,
    points: [Vec<(u8, u8)>; 2],
    /// Дрейф каждого стика в процентах; `None` — стик трогали.
    result: Option<[Option<f32>; 2]>,
    /// Открыта вкладка «Связь».
    pub link: bool,
}

impl App {
    pub(super) fn check(&mut self, ui: &mut Ui, r: Rect, st: &Status) {
        let pal = self.pal;
        let tabs = Rect::from_min_max(pos2(r.right() - 300.0, r.top() + 20.0), pos2(r.right(), r.top() + 56.0));
        let names = [tr("Кнопки и стики"), tr("Связь")];
        if let Some(i) = self.choice(ui, tabs, "tabs", &names, self.check.link as usize) {
            self.check = Check { link: i == 1, ..Check::default() };
        }
        if self.check.link {
            return self.link(ui, r);
        }
        if st.link.is_none() {
            self.check = Check::default();
            let text = tr("Подключите геймпад, и здесь будут видны нажатия и стики.");
            ui.painter().text(r.min + vec2(0.0, 84.0), Align2::LEFT_CENTER, text, plain(14.5), c(pal.dim));
            return;
        }
        // Показываем и самое мелкое дрожание, которое в остальном окне не важно.
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        let s = st.state;
        self.check.pressed.extend(Btn::ALL.into_iter().filter(|b| s.value(*b) > 64));
        for (i, (name, at)) in
            [(tr("Левый стик"), (s.lx, s.ly)), (tr("Правый стик"), (s.rx, s.ry))].into_iter().enumerate()
        {
            let box_ = Rect::from_min_size(r.min + vec2(172.0 * i as f32, 70.0), vec2(160.0, 196.0));
            self.stick_plot(ui, box_, name, at);
        }
        self.drift(ui, Rect::from_min_max(r.min + vec2(348.0, 70.0), pos2(r.right(), r.top() + 266.0)), s);

        for (i, (name, v)) in [("L2", s.l2), ("R2", s.r2)].into_iter().enumerate() {
            let area = half(r, i as u8, 282.0, 42.0);
            let p = ui.painter();
            p.text(area.left_top() + vec2(0.0, 9.0), Align2::LEFT_CENTER, name, bold(15.0), c(pal.ink));
            let percent = format!("{}%", (v as f32 / 2.55).round());
            p.text(area.right_top() + vec2(0.0, 9.0), Align2::RIGHT_CENTER, percent, bold(15.0), c(pal.ink));
            let bar = area.with_min_y(area.bottom() - 16.0);
            p.rect_filled(bar, 8.0, c(pal.track));
            let done = bar.with_max_x(bar.left() + bar.width() * v as f32 / 255.0);
            p.with_clip_rect(done).rect_filled(bar, 8.0, c(pal.pri));
        }

        let buttons = KEYS.iter().filter(|k| !matches!(k.0, Btn::L2 | Btn::R2));
        let cell = vec2((r.width() - 24.0) / 4.0, 34.0);
        for (i, (b, name, _)) in buttons.enumerate() {
            let at = r.min + vec2((cell.x + 8.0) * (i % 4) as f32, 340.0 + 40.0 * (i / 4) as f32);
            let rect = Rect::from_min_size(at, cell);
            let k = self.motion.on(("check", *b), s.value(*b) > 0, FAST);
            let was = self.check.pressed.contains(b);
            let (rest, ink) = if was { (pal.ter_box, pal.on_ter_box) } else { (pal.sec_box, pal.on_sec_box) };
            let (fill, ink) = (mix(c(rest), c(pal.pri), k), mix(c(ink), c(pal.on_pri), k));
            let p = ui.painter();
            p.rect_filled(rect, lerp(10.0..=17.0, k), fill);
            let room = if was { 26.0 } else { 0.0 };
            let mut job = text::LayoutJob::simple_singleline(tr(name).into(), bold(13.8), ink);
            job.wrap = text::TextWrapping::truncate_at_width(rect.width() - 20.0 - room);
            let g = p.layout_job(job);
            p.galley(pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0), g, ink);
            if was {
                w::icon(p, pos2(rect.right() - 17.0, rect.center().y), 16.0, 2.0, ink, Icon::Check, 0.0);
            }
        }
        let left = Btn::ALL.len() - self.check.pressed.len();
        let text = if left == 0 {
            tr("Все кнопки и курки работают.").to_string()
        } else {
            trf("Нажмите каждую кнопку и оба курка. Осталось: {}", &[&left])
        };
        ui.painter().text(r.min + vec2(0.0, 514.0), Align2::LEFT_CENTER, text, plain(14.0), c(pal.dim));
    }

    /// Круг хода стика, мёртвая зона и точка.
    fn stick_plot(&self, ui: &Ui, rect: Rect, name: &str, at: (u8, u8)) {
        let pal = self.pal;
        let p = ui.painter();
        let (o, r) = (pos2(rect.center().x, rect.top() + 76.0), 74.0);
        p.circle_filled(o, r, c(pal.sec_box));
        let grid = Stroke::new(1.0_f32, c(pal.track));
        p.line_segment([o - vec2(r, 0.0), o + vec2(r, 0.0)], grid);
        p.line_segment([o - vec2(0.0, r), o + vec2(0.0, r)], grid);
        p.circle_filled(o, r * self.cfg.deadzone as f32 / 100.0, mix(c(pal.sec_box), c(pal.ink), 0.3));
        let d = (vec2(at.0 as f32, at.1 as f32) - Vec2::splat(127.5)) / 127.5;
        // Диагональ у некоторых стиков выходит за круг: точку оставляем на краю.
        let d = d / d.length().max(1.0);
        p.circle_filled(o + d * r, 7.0, c(pal.pri));
        let far = (drift::reach(at) * 100.0).round();
        p.text(pos2(o.x, rect.top() + 164.0), Align2::CENTER_CENTER, name, bold(14.5), c(pal.ink));
        let text = trf("от середины {}%", &[&far]);
        p.text(pos2(o.x, rect.top() + 184.0), Align2::CENTER_CENTER, text, plain(13.8), c(pal.dim));
    }

    fn drift(&mut self, ui: &mut Ui, card: Rect, s: stickmorph::ds4::PadState) {
        let pal = self.pal;
        if let Some(t) = self.check.started {
            self.check.points[0].push((s.lx, s.ly));
            self.check.points[1].push((s.rx, s.ry));
            if t.elapsed() >= MEASURE {
                self.check.started = None;
                self.check.result = Some(std::mem::take(&mut self.check.points).map(|p| drift::measure(&p)));
            }
        }
        let ink = c(pal.on_sec_box);
        ui.painter().rect_filled(card, 20.0, c(pal.sec_box));
        ui.painter().text(card.min + vec2(18.0, 24.0), Align2::LEFT_CENTER, tr("Дрейф стиков"), bold(15.0), ink);
        let busy = self.check.started.is_some();
        let mut fix = None;
        let text = match self.check.result {
            _ if busy => tr("Не трогайте стики, замеряю…").to_string(),
            None => tr("Отпустите оба стика и нажмите «Замерить». Покажу, уходят ли они от середины сами.").into(),
            Some([Some(a), Some(b)]) => {
                let (worst, show) = (a.max(b), |v: f32| v.ceil());
                let verdict = if worst <= self.cfg.deadzone as f32 {
                    tr("Мёртвая зона это скрывает, всё в порядке.")
                } else {
                    fix = Some(drift::advice(worst));
                    if worst > 30.0 {
                        tr("Слишком много, стик пора чинить. Большая мёртвая зона поможет лишь отчасти.")
                    } else {
                        tr("Увеличьте мёртвую зону, и в игре этого не будет.")
                    }
                };
                format!("{}\n{verdict}", trf("Левый уходит на {}%, правый на {}%.", &[&show(a), &show(b)]))
            }
            Some(_) => tr("Стик сдвинулся во время замера. Отпустите оба и попробуйте ещё раз.").into(),
        };
        let g = ui.painter().layout(text, plain(14.0), ink, card.width() - 36.0);
        ui.painter().galley(card.min + vec2(18.0, 42.0), g, ink);

        let row = Rect::from_min_max(pos2(card.left() + 14.0, card.bottom() - 52.0), card.max - vec2(14.0, 12.0));
        if let Some(t) = self.check.started {
            let bar = Rect::from_center_size(row.center(), vec2(row.width() - 8.0, 8.0));
            ui.painter().rect_filled(bar, 4.0, c(pal.track));
            let k = t.elapsed().as_secs_f32() / MEASURE.as_secs_f32();
            let done = bar.with_max_x(bar.left() + bar.width() * k.min(1.0));
            ui.painter().with_clip_rect(done).rect_filled(bar, 4.0, c(pal.pri));
            return;
        }
        let again = if self.check.result.is_some() { tr("Ещё раз") } else { tr("Замерить") };
        let wide = |s: &str| ui.painter().layout_no_wrap(s.into(), bold(14.5), ink).size().x + 36.0;
        let a = row.with_max_x(row.left() + wide(again));
        let (fill, on) = if fix.is_some() { (pal.card, pal.ink) } else { (pal.pri, pal.on_pri) };
        if w::pill(ui, &mut self.motion, a, again, c(fill), c(on), 20.0, 20.0).clicked() {
            (self.check.started, self.check.result) = (Some(Instant::now()), None);
        }
        if let Some(v) = fix {
            let label = trf("Поставить {}%", &[&v]);
            let b = row.with_min_x(a.right() + 8.0).with_max_x(a.right() + 8.0 + wide(&label));
            if w::pill(ui, &mut self.motion, b, &label, c(pal.pri), c(pal.on_pri), 20.0, 20.0).clicked() {
                self.cfg.deadzone = v;
            }
        }
    }
}
