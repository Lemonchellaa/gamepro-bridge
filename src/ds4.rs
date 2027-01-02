//! Протокол DualShock 4: разбор входных отчётов и сборка выходных.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Usb,
    Bluetooth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Btn {
    Cross,
    Circle,
    Square,
    Triangle,
    Up,
    Down,
    Left,
    Right,
    L1,
    R1,
    L2,
    R2,
    L3,
    R3,
    Share,
    Options,
    Ps,
    Touch,
}

impl Btn {
    pub const ALL: [Btn; 18] = [
        Btn::Cross,
        Btn::Circle,
        Btn::Square,
        Btn::Triangle,
        Btn::Up,
        Btn::Down,
        Btn::Left,
        Btn::Right,
        Btn::L1,
        Btn::R1,
        Btn::L2,
        Btn::R2,
        Btn::L3,
        Btn::R3,
        Btn::Share,
        Btn::Options,
        Btn::Ps,
        Btn::Touch,
    ];
    fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// Палец на тачпаде: 0–1919 вправо, 0–941 вниз (у DualSense до 1079). `id` новый у каждого касания.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finger {
    pub id: u8,
    pub x: u16,
    pub y: u16,
}

/// Стики: 0 — влево/вверх, 128 — центр, 255 — вправо/вниз.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadState {
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
    pub l2: u8,
    pub r2: u8,
    pub(crate) buttons: u32,
    /// Заряд в процентах; короткий отчёт Bluetooth его не содержит.
    pub battery: Option<u8>,
    pub charging: bool,
    pub touch: [Option<Finger>; 2],
    /// Скорость поворота, как её прислал геймпад: наклон вперёд-назад, поворот влево-вправо, крен.
    pub gyro: Option<[i16; 3]>,
}

impl Default for PadState {
    fn default() -> Self {
        Self {
            lx: 128,
            ly: 128,
            rx: 128,
            ry: 128,
            l2: 0,
            r2: 0,
            buttons: 0,
            battery: None,
            charging: false,
            touch: [None; 2],
            gyro: None,
        }
    }
}

impl PadState {
    pub fn set(&mut self, b: Btn, on: bool) {
        if on {
            self.buttons |= b.bit()
        } else {
            self.buttons &= !b.bit()
        }
    }

    /// Кнопки из трёх байт, общих для DualShock 4 и DualSense.
    pub(crate) fn set_buttons(&mut self, d: &[u8]) {
        let hat = d[0] & 0x0F;
        self.set(Btn::Up, matches!(hat, 7 | 0 | 1));
        self.set(Btn::Right, matches!(hat, 1..=3));
        self.set(Btn::Down, matches!(hat, 3..=5));
        self.set(Btn::Left, matches!(hat, 5..=7));
        for (byte, mask, b) in [
            (0, 0x10, Btn::Square),
            (0, 0x20, Btn::Cross),
            (0, 0x40, Btn::Circle),
            (0, 0x80, Btn::Triangle),
            (1, 0x01, Btn::L1),
            (1, 0x02, Btn::R1),
            (1, 0x10, Btn::Share),
            (1, 0x20, Btn::Options),
            (1, 0x40, Btn::L3),
            (1, 0x80, Btn::R3),
            (2, 0x01, Btn::Ps),
            (2, 0x02, Btn::Touch),
        ] {
            self.set(b, d[byte] & mask != 0);
        }
    }

    /// Сила нажатия: у курков аналоговая, у остальных кнопок 0 или 255.
    pub fn value(&self, b: Btn) -> u8 {
        match b {
            Btn::L2 => self.l2,
            Btn::R2 => self.r2,
            _ if self.buttons & b.bit() != 0 => 255,
            _ => 0,
        }
    }
}

/// Три оси датчика движения.
pub(crate) fn axes(d: &[u8]) -> [i16; 3] {
    [0, 2, 4].map(|i| i16::from_le_bytes([d[i], d[i + 1]]))
}

