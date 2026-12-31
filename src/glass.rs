//! The glass: what is behind the panel, blurred, bent at the edges and tinted. No Windows code here.

/// Pixels as 0xAARRGGBB, colours already multiplied by alpha where there is any.
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

/// Where the glass lies inside the picture, and how round its corners are. All in pixels.
#[derive(Clone, Copy)]
pub struct Pane {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub round: f32,
}

type Rgb = [f32; 3];
const LEAF: Rgb = [2.0, 62.0, 40.0];
const SHADE: Rgb = [2.0, 22.0, 15.0];
/// How much of the leaf colour covers the glass. White text has to stay readable over a white window.
const TINT: f32 = 0.82;

impl Pane {
    /// Distance to the edge (negative inside) and the direction to it.
    fn edge(&self, x: f32, y: f32) -> (f32, f32, f32) {
        let (hw, hh) = (self.w / 2.0, self.h / 2.0);
        let (px, py) = (x - self.x - hw, y - self.y - hh);
        let (qx, qy) = (px.abs() - hw + self.round, py.abs() - hh + self.round);
        let (ox, oy) = (qx.max(0.0), qy.max(0.0));
        let out = ox.hypot(oy);
        let d = out + qx.max(qy).min(0.0) - self.round;
        let (nx, ny) = if out > 0.0 {
            (ox / out, oy / out)
        } else if qx > qy {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        };
        (d, nx * px.signum(), ny * py.signum())
    }
}

fn split(p: u32) -> Rgb {
    [16, 8, 0].map(|s| (p >> s & 255) as f32)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Averages over `r` pixels to both sides, along the rows, and turns the picture on its side.
fn smear(from: &[Rgb], w: usize, h: usize, r: usize) -> Vec<Rgb> {
    let mut to = vec![[0.0; 3]; w * h];
    let n = (2 * r + 1) as f32;
    for y in 0..h {
        let row = &from[y * w..(y + 1) * w];
        let at = |x: isize| row[x.clamp(0, w as isize - 1) as usize];
        let mut sum = [0.0; 3];
        (-(r as isize)..=r as isize).for_each(|x| (0..3).for_each(|i| sum[i] += at(x)[i]));
        for x in 0..w {
            to[x * h + y] = sum.map(|s| s / n);
            let (new, old) = (at((x + r + 1) as isize), at(x as isize - r as isize));
            (0..3).for_each(|i| sum[i] += new[i] - old[i]);
        }
    }
    to
}

fn blur(px: Vec<Rgb>, w: usize, h: usize, r: usize, times: usize) -> Vec<Rgb> {
    (0..times).fold(px, |px, _| smear(&smear(&px, w, h, r), h, w, r))
}

/// A strong blur leaves no detail, so it is made from a picture a quarter as wide and high.
struct Small {
    w: usize,
    h: usize,
    px: Vec<Rgb>,
}

const LESS: usize = 4;

impl Small {
    fn new(behind: &Picture, r: f32) -> Self {
        let (w, h) = (behind.w.div_ceil(LESS), behind.h.div_ceil(LESS));
        let mut px = vec![[0.0; 3]; w * h];
        for (i, out) in px.iter_mut().enumerate() {
            let (x, y) = (i % w * LESS, i / w * LESS);
            let mut n = 0.0;
            for y in y..(y + LESS).min(behind.h) {
                for &p in &behind.px[y * behind.w + x..y * behind.w + (x + LESS).min(behind.w)] {
                    let c = split(p);
                    (0..3).for_each(|i| out[i] += c[i]);
                    n += 1.0;
                }
            }
            *out = out.map(|c| c / n);
        }
        Self { w, h, px: blur(px, w, h, (r / LESS as f32).round() as usize, 2) }
    }

    /// The colour at a point of the big picture, blended from the four nearest.
    fn at(&self, x: f32, y: f32) -> Rgb {
        let x = (x / LESS as f32 - 0.5).clamp(0.0, self.w as f32 - 1.0);
        let y = (y / LESS as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0);
        let (l, t) = (x as usize, y as usize);
        let (r, b) = ((l + 1).min(self.w - 1), (t + 1).min(self.h - 1));
        let row = |y: usize| mix(self.px[y * self.w + l], self.px[y * self.w + r], x.fract());
        mix(row(t), row(b), y.fract())
    }
}

/// `behind` is the screen under the whole picture. The result has the pane with its shadow, and is clear elsewhere.
pub fn glass(behind: &Picture, pane: Pane, scale: f32) -> Picture {
    let (w, h) = (behind.w, behind.h);
    let mut px = vec![0; w * h];
    let raw: Vec<Rgb> = behind.px.iter().map(|&p| split(p)).collect();
    let (near, far) = std::thread::scope(|s| {
        let far = s.spawn(|| Small::new(behind, 11.0 * scale));
        (blur(raw, w, h, (1.5 * scale) as usize, 1), far.join().unwrap())
    });
    let part = h.div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get().min(8)));
    std::thread::scope(|s| {
        for (i, rows) in px.chunks_mut(part * w).enumerate() {
            let (near, far) = (&near, &far);
            s.spawn(move || pour(rows, i * part, (w, h), near, far, pane, scale));
        }
    });
    Picture { w, h, px }
}

