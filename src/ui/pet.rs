//! Питомец Стик под плитками настроек: спит вместе с геймпадом и радуется, когда играют.

use super::*;
use std::f32::consts::{PI, TAU};
use stickmorph::ds4::PadState;
use stickmorph::idle::Idle;
use stickmorph::shapes::Kind;

/// Геймпад лежит столько — питомец засыпает.
const NAP: Duration = Duration::from_secs(60);
/// Столько радуется после последнего нажатия: между нажатиями настроение не прыгает.
const FUN: Duration = Duration::from_millis(2500);
/// Столько мурчит после поглаживания.
const PURR: Duration = Duration::from_millis(2200);
const WEAK: u8 = 15;
/// Моргает раз в столько секунд.
const BLINK: f32 = 4.3;
/// Мягкая пружина для тела: желе, а не кнопка.
const JELLY: Kind = SLOW;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    Away,
    Nap,
    Calm,
    Play,
    Shake,
    Tired,
    Snack,
    Love,
}

/// Что сейчас происходит вокруг питомца.
#[derive(Clone, Copy, Debug, Default)]
struct Around {
    stroked: bool,
    connected: bool,
    shaking: bool,
    playing: bool,
    charging: bool,
    weak: bool,
    resting: bool,
}

impl Mood {
    fn of(a: Around) -> Self {
        match a {
            Around { stroked: true, .. } => Mood::Love,
            Around { connected: false, .. } => Mood::Away,
            Around { shaking: true, .. } => Mood::Shake,
            Around { playing: true, .. } => Mood::Play,
            Around { charging: true, .. } => Mood::Snack,
            Around { weak: true, .. } => Mood::Tired,
            Around { resting: true, .. } => Mood::Nap,
            _ => Mood::Calm,
        }
    }

    fn asleep(self) -> bool {
        matches!(self, Mood::Away | Mood::Nap)
    }

    fn text(self) -> &'static str {
        match self {
            Mood::Away => tr("Спит. Нажмите PS, и он проснётся"),
            Mood::Nap => tr("Задремал, пока геймпад лежит"),
            Mood::Calm => tr("Ждёт, когда начнём играть"),
            Mood::Play => tr("Ура, играем!"),
            Mood::Shake => tr("Ого, вот это трясёт!"),
            Mood::Tired => tr("Совсем без сил, поставьте геймпад на зарядку"),
            Mood::Snack => tr("Подкрепляется, пока геймпад заряжается"),
            Mood::Love => tr("Мур! Ему нравится"),
        }
    }

    fn body(self) -> Radii {
        match self {
            Mood::Away | Mood::Nap => rounded(N, 92.0, 62.0, 31.0),
            Mood::Calm => cookie(N, 8, 38.0, 0.035),
            Mood::Play => cookie(N, 5, 38.0, 0.075),
            Mood::Shake => cookie(N, 12, 38.0, 0.06),
            Mood::Tired => rounded(N, 84.0, 66.0, 28.0),
            Mood::Snack => cookie(N, 4, 38.0, 0.07),
            Mood::Love => cookie(N, 6, 38.0, 0.07),
        }
    }
}

pub struct Pet {
    idle: Idle,
    mood: Mood,
    /// Форма, из которой тело перетекает в нынешнюю, и ход превращения.
    from: Radii,
    to: Radii,
    turn: Spring,
    played: Option<Instant>,
    stroked: Option<Instant>,
}

impl Default for Pet {
    fn default() -> Self {
        let body = Mood::Away.body();
        let (from, to) = (body.clone(), body);
        let idle = Idle::new(Instant::now());
        Self { idle, mood: Mood::Away, from, to, turn: Spring::at(1.0), played: None, stroked: None }
    }
}

/// Через сколько нужен следующий кадр: спит питомец медленно, чаще рисуем только прыжки и моргание.
fn pause(mood: Mood, time: f32) -> Duration {
    let beat = time % BLINK;
    match mood {
        Mood::Away | Mood::Nap => Duration::from_millis(80),
        Mood::Calm if beat > 0.6 => Duration::from_secs_f32((BLINK - beat).clamp(0.01, 0.066)),
        _ => Duration::from_millis(33),
    }
}