/// Четыре байта пальца; `bottom` — нижняя строка тачпада.
pub(crate) fn finger(f: &[u8], bottom: u16) -> Option<Finger> {
    (f[0] & 0x80 == 0).then(|| Finger {
        id: f[0],
        x: (f[1] as u16 | (f[2] as u16 & 0x0F) << 8).min(1919),
        y: ((f[2] >> 4) as u16 | (f[3] as u16) << 4).min(bottom),
    })
}

pub fn parse_input(link: Link, r: &[u8]) -> Option<PadState> {
    let (d, full) = match (link, *r.first()?) {
        (Link::Usb, 0x01) => (r.get(1..)?, true),
        (Link::Bluetooth, 0x01) => (r.get(1..)?, false),
        (Link::Bluetooth, 0x11..=0x19) => (r.get(3..)?, true),
        _ => return None,
    };
    if d.len() < if full { 30 } else { 9 } {
        return None;
    }
    let mut s = PadState { lx: d[0], ly: d[1], rx: d[2], ry: d[3], l2: d[7], r2: d[8], ..Default::default() };
    s.set_buttons(&d[4..7]);
    if full {
        let level = d[29] & 0x0F;
        s.charging = d[29] & 0x10 != 0;
        s.battery = Some(if level >= 10 { 100 } else { level * 10 + 5 });
        s.gyro = Some(axes(&d[12..18]));
        // Отсчётов тачпада бывает до четырёх по 9 байт, последний самый свежий.
        let last = match d.get(32) {
            Some(n @ 1..=4) => 33 + 9 * (*n as usize - 1),
            _ => 33,
        };
        s.touch = [1, 5].map(|i| finger(d.get(last + i..last + i + 4)?, 941));
    }
    Some(s)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// Большой (левый, низкочастотный) мотор.
    pub big: u8,
    /// Малый (правый, высокочастотный) мотор.
    pub small: u8,
    pub rgb: [u8; 3],
}

pub fn build_output(link: Link, o: Output) -> Vec<u8> {
    let body = [0x07, 0, 0, o.small, o.big, o.rgb[0], o.rgb[1], o.rgb[2], 0, 0];
    match link {
        Link::Usb => {
            let mut r = vec![0u8; 32];
            r[0] = 0x05;
            r[1..11].copy_from_slice(&body);
            r
        }
        Link::Bluetooth => {
            let mut r = vec![0u8; 78];
            r[0] = 0x11;
            r[1] = 0xC0; // HID + CRC32
            r[3..13].copy_from_slice(&body);
            let crc = crc32(0xA2, &r[..74]);
            r[74..].copy_from_slice(&crc.to_le_bytes());
            r
        }
    }
}

