//! Свои уведомления о подключении, отключении и разрядке геймпада: в тех же цветах и фигурах, что и окно.
//! Картинку готовит egui, а показывает прозрачное окно Windows. Оно не берёт фокус, пропускает мышь
//! и существует, только пока уведомление на экране.

use crate::widgets::{self as w, c, plain, wide, Icon, N};
use crate::{window, Shared};
use eframe::egui::epaint::{ImageData, Primitive, Vertex};
use eframe::egui::*;
use std::ptr::{null, null_mut};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use stickmorph::config::Config;
use stickmorph::ds4::Link;
use stickmorph::engine::{Event, Notice};
use stickmorph::lang::tr;
use stickmorph::log::log;
use stickmorph::run::lock;
use stickmorph::shapes::{cookie, Spring, COLOR, SLOW};
use stickmorph::theme::Palette;
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Сколько уведомление стоит на месте.
const HOLD: Duration = Duration::from_secs(4);
/// Холст с запасом на тень и длинные надписи; карточка прижата к правому верхнему углу.
const CANVAS: Vec2 = vec2(560.0, 128.0);
const MARGIN: f32 = 24.0;
const HEIGHT: f32 = 76.0;
/// Насколько сбоку выезжает карточка.
const SLIDE: f32 = 48.0;

pub fn spawn(shared: Shared) {
    let Some(notices) = lock(&shared.engine).take_notices() else {
        return;
    };
    std::thread::spawn(move || {
        // Без этого на экране с масштабом Windows растянула бы картинку.
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        while let Ok(n) = notices.recv() {
            if wanted(&n, &shared) && !show(n, &notices, &shared) {
                log("уведомление не показалось");
            }
        }
    });
}

/// Просил ли человек сообщать о таком.
fn wanted(n: &Notice, shared: &Shared) -> bool {
    let cfg = lock(&shared.engine).current();
    if n.event == Event::Low {
        cfg.warn_battery
    } else {
        cfg.notify
    }
}

/// Показывает уведомление; новое событие меняет его на месте. `false` — Windows не дала окно.
fn show(first: Notice, notices: &Receiver<Notice>, shared: &Shared) -> bool {
    let (corner, scale) = place();
    let Some(mut card) = Card::new() else {
        return false;
    };
    let draw = |card: &mut Card, n: &Notice| {
        let cfg = lock(&shared.engine).current();
        card.load(&picture(n, &cfg, cfg.dark.unwrap_or_else(window::dark_apps), scale))
    };
    if !draw(&mut card, &first) {
        return false;
    }
    let animate = window::animations();
    let (mut at, mut seen) = (Spring::at(0.0), Spring::at(0.0));
    let (mut since, mut last) = (Instant::now(), Instant::now());
    loop {
        if let Some(n) = notices.try_iter().filter(|n| wanted(n, shared)).last() {
            if !draw(&mut card, &n) {
                return false;
            }
            since = Instant::now();
        }
        let to = if since.elapsed() < HOLD { 1.0 } else { 0.0 };
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        let moving = if animate {
            at.step(to, SLOW, dt) | seen.step(to, COLOR, dt)
        } else {
            (at, seen) = (Spring::at(to), Spring::at(to));
            false
        };
        if to == 0.0 && seen.x < 0.01 {
            return true;
        }
        let x = corner.0 - card.size.0 + ((1.0 - at.x) * SLIDE * scale) as i32;
        if !card.put(x, corner.1, seen.x) {
            return false;
        }
        pump();
        std::thread::sleep(Duration::from_millis(if moving { 8 } else { 50 }));
    }
}

/// Правый верхний угол рабочей области экрана с игрой и масштаб рисунка на нём.
fn place() -> ((i32, i32), f32) {
    unsafe {
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        ((info.rcWork.right, info.rcWork.top), x as f32 / 96.0 * crate::ui::zoom())
    }
}

fn pump() {
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&m);
        }
    }
}

/// Прозрачное окно и картинка в памяти, которую Windows на нём показывает.
struct Card {
    window: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    size: (i32, i32),
}

