//! Протокол DualSense: разбор входных отчётов и сборка выходных. Раскладка отчётов — как в драйвере Linux.

use crate::ds4::{axes, crc32, finger, Btn, Link, Output, PadState};

/// Обязательная метка отчёта Bluetooth, смысл неизвестен.
const TAG: u8 = 0x10;

pub fn parse_input(link: Link, r: &[u8]) -> Option<PadState> {
    let d = match (link, *r.first()?) {
        (Link::Usb, 0x01) => r.get(1..)?,
        (Link::Bluetooth, 0x31) => r.get(2..)?,
        // До запроса калибровки геймпад шлёт краткий отчёт, такой же, как у DualShock 4.
        (Link::Bluetooth, 0x01) => return crate::ds4::parse_input(link, r),
        _ => return None,
    };
    if d.len() < 53 {
        return None;
    }
    let mut s = PadState { lx: d[0], ly: d[1], rx: d[2], ry: d[3], l2: d[4], r2: d[5], ..Default::default() };
    s.set_buttons(&d[7..10]);
    s.set(Btn::Touch, d[9] & 0x02 != 0);
    s.touch = [32, 36].map(|i| finger(&d[i..i + 4], 1079));
    s.gyro = Some(axes(&d[15..21]));
    let level = (d[52] & 0x0F).min(10);
    let percent = (level * 10 + 5).min(100);
    (s.battery, s.charging) = match d[52] >> 4 {
        0 => (Some(percent), false),
        1 => (Some(percent), true),
        2 => (Some(100), true),
        _ => (None, false), // ошибка зарядки: уровню верить нельзя
    };
    Some(s)
}

/// Общая часть выходного отчёта, 47 байт.
fn wrap(link: Link, body: [u8; 47], seq: u8) -> Vec<u8> {
    match link {
        Link::Usb => [&[0x02], &body[..]].concat(),
        Link::Bluetooth => {
            let mut r = vec![0u8; 78];
            r[..3].copy_from_slice(&[0x31, seq << 4, TAG]);
            r[3..50].copy_from_slice(&body);
            let crc = crc32(0xA2, &r[..74]);
            r[74..].copy_from_slice(&crc.to_le_bytes());
            r
        }
    }
}

/// `new_rumble` — прошивка 2.21 и новее: там обычная вибрация включается другим битом.
pub fn build_output(link: Link, o: Output, new_rumble: bool, seq: u8) -> Vec<u8> {
    let mut b = [0u8; 47];
    b[0] = 0x02 | !new_rumble as u8;
    b[1] = 0x04; // меняем цвет полоски
    b[2] = o.small;
    b[3] = o.big;
    b[38] = (new_rumble as u8) << 2;
    b[44..].copy_from_slice(&o.rgb);
    wrap(link, b, seq)
}

/// Гасит заставку полоски после включения: до этого геймпад не слушает команды цвета.
pub fn build_greeting(link: Link, seq: u8) -> Vec<u8> {
    let mut b = [0u8; 47];
    b[38] = 0x02;
    b[41] = 0x02;
    wrap(link, b, seq)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ds4::Finger;

    /// Данные отчёта без заголовка: крестик, L1, Create, PS, палец в правом нижнем углу, заряд 70 %.
    fn sample() -> [u8; 63] {
        let mut d = [0u8; 63];
        d[..11].copy_from_slice(&[0, 255, 128, 127, 10, 200, 99, 0x28, 0x11, 0x01, 0]);
        d[32..40].copy_from_slice(&[0x05, 0x7F, 0x77, 0x43, 0x80, 0, 0, 0]);
        d[52] = 0x07;
        d
    }

    #[test]
    fn parses_usb_and_bluetooth_alike() {
        let usb = parse_input(Link::Usb, &[&[1], &sample()[..]].concat()).unwrap();
        let bt = parse_input(Link::Bluetooth, &[&[0x31, 0x10], &sample()[..], &[0; 13]].concat()).unwrap();
        assert_eq!(usb, bt);
        assert_eq!((usb.lx, usb.ly, usb.rx, usb.ry, usb.l2, usb.r2), (0, 255, 128, 127, 10, 200));
        let on: Vec<Btn> = Btn::ALL.into_iter().filter(|b| usb.value(*b) == 255).collect();
        assert_eq!(on, [Btn::Cross, Btn::L1, Btn::Share, Btn::Ps]);
        assert_eq!(usb.touch, [Some(Finger { id: 5, x: 1919, y: 1079 }), None]);
        assert_eq!((usb.battery, usb.charging), (Some(75), false));
    }

    #[test]
    fn battery_states() {
        let at = |v: u8| {
            let mut d = sample();
            d[52] = v;
            let s = parse_input(Link::Usb, &[&[1], &d[..]].concat()).unwrap();
            (s.battery, s.charging)
        };
        assert_eq!(
            [0x00, 0x0A, 0x13, 0x25].map(at),
            [(Some(5), false), (Some(100), false), (Some(35), true), (Some(100), true)]
        );
        assert_eq!(at(0xB4), (None, false));
        assert_eq!(at(0x0F).0, Some(100));
    }

    #[test]
    fn short_report_is_understood() {
        let s = parse_input(Link::Bluetooth, &[1, 9, 128, 128, 128, 0x28, 0, 0, 0, 77]).unwrap();
        assert_eq!((s.lx, s.r2, s.value(Btn::Cross), s.battery), (9, 77, 255, None));
    }

    #[test]
    fn output_places_everything() {
        let o = Output { big: 200, small: 50, rgb: [1, 2, 3] };
        let u = build_output(Link::Usb, o, true, 0);
        assert_eq!((u.len(), &u[..5], u[39], &u[45..48]), (48, &[2, 2, 4, 50, 200][..], 4, &[1u8, 2, 3][..]));
        let old = build_output(Link::Usb, o, false, 0);
        assert_eq!((old[1], old[39]), (3, 0));
        let b = build_output(Link::Bluetooth, o, true, 5);
        assert_eq!((b.len(), &b[..3], &b[3..50]), (78, &[0x31, 0x50, 0x10][..], &u[1..]));
        assert_eq!(b[74..], crc32(0xA2, &b[..74]).to_le_bytes());
        let g = build_greeting(Link::Usb, 0);
        assert_eq!((g[1], g[2], g[39], g[42]), (0, 0, 2, 2));
    }

    #[test]
    fn garbage_never_panics() {
        for len in 0..80 {
            for id in [0x01, 0x31, 0x11, 0xFF] {
                let r: Vec<u8> = std::iter::once(id).chain((0..len).map(|i| (i * 37 + 200) as u8)).collect();
                for link in [Link::Usb, Link::Bluetooth] {
                    let s = parse_input(link, &r);
                    assert!(s.and_then(|s| s.battery).is_none_or(|b| b <= 100));
                }
            }
        }
        assert!(parse_input(Link::Usb, &[]).is_none());
        assert!(parse_input(Link::Usb, &[1; 53]).is_none());
    }
}