/// CRC-32 с байтом заголовка Bluetooth HID перед данными.
pub fn crc32(header: u8, data: &[u8]) -> u32 {
    !std::iter::once(&header).chain(data).fold(!0u32, |mut c, b| {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
        c
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_reference() {
        assert_eq!(crc32(b'1', b"23456789"), 0xCBF4_3926);
    }

    #[test]
    fn parses_full_bluetooth_report() {
        let mut r = vec![0u8; 78];
        r[0] = 0x11;
        r[3..12].copy_from_slice(&[0, 255, 128, 127, 0x21, 0x41, 0x03, 10, 200]);
        r[32] = 0x17;
        let s = parse_input(Link::Bluetooth, &r).unwrap();
        assert_eq!((s.lx, s.ly, s.rx, s.ry, s.l2, s.r2), (0, 255, 128, 127, 10, 200));
        for b in [Btn::Up, Btn::Right, Btn::Cross, Btn::L1, Btn::L3, Btn::Ps, Btn::Touch] {
            assert_eq!(s.value(b), 255, "{b:?}");
        }
        for b in [Btn::Down, Btn::Left, Btn::Circle, Btn::R1, Btn::Share] {
            assert_eq!(s.value(b), 0, "{b:?}");
        }
        assert_eq!((s.battery, s.charging), (Some(75), true));
        r[15..21].copy_from_slice(&[0x52, 0x01, 0xFD, 0xFA, 0, 0]);
        assert_eq!(parse_input(Link::Bluetooth, &r).unwrap().gyro, Some([338, -1283, 0]));
    }

    #[test]
    fn parses_touches() {
        // Байты настоящего GPS13B: первый палец на тачпаде, второй уже поднят.
        let mut r = vec![0u8; 78];
        r[0] = 0x11;
        r[35] = 1;
        r[37..45].copy_from_slice(&[0x11, 0x9C, 0xB2, 0x0E, 0x91, 0x68, 0x62, 0x11]);
        let touch = |r: &[u8]| parse_input(Link::Bluetooth, r).unwrap().touch;
        assert_eq!(touch(&r), [Some(Finger { id: 0x11, x: 668, y: 235 }), None]);
        // Два отсчёта: берётся второй.
        r[35] = 2;
        r[46..54].copy_from_slice(&[0x11, 0x00, 0x00, 0x00, 0x12, 0x7F, 0xD7, 0x3A]);
        assert_eq!(touch(&r), [Some(Finger { id: 0x11, x: 0, y: 0 }), Some(Finger { id: 0x12, x: 1919, y: 941 })]);
        assert_eq!(parse_input(Link::Bluetooth, &r[..40]).unwrap().touch, [None; 2]);
    }

    #[test]
    fn parses_short_bluetooth_report() {
        let s = parse_input(Link::Bluetooth, &[1, 128, 128, 128, 128, 0x88, 0, 0, 0, 0]).unwrap();
        assert_eq!(s.value(Btn::Triangle), 255);
        assert_eq!(s.value(Btn::Up), 0);
        assert_eq!(s.battery, None);
    }

    #[test]
    fn random_reports_never_panic() {
        let mut x = 1u32;
        let mut next = || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 24) as u8
        };
        let mut mouse = crate::touch::Mouse::default();
        let rules = crate::touch::Rules { speed: 2.0, scroll: 2.0, tap: true, press: true };
        let mut held = 0i32;
        for i in 0..200_000u32 {
            let mut r: Vec<u8> = (0..next() % 80).map(|_| next()).collect();
            if let Some(id) = r.first_mut() {
                *id = if *id < 100 { 0x01 } else { 0x11 };
            }
            let link = if next() < 128 { Link::Usb } else { Link::Bluetooth };
            let Some(s) = parse_input(link, &r) else { continue };
            assert!(s.battery.is_none_or(|b| b <= 100));
            for a in mouse.step(s.touch, s.value(Btn::Touch) > 0, rules, i * 3, 3.0) {
                use crate::touch::Action::*;
                held += matches!(a, Left(true) | Right(true)) as i32 - matches!(a, Left(false) | Right(false)) as i32;
                assert!((0..=2).contains(&held), "{held}");
            }
        }
        for _ in mouse.stop() {
            held -= 1;
        }
        // Ни одна кнопка мыши не остаётся зажатой.
        assert_eq!(held, 0);
    }

    #[test]
    fn rejects_truncated_and_unknown() {
        assert!(parse_input(Link::Bluetooth, &[]).is_none());
        assert!(parse_input(Link::Bluetooth, &[0x11, 0, 0, 1]).is_none());
        assert!(parse_input(Link::Usb, &[0x42; 64]).is_none());
    }

    #[test]
    fn output_places_motors_and_crc() {
        let o = Output { big: 200, small: 50, rgb: [1, 2, 3] };
        let u = build_output(Link::Usb, o);
        assert_eq!((u.len(), u[0], u[4], u[5], &u[6..9]), (32, 5, 50, 200, &[1u8, 2, 3][..]));
        let b = build_output(Link::Bluetooth, o);
        assert_eq!((b.len(), b[0], b[6], b[7], &b[8..11]), (78, 0x11, 50, 200, &[1u8, 2, 3][..]));
        assert_eq!(b[74..], crc32(0xA2, &b[..74]).to_le_bytes());
    }
}
