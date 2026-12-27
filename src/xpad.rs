//! Проводной геймпад Xbox 360 со стороны USB: дескрипторы, отчёты, команды вибрации.

pub const VID: u16 = 0x045E;
pub const PID: u16 = 0x028E;
pub const BCD: u16 = 0x0114;

const DEVICE: [u8; 18] = [18, 1, 0, 2, 0xFF, 0xFF, 0xFF, 8, 0x5E, 4, 0x8E, 2, 0x14, 1, 1, 2, 3, 1];

#[rustfmt::skip]
const CONFIG: [u8; 153] = [
    9, 2, 153, 0, 4, 1, 0, 0xA0, 0xFA,
    // Интерфейс 0: кнопки, стики и вибрация
    9, 4, 0, 0, 2, 0xFF, 0x5D, 1, 0,
    17, 0x21, 0, 1, 1, 0x25, 0x81, 0x14, 0, 0, 0, 0, 0x13, 1, 8, 0, 0,
    7, 5, 0x81, 3, 32, 0, 4,
    7, 5, 0x01, 3, 32, 0, 8,
    // Интерфейс 1: гарнитура
    9, 4, 1, 0, 4, 0xFF, 0x5D, 3, 0,
    27, 0x21, 0, 1, 1, 1, 0x82, 0x40, 1, 2, 0x20, 0x16, 0x83, 0, 0, 0, 0, 0, 0, 0x16, 3, 0, 0, 0, 0, 0, 0,
    7, 5, 0x82, 3, 32, 0, 2,
    7, 5, 0x02, 3, 32, 0, 4,
    7, 5, 0x83, 3, 32, 0, 64,
    7, 5, 0x03, 3, 32, 0, 16,
    // Интерфейс 2: дополнительный разъём
    9, 4, 2, 0, 1, 0xFF, 0x5D, 2, 0,
    9, 0x21, 0, 1, 1, 0x22, 0x84, 7, 0,
    7, 5, 0x84, 3, 32, 0, 16,
    // Интерфейс 3: защита
    9, 4, 3, 0, 0, 0xFF, 0xFD, 0x13, 4,
    6, 0x41, 0, 1, 1, 3,
];

/// Классы интерфейсов для списка устройств USB/IP.
pub const INTERFACES: [[u8; 3]; 4] = [[0xFF, 0x5D, 1], [0xFF, 0x5D, 3], [0xFF, 0x5D, 2], [0xFF, 0xFD, 0x13]];

pub mod btn {
    pub const UP: u16 = 0x0001;
    pub const DOWN: u16 = 0x0002;
    pub const LEFT: u16 = 0x0004;
    pub const RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const L3: u16 = 0x0040;
    pub const R3: u16 = 0x0080;
    pub const LB: u16 = 0x0100;
    pub const RB: u16 = 0x0200;
    pub const GUIDE: u16 = 0x0400;
    pub const A: u16 = 0x1000;
    pub const B: u16 = 0x2000;
    pub const X: u16 = 0x4000;
    pub const Y: u16 = 0x8000;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XState {
    pub buttons: u16,
    pub lt: u8,
    pub rt: u8,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

impl XState {
    pub fn report(&self) -> [u8; 20] {
        let mut r = [0u8; 20];
        r[1] = 20;
        r[2..4].copy_from_slice(&self.buttons.to_le_bytes());
        r[4] = self.lt;
        r[5] = self.rt;
        for (i, v) in [self.lx, self.ly, self.rx, self.ry].into_iter().enumerate() {
            r[6 + i * 2..8 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        r
    }
}

/// Команда вибрации (левый, правый мотор); команды индикаторов дают `None`.
pub fn parse_rumble(d: &[u8]) -> Option<(u8, u8)> {
    (d.len() >= 5 && d[0] == 0 && d[1] == 8).then(|| (d[3], d[4]))
}

/// Ответ на управляющий запрос; `None` — запрос не поддерживается (STALL).
pub fn control(setup: [u8; 8]) -> Option<Vec<u8>> {
    let [kind, req, val_lo, val_hi, _, _, len_lo, len_hi] = setup;
    if kind & 0x80 == 0 {
        return Some(Vec::new()); // SET_CONFIGURATION, SET_INTERFACE и подобные
    }
    let mut data = match (kind, req) {
        (0x80, 6) => match (val_hi, val_lo) {
            (1, _) => DEVICE.to_vec(),
            (2, 0) => CONFIG.to_vec(),
            (3, 0) => vec![4, 3, 9, 4],
            (3, 1) => string("GamePro Bridge"),
            (3, 2) => string("Controller"),
            (3, 3) => string("GPS13B01"),
            _ => return None,
        },
        (0x80..=0x82, 0) => vec![0, 0],
        (0x80, 8) => vec![1],
        (0x81, 10) => vec![0],
        (0xC0, 1) => vec![0x13, 0xB0, 0x00, 0x01], // серийный номер
        (0xC1, 1) if val_hi == 1 => {
            // Возможности: все кнопки, курки и оси
            let mut r = [0xFFu8; 20];
            r[0] = 0;
            r[1] = 20;
            r[14..].fill(0);
            r.to_vec()
        }
        (0xC1, 1) => vec![0, 8, 0, 0xFF, 0xFF, 0, 0, 0], // возможности вибрации
        _ => return None,
    };
    data.truncate(u16::from_le_bytes([len_lo, len_hi]) as usize);
    Some(data)
}

fn string(s: &str) -> Vec<u8> {
    let mut v = vec![0, 3];
    v.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
    v[0] = v.len() as u8;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_descriptor_is_consistent() {
        let (mut i, mut ifaces, mut eps) = (0, 0, 0);
        while i < CONFIG.len() {
            ifaces += (CONFIG[i + 1] == 4) as u8;
            eps += (CONFIG[i + 1] == 5) as u8;
            i += CONFIG[i] as usize;
        }
        assert_eq!((i, ifaces, eps), (153, 4, 7));
    }

    #[test]
    fn report_layout() {
        let s = XState { buttons: btn::A | btn::UP, lt: 1, rt: 2, lx: -2, ly: 3, rx: 0x1234, ry: 5 };
        assert_eq!(s.report()[..14], [0, 20, 0x01, 0x10, 1, 2, 0xFE, 0xFF, 3, 0, 0x34, 0x12, 5, 0]);
    }

    #[test]
    fn rumble_and_led() {
        assert_eq!(parse_rumble(&[0, 8, 0, 200, 50, 0, 0, 0]), Some((200, 50)));
        assert_eq!(parse_rumble(&[1, 3, 6]), None);
        assert_eq!(parse_rumble(&[]), None);
    }

    #[test]
    fn control_truncates_and_stalls() {
        assert_eq!(control([0x80, 6, 0, 2, 0, 0, 9, 0]).unwrap(), CONFIG[..9]);
        assert_eq!(control([0x80, 6, 0xEE, 3, 0, 0, 255, 0]), None);
        assert_eq!(control([0x00, 9, 1, 0, 0, 0, 0, 0]), Some(vec![]));
    }
}
