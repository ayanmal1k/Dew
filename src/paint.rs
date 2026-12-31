//! Draws what lies on the glass: the files, the words and Dew itself.

use crate::glass::Picture;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC;
use windows::core::{Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

const WHITE: u32 = 0xffffff;
const PALE: u32 = 0xd3ebdd;
const SUNRISE: u32 = 0xffce7a;
const INK: u32 = 0x06281d;

/// Everything here is in design units, 96 to the inch. The brush turns them into pixels.
pub const SIDE: f32 = 44.0;
pub const ABOVE: f32 = 100.0;
pub const BELOW: f32 = 56.0;
const PAD: f32 = 20.0;
const GAP: f32 = 12.0;
const TILE: (f32, f32) = (134.0, 158.0);
pub const THUMB: (f32, f32) = (112.0, 88.0);
pub const PANE_H: f32 = PAD + TILE.1 + 46.0;
pub const ROUND: f32 = 34.0;

/// The settings card.
pub const CARD: (f32, f32) = (340.0, 404.0);

/// Line `i` of the settings card. The folders stand a little apart, and so does the last one.
pub fn line(i: usize) -> D2D_RECT_F {
    let apart = if i >= 2 { 26.0 } else { 0.0 } + if i >= crate::settings::COUNT { 10.0 } else { 0.0 };
    rect(SIDE + 16.0, ABOVE + 82.0 + i as f32 * 42.0 + apart, CARD.0 - 32.0, 38.0)
}

pub fn line_at(x: f32, y: f32) -> Option<usize> {
    (0..=crate::settings::COUNT).find(|&i| {
        let r = line(i);
        (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y)
    })
}

pub fn pane_width(files: usize) -> f32 {
    let n = files.clamp(3, 5) as f32;
    2.0 * PAD + n * TILE.0 + (n - 1.0) * GAP
}

fn tile(i: usize, files: usize) -> D2D_RECT_F {
    let all = files as f32 * (TILE.0 + GAP) - GAP;
    let left = SIDE + (pane_width(files) - all) / 2.0 + i as f32 * (TILE.0 + GAP);
    rect(left, ABOVE + PAD, TILE.0, TILE.1)
}

pub fn middle(i: usize, files: usize) -> f32 {
    let t = tile(i, files);
    (t.left + t.right) / 2.0
}

/// Which file is at this point?
pub fn hit(x: f32, y: f32, files: usize) -> Option<usize> {
    (0..files).find(|&i| {
        let t = tile(i, files);
        (t.left..t.right).contains(&x) && (t.top..t.bottom).contains(&y)
    })
}

pub struct Item {
    pub name: String,
    pub about: String,
    pub picture: Option<ID2D1Bitmap>,
}

/// Where Dew is, how far it has popped up (0 to 1 and a bit), and how much it leans.
#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    Hello,
    HereYouGo,
    Lost,
}

pub struct Pose {
    pub x: f32,
    pub up: f32,
    pub lean: f32,
}

pub struct Brush {
    factory: ID2D1Factory,
    write: IDWriteFactory,
    to: ID2D1DCRenderTarget,
    name: IDWriteTextFormat,
    small: IDWriteTextFormat,
    line: IDWriteTextFormat,
    title: IDWriteTextFormat,
    scale: f32,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let c = |s: u32| (rgb >> s & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a }
}

fn at(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

fn round(r: D2D_RECT_F, by: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect: r, radiusX: by, radiusY: by }
}