fn within(t: Option<Instant>, long: Duration) -> bool {
    t.is_some_and(|t| t.elapsed() < long)
}

/// Отклонение стика, −1–1 по каждой оси; дрожание в покое не считается.
fn lean(x: u8, y: u8) -> Vec2 {
    let d = (vec2(x as f32, y as f32) - Vec2::splat(127.5)) / 127.5;
    if d.length() < 0.15 {
        Vec2::ZERO
    } else {
        d / d.length().max(1.0)
    }
}

impl Pet {
    fn look_around(&mut self, st: &Status) {
        let s: PadState = st.state;
        let rest = self.idle.step(&s, Instant::now());
        let busy = Btn::ALL.iter().any(|b| s.value(*b) > 64) || lean(s.lx, s.ly) != Vec2::ZERO;
        if busy || lean(s.rx, s.ry) != Vec2::ZERO {
            self.played = Some(Instant::now());
        }
        let mood = Mood::of(Around {
            stroked: within(self.stroked, PURR),
            connected: st.link.is_some(),
            shaking: st.motors != (0, 0),
            playing: within(self.played, FUN),
            charging: s.charging,
            weak: s.battery.is_some_and(|b| b <= WEAK),
            resting: rest > NAP,
        });
        if mood != self.mood {
            self.from = w::morph(&self.from, &self.to, self.turn.x, 1.0).collect();
            (self.mood, self.to, self.turn) = (mood, mood.body(), Spring::at(0.0));
        }
    }
}

