use super::*;
static FACE: OnceLock<&'static str> = OnceLock::new();
pub fn face() -> &'static str {
    FACE.get_or_init(|| unsafe {
        for bytes in [
            include_bytes!("Regular.ttf").as_slice(),
            include_bytes!("Bold.ttf").as_slice(),
        ] {
            let mut count = 0u32;
            AddFontMemResourceEx(bytes.as_ptr().cast(), bytes.len() as u32, nil(), &mut count);
        }
        let dc = CreateCompatibleDC(nil());
        for name in ["Spotify Mix", "Spotify Mix UI", "Kip Sans"] {
            let f = CreateFontW(
                -18,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide(name).as_ptr(),
            );
            let old = SelectObject(dc, f);
            let mut buf = [0u16; 64];
            let len = GetTextFaceW(dc, 64, buf.as_mut_ptr());
            SelectObject(dc, old);
            DeleteObject(f);
            if len > 0
                && String::from_utf16_lossy(&buf[..len as usize])
                    .trim_end_matches('\0')
                    .eq_ignore_ascii_case(name)
            {
                DeleteDC(dc);
                return name;
            }
        }
        DeleteDC(dc);
        "Segoe UI"
    })
}
pub unsafe fn contrast(dc: HDC, x: i32, y: i32) -> u32 {
    let mut sum = 0;
    for a in -3..=3 {
        for b in -3..=3 {
            let c = GetPixel(dc, x + a * 2, y + b * 2);
            sum += ((c & 255) * 3 + ((c >> 8) & 255) * 6 + ((c >> 16) & 255)) / 10;
        }
    }
    if sum > 49 * 141 {
        0x0b0b0b
    } else {
        0xffffff
    }
}
// Render small controls at four times display resolution.
pub unsafe fn icon_at(dc: HDC, x: i32, y: i32, size: i32, id: i32, color: u32, active: bool) {
    let size = size + size % 2;
    let side = size * 4;
    let a = x - size / 2;
    let b = y - size / 2;
    let tmp = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, side, side);
    let old = SelectObject(tmp, bmp);
    StretchBlt(tmp, 0, 0, side, side, dc, a, b, size, size, SRCCOPY);
    let k = |v: i32| v * side / 32;
    let pen = CreatePen(PS_SOLID, k(2).max(3), color);
    let op = SelectObject(tmp, pen);
    let ob = SelectObject(tmp, GetStockObject(NULL_BRUSH));
    let path = |coords: &[(i32, i32)]| {
        let pts: Vec<_> = coords
            .iter()
            .map(|&(x, y)| POINT { x: k(x), y: k(y) })
            .collect();
        Polyline(tmp, pts.as_ptr(), pts.len() as i32);
    };
    let solid = |points: &[(i32, i32)], c: u32| {
        let brush = CreateSolidBrush(c);
        let old = SelectObject(tmp, brush);
        let before = SelectObject(tmp, GetStockObject(NULL_PEN));
        let v: Vec<_> = points
            .iter()
            .map(|&(x, y)| POINT { x: k(x), y: k(y) })
            .collect();
        Polygon(tmp, v.as_ptr(), v.len() as i32);
        SelectObject(tmp, before);
        SelectObject(tmp, old);
        DeleteObject(brush);
    };
    match id {
        11 | 13 => {
            let x = |v| if id == 13 { v } else { 32 - v };
            for a in [2, 15] {
                solid(&[(x(a), 7), (x(a + 14), 16), (x(a), 25)], color);
            }
        }
        12 => {
            SelectObject(tmp, GetStockObject(NULL_PEN));
            if active {
                for a in [7, 18] {
                    shape(tmp, k(a), k(5), k(7), k(22), k(3), color);
                }
            } else {
                solid(&[(8, 4), (28, 16), (8, 28)], color);
            }
        }
        1 | 3 => {
            let x = |v| if id == 3 { v } else { 32 - v };
            solid(&[(x(5), 5), (x(22), 16), (x(5), 27)], color);
            solid(&[(x(22), 5), (x(26), 5), (x(26), 27), (x(22), 27)], color);
        }
        2 => {
            SelectObject(tmp, GetStockObject(NULL_PEN));
            shape(tmp, 1, 1, side - 2, side - 2, side, color);
            if active {
                for v in [11, 18] {
                    shape(tmp, k(v), k(10), k(3), k(12), k(1), BG);
                }
            } else {
                solid(&[(12, 9), (23, 16), (12, 23)], BG);
            }
        }
        5 => {
            path(&[(7, 7), (25, 25)]);
            path(&[(25, 7), (7, 25)]);
        }
        6 => {
            path(&[(3, 8), (7, 8), (10, 9), (13, 13)]);
            path(&[(3, 24), (7, 24), (10, 23), (21, 9), (24, 8), (28, 8)]);
            path(&[(18, 19), (21, 23), (24, 24), (28, 24)]);
            for v in [8, 24] {
                path(&[(24, v - 4), (28, v), (24, v + 4)]);
            }
        }
        7 => {
            path(&[(4, 15), (4, 12), (5, 9), (8, 8), (26, 8)]);
            path(&[(22, 4), (26, 8), (22, 12)]);
            path(&[(28, 17), (28, 20), (27, 23), (24, 24), (6, 24)]);
            path(&[(10, 20), (6, 24), (10, 28)]);
            if active {
                path(&[(14, 14), (16, 12), (16, 20)]);
            }
        }
        8 => {
            RoundRect(tmp, k(11), k(3), k(21), k(20), k(10), k(10));
            path(&[
                (6, 14),
                (6, 16),
                (7, 19),
                (9, 22),
                (12, 24),
                (16, 25),
                (20, 24),
                (23, 22),
                (25, 19),
                (26, 16),
                (26, 14),
            ]);
            path(&[(16, 25), (16, 29)]);
            path(&[(11, 29), (21, 29)]);
        }
        _ => (),
    }
    SelectObject(tmp, op);
    SelectObject(tmp, ob);
    DeleteObject(pen);
    let mode = SetStretchBltMode(dc, HALFTONE);
    SetBrushOrgEx(dc, 0, 0, nil());
    StretchBlt(dc, a, b, size, size, tmp, 0, 0, side, side, SRCCOPY);
    SetStretchBltMode(dc, mode);
    SelectObject(tmp, old);
    DeleteObject(bmp);
    DeleteDC(tmp);
}
#[test]
fn typography() {
    assert_ne!(face(), "Segoe UI");
}
