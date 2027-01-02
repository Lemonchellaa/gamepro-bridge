//! Разделы «Стики и курки» и «Гироскоп».

use super::*;
use stickmorph::config::{bend, Hold};

impl App {
    pub(super) fn sticks(&mut self, ui: &mut Ui, r: Rect, st: &Status) {
        let s = st.state;
        let reach = |x: u8, y: u8| {
            let d = (vec2(x as f32, y as f32) - Vec2::splat(127.5)) / 127.5;
            st.link.map(|_| d.length().min(1.0))
        };
        for (i, name, at) in [(0, tr("Левый стик"), reach(s.lx, s.ly)), (1, tr("Правый стик"), reach(s.rx, s.ry))]
        {
            let curve = if i == 0 { self.cfg.curve_left } else { self.cfg.curve_right };
            let shown = match curve {
                0 => tr("обычный").to_string(),
                v if v > 0 => trf("точнее на {}%", &[&v]),
                v => trf("резче на {}%", &[&-v]),
            };
            let mut v = (curve as i32 + 100) as u32;
            self.named(ui, half(r, i, 70.0, 70.0), name, &shown, &mut v, 0, 200, 0.0);
            // Середину легко поймать мышью.
            let new = if v.abs_diff(100) <= 3 && v.abs_diff(100) != 0 && ui.input(|i| i.pointer.any_down()) {
                0
            } else {
                v as i32 - 100
            };
            *(if i == 0 { &mut self.cfg.curve_left } else { &mut self.cfg.curve_right }) = new as i8;
            self.graph(ui, half(r, i, 152.0, 170.0), new as i8, at);
        }

        let row = Rect::from_min_size(r.min + vec2(0.0, 340.0), vec2(r.width(), 70.0));
        let mut v = self.cfg.deadzone as u32;
        self.slider(ui, row, tr("Мёртвая зона"), &mut v, 0, 30);
        self.cfg.deadzone = v as u8;

        let mut v = self.cfg.trigger_start as u32;
        self.slider(ui, half(r, 0, 426.0, 70.0), tr("Курок начинает с"), &mut v, 0, 50);
        self.cfg.trigger_start = v as u8;
        let low = (self.cfg.trigger_start + Config::TRIGGER_GAP) as u32;
        let mut v = self.cfg.trigger_full as u32;
        self.slider(ui, half(r, 1, 426.0, 70.0), tr("Курок нажат полностью на"), &mut v, 20, 100);
        self.cfg.trigger_full = v.max(low) as u8;
        let text = tr("Если стик сам уводит в сторону, увеличьте мёртвую зону. Замер: «Геймпад», вкладка «Проверка».");
        let at = r.min + vec2(0.0, 514.0);
        ui.painter().text(at, Align2::LEFT_CENTER, text, plain(13.8), c(self.pal.dim));
    }

    /// Кривая: по горизонтали отклонение стика, по вертикали то, что увидит игра.
    fn graph(&self, ui: &Ui, card: Rect, curve: i8, at: Option<f32>) {
        let pal = self.pal;
        let p = ui.painter();
        p.rect_filled(card, 20.0, c(pal.sec_box));
        let area = card.shrink2(vec2(22.0, 18.0));
        let spot = |x: f32, y: f32| pos2(area.left() + area.width() * x, area.bottom() - area.height() * y);
        let thin = Stroke::new(1.0_f32, c(pal.track));
        for k in [0.0, 0.5, 1.0] {
            p.line_segment([spot(0.0, k), spot(1.0, k)], thin);
            p.line_segment([spot(k, 0.0), spot(k, 1.0)], thin);
        }
        let out = |x: f32| bend(x, self.cfg.deadzone, curve);
        let line = (0..=100).map(|i| i as f32 / 100.0).map(|x| spot(x, out(x))).collect();
        p.add(Shape::line(line, Stroke::new(3.0_f32, c(pal.pri))));
        if let Some(x) = at {
            p.circle_filled(spot(x, out(x)), 7.0, c(pal.ter));
        }
    }

    pub(super) fn gyro(&mut self, ui: &mut Ui, r: Rect, st: &Status) {
        let pal = self.pal;
        let m = &mut self.motion;
        let (mouse, flip) = (&mut self.cfg.gyro_mouse, &mut self.cfg.gyro_flip);
        let about = tr("Поворот геймпада двигает курсор");
        w::tile(ui, m, &pal, half(r, 0, 74.0, 64.0), Icon::Gyro, tr("Мышь"), about, mouse);
        let about = tr("Вверх и вниз наоборот");
        w::tile(ui, m, &pal, half(r, 1, 74.0, 64.0), Icon::Flip, tr("Перевернуть"), about, flip);

        let row = |y: f32, h: f32| Rect::from_min_size(r.min + vec2(0.0, y), vec2(r.width(), h));
        self.label(ui, row(160.0, 20.0).left_center(), tr("Работает, пока держу"));
        let now = Hold::ALL.iter().position(|h| *h == self.cfg.gyro_hold).unwrap_or(0);
        if let Some(i) = self.choice(ui, row(188.0, 40.0), "hold", &Hold::ALL.map(Hold::label), now) {
            self.cfg.gyro_hold = Hold::ALL[i];
        }
        let (min, max) = (*Config::TOUCH_SPEED.start() as u32, *Config::TOUCH_SPEED.end() as u32);
        let mut v = self.cfg.gyro_speed as u32;
        self.slider(ui, row(250.0, 70.0), tr("Скорость курсора"), &mut v, min, max);
        self.cfg.gyro_speed = v as u16;

        let rows = [
            (tr("Повернуть влево, вправо"), tr("курсор идёт в ту же сторону")),
            (tr("Наклонить от себя, на себя"), tr("курсор идёт вниз и вверх")),
            (tr("Курсор ползёт сам"), tr("положите геймпад на стол на пару секунд")),
        ];
        self.help(ui, row(342.0, 122.0), tr("Как пользоваться"), &rows);
        let text = if st.link.is_some() && st.state.battery.is_some() && st.state.gyro.is_none() {
            tr("Этот геймпад не присылает данные гироскопа.")
        } else {
            tr("В игре это помогает целиться, если она понимает мышь и геймпад одновременно.")
        };
        ui.painter().text(row(478.0, 20.0).left_center(), Align2::LEFT_CENTER, text, plain(14.0), c(pal.dim));
    }
}
