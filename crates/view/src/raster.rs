//! GPU 없이 그린다. 같은 도형 목록이면 어느 컴퓨터에서나 거의 같은 그림이 나온다.
use ab_glyph::{Font, FontRef, ScaleFont};
use tiny_skia::{
    Color as Sk, FillRule, LineCap, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Stroke,
    Transform,
};

use crate::{Align, Color, HEIGHT, Scene, Shape, WIDTH};

pub const FONT: &[u8] = include_bytes!("../../../assets/font/GowunDodum-subset.ttf");

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let [r, g, b, a] = c.0.map(|v| v.clamp(0.0, 1.0));
    p.set_color(Sk::from_rgba(r, g, b, a).unwrap_or(Sk::BLACK));
    p
}

pub fn render(scene: &Scene) -> Result<Pixmap, String> {
    let mut m = Pixmap::new(WIDTH as u32, HEIGHT as u32).ok_or("그림판을 만들지 못함")?;
    m.fill(Sk::BLACK);
    let font = FontRef::try_from_slice(FONT).map_err(|e| e.to_string())?;
    let id = Transform::identity();
    for s in &scene.shapes {
        match s {
            Shape::Poly(pts, c) => {
                let mut b = PathBuilder::new();
                for (i, p) in pts.iter().enumerate() {
                    if i == 0 {
                        b.move_to(p[0], p[1])
                    } else {
                        b.line_to(p[0], p[1])
                    }
                }
                b.close();
                if let Some(path) = b.finish() {
                    m.fill_path(&path, &paint(*c), FillRule::Winding, id, None);
                }
            }
            Shape::Circle(p, r, c) => {
                if let Some(path) = PathBuilder::from_circle(p[0], p[1], *r) {
                    m.fill_path(&path, &paint(*c), FillRule::Winding, id, None);
                }
            }
            Shape::Line(a, b, w, c) => {
                let mut pb = PathBuilder::new();
                pb.move_to(a[0], a[1]);
                pb.line_to(b[0], b[1]);
                if let Some(path) = pb.finish() {
                    let st = Stroke {
                        width: *w,
                        line_cap: LineCap::Butt,
                        ..Stroke::default()
                    };
                    m.stroke_path(&path, &paint(*c), &st, id, None);
                }
            }
            Shape::Text {
                at,
                size,
                align,
                color,
                text,
            } => write(&mut m, &font, *at, *size, *align, *color, text),
        }
    }
    Ok(m)
}

fn write(
    m: &mut Pixmap,
    font: &FontRef<'_>,
    at: [f32; 2],
    size: f32,
    align: Align,
    c: Color,
    text: &str,
) {
    let f = font.as_scaled(size);
    let width: f32 = text.chars().map(|ch| f.h_advance(f.glyph_id(ch))).sum();
    let mut x = match align {
        Align::Left => at[0],
        Align::Center => at[0] - width / 2.0,
        Align::Right => at[0] - width,
    };
    let base = at[1] + (f.ascent() + f.descent()) / 2.0;
    let (w, h) = (m.width() as i32, m.height() as i32);
    for ch in text.chars() {
        let id = f.glyph_id(ch);
        let g = id.with_scale_and_position(size, ab_glyph::point(x, base));
        x += f.h_advance(id);
        let Some(o) = font.outline_glyph(g) else {
            continue;
        };
        let b = o.px_bounds();
        o.draw(|gx, gy, cov| {
            let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
            if px < 0 || py < 0 || px >= w || py >= h {
                return;
            }
            let a = (cov * c.0[3]).clamp(0.0, 1.0);
            let dst = &mut m.pixels_mut()[(py * w + px) as usize];
            let mix = |s: f32, d: u8| (s * 255.0 * a + d as f32 * (1.0 - a)).round() as u8;
            let (r, g, bl) = (
                mix(c.0[0], dst.red()),
                mix(c.0[1], dst.green()),
                mix(c.0[2], dst.blue()),
            );
            if let Some(p) = PremultipliedColorU8::from_rgba(r, g, bl, 255) {
                *dst = p;
            }
        });
    }
}

/// 두 그림에서 눈에 띄게 다른 픽셀의 비율(백만분율).
pub fn diff_ppm(a: &Pixmap, b: &Pixmap) -> Result<u64, String> {
    if (a.width(), a.height()) != (b.width(), b.height()) {
        return Err("그림 크기가 다름".into());
    }
    let far = |x: u8, y: u8| x.abs_diff(y) > 12;
    let n = a
        .pixels()
        .iter()
        .zip(b.pixels())
        .filter(|(p, q)| {
            far(p.red(), q.red()) || far(p.green(), q.green()) || far(p.blue(), q.blue())
        })
        .count();
    Ok(n as u64 * 1_000_000 / a.pixels().len() as u64)
}

pub fn load(p: &std::path::Path) -> Result<Pixmap, String> {
    Pixmap::load_png(p).map_err(|e| format!("{}: {e}", p.display()))
}
