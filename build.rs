//! Вкладывает в Stickmorph.exe значок, нарисованный `src/icon.rs`: его показывают Проводник и панель задач.
//! Файл ресурсов пишем сами, компоновщик MSVC берёт его без rc.exe.

#[path = "src/icon.rs"]
mod icon;

use std::{env, fs, path::Path};

const SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon.rs");

    let mut res = Vec::new();
    add(&mut res, 0, 0, &[]); // так начинается каждый файл .res
    let mut group: Vec<u8> = [0u16, 1, SIZES.len() as u16].into_iter().flat_map(u16::to_le_bytes).collect();
    for (id, size) in (1u16..).zip(SIZES) {
        let data = if size == 256 { png(size) } else { bmp(size) };
        add(&mut res, RT_ICON, id, &data);
        group.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]); // 256 записывается нулём
        group.extend((data.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    add(&mut res, RT_GROUP_ICON, 1, &group);

    let path = Path::new(&env::var("OUT_DIR").unwrap()).join("icon.res");
    fs::write(&path, res).unwrap();
    println!("cargo:rustc-link-arg-bin=Stickmorph={}", path.display());
}

fn add(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes());
    for v in [0xFFFF, kind, 0xFFFF, id] {
        res.extend(v.to_le_bytes());
    }
    res.extend([0; 16]);
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}

fn png(size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, size, size);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&icon::rgba(size, false)).unwrap();
    out
}

/// 32-битный значок: строки снизу вверх, BGRA, в конце пустая маска.
fn bmp(size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [40, size, size * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for row in icon::rgba(size, false).chunks_exact(size as usize * 4).rev() {
        out.extend(row.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    out.resize(out.len() + (size.div_ceil(32) * 4 * size) as usize, 0);
    out
}
