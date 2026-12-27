use miknah_ui::egui;
use std::collections::HashMap;

#[derive(Default)]
pub struct Plates(HashMap<egui::TextureId, egui::ColorImage>);

impl Plates {
    pub fn keep(&mut self, d: &egui::TexturesDelta) {
        for (id, delta) in &d.set {
            let egui::ImageData::Color(new) = &delta.image;
            match (delta.pos, self.0.get_mut(id)) {
                (Some([x, y]), Some(whole)) => {
                    for row in 0..new.height() {
                        let to = (y + row) * whole.width() + x;
                        let from = row * new.width();
                        whole.pixels[to..to + new.width()].copy_from_slice(&new.pixels[from..from + new.width()]);
                    }
                }
                _ => {
                    self.0.insert(*id, (**new).clone());
                }
            }
        }
        for id in &d.free {
            self.0.remove(id);
        }
    }

    pub fn paint(&self, prims: &[egui::ClippedPrimitive], size: [usize; 2], scale: f32) -> Vec<u8> {
        let mut to = vec![0.0f32; size[0] * size[1] * 4];
        for p in prims {
            let egui::epaint::Primitive::Mesh(m) = &p.primitive else { continue };
            let Some(tex) = self.0.get(&m.texture_id) else { continue };
            let clip = p.clip_rect;
            let at = |v: f32, most: usize| ((v * scale).round().max(0.0) as usize).min(most);
            let bounds = [at(clip.min.x, size[0]), at(clip.min.y, size[1]), at(clip.max.x, size[0]), at(clip.max.y, size[1])];
            for t in m.indices.chunks_exact(3) {
                triangle(&mut to, size, scale, bounds, tex, [&m.vertices[t[0] as usize], &m.vertices[t[1] as usize], &m.vertices[t[2] as usize]]);
            }
        }
        to.iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect()
    }
}