impl Card {
    fn new() -> Option<Self> {
        let class: Vec<u16> = "Static\0".encode_utf16().collect();
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        unsafe {
            let window = CreateWindowExW(
                style,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            let card = Self { window, dc: CreateCompatibleDC(null_mut()), bitmap: null_mut(), size: (0, 0) };
            (!card.window.is_null() && !card.dc.is_null()).then_some(card)
        }
    }

    fn load(&mut self, img: &ColorImage) -> bool {
        let [width, height] = img.size;
        unsafe {
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // строки сверху вниз
                biPlanes: 1,
                biBitCount: 32,
                ..std::mem::zeroed()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                return false;
            }
            let out = std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), width * height);
            for (to, p) in out.iter_mut().zip(&img.pixels) {
                *to = [p.b(), p.g(), p.r(), p.a()];
            }
            SelectObject(self.dc, bitmap);
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            self.bitmap = bitmap;
        }
        self.size = (width as i32, height as i32);
        true
    }

    fn put(&self, x: i32, y: i32, alpha: f32) -> bool {
        let (at, from) = (POINT { x, y }, POINT { x: 0, y: 0 });
        let size = SIZE { cx: self.size.0, cy: self.size.1 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let ok = UpdateLayeredWindow(self.window, null_mut(), &at, &size, self.dc, &from, 0, &blend, ULW_ALPHA);
            ShowWindow(self.window, SW_SHOWNOACTIVATE);
            ok != 0
        }
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
            DeleteDC(self.dc);
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
    }
}

/// Готовая картинка уведомления.
pub fn picture(n: &Notice, cfg: &Config, dark: bool, scale: f32) -> ColorImage {
    let ctx = Context::default();
    w::fonts(&ctx);
    let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, CANVAS)), ..Default::default() };
    input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
    let pal = Palette::new(cfg.color, dark);
    let out = ctx.run(input, |ctx| card(&ctx.layer_painter(LayerId::background()), &pal, n, cfg));
    let atlas = out.textures_delta.set.iter().find_map(|(_, d)| match (&d.image, d.pos) {
        (ImageData::Font(f), None) => Some(ColorImage { size: f.size, pixels: f.srgba_pixels(None).collect() }),
        _ => None,
    });
    let size = (CANVAS * scale).ceil();
    let mut img = ColorImage::new([size.x as usize, size.y as usize], Color32::TRANSPARENT);
    let atlas = atlas.unwrap_or_else(|| ColorImage::new([1, 1], Color32::WHITE));
    for p in ctx.tessellate(out.shapes, scale) {
        if let Primitive::Mesh(m) = p.primitive {
            for t in m.indices.as_chunks::<3>().0 {
                triangle(&mut img, &atlas, p.clip_rect * scale, [0, 1, 2].map(|i| m.vertices[t[i] as usize]), scale);
            }
        }
    }
    img
}