/// Some rows of the glass, starting at row `top`.
fn pour(rows: &mut [u32], top: usize, (w, h): (usize, usize), near: &[Rgb], far: &Small, pane: Pane, scale: f32) {
    let (bevel, throw) = (26.0 * scale, 46.0 * scale);
    for (i, out) in rows.iter_mut().enumerate() {
        let i = i + top * w;
        let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
        let (d, nx, ny) = pane.edge(x, y);
        let cover = (0.5 - d).clamp(0.0, 1.0);
        let mut color = [0.0; 3];
        if cover > 0.0 {
            let k = (1.0 + d.min(0.0) / bevel).clamp(0.0, 1.0).powi(2);
            // thick glass shows, at its edge, what lies further in
            let (sx, sy) = (x - nx * k * throw, y - ny * k * throw);
            let from = (sy.clamp(0.0, h as f32 - 1.0) as usize) * w + sx.clamp(0.0, w as f32 - 1.0) as usize;
            let seen = mix(far.at(sx, sy), near[from], k);
            let grey = seen[0] * 0.3 + seen[1] * 0.59 + seen[2] * 0.11;
            let vivid = seen.map(|c| (grey + (c - grey) * 1.6).clamp(0.0, 255.0));
            color = mix(vivid, LEAF, TINT - 0.34 * k);
            // light comes from the upper left and leaves, warmer, at the lower right
            let facing = -(nx * 0.5 + ny * 0.87);
            let rim = (1.0 - (d + 1.6 * scale).abs() / (1.6 * scale)).clamp(0.0, 1.0);
            color = mix(color, [255.0; 3], rim * (0.34 + 0.5 * facing.max(0.0)) + 0.16 * k * facing.max(0.0));
            color = mix(color, [190.0, 255.0, 205.0], 0.3 * k * (-facing).max(0.0));
        }
        let (below, ..) = pane.edge(x, y - 12.0 * scale);
        let dark = 0.42 * (1.0 - (below.max(0.0) / (30.0 * scale)).min(1.0)).powi(2);
        let a = cover + dark * (1.0 - cover);
        let c: [u32; 3] = std::array::from_fn(|i| (color[i] * cover + SHADE[i] * dark * (1.0 - cover)).round() as u32);
        *out = ((a * 255.0).round() as u32) << 24 | c[0].min(255) << 16 | c[1].min(255) << 8 | c[2].min(255);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(p: u32) -> f32 {
        let c = split(p)
            .map(|c| if c / 255.0 <= 0.04045 { c / 255.0 / 12.92 } else { ((c / 255.0 + 0.055) / 1.055).powf(2.4) });
        c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
    }

    #[test]
    fn white_text_is_readable_over_anything() {
        let pane = Pane { x: 40.0, y: 40.0, w: 320.0, h: 160.0, round: 40.0 };
        for behind in [0xffffff, 0x000000, 0xffff00, 0x00ffff] {
            let out = glass(&Picture { w: 400, h: 260, px: vec![behind; 400 * 260] }, pane, 1.0);
            assert_eq!(out.px[0], 0, "clear outside");
            for (x, y) in [(200, 120), (70, 176), (330, 176)] {
                let p = out.px[y * 400 + x];
                assert_eq!(p >> 24, 255, "solid inside");
                let contrast = 1.05 / (luminance(p) + 0.05);
                assert!(contrast > 4.5, "{contrast} over {behind:06x} at {x},{y}");
            }
            assert!(
                out.px.iter().all(|p| split(*p).iter().all(|&c| c <= (p >> 24) as f32 + 1.0)),
                "colours fit their alpha"
            );
        }
    }

    #[test]
    #[ignore = "a measurement: cargo test --release -- --ignored --nocapture"]
    fn how_long_it_takes() {
        for scale in [1.0, 1.5, 2.0] {
            let (w, h) = ((848.0 * scale) as usize, (380.0 * scale) as usize);
            let pane =
                Pane { x: 44.0 * scale, y: 100.0 * scale, w: 758.0 * scale, h: 224.0 * scale, round: 34.0 * scale };
            let behind = Picture { w, h, px: (0..w * h).map(|i| i as u32 * 7919).collect() };
            let start = std::time::Instant::now();
            glass(&behind, pane, scale);
            println!("scale {scale}: {:?}", start.elapsed());
        }
    }
}