fn texel(t: &egui::ColorImage, uv: egui::Pos2) -> [f32; 4] {
    let (w, h) = (t.width(), t.height());
    let (x, y) = (uv.x * w as f32 - 0.5, uv.y * h as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let one = |dx: f32, dy: f32| {
        let (px, py) = (((x.floor() + dx).max(0.0) as usize).min(w - 1), ((y.floor() + dy).max(0.0) as usize).min(h - 1));
        t.pixels[py * w + px].to_array().map(f32::from)
    };
    let (a, b, c, d) = (one(0.0, 0.0), one(1.0, 0.0), one(0.0, 1.0), one(1.0, 1.0));
    std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
}

fn triangle(to: &mut [f32], size: [usize; 2], scale: f32, clip: [usize; 4], tex: &egui::ColorImage, v: [&egui::epaint::Vertex; 3]) {
    let p = v.map(|v| [v.pos.x * scale, v.pos.y * scale]);
    let edge = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let area = edge(p[0], p[1], p[2]);
    if area == 0.0 {
        return;
    }
    let lo = |i: usize| p.iter().map(|q| q[i]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
    let hi = |i: usize| p.iter().map(|q| q[i]).fold(0.0, f32::max).ceil() as usize;
    let inside = |w: f32, a: [f32; 2], b: [f32; 2]| w > 0.0 || (w == 0.0 && ((b[1] - a[1]) * area.signum() < 0.0 || (b[1] == a[1] && (b[0] - a[0]) * area.signum() > 0.0)));
    for y in lo(1).max(clip[1])..hi(1).min(clip[3]) {
        for x in lo(0).max(clip[0])..hi(0).min(clip[2]) {
            let c = [x as f32 + 0.5, y as f32 + 0.5];
            let w = [edge(p[1], p[2], c) / area, edge(p[2], p[0], c) / area, edge(p[0], p[1], c) / area];
            if !(inside(w[0], p[1], p[2]) && inside(w[1], p[2], p[0]) && inside(w[2], p[0], p[1])) {
                continue;
            }
            let mix = |f: &dyn Fn(&egui::epaint::Vertex) -> f32| w[0] * f(v[0]) + w[1] * f(v[1]) + w[2] * f(v[2]);
            let uv = egui::pos2(mix(&|v| v.uv.x), mix(&|v| v.uv.y));
            let t = texel(tex, uv);
            let src: [f32; 4] = std::array::from_fn(|i| mix(&|v| f32::from(v.color.to_array()[i])) * t[i] / 255.0);
            let at = (y * size[0] + x) * 4;
            for (i, s) in src.iter().enumerate() {
                to[at + i] = s + to[at + i] * (1.0 - src[3] / 255.0);
            }
        }
    }
}

pub fn png(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let stride = w as usize * 4;
    let mut raw = Vec::with_capacity(rgba.len() + h as usize);
    for (y, row) in rgba.chunks_exact(stride).enumerate() {
        raw.push(2);
        raw.extend(row.iter().enumerate().map(|(x, v)| v.wrapping_sub(if y == 0 { 0 } else { rgba[(y - 1) * stride + x] })));
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let head: Vec<u8> = [&w.to_be_bytes()[..], &h.to_be_bytes()[..], &[8, 6, 0, 0, 0]].concat();
    for (kind, body) in [(b"IHDR", head), (b"IDAT", zlib(&raw)), (b"IEND", Vec::new())] {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let from = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(&body);
        let sum = crc(&out[from..]);
        out.extend_from_slice(&sum.to_be_bytes());
    }
    out
}

fn crc(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ u32::from(*x), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 }))
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn low(&mut self, v: u32, n: u32) {
        self.acc |= v << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    fn code(&mut self, v: u32, n: u32) {
        self.low(v.reverse_bits() >> (32 - n), n);
    }

    fn symbol(&mut self, s: u32) {
        match s {
            0..=143 => self.code(0x30 + s, 8),
            144..=255 => self.code(0x190 + s - 144, 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(0xc0 + s - 280, 8),
        }
    }
}

fn zlib(raw: &[u8]) -> Vec<u8> {
    let mut b = Bits { out: vec![0x78, 0x01], ..Bits::default() };
    b.low(0b011, 3);
    let mut i = 0;
    while i < raw.len() {
        let run = if i == 0 { 0 } else { raw[i..].iter().take(258).take_while(|v| **v == raw[i - 1]).count() };
        if run == 258 {
            b.symbol(285);
            b.code(0, 5);
            i += 258;
        } else if run >= 3 {
            let n = run.min(10);
            b.symbol(254 + n as u32);
            b.code(0, 5);
            i += n;
        } else {
            b.symbol(u32::from(raw[i]));
            i += 1;
        }
    }
    b.symbol(256);
    b.low(0, 7);
    let (x, y) = raw.iter().fold((1u32, 0u32), |(x, y), v| {
        let x = (x + u32::from(*v)) % 65_521;
        (x, (y + x) % 65_521)
    });
    b.out.extend_from_slice(&((y << 16) | x).to_be_bytes());
    b.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_written_whole_and_the_same_twice() {
        let ctx = egui::Context::default();
        let mut plates = Plates::default();
        let mut paint = || {
            let out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(40.0, 20.0))), ..Default::default() }, |ui| {
                ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(10.0, 5.0), egui::vec2(20.0, 10.0)), 0.0, egui::Color32::from_rgb(200, 10, 20));
            });
            plates.keep(&out.textures_delta);
            plates.paint(&ctx.tessellate(out.shapes, 1.0), [40, 20], 1.0)
        };
        let (a, b) = (paint(), paint());
        assert_eq!(a, b);
        let px = |x: usize, y: usize| &a[(y * 40 + x) * 4..][..4];
        assert_eq!((px(20, 10), px(2, 2)[0]), (&[200, 10, 20, 255][..], 0));
        assert_eq!(&png(&a, 40, 20)[1..4], b"PNG");
        assert_eq!(crc(b"IEND"), 0xae42_6082);
    }
}