fn card(p: &Painter, pal: &Palette, n: &Notice, cfg: &Config) {
    let (ink, dim) = (c(pal.ink), c(pal.dim));
    let low = n.battery.is_some_and(|b| b <= 30) && !n.charging;
    let title = p.layout_no_wrap(cfg.shown_model(n.model).name().into(), wide(19.0), ink);
    let on = n.event == Event::On;
    let mut about = match n.event {
        Event::On => tr("Подключён"),
        Event::Off => tr("Отключён"),
        Event::Slept => tr("Выключен, чтобы беречь заряд"),
        Event::Low => tr("Скоро разрядится, поставьте на зарядку"),
    }
    .to_string();
    if on {
        about += if n.link == Link::Usb { " · USB" } else { " · Bluetooth" };
    }
    if n.charging && on {
        about += &format!(" · {}", tr("заряжается"));
    }
    let about = p.layout_no_wrap(about, plain(14.5), dim);
    let charge = n.battery.map(|b| p.layout_no_wrap(format!("{b}%"), wide(19.0), ink));
    let pill = charge.as_ref().map_or(0.0, |g| g.size().x + 32.0);

    let text = title.size().x.max(about.size().x);
    let width = 84.0 + text + if pill > 0.0 { 20.0 + pill } else { 0.0 } + 20.0;
    let rect = Rect::from_min_size(pos2(CANVAS.x - MARGIN - width, MARGIN), vec2(width, HEIGHT));
    let shadow = epaint::Shadow { offset: [0, 4], blur: 20, spread: 0, color: Color32::from_black_alpha(90) };
    p.add(shadow.as_shape(rect, 28.0));
    p.rect_filled(rect, 28.0, c(pal.menu));

    let (fill, sign, icon) = match (n.event, n.link) {
        (Event::On, Link::Usb) => (pal.pri, pal.on_pri, Icon::Usb),
        (Event::On, Link::Bluetooth) => (pal.pri, pal.on_pri, Icon::Bluetooth),
        (Event::Slept, _) => (pal.sec_box, pal.on_sec_box, Icon::Power),
        (Event::Low, _) => (pal.err, pal.on_err, Icon::Battery),
        _ => (pal.err_box, pal.on_err_box, Icon::Close),
    };
    let (at, mid) = (pos2(rect.left() + 42.0, rect.center().y), rect.center().y);
    let lobes = if n.event != Event::Off { cookie(N, 9, 25.0, 0.045) } else { cookie(N, 4, 24.0, 0.09) };
    w::blob(p, at, lobes.into_iter(), 0.0, c(fill));
    w::icon(p, at, 24.0, 2.2, c(sign), icon, 0.0);

    let x = rect.left() + 84.0;
    p.galley(pos2(x, mid - 12.0 - title.size().y / 2.0), title, ink);
    p.galley(pos2(x, mid + 12.0 - about.size().y / 2.0), about, dim);
    if let Some(g) = charge {
        let (fill, on) = if low { (pal.err, pal.on_err) } else { (pal.sec_box, pal.on_sec_box) };
        let r = Rect::from_min_max(pos2(rect.right() - 20.0 - pill, mid - 20.0), pos2(rect.right() - 20.0, mid + 20.0));
        p.rect_filled(r, 20.0, c(fill));
        p.galley_with_override_text_color(r.center() - g.size() / 2.0, g, c(on));
    }
}

/// Закрашивает треугольник. Координаты округлены до 1/256 точки, чтобы у соседних треугольников
/// не было ни щелей, ни двойного края.
fn triangle(img: &mut ColorImage, atlas: &ColorImage, clip: Rect, v: [Vertex; 3], scale: f32) {
    let fixed = |p: Pos2| ((p.x * scale * 256.0).round() as i64, (p.y * scale * 256.0).round() as i64);
    let cross = |a: (i64, i64), b: (i64, i64), p: (i64, i64)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let (mut v, mut q) = (v, v.map(|v| fixed(v.pos)));
    let mut area = cross(q[0], q[1], q[2]);
    if area == 0 {
        return;
    }
    if area < 0 {
        v.swap(1, 2);
        q.swap(1, 2);
        area = -area;
    }
    // Точка ровно на общей стороне достаётся только одному из треугольников.
    let edge = |a: (i64, i64), b: (i64, i64)| (b.1 < a.1 || b.1 == a.1 && b.0 > a.0) as i64 - 1;
    let sides = [(q[1], q[2]), (q[2], q[0]), (q[0], q[1])].map(|(a, b)| (a, b, edge(a, b)));
    let span = |of: fn(&(i64, i64)) -> i64, lo: f32, hi: f32, size: usize| {
        let (min, max) = (q.iter().map(of).min().unwrap() >> 8, (q.iter().map(of).max().unwrap() >> 8) + 1);
        (min.max(lo.round() as i64).max(0), max.min(hi.round() as i64).min(size as i64))
    };
    let (x0, x1) = span(|p| p.0, clip.min.x, clip.max.x, img.size[0]);
    let (y0, y1) = span(|p| p.1, clip.min.y, clip.max.y, img.size[1]);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = (x * 256 + 128, y * 256 + 128);
            let k = sides.map(|(a, b, bias)| (cross(a, b, p), bias));
            if k.iter().any(|(s, bias)| s + bias < 0) {
                continue;
            }
            let k = k.map(|(s, _)| s as f32 / area as f32);
            let mix = |of: &dyn Fn(&Vertex) -> f32| k[0] * of(&v[0]) + k[1] * of(&v[1]) + k[2] * of(&v[2]);
            let tex = sample(atlas, mix(&|v| v.uv.x), mix(&|v| v.uv.y));
            let src: [f32; 4] = std::array::from_fn(|i| mix(&|v| v.color[i] as f32) * tex[i] / 255.0);
            let to = &mut img.pixels[y as usize * img.size[0] + x as usize];
            let keep = 1.0 - src[3] / 255.0;
            let [r, g, b, a] = std::array::from_fn(|i| (src[i] + to[i] as f32 * keep).round().clamp(0.0, 255.0) as u8);
            *to = Color32::from_rgba_premultiplied(r, g, b, a);
        }
    }
}