impl App {
    pub(super) fn pet(&mut self, ui: &mut Ui, card: Rect, st: &Status) {
        let pal = self.pal;
        self.pet.look_around(st);
        let mood = self.pet.mood;
        ui.painter().rect_filled(card, 28.0, self.card());
        let m = &mut self.motion;
        let alive = m.enabled;
        if alive {
            m.moving |= self.pet.turn.step(1.0, JELLY, m.dt);
        } else {
            self.pet.turn = Spring::at(1.0);
        }
        // Пока окно впереди, питомец живой; за спиной у других окон он замирает и процессор не тратит.
        let seen = ui.input(|i| i.focused) || cfg!(feature = "demo");
        if self.shared.unseen.load(Relaxed) {
            // Кадр попросит `watch`, когда окно снова покажется.
        } else if alive && seen {
            repaint_after(ui.ctx(), pause(mood, ui.input(|i| i.time) as f32));
        } else {
            repaint_after(ui.ctx(), Duration::from_secs(5));
        }
        let time = if alive { ui.input(|i| i.time) as f32 } else { 0.0 };
        let wave = |speed: f32| (time * speed).sin();

        let home = pos2(card.left() + 78.0, card.bottom() - 54.0);
        let zone = Rect::from_center_size(home, vec2(104.0, 92.0));
        let label = format!("{}: {}", tr("Стик"), mood.text());
        let r = w::hit(ui, zone, "pet", w::info(&label), 40.0).on_hover_text(tr("Погладить"));
        if r.clicked() {
            self.pet.stroked = Some(Instant::now());
        }

        // Движение тела: дыхание, прыжки, дрожь.
        let m = &mut self.motion;
        let press = m.on("pet press", r.is_pointer_button_down_on(), FAST);
        let hop = m.on("pet hop", mood == Mood::Play, SLOW).max(0.0);
        let breath = if mood.asleep() { 0.035 * wave(1.7) } else { 0.018 * wave(3.0) };
        let jump = (time * 7.0).sin().abs() * hop;
        let squash = vec2(1.0 - breath + 0.12 * press - 0.05 * jump, 1.0 + breath - 0.16 * press + 0.06 * jump);
        let shake = if mood == Mood::Shake { vec2(wave(61.0), wave(47.0)) * 2.2 } else { Vec2::ZERO };
        let down = m.on("pet low", mood.asleep() || mood == Mood::Tired, SLOW);
        let o = home + shake + vec2(0.0, 7.0 * down - 9.0 * jump + 5.0 * press);
        // Пружина держит размах, а не само качание: иначе она никогда не остановится и кадры пойдут без паузы.
        let tilt = 0.14 * m.on("pet sway", mood == Mood::Love, SLOW) * wave(6.0) + 0.07 * hop * wave(7.0);

        // Тень остаётся на земле и сжимается, когда он подпрыгнул.
        let p = ui.painter().with_clip_rect(card);
        let ground = pos2(home.x, card.bottom() - 12.0);
        let shadow = vec2(34.0 + 8.0 * down - 8.0 * jump, 4.5);
        p.add(Shape::ellipse_filled(ground, shadow, Color32::from_black_alpha(46)));

        let tone = |m: &mut Motion, which: &str, on: bool| m.on(("pet tone", which), on, COLOR);
        let mut skin = c(pal.pri);
        let mut ink = c(pal.on_pri);
        for (which, on, fill, over) in [
            ("sleep", mood.asleep(), pal.sec_box, pal.on_sec_box),
            ("weak", mood == Mood::Tired, pal.err_box, pal.on_err_box),
            ("love", mood == Mood::Love, pal.ter, pal.on_ter),
        ] {
            let k = tone(m, which, on);
            (skin, ink) = (mix(skin, c(fill), k), mix(ink, c(over), k));
        }

        // Стик на макушке: наклоняется вместе с левым стиком, во сне свисает.
        let s = st.state;
        let stick = if st.link.is_some() { lean(s.lx, s.ly) } else { Vec2::ZERO };
        let droop = m.on("pet droop", mood.asleep(), SLOW);
        let (dx, dy) = (m.to("pet stick x", stick.x, FAST), m.to("pet stick y", stick.y, FAST));
        let root = o + vec2(0.0, -28.0 * squash.y + 8.0 * down);
        let tip = root + vec2(13.0 * dx + 19.0 * droop + 2.0 * wave(2.3), -25.0 + 5.0 * dy + 12.0 * droop);
        p.line_segment([root, tip], Stroke::new(5.0_f32, c(pal.stick)));
        p.circle_filled(tip, 9.0, c(pal.stick));
        p.circle_filled(tip, 6.0, c(pal.cap));

        let radii = w::morph(&self.pet.from, &self.pet.to, self.pet.turn.x, 1.0);
        // Форма медленно крутится сама, лицо остаётся прямо.
        let spin = match mood {
            Mood::Calm | Mood::Snack | Mood::Love => time * 0.35 % TAU,
            Mood::Play => time * 1.1 % TAU,
            _ => 0.0,
        };
        w::blob_in(&p, o, radii, spin * self.pet.turn.x.clamp(0.0, 1.0), squash, skin);

        // Смотрит туда, куда ведут стики, а без них — на курсор.
        let right = if st.link.is_some() { lean(s.rx, s.ry) } else { Vec2::ZERO };
        let pointer = ui.input(|i| i.pointer.hover_pos()).map_or(Vec2::ZERO, |q| {
            let d = q - o;
            d / d.length().max(60.0)
        });
        let eyes = [right, stick, pointer].into_iter().find(|d| *d != Vec2::ZERO).unwrap_or(Vec2::ZERO);
        let eyes = if mood.asleep() { Vec2::ZERO } else { eyes };
        let look = vec2(m.to("pet look x", eyes.x, SLOW), m.to("pet look y", eyes.y, SLOW));
        face(&p, o + look * vec2(7.0, 5.0), mood, ink, tilt, time);
        extras(&p, o, mood, &pal, time, alive);

        let left = card.left() + 148.0;
        let g = ui.painter().layout(mood.text().into(), plain(14.0), c(pal.dim), card.right() - left - 18.0);
        let top = card.center().y - (g.size().y + 26.0) / 2.0;
        ui.painter().text(pos2(left, top + 10.0), Align2::LEFT_CENTER, tr("Стик"), wide(19.0), c(pal.ink));
        ui.painter().galley(pos2(left, top + 26.0), g, c(pal.dim));
    }
}

fn curve(p: &Painter, points: impl Iterator<Item = Pos2>, width: f32, ink: Color32) {
    let v: Vec<Pos2> = points.collect();
    for end in [v[0], v[v.len() - 1]] {
        p.circle_filled(end, width / 2.0, ink);
    }
    p.add(Shape::line(v, Stroke::new(width, ink)));
}

