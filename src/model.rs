//! Какой геймпад подключён и на каком языке с ним говорить.

use crate::ds4::{self, Link, Output, PadState};
use crate::ds5;
use crate::lang::{self, tr};
use crate::update;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

pub const SONY: u16 = 0x054C;
pub const DONGLE: u16 = 0x0BA0;
const DUALSENSE: u16 = 0x0CE6;
const EDGE: u16 = 0x0DF2;
pub const PIDS: [u16; 5] = [0x05C4, 0x09CC, DONGLE, DUALSENSE, EDGE];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Model {
    Gps13b,
    DualShock4,
    DualSense,
    DualSenseEdge,
    Other,
}

impl Model {
    /// Все они представляются как DualShock 4, поэтому название можно поправить вручную.
    pub const ALIKE: [Model; 3] = [Model::Gps13b, Model::DualShock4, Model::Other];

    /// `address` — первый байт адреса Bluetooth. У копий адрес придуман и помечен как местный,
    /// Sony ставит заводской. Копия, скорее всего, GPS13B: программа сделана для него.
    pub fn detect(pid: u16, address: Option<u8>) -> Self {
        match pid {
            DUALSENSE => Model::DualSense,
            EDGE => Model::DualSenseEdge,
            DONGLE => Model::DualShock4,
            _ if address.is_some_and(|a| a & 2 == 0) => Model::DualShock4,
            _ => Model::Gps13b,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Model::Gps13b => "GPS13B",
            Model::DualShock4 => "DualShock 4",
            Model::DualSense => "DualSense",
            Model::DualSenseEdge => "DualSense Edge",
            Model::Other => tr("Геймпад"),
        }
    }

    pub fn is_dualsense(self) -> bool {
        matches!(self, Model::DualSense | Model::DualSenseEdge)
    }

    /// Проверяли ли программу на настоящем геймпаде этой модели.
    pub fn tested(self) -> bool {
        self == Model::Gps13b
    }

    /// Нижняя строка тачпада.
    pub fn touch_bottom(self) -> u16 {
        if self.is_dualsense() {
            1079
        } else {
            941
        }
    }
}

/// Сведения о подключённом геймпаде для окна, журнала и отчёта. Адреса здесь нет намеренно.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadInfo {
    pub model: Model,
    /// Номера, прошивка и длины отчётов одной строкой.
    pub details: String,
}

impl PadInfo {
    /// Страница GitHub, где отчёт о геймпаде уже начат. Отправляет его сам человек.
    pub fn report_url(&self, shown: Model) -> String {
        let form = format!("gamepad-{}.yml", lang::pick(["ru", "uk", "en"]));
        let details = format!("Stickmorph {}, {}", update::version(), self.details);
        format!(
            "https://github.com/{}/issues/new?template={form}&title={}&details={}",
            update::REPO,
            escape(shown.name()),
            escape(&details)
        )
    }
}

/// Текст для адреса страницы.
fn escape(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
        out
    })
}

/// Разбор и сборка отчётов подключённого геймпада.
#[derive(Debug)]
pub struct Protocol {
    pub link: Link,
    pub dualsense: bool,
    pub new_rumble: bool,
    /// Беспроводной адаптер Sony: шлёт отчёты, даже когда геймпад выключен.
    pub dongle: bool,
    seq: AtomicU8,
}

impl Protocol {
    pub fn new(link: Link, dualsense: bool, new_rumble: bool) -> Self {
        Self { link, dualsense, new_rumble, dongle: false, seq: AtomicU8::new(0) }
    }

    pub fn parse(&self, r: &[u8]) -> Option<PadState> {
        if self.dongle && r.get(31).is_some_and(|b| b & 0x04 != 0) {
            return None; // к адаптеру никто не подключён, в отчёте мусор
        }
        if self.dualsense {
            ds5::parse_input(self.link, r)
        } else {
            ds4::parse_input(self.link, r)
        }
    }

    pub fn output(&self, o: Output) -> Vec<u8> {
        if self.dualsense {
            ds5::build_output(self.link, o, self.new_rumble, self.next())
        } else {
            ds4::build_output(self.link, o)
        }
    }

    /// Что отправить один раз после подключения.
    pub fn greeting(&self) -> Option<Vec<u8>> {
        self.dualsense.then(|| ds5::build_greeting(self.link, self.next()))
    }

    /// Номер полного отчёта и место акселерометра в нём.
    pub fn motion(&self) -> (u8, usize) {
        match (self.dualsense, self.link) {
            (false, Link::Usb) => (0x01, 19),
            (false, Link::Bluetooth) => (0x11, 21),
            (true, Link::Usb) => (0x01, 22),
            (true, Link::Bluetooth) => (0x31, 23),
        }
    }

    /// Счётчик отчётов 0–15.
    fn next(&self) -> u8 {
        self.seq.fetch_add(1, Relaxed) & 0x0F
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_are_told_from_sony() {
        assert_eq!(Model::detect(0x09CC, Some(0x8A)), Model::Gps13b);
        assert_eq!(Model::detect(0x09CC, Some(0xA4)), Model::DualShock4);
        assert_eq!(Model::detect(0x05C4, None), Model::Gps13b);
        assert_eq!(Model::detect(DONGLE, None), Model::DualShock4);
        assert_eq!(Model::detect(DUALSENSE, None), Model::DualSense);
        assert_eq!(Model::detect(EDGE, Some(0x8A)), Model::DualSenseEdge);
    }

    #[test]
    fn report_link_is_safe() {
        assert_eq!(escape("DualSense Edge/ы&"), "DualSense%20Edge%2F%D1%8B%26");
        let info = PadInfo { model: Model::DualSense, details: "054c:0ce6 Usb, fw 0224".into() };
        let url = info.report_url(info.model);
        assert!(url.starts_with("https://github.com/") && url.is_ascii() && !url.contains(' '), "{url}");
        assert!(url.contains("&title=DualSense&details=Stickmorph%20"), "{url}");
    }

    #[test]
    fn empty_dongle_presses_nothing() {
        let mut p = Protocol::new(Link::Usb, false, false);
        let mut r = [0u8; 64];
        r[0] = 1;
        r[31] = 0x04;
        // У обычного геймпада этот бит ничего не значит.
        assert!(p.parse(&r).is_some());
        p.dongle = true;
        assert!(p.parse(&r).is_none());
        r[31] = 0;
        assert!(p.parse(&r).is_some());
    }

    #[test]
    fn gyro_lies_right_before_the_accelerometer() {
        for (dualsense, link) in
            [(false, Link::Usb), (false, Link::Bluetooth), (true, Link::Usb), (true, Link::Bluetooth)]
        {
            let p = Protocol::new(link, dualsense, false);
            let (id, at) = p.motion();
            let mut r = [0u8; 78];
            r[0] = id;
            (r[at - 6], r[at - 4], r[at - 2]) = (1, 2, 3);
            assert_eq!(p.parse(&r).unwrap().gyro, Some([1, 2, 3]), "{dualsense} {link:?}");
        }
    }

    #[test]
    fn counter_goes_round() {
        let p = Protocol::new(Link::Bluetooth, true, true);
        assert_eq!(p.greeting().unwrap()[1], 0);
        for i in 1..40u8 {
            assert_eq!(p.output(Output::default())[1], (i % 16) << 4);
        }
        assert!(Protocol::new(Link::Usb, false, false).greeting().is_none());
    }
}
