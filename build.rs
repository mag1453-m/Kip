use std::{env, fmt::Write, fs, path::PathBuf};

fn inside(x: f64, y: f64, cx: f64, cy: f64, r: f64) -> bool {
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}
// Design grid is 100 x 100. Hint the equalizer to whole pixels at tray size.
fn green(x: f64, y: f64, small: bool) -> bool {
    if !inside(x, y, x.clamp(28.5, 71.5), 50., 18.5) {
        return true;
    }
    if inside(x, y, 29., 50., 11.5) {
        return true;
    }
    let bars = if small {
        [(46.875, 12.5), (59.375, 25.), (71.875, 18.75)]
    } else {
        [(46., 15.), (58., 24.), (70., 18.)]
    };
    let r = if small { 3.4 } else { 3.6 };
    bars.iter()
        .any(|&(cx, h)| inside(x, y, cx, y.clamp(62. - h + r, 62. - r), r))
}
fn dib(n: usize) -> Vec<u8> {
    let mut b = Vec::new();
    let stride = n.div_ceil(32) * 4;
    let mut mask = vec![0u8; n * stride];
    for v in [
        40,
        n as u32,
        2 * n as u32,
        0x00200001,
        0,
        (n * n * 4) as u32,
        0,
        0,
        0,
        0,
    ] {
        b.extend(v.to_le_bytes());
    }
    for row in 0..n {
        for col in 0..n {
            let (mut a, mut g) = (0, 0);
            for i in 0..64 {
                let p = |v: usize| (v as f64 + 0.5) * 100. / (n * 8) as f64;
                let x = p(col * 8 + i % 8);
                let y = p((n - 1 - row) * 8 + i / 8);
                if inside(x, y, 50., 50., 50.) {
                    a += 1;
                    if green(x, y, n <= 20) {
                        g += 1;
                    }
                }
            }
            if a == 0 {
                mask[row * stride + col / 8] |= 128 >> (col % 8);
            }
            let channel = |c: i32| ((c * g + a / 2) / a.max(1)) as u8;
            b.extend([
                channel(96),
                channel(215),
                channel(30),
                ((a * 255 + 32) / 64) as u8,
            ]);
        }
    }
    b.extend(mask);
    b
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let count = sizes.len();
    let mut ico = vec![0, 0, 1, 0, count as u8, 0];
    let mut group = ico.clone();
    let mut images = Vec::new();
    for (i, n) in sizes.into_iter().enumerate() {
        let data = dib(n);
        let mut entry = vec![n as u8, n as u8, 0, 0, 1, 0, 32, 0];
        entry.extend((data.len() as u32).to_le_bytes());
        group.extend(&entry);
        group.extend(((i + 1) as u16).to_le_bytes());
        ico.extend(entry);
        ico.extend(((6 + count * 16 + images.len()) as u32).to_le_bytes());
        images.extend(data);
    }
    ico.extend(images);
    fs::write(out.join("Kip.ico"), &ico).unwrap();

    // PE resource tree: RT_ICON and RT_GROUP_ICON, neutral language.
    // LLVM's integrated assembler keeps the build independent of windres.
    let mut asm = String::from(".section .rsrc,\"dr\"\n.Lkip_root:\n.zero 14\n.short 2\n");
    for (kind, name) in [(3, "images"), (14, "group")] {
        writeln!(asm, ".long {kind}, .Lkip_{name} - .Lkip_root + 0x80000000").unwrap();
    }
    writeln!(asm, ".Lkip_images:\n.zero 14\n.short {count}").unwrap();
    for i in 1..=count {
        writeln!(asm, ".long {i}, .Lkip_lang{i} - .Lkip_root + 0x80000000").unwrap();
    }
    writeln!(
        asm,
        ".Lkip_group:\n.zero 14\n.short 1\n.long 1, .Lkip_lang0 - .Lkip_root + 0x80000000"
    )
    .unwrap();
    for i in 0..=count {
        writeln!(
            asm,
            ".Lkip_lang{i}:\n.zero 14\n.short 1\n.long 0, .Lkip_info{i} - .Lkip_root"
        )
        .unwrap();
        let data = if i == 0 {
            &group[..]
        } else {
            let j = 6 + 16 * (i - 1);
            let field = |k: usize| u32::from_le_bytes(ico[k..k + 4].try_into().unwrap()) as usize;
            let start = field(j + 12);
            &ico[start..start + field(j + 8)]
        };
        writeln!(
            asm,
            ".Lkip_info{i}:\n.rva .Lkip_data{i}\n.long {},0,0\n.Lkip_data{i}:",
            data.len()
        )
        .unwrap();
        for chunk in data.chunks(64) {
            asm.push_str(".byte ");
            for (k, v) in chunk.iter().enumerate() {
                if k > 0 {
                    asm.push(',');
                }
                write!(asm, "{v}").unwrap();
            }
            asm.push('\n');
        }
        asm.push_str(".balign 4\n");
    }
    asm.push_str(".text\n");
    fs::write(out.join("icon.s"), asm).unwrap();
}