/// Цвет текстуры со сглаживанием между точками.
fn sample(t: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let (x, y) = (u * t.size[0] as f32 - 0.5, v * t.size[1] as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let at = |dx: f32, dy: f32| {
        let clamp = |v: f32, n: usize| (v.max(0.0) as usize).min(n - 1);
        t.pixels[clamp(y.floor() + dy, t.size[1]) * t.size[0] + clamp(x.floor() + dx, t.size[0])]
    };
    let (a, b, c, d) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0));
    std::array::from_fn(|i| {
        let row = |l: Color32, r: Color32| l[i] as f32 * (1.0 - fx) + r[i] as f32 * fx;
        row(a, b) * (1.0 - fy) + row(c, d) * fy
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use stickmorph::model::Model;

    #[test]
    fn halves_of_a_square_meet_without_a_seam() {
        let white = ColorImage::new([1, 1], Color32::WHITE);
        let half = Color32::from_rgba_premultiplied(100, 50, 25, 128);
        for shift in [0.0, 0.5, 0.3] {
            let mut img = ColorImage::new([12, 12], Color32::TRANSPARENT);
            let v = |x: f32, y: f32| Vertex { pos: pos2(x + shift, y + shift), uv: Pos2::ZERO, color: half };
            let (a, b, c, d) = (v(1.0, 1.0), v(9.0, 1.0), v(9.0, 9.0), v(1.0, 9.0));
            // Направление обхода у треугольников разное.
            triangle(&mut img, &white, Rect::EVERYTHING, [a, b, c], 1.0);
            triangle(&mut img, &white, Rect::EVERYTHING, [a, d, c], 1.0);
            let painted: Vec<_> = img.pixels.iter().filter(|p| **p != Color32::TRANSPARENT).collect();
            assert_eq!(painted.len(), 64, "{shift}");
            assert!(painted.iter().all(|p| **p == half), "{shift}");
        }
    }

    #[test]
    fn card_fits_the_canvas_in_every_state() {
        for (event, link, charging) in [
            (Event::On, Link::Bluetooth, true),
            (Event::On, Link::Usb, true),
            (Event::Off, Link::Usb, false),
            (Event::Low, Link::Bluetooth, false),
            (Event::Slept, Link::Bluetooth, false),
        ] {
            let n = Notice { event, link, charging, model: Model::DualSenseEdge, battery: Some(100) };
            for scale in [0.87, 1.74] {
                let img = picture(&n, &Config::default(), true, scale);
                let [width, height] = img.size;
                let alpha = |x: usize, y: usize| img.pixels[y * width + x].a();
                // Середина карточки непрозрачна, края холста пусты.
                assert_eq!(alpha(width * 3 / 4, height / 2), 255);
                assert!((0..width).all(|x| alpha(x, 0) == 0) && (0..height).all(|y| alpha(0, y) == 0));
            }
        }
    }
}
