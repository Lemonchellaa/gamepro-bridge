//! Значок программы: силуэт геймпада, нарисованный кодом.

/// `badge` — оранжевая отметка «есть обновление».
pub fn rgba(size: u32, badge: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            // Сглаживание 4×4
            let (mut body, mut mark) = (0u32, 0u32);
            for i in 0..16 {
                let px = (x as f32 + (i % 4) as f32 / 4.0 + 0.125) / size as f32;
                let py = (y as f32 + (i / 4) as f32 / 4.0 + 0.125) / size as f32;
                if in_body(px, py) {
                    body += 1;
                    mark += in_mark(px, py) as u32;
                }
            }
            let (dx, dy) = ((x as f32 + 0.5) / size as f32 - 0.8, (y as f32 + 0.5) / size as f32 - 0.2);
            if badge && dx.hypot(dy) < 0.19 {
                out.extend([0xFF, 0x9A, 0x2B, 0xFF]);
                continue;
            }
            let mix = |a: u32, b: u32| {
                if body == 0 {
                    0
                } else {
                    ((a * (body - mark) + b * mark) / body) as u8
                }
            };
            out.extend([mix(0x4D, 255), mix(0x8D, 255), 255, (body * 255 / 16) as u8]);
        }
    }
    out
}

fn in_body(x: f32, y: f32) -> bool {
    let x = 0.5 - (x - 0.5).abs(); // симметрия
    let capsule = |ax: f32, ay: f32, bx: f32, by: f32, r: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (x - ax - t * dx).hypot(y - ay - t * dy) < r
    };
    capsule(0.25, 0.40, 0.5, 0.40, 0.2) || capsule(0.24, 0.42, 0.15, 0.71, 0.13)
}

fn in_mark(x: f32, y: f32) -> bool {
    let (dx, dy) = ((x - 0.28).abs(), (y - 0.4).abs());
    let cross = (dx < 0.03 && dy < 0.095) || (dx < 0.095 && dy < 0.03);
    cross || (x - 0.72).hypot(y - 0.4) < 0.06
}
