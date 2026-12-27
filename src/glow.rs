use super::*;
const S: usize = 40;
type Pixel = [f32; 3];
pub struct Backdrop {
    blur: Vec<Pixel>,
    colors: [Pixel; 3],
}
impl Backdrop {
    pub fn accent(&self) -> u32 {
        let [b, g, r] = self.colors[0].map(|v| (100. + v * 0.61).min(255.) as u32);
        r | (g << 8) | (b << 16)
    }
    pub fn sample(art: &[u8]) -> Option<Self> {
        if art.len() < 320 * 320 * 4 {
            return None;
        }
        let mut blur = vec![[0.; 3]; S * S];
        let mut bins = [([0f32; 3], 0u32); 64];
        for y in 0..320 {
            for x in 0..320 {
                let i = (y * 320 + x) * 4;
                let b = &art[i..i + 3];
                let bin = &mut bins[((b[0] >> 6) as usize) * 16
                    + ((b[1] >> 6) as usize) * 4
                    + (b[2] >> 6) as usize];
                bin.1 += 1;
                for c in 0..3 {
                    blur[y / 8 * S + x / 8][c] += b[c] as f32 / 64.;
                    bin.0[c] += b[c] as f32;
                }
            }
        }
        let mut ranked = Vec::new();
        for (mut v, count) in bins {
            if count < 70 {
                continue;
            }
            for c in &mut v {
                *c /= count as f32;
            }
            let hi = v[0].max(v[1]).max(v[2]);
            let lo = v[0].min(v[1]).min(v[2]);
            let score = (count as f32).sqrt() * (hi - lo + 16.) * (hi + 32.).sqrt();
            let scale = (220. / hi.max(1.)).min(3.4);
            for c in &mut v {
                *c = (*c * scale).min(255.)
            }
            ranked.push((score, v));
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        let first = ranked.first().map(|x| x.1).unwrap_or([110.; 3]);
        let mut colors = [first; 3];
        let mut used = 1;
        for (_, v) in ranked {
            if used == 3 {
                break;
            }
            if colors[..used]
                .iter()
                .all(|p| (0..3).map(|i| (v[i] - p[i]).abs()).sum::<f32>() > 85.)
            {
                colors[used] = v;
                used += 1;
            }
        }
        for step in [1, S, 1, S, 1, S] {
            let src = blur.clone();
            for i in 0..S * S {
                let pos = i / step % S;
                for c in 0..3 {
                    blur[i][c] = (-2..=2)
                        .map(|k| {
                            src[i - pos * step + ((pos as i32 + k).clamp(0, 39) as usize) * step][c]
                        })
                        .sum::<f32>()
                        / 5.;
                }
            }
        }
        Some(Self { blur, colors })
    }
    fn pixels(&self, overlay: bool, t: f32) -> Vec<[u8; 4]> {
        let mut out = vec![[0; 4]; S * S];
        let centers = [
            0.45 + 0.44 * (t * 0.76).sin(),
            0.54 + 0.41 * (t * 0.57 + 2.6).sin(),
            0.5 + 0.48 * (t * 0.94 + 4.1).sin(),
        ];
        for y in 0..S {
            let v = y as f32 / 39.;
            let wave = 0.25 + 0.08 * (t * 0.82 + v * 5.).cos();
            let mut light = [0f32; 3];
            for j in 0..3 {
                let d = (v - centers[j]) * 4.6;
                let amount = (-d * d).exp();
                for c in 0..3 {
                    light[c] += self.colors[j][c] * amount;
                }
            }
            for x in 0..S {
                let u = (39 - x) as f32 / 39.;
                let falloff = 0.44 * (-u * u / (wave * wave)).exp() + 0.18 * (-u * 15.).exp();
                let i = y * S + x;
                for c in 0..3 {
                    let base = if overlay {
                        8. + self.blur[i][c] * 0.39
                    } else {
                        [22., 19., 18.][c] + self.colors[0][c] * 0.026
                    };
                    let glow = if prefs::THEME.load(Relaxed) {
                        light[c]
                    } else {
                        0.
                    } * falloff
                        * (if overlay { 0.46 } else { 1. });
                    out[i][c] = (base + glow.min(158.)).min(128. + 65. * (-u * 13.).exp()) as u8;
                }
            }
        }
        out
    }
    pub unsafe fn draw(&self, dc: HDC, w: i32, h: i32, overlay: bool) {
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        let t = START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f32();
        let small = self.pixels(overlay, t);
        let mut pixels = vec![[0u8; 4]; (w * h) as usize];
        let cols: Vec<_> = (0..w)
            .map(|x| {
                let q = x as usize * (S - 1) * 256 / w as usize;
                (q >> 8, (q & 255) as u32)
            })
            .collect();
        for (y, row) in pixels.chunks_mut(w as usize).enumerate() {
            let q = y * (S - 1) * 256 / h as usize;
            let fy = (q & 255) as u32;
            let mut line = [[0u32; 3]; S];
            for (x, v) in line.iter_mut().enumerate() {
                let i = (q >> 8) * S + x;
                for c in 0..3 {
                    v[c] = small[i][c] as u32 * (256 - fy) + small[i + S][c] as u32 * fy;
                }
            }
            for (p, &(i, fx)) in row.iter_mut().zip(&cols) {
                for c in 0..3 {
                    p[c] = ((line[i][c] * (256 - fx) + line[i + 1][c] * fx + 32768) >> 16) as u8;
                }
            }
        }
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = 40;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, nil());
        StretchDIBits(
            dc,
            0,
            0,
            w,
            h,
            0,
            0,
            w,
            h,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}
#[test]
fn palette_and_motion() {
    let mut a = vec![0; 320 * 320 * 4];
    for (i, p) in a.chunks_mut(4).enumerate() {
        p[if i % 320 < 160 { 2 } else { 0 }] = 230;
    }
    let b = Backdrop::sample(&a).unwrap();
    let mid = b.blur[20 * S + 20];
    assert!(mid[0] > 35. && mid[2] > 35.);
    assert_ne!(b.pixels(false, 0.), b.pixels(false, 2.));
    assert!(b.pixels(true, 0.)[12][2] > 60);
}
