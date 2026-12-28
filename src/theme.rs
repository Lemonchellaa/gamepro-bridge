//! Палитра Material: оттенок берётся из цвета подсветки, а номер тона (0–100) задаёт
//! светлоту, поэтому надписи одинаково читаются при любом цвете.

pub type Rgb = [u8; 3];

macro_rules! palette {
    ($($name:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Palette { $(pub $name: Rgb),+ }
        impl Palette {
            pub fn lerp(&self, to: &Self, t: f32) -> Self {
                Self { $($name: std::array::from_fn(|i| {
                    let (a, b) = (self.$name[i] as f32, to.$name[i] as f32);
                    (a + (b - a) * t).round().clamp(0.0, 255.0) as u8
                })),+ }
            }
        }
    };
}
// `on_*` — цвет надписей поверх одноимённой заливки.
palette! {
    bg, card, high, menu, ink, dim, body, track, motor, stick, cap,
    pri, on_pri, pri_box, on_pri_box, sec_box, on_sec_box, ter, on_ter, ter_box, on_ter_box,
    key, on_key, face, on_face, err_box, on_err_box, err, on_err,
}

/// OKLCH → линейный RGB.
fn linear(l: f32, c: f32, h: f32) -> [f32; 3] {
    let (a, b) = (c * h.cos(), c * h.sin());
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z,
        -0.004_196_086 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
}

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn to_linear(c: Rgb) -> [f32; 3] {
    c.map(|v| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// Оттенок цвета в радианах; серый считается синим.
fn hue(c: Rgb) -> f32 {
    let [r, g, b] = to_linear(c);
    let x = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let y = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let z = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let (a, b) =
        (1.977_998_5 * x - 2.428_592_2 * y + 0.450_593_7 * z, 0.025_904_037 * x + 0.782_771_77 * y - 0.808_675_77 * z);
    if a.hypot(b) < 0.01 {
        262f32.to_radians()
    } else {
        b.atan2(a)
    }
}

/// Цвет с заданными оттенком, насыщенностью и тоном (светлота CIE L*).
fn tone(h: f32, chroma: f32, t: f32) -> Rgb {
    let want = if t > 8.0 { ((t + 16.0) / 116.0).powi(3) } else { t / 903.3 };
    let (mut lo, mut hi, mut rgb) = (0.0f32, 1.0f32, [0.0f32; 3]);
    for _ in 0..16 {
        let l = (lo + hi) / 2.0;
        let mut c = chroma;
        // Вне цветов экрана снижаем насыщенность, а не искажаем оттенок.
        loop {
            rgb = linear(l, c, h);
            if c < 0.002 || rgb.iter().all(|v| (-0.0005..=1.0005).contains(v)) {
                break;
            }
            c *= 0.94;
        }
        if luminance(rgb) < want {
            lo = l;
        } else {
            hi = l;
        }
    }
    rgb.map(|v| {
        let v = v.clamp(0.0, 1.0);
        let s = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (s * 255.0).round() as u8
    })
}

impl Palette {
    pub fn new(seed: Rgb, dark: bool) -> Self {
        let h = hue(seed);
        // От белой подсветки и окно почти бесцветное.
        let k = if seed.iter().max().unwrap() - seed.iter().min().unwrap() < 24 { 0.25 } else { 1.0 };
        let p = |t| tone(h, 0.15 * k, t);
        let s = |t| tone(h, 0.05 * k, t);
        let t3 = |t| tone(h + 55f32.to_radians(), 0.1 * k, t);
        let n = |t| tone(h, 0.014, t);
        let e = |t| tone(26f32.to_radians(), 0.15, t);
        if dark {
            Self {
                bg: n(6.0),
                card: n(12.0),
                high: n(26.0),
                menu: n(17.0),
                ink: n(92.0),
                dim: n(80.0),
                body: n(23.0),
                track: s(34.0),
                motor: s(32.0),
                stick: s(33.0),
                cap: s(48.0),
                pri: p(80.0),
                on_pri: p(16.0),
                pri_box: p(32.0),
                on_pri_box: p(92.0),
                sec_box: s(30.0),
                on_sec_box: s(92.0),
                ter: t3(82.0),
                on_ter: t3(14.0),
                ter_box: t3(32.0),
                on_ter_box: t3(92.0),
                key: s(40.0),
                on_key: s(96.0),
                face: t3(44.0),
                on_face: t3(97.0),
                err_box: e(30.0),
                on_err_box: e(92.0),
                err: e(80.0),
                on_err: e(14.0),
            }
        } else {
            Self {
                bg: n(95.0),
                card: n(99.0),
                high: n(85.0),
                menu: n(97.0),
                ink: n(10.0),
                dim: n(32.0),
                body: s(90.0),
                track: s(86.0),
                motor: s(80.0),
                stick: s(80.0),
                cap: s(66.0),
                pri: p(40.0),
                on_pri: p(100.0),
                pri_box: p(80.0),
                on_pri_box: p(10.0),
                sec_box: s(86.0),
                on_sec_box: s(12.0),
                ter: t3(36.0),
                on_ter: t3(100.0),
                ter_box: t3(88.0),
                on_ter_box: t3(14.0),
                key: s(75.0),
                on_key: s(8.0),
                face: t3(76.0),
                on_face: t3(8.0),
                err_box: e(90.0),
                on_err_box: e(12.0),
                err: e(42.0),
                on_err: e(100.0),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Rgb, b: Rgb) -> f32 {
        let (a, b) = (luminance(to_linear(a)), luminance(to_linear(b)));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_is_readable_for_any_colour() {
        let seeds = (0..24).map(|i| tone(i as f32 * 0.2618, 0.15, 60.0)).chain([[128; 3], [0; 3], [255; 3]]);
        for seed in seeds {
            for dark in [true, false] {
                let p = Palette::new(seed, dark);
                for (what, a, b) in [
                    ("ink", p.ink, p.card),
                    ("dim", p.dim, p.card),
                    ("pri", p.on_pri, p.pri),
                    ("pri_box", p.on_pri_box, p.pri_box),
                    ("sec_box", p.on_sec_box, p.sec_box),
                    ("ter", p.on_ter, p.ter),
                    ("ter_box", p.on_ter_box, p.ter_box),
                    ("key", p.on_key, p.key),
                    ("face", p.on_face, p.face),
                    ("err_box", p.on_err_box, p.err_box),
                    ("err", p.on_err, p.err),
                ] {
                    let c = contrast(a, b);
                    assert!(c >= 4.5, "{what} {seed:?} dark={dark}: {c}");
                }
            }
        }
    }

    #[test]
    fn hue_survives_round_trip() {
        for deg in [26.0f32, 72.0, 146.0, 190.0, 262.0, 342.0] {
            let h = hue(tone(deg.to_radians(), 0.12, 60.0)).to_degrees().rem_euclid(360.0);
            assert!((h - deg).abs() < 3.0, "{deg} -> {h}");
        }
    }

    #[test]
    fn lerp_reaches_both_ends() {
        let (a, b) = (Palette::new([0x4D, 0x8D, 0xFF], true), Palette::new([0xE0, 0x9A, 0x2B], false));
        assert_eq!(a.lerp(&b, 0.0), a);
        assert_eq!(a.lerp(&b, 1.0), b);
    }
}
