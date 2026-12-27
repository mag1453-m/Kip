type Pixel = [f32; 3];
pub struct Backdrop {
    vivid: Pixel,
    main: Pixel,
}
impl Backdrop {
    pub fn accent(&self) -> u32 {
        let [b, g, r] = self.vivid.map(|v| (100. + v * 0.61).min(255.) as u32);
        r | (g << 8) | (b << 16)
    }
    // A dark tone of the cover for flat surfaces. White text stays readable on it.
    pub fn tone(&self, amount: f32) -> u32 {
        let [b, g, r] = self.main.map(|v| (10. + v * amount).min(70.) as u32);
        r | (g << 8) | (b << 16)
    }
    pub fn sample(art: &[u8]) -> Option<Self> {
        if art.len() < 320 * 320 * 4 {
            return None;
        }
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
                    bin.0[c] += b[c] as f32;
                }
            }
        }
        // `vivid` is the most colorful part of the cover, `main` covers the largest area.
        let mut vivid = (0., [110.; 3]);
        let mut main = (0, [110.; 3]);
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
            if score > vivid.0 {
                vivid = (score, v);
            }
            if count > main.0 {
                main = (count, v);
            }
        }
        Some(Self {
            vivid: vivid.1,
            main: main.1,
        })
    }
}
#[test]
fn palette() {
    let mut a = vec![0; 320 * 320 * 4];
    for (i, p) in a.chunks_mut(4).enumerate() {
        p[if i % 320 < 200 { 2 } else { 0 }] = 230;
    }
    let b = Backdrop::sample(&a).unwrap();
    let tone = b.tone(0.2);
    assert!(b.accent() & 255 > 200);
    assert!(tone & 255 > 40 && (tone >> 16) & 255 < 20);
    for shift in [0, 8, 16] {
        assert!((b.tone(1.) >> shift) & 255 <= 70);
    }
    assert!(Backdrop::sample(&a[4..]).is_none());
}
