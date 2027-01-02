//! Проверка дрейфа: насколько отпущенный стик уходит от середины.

/// Если за время проверки стик сдвинулся сильнее, его трогали. Доли полного хода.
const TOUCHED: f32 = 0.12;
/// Запас сверху: дрейф немного меняется от раза к разу.
const SPARE: u8 = 3;

/// Отклонение отпущенного стика в процентах хода; `None` — стик трогали или данных мало.
pub fn measure(points: &[(u8, u8)]) -> Option<f32> {
    let span = |v: fn(&(u8, u8)) -> u8| {
        let all = points.iter().map(v);
        Some((all.clone().max()? - all.min()?) as f32 / 127.5)
    };
    if points.len() < 20 || span(|p| p.0)? > TOUCHED || span(|p| p.1)? > TOUCHED {
        return None;
    }
    points.iter().map(|&p| reach(p) * 100.0).reduce(f32::max)
}

/// Отклонение от середины, 0–1. Между 127 и 128 середины нет, обе точки считаются ею.
pub fn reach((x, y): (u8, u8)) -> f32 {
    let off = |v: u8| ((v as f32 - 127.5).abs() - 0.5) / 127.0;
    off(x).hypot(off(y)).min(1.0)
}

/// Какая мёртвая зона скроет такой дрейф.
pub fn advice(drift: f32) -> u8 {
    (drift.ceil() as u8).saturating_add(SPARE).clamp(5, 30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_stick_has_no_drift() {
        let points: Vec<_> = (0..60).map(|i| (127 + i % 2, 128)).collect();
        assert_eq!(measure(&points), Some(0.0));
        assert_eq!(advice(0.0), 5);
    }

    #[test]
    fn worn_stick_is_measured() {
        let points: Vec<_> = (0..60).map(|i| (140 + i % 3, 128)).collect();
        let d = measure(&points).unwrap();
        assert!((10.0..12.0).contains(&d), "{d}");
        assert_eq!(advice(d), 15);
        assert_eq!(advice(90.0), 30);
    }

    #[test]
    fn moved_stick_is_not_drift() {
        let points: Vec<_> = (0..60).map(|i| (128 + i, 128)).collect();
        assert_eq!(measure(&points), None);
        assert_eq!(measure(&[(128, 128); 5]), None);
        assert_eq!(measure(&[]), None);
    }
}