/// Глаза и рот; `tilt` наклоняет всё лицо.
fn face(p: &Painter, o: Pos2, mood: Mood, ink: Color32, tilt: f32, time: f32) {
    let rot = emath::Rot2::from_angle(tilt);
    let at = |x: f32, y: f32| o + rot * vec2(x, y);
    // Дуга: `up` больше нуля — выпуклая вверх.
    let arc = |x: f32, y: f32, half: f32, up: f32| {
        (0..=12).map(move |i| {
            let t = i as f32 / 6.0 - 1.0;
            at(x + half * t, y - up * (1.0 - t * t))
        })
    };
    // Моргает раз в несколько секунд, иногда дважды.
    let beat = time % BLINK;
    let blink = [0.0, 0.32].iter().map(|t| ((beat - t - 0.09).abs() / 0.09).min(1.0)).fold(1.0, f32::min);
    let blink = if time == 0.0 { 1.0 } else { blink };
    for x in [-14.0, 14.0] {
        match mood {
            Mood::Away | Mood::Nap => curve(p, arc(x, 0.0, 6.0, -3.5), 2.8, ink),
            Mood::Play | Mood::Love => curve(p, arc(x, -2.0, 6.0, 6.5), 3.2, ink),
            Mood::Shake => {
                p.circle_stroke(at(x, -4.0), 6.5, Stroke::new(2.6_f32, ink));
                p.circle_filled(at(x, -4.0), 2.2, ink);
            }
            Mood::Tired => {
                // Веки опущены к вискам: грустный, а не сердитый.
                let out = x.signum();
                curve(p, [at(x - 6.0 * out, -7.5), at(x + 6.0 * out, -3.5)].into_iter(), 2.8, ink);
                p.add(Shape::ellipse_filled(at(x, -0.5), vec2(3.4, 3.6), ink));
            }
            Mood::Calm | Mood::Snack => {
                p.add(Shape::ellipse_filled(at(x, -4.0), vec2(4.2, (6.6 * blink).max(1.3)), ink));
            }
        }
    }
    match mood {
        Mood::Away | Mood::Nap => {
            p.add(Shape::ellipse_filled(at(0.0, 10.0), Vec2::splat(2.6 + 0.9 * (time * 1.7).sin()), ink));
        }
        Mood::Play => {
            // Открытый рот: полукруг.
            let mouth = (0..=14).map(|i| {
                let a = PI * i as f32 / 14.0;
                at(8.5 * a.cos(), 6.0 + 9.0 * a.sin())
            });
            p.add(Shape::convex_polygon(mouth.collect(), ink, Stroke::NONE));
        }
        Mood::Shake => {
            p.add(Shape::ellipse_filled(at(0.0, 11.0), vec2(4.0, 5.0), ink));
        }
        Mood::Tired => curve(p, arc(0.0, 13.0, 6.0, 3.5), 2.6, ink),
        Mood::Snack => {
            let chew = 2.0 + 3.0 * (time * 9.0).sin().abs();
            p.add(Shape::ellipse_filled(at(0.0, 9.0), vec2(5.5, chew), ink));
        }
        Mood::Calm | Mood::Love => curve(p, arc(0.0, 7.0, 6.5, -4.5), 2.8, ink),
    }
}