impl Brush {
    pub fn new(scale: f32) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // drawn by the processor: opens at once, and the picture has to end up in ordinary memory anyway
            let to = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            })?;
            to.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let font = |size: f32, weight| -> Result<IDWriteTextFormat> {
                let (normal, wide) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
                let f = write.CreateTextFormat(w!("Segoe UI"), None, weight, normal, wide, size, w!(""))?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                // cut names in front of the ending: "Screenshot 2026….png"
                let cut = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: '.' as u32,
                    delimiterCount: 1,
                };
                f.SetTrimming(&cut, &write.CreateEllipsisTrimmingSign(&f)?)?;
                Ok(f)
            };
            let name = font(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let small = font(11.5, DWRITE_FONT_WEIGHT_NORMAL)?;
            let line = font(13.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let title = font(20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            Ok(Self { factory, write, to, name, small, line, title, scale })
        }
    }

    pub fn bitmap(&self, p: &Picture) -> Option<ID2D1Bitmap> {
        let (format, alpha) = (DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED);
        let about = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format, alphaMode: alpha },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let size = D2D_SIZE_U { width: p.w as u32, height: p.h as u32 };
        unsafe { self.to.CreateBitmap(size, Some(p.px.as_ptr() as _), p.w as u32 * 4, &about).ok() }
    }

    fn solid(&self, rgb: u32, a: f32) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.to.CreateSolidColorBrush(&color(rgb, a), None) }
    }

    fn text(&self, s: &str, font: &IDWriteTextFormat, r: D2D_RECT_F, rgb: u32) -> Result<()> {
        let s: Vec<u16> = s.encode_utf16().collect();
        let (clip, how) = (D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        unsafe { self.to.DrawText(&s, font, &r, &self.solid(rgb, 1.0)?, clip, how) };
        Ok(())
    }

    fn wide(&self, s: &str, font: &IDWriteTextFormat) -> Result<f32> {
        let s: Vec<u16> = s.encode_utf16().collect();
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { self.write.CreateTextLayout(&s, font, 4000.0, 100.0)?.GetMetrics(&mut m)? };
        Ok(m.widthIncludingTrailingWhitespace)
    }

    /// Draws on `dc`, which holds a picture of `size` pixels, what `what` draws.
    pub fn on(&self, dc: *mut core::ffi::c_void, size: (i32, i32), what: impl FnOnce() -> Result<()>) -> Result<()> {
        unsafe {
            self.to.BindDC(HDC(dc), &RECT { left: 0, top: 0, right: size.0, bottom: size.1 })?;
            self.to.BeginDraw();
            self.to.SetTransform(&self.base());
            let drawn = what();
            self.to.EndDraw(None, None)?;
            drawn
        }
    }

    fn base(&self) -> Matrix3x2 {
        Matrix3x2 { M11: self.scale, M22: self.scale, ..Default::default() }
    }

    /// The panel with the files. `on` is the chosen one, and `under` the one under the mouse.
    pub fn files(&self, items: &[Item], on: usize, under: Option<usize>, dew: &Pose) -> Result<()> {
        unsafe {
            let n = items.len();
            for (i, item) in items.iter().enumerate() {
                let t = tile(i, n);
                let chosen = i == on;
                self.to.FillRoundedRectangle(
                    &round(t, 18.0),
                    &self.solid(
                        WHITE,
                        if chosen {
                            0.2
                        } else if under == Some(i) {
                            0.15
                        } else {
                            0.07
                        },
                    )?,
                );
                let edge = rect(t.left + 1.0, t.top + 1.0, TILE.0 - 2.0, TILE.1 - 2.0);
                let ring = if chosen { self.solid(SUNRISE, 1.0)? } else { self.solid(WHITE, 0.16)? };
                self.to.DrawRoundedRectangle(&round(edge, 17.0), &ring, if chosen { 2.0 } else { 1.0 }, None);
                if let Some(p) = &item.picture {
                    let s = p.GetPixelSize();
                    let (w, h) = (s.width as f32, s.height as f32);
                    let by = (THUMB.0 / w).min(THUMB.1 / h).min(1.0 / self.scale * 1.01);
                    let (w, h) = (w * by, h * by);
                    let to = rect(t.left + (TILE.0 - w) / 2.0, t.top + 12.0 + (THUMB.1 - h) / 2.0, w, h);
                    let place = Matrix3x2 { M11: by, M22: by, M31: to.left, M32: to.top, ..Default::default() };
                    let look = D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: place };
                    let fill = self.to.CreateBitmapBrush(p, None, Some(&look))?;
                    self.to.FillRoundedRectangle(&round(to, 5.0), &fill);
                }
                let inside = |y: f32, h: f32| rect(t.left + 11.0, t.top + y, TILE.0 - 22.0, h);
                self.text(&item.name, &self.name, inside(109.0, 20.0), WHITE)?;
                self.text(&item.about, &self.small, inside(128.0, 18.0), PALE)?;
            }

            let (left, right) = (SIDE + PAD + 6.0, SIDE + pane_width(n) - PAD - 6.0);
            let y = ABOVE + PAD + TILE.1 + 13.0;
            let hint = if n == 0 { "Esc to close" } else { "\u{2190} \u{2192} choose     Enter upload     Esc close" };
            let start = right - self.wide(hint, &self.line)?;
            self.text(hint, &self.line, rect(start, y, right - start + 1.0, 20.0), PALE)?;
            if let Some(item) = items.get(on) {
                let first = "Hand over ";
                let next = left + self.wide(first, &self.line)?;
                self.text(first, &self.line, rect(left, y, next - left + 1.0, 20.0), PALE)?;
                self.text(&item.name, &self.name, rect(next, y, (start - 20.0 - next).max(0.0), 20.0), SUNRISE)?;
            } else {
                self.text("Nothing new yet", &self.title, rect(left, ABOVE + 74.0, right - left, 30.0), WHITE)?;
                let where_from = "Files in Downloads, Screenshots and on your Desktop show up here.";
                self.text(where_from, &self.line, rect(left, ABOVE + 106.0, right - left, 22.0), PALE)?;
            }
            self.dew(dew, if n > 0 { Mood::HereYouGo } else { Mood::Lost })
        }
    }

    /// Dew's own drawing is 200 wide and 240 high.
    fn dew(&self, pose: &Pose, mood: Mood) -> Result<()> {
        unsafe {
            let s = 0.45 * pose.up.max(0.01);
            // it leans and grows around the point it stands on
            let (sin, cos) = pose.lean.sin_cos();
            let (x, y) = (pose.x, ABOVE + 12.0);
            let place = Matrix3x2 {
                M11: s * cos,
                M12: s * sin,
                M21: -s * sin,
                M22: s * cos,
                M31: x - s * (100.0 * cos - 232.0 * sin),
                M32: y - s * (100.0 * sin + 232.0 * cos),
            };
            self.body(&(place * self.base()), mood)
        }
    }

    unsafe fn body(&self, place: &Matrix3x2, mood: Mood) -> Result<()> {
        unsafe {
            self.to.SetTransform(place);
            let ellipse = |x: f32, y: f32, rx: f32, ry: f32| D2D1_ELLIPSE { point: at(x, y), radiusX: rx, radiusY: ry };
            let dot = |x: f32, y: f32, r: f32, rgb: u32| -> Result<()> {
                self.to.FillEllipse(&ellipse(x, y, r, r), &self.solid(rgb, 1.0)?);
                Ok(())
            };

            self.to.FillEllipse(&ellipse(104.0, 230.0, 58.0, 7.0), &self.solid(0x052018, 0.35)?);
            let body = self.path("M 100 10 C 116 54 176 96 176 152 A 76 24 152 C 24 96 84 54 100 10 Z")?;
            let glass = self.stops(&[
                (0.0, 0x0c4a36, 0.85),
                (0.45, 0x4fae7f, 0.8),
                (0.8, 0xb9efc6, 0.92),
                (1.0, 0xf1ffe9, 1.0),
            ])?;
            let along =
                D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: at(54.0, 10.0), endPoint: at(130.0, 228.0) };
            self.to.FillGeometry(&body, &self.to.CreateLinearGradientBrush(&along, None, &glass)?, None);
            let sun = self.stops(&[(0.0, 0xffe29a, 0.95), (1.0, 0xffe29a, 0.0)])?;
            let glow = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: at(118.0, 197.0),
                radiusX: 76.0,
                radiusY: 109.0,
                ..Default::default()
            };
            self.to.FillGeometry(&body, &self.to.CreateRadialGradientBrush(&glow, None, &sun)?, None);
            self.stroke(
                "M 100 13 C 116 56 173.5 98 173.5 152 A 73.5 26.5 152 C 26.5 98 84 56 100 13 Z",
                WHITE,
                0.75,
                3.0,
            )?;
            self.stroke("M 44 178 A 64 150 188", WHITE, 0.85, 7.0)?;
            self.stroke("M 78 74 C 60 92 46 110 42 134", WHITE, 1.0, 11.0)?;
            dot(42.0, 153.0, 5.5, WHITE)?;

            if mood == Mood::Lost {
                for x in [78.0, 126.0] {
                    dot(x, 146.0, 9.0, INK)?;
                    dot(x + 2.0, 150.0, 3.0, WHITE)?;
                }
                self.stroke("M 68 127 C 73 122 79 120 85 122", INK, 1.0, 4.0)?;
                self.stroke("M 119 122 C 125 120 131 122 136 127", INK, 1.0, 4.0)?;
                return self.stroke("M 92 173 C 98 165 106 165 112 173", INK, 1.0, 4.0);
            }
            for x in [78.0, 126.0] {
                dot(x, 142.0, 9.0, INK)?;
                dot(x + 3.0, 138.5, 3.0, WHITE)?;
            }
            self.stroke("M 93 150 C 99 156 105 156 111 150", INK, 1.0, 4.0)?;
            if mood == Mood::Hello {
                return Ok(());
            }
            // the sheet of paper, turned by 7 degrees
            let sheet = self.path("M 66 171 L 111.7 165.4 L 131.7 181 L 137.1 224.7 L 73.5 232.5 Z")?;
            self.to.FillGeometry(&sheet, &self.solid(WHITE, 1.0)?, None);
            let corner = self.path("M 111.7 165.4 L 113.9 183.2 L 131.7 181 Z")?;
            self.to.FillGeometry(&corner, &self.solid(0xffb648, 1.0)?, None);
            for line in ["M 79.4 197.6 L 119.1 192.8", "M 80.9 209.5 L 120.6 204.7", "M 82.4 221.4 L 108.2 218.3"] {
                self.stroke(line, 0x8fb5a3, 1.0, 4.0)?;
            }
            for (x, y) in [(66.0, 200.0), (139.0, 194.0)] {
                dot(x, y, 9.0, 0xd6f7d9)?;
                self.to.DrawEllipse(&ellipse(x, y, 9.0, 9.0), &self.solid(WHITE, 1.0)?, 2.5, None);
            }
            Ok(())
        }
    }

    /// Dew alone, to fill a square picture: for the tray and the program's own icon.
    pub fn icon(&self, side: f32) -> Result<()> {
        let s = side / 228.0;
        unsafe {
            self.body(
                &Matrix3x2 { M11: s, M22: s, M31: side / 2.0 - 100.0 * s, M32: -8.0 * s, ..Default::default() },
                Mood::Hello,
            )
        }
    }

    /// The settings: a line with a switch for each, and the way out. `on` is the line the keys are at.
    pub fn card(&self, states: &[bool], on: Option<usize>, dew: &Pose) -> Result<()> {
        unsafe {
            let left = SIDE + 24.0;
            let title = if std::env::args().any(|a| a == "--installed") { "Dew is installed" } else { "Dew is awake" };
            self.text(title, &self.title, rect(left, ABOVE + 22.0, 290.0, 28.0), WHITE)?;
            self.text(
                "It hands your newest files to upload windows.",
                &self.line,
                rect(left, ABOVE + 50.0, 300.0, 20.0),
                PALE,
            )?;
            self.text("Look for new files in", &self.small, rect(left, line(2).top - 20.0, 290.0, 18.0), PALE)?;
            for i in 0..=states.len() {
                let r = line(i);
                let here = on == Some(i);
                self.to.FillRoundedRectangle(&round(r, 12.0), &self.solid(WHITE, if here { 0.2 } else { 0.07 })?);
                if here {
                    let edge = rect(r.left + 1.0, r.top + 1.0, r.right - r.left - 2.0, r.bottom - r.top - 2.0);
                    self.to.DrawRoundedRectangle(&round(edge, 11.0), &self.solid(SUNRISE, 1.0)?, 2.0, None);
                }
                let words = rect(r.left + 12.0, r.top + 9.0, 220.0, 20.0);
                let Some(&yes) = states.get(i) else {
                    self.text("Quit Dew", &self.name, words, WHITE)?;
                    break;
                };
                self.text(crate::settings::LABELS[i], &self.name, words, WHITE)?;
                let s = rect(r.right - 50.0, r.top + 8.0, 38.0, 22.0);
                let track = if yes { self.solid(SUNRISE, 1.0)? } else { self.solid(WHITE, 0.22)? };
                self.to.FillRoundedRectangle(&round(s, 11.0), &track);
                let knob = D2D1_ELLIPSE {
                    point: at(if yes { s.right - 11.0 } else { s.left + 11.0 }, s.top + 11.0),
                    radiusX: 8.0,
                    radiusY: 8.0,
                };
                self.to.FillEllipse(&knob, &self.solid(if yes { INK } else { WHITE }, 1.0)?);
            }
            let tip = "Ctrl + Alt + V opens it in any upload window.";
            self.text(tip, &self.small, rect(left, ABOVE + CARD.1 - 30.0, 300.0, 18.0), PALE)?;
            self.dew(dew, Mood::Hello)
        }
    }

    fn stops(&self, list: &[(f32, u32, f32)]) -> Result<ID2D1GradientStopCollection> {
        let list: Vec<_> =
            list.iter().map(|&(p, c, a)| D2D1_GRADIENT_STOP { position: p, color: color(c, a) }).collect();
        unsafe { self.to.CreateGradientStopCollection(&list, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
    }

    fn stroke(&self, path: &str, rgb: u32, a: f32, wide: f32) -> Result<()> {
        let (r, j) = (D2D1_CAP_STYLE_ROUND, D2D1_LINE_JOIN_ROUND);
        let style =
            D2D1_STROKE_STYLE_PROPERTIES { startCap: r, endCap: r, lineJoin: j, miterLimit: 1.0, ..Default::default() };
        unsafe {
            let style = self.factory.CreateStrokeStyle(&style, None)?;
            self.to.DrawGeometry(&self.path(path)?, &self.solid(rgb, a)?, wide, &style);
        }
        Ok(())
    }

    /// Like an SVG path, with spaces between everything. `A radius x y` is a clockwise arc if it runs from right to
    /// left, and the other way round if it runs from left to right, so it always bulges downwards.
    fn path(&self, text: &str) -> Result<ID2D1Geometry> {
        let mut parts = text.split(' ');
        let mut closed = false;
        unsafe {
            let shape = self.factory.CreatePathGeometry()?;
            let sink = shape.Open()?;
            let mut from = at(0.0, 0.0);
            while let Some(letter) = parts.next() {
                let mut n = || parts.next().and_then(|p| p.parse::<f32>().ok()).unwrap_or(0.0);
                match letter {
                    "M" => {
                        from = at(n(), n());
                        sink.BeginFigure(from, D2D1_FIGURE_BEGIN_FILLED);
                    }
                    "L" => {
                        from = at(n(), n());
                        sink.AddLine(from);
                    }
                    "C" => {
                        let (point1, point2, point3) = (at(n(), n()), at(n(), n()), at(n(), n()));
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1, point2, point3 });
                        from = point3;
                    }
                    "A" => {
                        let (r, to) = (n(), at(n(), n()));
                        let clockwise = to.X < from.X;
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: to,
                            size: D2D_SIZE_F { width: r, height: r },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION(clockwise as i32),
                            arcSize: D2D1_ARC_SIZE_SMALL,
                        });
                        from = to;
                    }
                    _ => closed = true,
                }
            }
            sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            sink.Close()?;
            shape.cast()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_can_be_clicked_and_fits_on_the_glass() {
        for files in 1..=5 {
            for i in 0..files {
                assert_eq!(hit(middle(i, files), ABOVE + 90.0, files), Some(i));
            }
            assert!(tile(0, files).left >= SIDE + PAD - 0.1);
            assert!(tile(files - 1, files).right <= SIDE + pane_width(files) - PAD + 0.1);
            assert_eq!(hit(SIDE + 2.0, ABOVE + 90.0, files), None);
        }
        assert_eq!(hit(200.0, ABOVE + 90.0, 0), None);
    }
}
