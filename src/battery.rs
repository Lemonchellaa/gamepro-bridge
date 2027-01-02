//! Спокойный показ заряда. Геймпад сообщает его делениями по 10 %, и на границе
//! двух делений значение скачет туда и обратно по нескольку раз.

use std::time::{Duration, Instant};

const STEP: u8 = 10;
/// После такого перерыва прежний заряд уже ничего не значит.
const FORGET: Duration = Duration::from_secs(60);

#[derive(Debug, Default)]
pub struct Battery {
    shown: Option<u8>,
    /// Новое значение и с какого времени оно держится без перерыва.
    waiting: Option<(u8, Instant)>,
    seen: Option<Instant>,
}

impl Battery {
    /// Принимает отсчёт геймпада и возвращает заряд для показа.
    pub fn steady(&mut self, raw: u8, charging: bool, now: Instant) -> u8 {
        if self.seen.is_none_or(|t| now.duration_since(t) > FORGET) {
            (self.shown, self.waiting) = (None, None);
        }
        self.seen = Some(now);
        let shown = *self.shown.get_or_insert(raw);
        if raw == shown {
            self.waiting = None;
            return shown;
        }
        let since = match self.waiting {
            Some((v, t)) if v == raw => t,
            _ => {
                self.waiting = Some((raw, now));
                now
            }
        };
        let hold = match (charging, raw > shown) {
            (true, true) => 5,
            (true, false) => 60,
            (false, false) => 20,
            // Без зарядки заряд не растёт. Большая разница значит, что ошиблись раньше.
            (false, true) if raw - shown > STEP => 60,
            (false, true) => return shown,
        };
        if now.duration_since(since) < Duration::from_secs(hold) {
            return shown;
        }
        (self.shown, self.waiting) = (Some(raw), None);
        raw
    }
}

/// Решает, когда предупредить о разрядке: один раз на 15 % и ещё раз на 5 %.
#[derive(Debug, Default)]
pub struct Alarm {
    /// Ступень, о которой человек уже знает.
    known: Option<u8>,
}

impl Alarm {
    pub fn due(&mut self, shown: u8, charging: bool) -> bool {
        let step = match shown {
            0..=5 => 0,
            6..=15 => 1,
            _ => 2,
        };
        // Заряд при подключении уже показало уведомление о нём.
        let fell = self.known.is_some_and(|k| step < k);
        self.known = Some(step);
        fell && !charging
    }
}

/// Заряд для журнала: прямо из отчёта геймпада, без сглаживания.
pub fn note(raw: Option<(u8, bool)>) -> String {
    match raw {
        Some((percent, true)) => format!("заряд {percent} %, заряжается"),
        Some((percent, false)) => format!("заряд {percent} %"),
        None => "заряд неизвестен".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_tells_charge_and_cable() {
        assert_eq!(note(Some((45, false))), "заряд 45 %");
        assert_eq!(note(Some((100, true))), "заряд 100 %, заряжается");
        assert_eq!(note(None), "заряд неизвестен");
    }

    #[test]
    fn alarm_rings_once_per_step() {
        let mut a = Alarm::default();
        let mut ring = |all: &[u8], charging| all.iter().filter(|v| a.due(**v, charging)).count();
        assert_eq!(ring(&[35, 25, 25], false), 0);
        assert_eq!(ring(&[15, 15, 15], false), 1);
        assert_eq!(ring(&[5, 5], false), 1);
        // На зарядке молчит, после неё предупреждает заново.
        assert_eq!(ring(&[5, 15, 25, 15], true), 0);
        assert_eq!(ring(&[25, 15], false), 1);
        // Подключили уже разряженным: о заряде сказало уведомление о подключении.
        assert!(!Alarm::default().due(5, false));
    }

    /// По отсчёту в секунду; возвращает всё, что было показано, без повторов подряд.
    fn run(b: &mut Battery, t: &mut Instant, raw: impl IntoIterator<Item = u8>, charging: bool) -> Vec<u8> {
        let mut out: Vec<u8> = raw
            .into_iter()
            .map(|v| {
                *t += Duration::from_secs(1);
                b.steady(v, charging, *t)
            })
            .collect();
        out.dedup();
        out
    }

    #[test]
    fn border_flicker_is_hidden() {
        let (mut b, mut t) = (Battery::default(), Instant::now());
        let flicker = (0..600).map(|i| if i % 7 == 3 { 55 } else { 45 });
        assert_eq!(run(&mut b, &mut t, flicker, false), [45]);
        // Даже долгий подъём на одно деление без зарядки не показывается.
        assert_eq!(run(&mut b, &mut t, [55; 300], false), [45]);
    }

    #[test]
    fn real_drain_goes_down_once() {
        let (mut b, mut t) = (Battery::default(), Instant::now());
        let drain = [55; 30].into_iter().chain((0..40).map(|i| if i % 4 == 0 { 55 } else { 45 })).chain([45; 30]);
        assert_eq!(run(&mut b, &mut t, drain, false), [55, 45]);
    }

    #[test]
    fn charging_goes_up_soon() {
        let (mut b, mut t) = (Battery::default(), Instant::now());
        run(&mut b, &mut t, [45; 5], false);
        assert_eq!(run(&mut b, &mut t, [55; 10], true), [45, 55]);
        assert_eq!(run(&mut b, &mut t, [45; 30], true), [55]);
    }

    #[test]
    fn wrong_start_is_corrected_and_long_break_forgets() {
        let (mut b, mut t) = (Battery::default(), Instant::now());
        assert_eq!(run(&mut b, &mut t, [5].into_iter().chain([75; 70]), false), [5, 75]);
        t += Duration::from_secs(30);
        assert_eq!(run(&mut b, &mut t, [85], false), [75]);
        t += Duration::from_secs(90);
        assert_eq!(run(&mut b, &mut t, [85], false), [85]);
    }
}