/// То, что летает вокруг: буквы сна, сердечки, искры, молнии.
fn extras(p: &Painter, o: Pos2, mood: Mood, pal: &Palette, time: f32, alive: bool) {
    let count = match mood {
        Mood::Away | Mood::Nap | Mood::Love => 3,
        Mood::Play => 4,
        Mood::Snack => 2,
        _ => 0,
    };
    for i in 0..count {
        let part = i as f32 / count as f32;
        // Каждый поднимается и тает по кругу.
        let speed = if mood.asleep() { 0.28 } else { 0.7 };
        let t = if alive { (time * speed + part).fract() } else { 0.25 + part * 0.5 };
        let show = (t * 5.0).min(1.0) * ((1.0 - t) * 2.5).min(1.0);
        let sway = (time * 2.0 + part * TAU).sin() * 3.0;
        match mood {
            Mood::Away | Mood::Nap => {
                let at = o + vec2(34.0 + 22.0 * t + sway * 0.5, -22.0 - 40.0 * t);
                let ink = c(pal.dim).gamma_multiply(show);
                p.text(at, Align2::CENTER_CENTER, "z", bold(11.0 + 7.0 * t), ink);
            }
            Mood::Love => {
                let side = [-36.0, 38.0, 8.0][i];
                heart(p, o + vec2(side + sway, -20.0 - 38.0 * t), 7.0 + 3.0 * t, c(pal.ter).gamma_multiply(show));
            }
            Mood::Snack => {
                let at = o + vec2([-46.0, 46.0][i] + sway, 6.0 - 34.0 * t);
                let bolt = [(1.5, -7.0), (-4.0, 1.0), (0.0, 1.0), (-1.5, 7.0), (4.0, -1.5), (0.0, -1.5), (1.5, -7.0)];
                let line = bolt.iter().map(|(x, y)| at + vec2(*x, *y));
                curve(p, line, 1.8, c(pal.ter).gamma_multiply(show));
            }
            _ => {
                let a = part * TAU + time * 0.6;
                let at = o + vec2(a.cos(), a.sin() * 0.8) * (44.0 + 8.0 * t);
                let star = cookie(N, 4, 3.5 * show + 0.5, 0.45);
                w::blob(p, at, star.into_iter(), a, c(pal.ter).gamma_multiply(show));
            }
        }
    }
}

/// Сердечко: две макушки и остриё.
fn heart(p: &Painter, o: Pos2, size: f32, fill: Color32) {
    let k = size / 16.0;
    let mut m = Mesh::default();
    m.colored_vertex(o, fill);
    for i in 0..48 {
        let t = i as f32 / 48.0 * TAU;
        let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
        m.colored_vertex(o + vec2(16.0 * t.sin().powi(3), -y) * k, fill);
        m.add_triangle(0, 1 + i, 1 + (i + 1) % 48);
    }
    p.add(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mood_follows_what_matters_most() {
        let on = Around { connected: true, ..Default::default() };
        assert_eq!(Mood::of(Around::default()), Mood::Away);
        assert_eq!(Mood::of(on), Mood::Calm);
        assert_eq!(Mood::of(Around { resting: true, ..on }), Mood::Nap);
        // Почти пустой геймпад беспокоит, но не посреди игры и не на зарядке.
        let weak = Around { weak: true, ..on };
        assert_eq!(Mood::of(weak), Mood::Tired);
        assert_eq!(Mood::of(Around { charging: true, ..weak }), Mood::Snack);
        assert_eq!(Mood::of(Around { playing: true, ..weak }), Mood::Play);
        assert_eq!(Mood::of(Around { playing: true, shaking: true, ..on }), Mood::Shake);
        // Погладить можно и спящего.
        assert_eq!(Mood::of(Around { stroked: true, ..Default::default() }), Mood::Love);
    }

    #[test]
    fn frames_come_only_as_often_as_needed() {
        let ms = |mood, time| pause(mood, time).as_millis();
        assert_eq!((ms(Mood::Nap, 1.0), ms(Mood::Calm, 2.0), ms(Mood::Play, 2.0)), (80, 66, 33));
        // Моргание не пропускаем: кадр приходится на его начало.
        assert!(ms(Mood::Calm, BLINK - 0.02) <= 20 && ms(Mood::Calm, 0.1) == 33);
    }

    #[test]
    fn worn_stick_does_not_keep_it_awake() {
        assert_eq!(lean(133, 122), Vec2::ZERO);
        assert!((lean(255, 255).length() - 1.0).abs() < 0.01);
    }

    #[test]
    fn bodies_can_flow_into_each_other() {
        for m in [Mood::Away, Mood::Calm, Mood::Play, Mood::Shake, Mood::Tired, Mood::Snack, Mood::Love] {
            assert!(m.body().len() == N && m.body().iter().all(|r| *r > 25.0 && *r < 50.0), "{m:?}");
        }
    }
}
