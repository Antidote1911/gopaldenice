//! Tout le rendu : décor de Marseille, personnages articulés, boss, interface.
//! Aucune image : uniquement des formes vectorielles avec contours, en deux passes
//! (silhouette sombre agrandie, puis couleurs par-dessus).

use crate::boss::{BState, Boss, Paw, PawMode};
use crate::game::*;
use crate::level::*;
use crate::pad::{self, B};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

#[path = "gfx_futur.rs"]
mod futur;

type P2 = (f32, f32);

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r, g, b, 255)
}
fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::from_rgba(r, g, b, a)
}
fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}
fn shade(c: Color, k: f32) -> Color {
    Color::new(c.r * k, c.g * k, c.b * k, c.a)
}
fn hash(i: i32) -> u32 {
    let mut x = (i as u32) ^ 0x9e37_79b9;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    x = x.wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}
fn r(x: f32, y: f32, w: f32, h: f32, c: Color) {
    draw_rectangle(x, y, w, h, c);
}
fn tri(a: P2, b: P2, c: P2, col: Color) {
    draw_triangle(vec2(a.0, a.1), vec2(b.0, b.1), vec2(c.0, c.1), col);
}

/// Ellipse lisse (le nombre de facettes suit la taille). Rotation en radians.
fn draw_ellipse(x: f32, y: f32, rx: f32, ry: f32, rot: f32, c: Color) {
    let n = ((rx.max(ry) * 2.2) as usize).clamp(14, 80);
    let (s, co) = rot.sin_cos();
    let pt = |i: usize| {
        let a = i as f32 / n as f32 * TAU;
        let (px, py) = (a.cos() * rx, a.sin() * ry);
        vec2(x + px * co - py * s, y + px * s + py * co)
    };
    let center = vec2(x, y);
    let mut prev = pt(0);
    for i in 1..=n {
        let cur = pt(i);
        draw_triangle(center, prev, cur, c);
        prev = cur;
    }
}
fn draw_circle(x: f32, y: f32, rad: f32, c: Color) {
    draw_ellipse(x, y, rad, rad, 0.0, c);
}
/// Trait à bouts ronds.
fn cap(a: P2, b: P2, w: f32, c: Color) {
    draw_line(a.0, a.1, b.0, b.1, w, c);
    draw_circle(a.0, a.1, w / 2.0, c);
    draw_circle(b.0, b.1, w / 2.0, c);
}
fn lerp2(a: P2, b: P2, t: f32) -> P2 {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// Articulation intermédiaire (genou, coude) entre deux points, par cinématique inverse.
fn ik(a: P2, b: P2, l1: f32, l2: f32, bend: f32) -> P2 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = (dx * dx + dy * dy).sqrt().max(0.001);
    let dc = d.min(l1 + l2 - 0.01);
    let t = (l1 * l1 - l2 * l2 + dc * dc) / (2.0 * dc);
    let h = (l1 * l1 - t * t).max(0.0).sqrt();
    let (ux, uy) = (dx / d, dy / d);
    (a.0 + ux * t - uy * h * bend, a.1 + uy * t + ux * h * bend)
}

const OUT: Color = Color::new(0.14, 0.09, 0.12, 1.0);

/// Pinceau à deux passes : `out` dessine la silhouette agrandie de `g`, sinon la couleur.
#[derive(Clone, Copy)]
struct Pen {
    out: bool,
    flash: bool,
    g: f32,
}

impl Pen {
    fn col(&self, c: Color) -> Color {
        if self.out {
            OUT
        } else if self.flash {
            mix(c, WHITE, 0.8)
        } else {
            c
        }
    }
    fn grow(&self) -> f32 {
        if self.out {
            self.g
        } else {
            0.0
        }
    }
    fn ell(&self, x: f32, y: f32, rx: f32, ry: f32, c: Color) {
        draw_ellipse(x, y, rx + self.grow(), ry + self.grow(), 0.0, self.col(c));
    }
    fn rell(&self, x: f32, y: f32, rx: f32, ry: f32, rot: f32, c: Color) {
        draw_ellipse(x, y, rx + self.grow(), ry + self.grow(), rot, self.col(c));
    }
    fn line(&self, a: P2, b: P2, w: f32, c: Color) {
        cap(a, b, w + 2.0 * self.grow(), self.col(c));
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        let g = self.grow();
        r(x - g, y - g, w + 2.0 * g, h + 2.0 * g, self.col(c));
    }
    fn tri(&self, a: P2, b: P2, c: P2, col: Color) {
        tri(a, b, c, self.col(col));
        if self.out {
            let w = self.g * 2.0;
            cap(a, b, w, OUT);
            cap(b, c, w, OUT);
            cap(c, a, w, OUT);
        }
    }
    /// Détail intérieur : seulement en passe couleur.
    fn fill(&self) -> bool {
        !self.out
    }
}

/// Dessine une forme en deux passes (contour puis couleur).
fn outlined(g: f32, flash: bool, f: impl Fn(&Pen)) {
    f(&Pen { out: true, flash, g });
    f(&Pen { out: false, flash, g });
}

/// Empile une transformation locale (translation, rotation, miroir horizontal).
fn push(x: f32, y: f32, rot: f32, sx: f32) {
    let gl = unsafe { get_internal_gl() }.quad_gl;
    gl.push_model_matrix(Mat4::from_translation(vec3(x, y, 0.0)) * Mat4::from_rotation_z(rot) * Mat4::from_scale(vec3(sx, 1.0, 1.0)));
}
/// Empile un simple changement d'échelle.
fn push_scale(s: f32) {
    let gl = unsafe { get_internal_gl() }.quad_gl;
    gl.push_model_matrix(Mat4::from_scale(vec3(s, s, 1.0)));
}
fn pop() {
    unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
}

/// Texte en pleine résolution, positionné en coordonnées virtuelles (480x270).
pub struct Txt<'a> {
    pub font: &'a Font,
    pub ox: f32,
    pub oy: f32,
    pub s: f32,
}

impl Txt<'_> {
    pub fn put(&self, text: &str, x: f32, y: f32, size: f32, col: Color, center: bool) {
        let fs = (size * self.s).round().max(6.0) as u16;
        let mut px = self.ox + x * self.s;
        if center {
            px -= measure_text(text, Some(self.font), fs, 1.0).width / 2.0;
        }
        let py = self.oy + y * self.s;
        let o = (self.s * 0.5).max(1.0);
        let shadow = Color::new(0.0, 0.0, 0.0, col.a);
        for (dx, dy) in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o), (o, o * 1.6)] {
            draw_text_ex(text, px + dx, py + dy, TextParams { font: Some(self.font), font_size: fs, color: shadow, ..Default::default() });
        }
        draw_text_ex(text, px, py, TextParams { font: Some(self.font), font_size: fs, color: col, ..Default::default() });
    }
}

// ---------------------------------------------------------------- décor

/// Fond en parallaxe : ciel, rade, Bonne Mère, immeubles, barques du port.
fn background(cam: f32, time: f32, dusk: f32) {
    let top = mix(rgb(52, 132, 228), rgb(46, 20, 62), dusk);
    let mid = mix(rgb(150, 205, 245), rgb(190, 70, 80), dusk);
    let bot = mix(rgb(255, 232, 190), rgb(250, 150, 60), dusk);
    for i in 0..64 {
        let t = i as f32 / 63.0;
        let c = if t < 0.6 { mix(top, mid, t / 0.6) } else { mix(mid, bot, (t - 0.6) / 0.4) };
        r(0.0, i as f32 * 3.0, VW, 3.2, c);
    }
    // Soleil et halo.
    let (sx, sy) = (392.0, 46.0 + dusk * 70.0);
    for i in 0..7 {
        draw_circle(sx, sy, 46.0 - i as f32 * 4.5, Color::new(1.0, 0.95, 0.7, 0.045));
    }
    draw_circle(sx, sy, 15.0, mix(rgb(255, 247, 210), rgb(255, 190, 110), dusk));
    draw_circle(sx - 3.0, sy - 3.0, 9.0, Color::new(1.0, 1.0, 0.95, 0.5));
    // Nuages.
    let cloud = mix(rgb(255, 255, 255), rgb(255, 170, 150), dusk);
    for i in 0..6 {
        let x = (i as f32 * 120.0 + 30.0 - cam * 0.03 - time * 2.5).rem_euclid(VW + 160.0) - 80.0;
        let y = 24.0 + (hash(i) % 46) as f32;
        let s = 0.7 + (hash(i * 3) % 60) as f32 / 100.0;
        for (dx, dy, rx, ry) in [(0.0, 0.0, 26.0, 7.0), (-14.0, -4.0, 13.0, 7.0), (4.0, -8.0, 15.0, 9.0), (18.0, -3.0, 12.0, 6.0)] {
            draw_ellipse(x + dx * s, y + dy * s + 1.5, rx * s, ry * s, 0.0, Color::new(cloud.r * 0.8, cloud.g * 0.82, cloud.b * 0.9, 0.5));
            draw_ellipse(x + dx * s, y + dy * s, rx * s, ry * s * 0.9, 0.0, Color::new(cloud.r, cloud.g, cloud.b, 0.85));
        }
    }
    // La rade.
    let sea_a = mix(rgb(70, 150, 210), rgb(120, 70, 110), dusk);
    let sea_b = mix(rgb(35, 105, 180), rgb(50, 40, 100), dusk);
    for i in 0..30 {
        r(0.0, 150.0 + i as f32 * 4.0, VW, 4.2, mix(sea_a, sea_b, i as f32 / 29.0));
    }
    for i in 0..26 {
        let x = (i as f32 * 41.0 + time * (4.0 + (i % 3) as f32 * 2.0)).rem_euclid(VW + 40.0) - 20.0;
        let y = 153.0 + (hash(i) % 30) as f32;
        let w = 5.0 + (hash(i * 5) % 12) as f32;
        r(x, y, w, 0.7, Color::new(1.0, 1.0, 1.0, 0.25 + 0.2 * (time * 2.0 + i as f32).sin()));
    }
    // Reflet du soleil.
    for i in 0..10 {
        let w = 8.0 + i as f32 * 3.0 + (time * 3.0 + i as f32).sin() * 3.0;
        r(sx - w / 2.0, 152.0 + i as f32 * 3.0, w, 1.0, Color::new(1.0, 0.95, 0.75, 0.28));
    }
    // Îles du Frioul et château d'If.
    let ix = 110.0 - cam * 0.04;
    let rock = mix(rgb(200, 190, 170), rgb(110, 70, 90), dusk);
    draw_ellipse(ix + 60.0, 152.0, 60.0, 5.0, 0.0, shade(rock, 0.92));
    draw_ellipse(ix, 152.0, 34.0, 6.0, 0.0, rock);
    r(ix - 9.0, 141.0, 18.0, 8.0, shade(rock, 1.06));
    r(ix - 12.0, 138.0, 5.0, 11.0, shade(rock, 1.1));
    r(ix + 7.0, 138.0, 5.0, 11.0, shade(rock, 1.1));
    r(ix - 9.0, 144.0, 18.0, 0.8, shade(rock, 0.8));
    // La colline et Notre-Dame de la Garde.
    let hx = 330.0 - cam * 0.08;
    let hill = mix(rgb(118, 150, 118), rgb(80, 50, 80), dusk);
    draw_ellipse(hx, 190.0, 180.0, 66.0, 0.0, hill);
    draw_ellipse(hx - 60.0, 196.0, 110.0, 44.0, 0.0, shade(hill, 1.1));
    for i in 0..40 {
        let a = (hash(i * 11) % 1000) as f32 / 1000.0;
        let b = (hash(i * 17) % 1000) as f32 / 1000.0;
        let (tx, ty) = (hx - 150.0 + a * 300.0, 150.0 + b * 40.0);
        if ((tx - hx) / 180.0).powi(2) + ((ty - 190.0) / 66.0).powi(2) < 0.9 {
            draw_ellipse(tx, ty, 4.0, 2.6, 0.0, shade(hill, 0.84));
        }
    }
    let stone = mix(rgb(238, 226, 200), rgb(190, 120, 110), dusk);
    r(hx - 20.0, 120.0, 36.0, 8.0, shade(stone, 0.9));
    r(hx - 17.0, 110.0, 30.0, 11.0, stone);
    for i in 0..3 {
        r(hx - 17.0, 112.5 + i as f32 * 3.0, 30.0, 0.9, shade(stone, 0.78));
    }
    draw_ellipse(hx - 9.0, 110.0, 6.0, 5.0, 0.0, shade(stone, 0.95));
    r(hx + 2.0, 92.0, 9.0, 20.0, stone);
    for i in 0..5 {
        r(hx + 2.0, 94.0 + i as f32 * 3.6, 9.0, 0.9, shade(stone, 0.78));
    }
    r(hx + 4.5, 95.5, 1.6, 3.5, shade(stone, 0.55));
    r(hx + 7.0, 95.5, 1.6, 3.5, shade(stone, 0.55));
    tri((hx + 1.0, 92.0), (hx + 12.0, 92.0), (hx + 6.5, 87.0), shade(stone, 0.92));
    draw_circle(hx + 6.5, 82.0, 4.5, Color::new(1.0, 0.85, 0.3, 0.25));
    r(hx + 5.6, 80.0, 1.8, 8.0, rgb(250, 205, 60));
    draw_circle(hx + 6.5, 79.3, 1.5, rgb(255, 220, 90));
    // Voile atmosphérique sur les lointains.
    r(0.0, 0.0, VW, 215.0, Color::new(bot.r, bot.g, bot.b, 0.10));

    buildings(cam, dusk);

    // Barques (pointus) et leurs mâts.
    let off = cam * 0.55;
    let i0 = (off / 76.0).floor() as i32 - 1;
    for i in i0..i0 + 9 {
        let x = i as f32 * 76.0 - off + (hash(i) % 20) as f32;
        let bob = (time * 1.5 + i as f32).sin() * 1.2;
        let tilt = (time * 1.1 + i as f32 * 2.0).sin() * 0.03;
        let mh = 36.0 + (hash(i * 5) % 28) as f32;
        let hc = [rgb(205, 58, 50), rgb(245, 245, 235), rgb(45, 105, 185), rgb(60, 150, 120)][(hash(i * 9) % 4) as usize];
        push(x, 234.0 + bob, tilt, 1.0);
        r(-0.8, -mh, 1.6, mh, rgb(92, 72, 60));
        draw_line(0.0, -mh + 1.0, 16.0, -2.0, 0.5, rgba(60, 50, 50, 200));
        draw_line(0.0, -mh + 1.0, -15.0, -2.0, 0.5, rgba(60, 50, 50, 200));
        tri((0.8, -mh + 2.0), (0.8, -mh + 7.0), (7.0, -mh + 4.5), rgb(215, 40, 45));
        tri((-17.0, -4.0), (17.0, -4.0), (13.0, 3.0), hc);
        tri((-17.0, -4.0), (13.0, 3.0), (-13.0, 3.0), hc);
        tri((17.0, -4.0), (21.0, -6.5), (15.0, -1.0), hc);
        r(-17.0, -4.6, 34.5, 1.3, rgb(250, 250, 240));
        r(-13.0, 1.6, 26.0, 1.4, shade(hc, 0.72));
        r(-6.0, -8.0, 9.0, 3.6, rgb(240, 235, 220));
        r(-4.5, -7.2, 2.0, 1.6, rgb(70, 90, 120));
        r(-1.5, -7.2, 2.0, 1.6, rgb(70, 90, 120));
        pop();
    }
    // L'eau du port au premier plan.
    let w_a = mix(rgb(40, 118, 190), rgb(60, 50, 110), dusk);
    let w_b = mix(rgb(20, 70, 140), rgb(30, 25, 70), dusk);
    for i in 0..10 {
        r(0.0, 235.0 + i as f32 * 4.0, VW, 4.2, mix(w_a, w_b, i as f32 / 9.0));
    }
    for i in 0..22 {
        let ph = time * 1.6 + i as f32 * 1.7;
        let x = (i as f32 * 37.0 - cam * 0.8 + ph.sin() * 6.0).rem_euclid(VW + 30.0) - 15.0;
        let y = 238.0 + (hash(i * 13) % 30) as f32;
        let w = 8.0 + (hash(i * 7) % 12) as f32;
        r(x, y, w, 0.8, Color::new(1.0, 1.0, 1.0, 0.22 + 0.14 * ph.cos()));
        r(x + 2.0, y + 1.2, w * 0.6, 0.6, Color::new(0.0, 0.1, 0.3, 0.2));
    }
}

/// Façades du Vieux-Port : volets, balcons, corniches, toits de tuiles.
fn buildings(cam: f32, dusk: f32) {
    let pal = [rgb(240, 204, 146), rgb(234, 174, 124), rgb(246, 226, 176), rgb(224, 154, 114), rgb(242, 196, 166), rgb(230, 214, 190)];
    let shut = [rgb(70, 132, 152), rgb(92, 142, 96), rgb(165, 84, 62), rgb(60, 96, 150)];
    let tint = |c: Color| mix(c, rgb(150, 70, 90), dusk * 0.45);
    let off = cam * 0.3;
    let i0 = (off / 46.0).floor() as i32 - 1;
    for i in i0..i0 + 13 {
        let x = i as f32 * 46.0 - off;
        let hg = 54.0 + (hash(i) % 46) as f32;
        let y0 = 202.0 - hg;
        let wall = tint(pal[(hash(i * 7) % 6) as usize]);
        let sc = tint(shut[(hash(i * 3) % 4) as usize]);
        let w = 44.0;
        r(x, y0, w, hg + 50.0, wall);
        r(x, y0, 3.0, hg + 50.0, shade(wall, 1.06));
        r(x + w - 4.0, y0, 4.0, hg + 50.0, shade(wall, 0.86));
        // Toit de tuiles, génoise et cheminée.
        let roof = tint(rgb(196, 98, 66));
        r(x - 1.5, y0 - 5.0, w + 3.0, 5.0, roof);
        for k in 0..12 {
            r(x - 1.0 + k as f32 * 3.9, y0 - 5.0, 0.7, 5.0, shade(roof, 0.78));
        }
        r(x - 1.5, y0 - 5.6, w + 3.0, 1.0, shade(roof, 1.15));
        r(x - 1.5, y0, w + 3.0, 1.4, shade(wall, 0.7));
        if hash(i * 23) % 2 == 0 {
            let cx = x + 6.0 + (hash(i * 29) % 26) as f32;
            r(cx, y0 - 12.0, 5.0, 8.0, shade(wall, 0.92));
            r(cx - 0.8, y0 - 13.0, 6.6, 1.6, shade(roof, 0.9));
        }
        // Fenêtres.
        let balcony = hash(i * 31) % 3 == 0;
        let mut wy = y0 + 8.0;
        let mut floor = 0;
        while wy < 196.0 {
            r(x, wy + 12.5, w - 4.0, 0.8, shade(wall, 0.88));
            for k in 0..3 {
                let wx = x + 6.0 + k as f32 * 12.5;
                let closed = hash(i * 131 + floor * 17 + k) % 6 == 0;
                r(wx - 0.8, wy - 0.8, 7.6, 11.6, shade(wall, 1.12));
                if closed {
                    r(wx, wy, 6.0, 10.0, sc);
                    for l in 0..5 {
                        r(wx, wy + 1.0 + l as f32 * 2.0, 6.0, 0.6, shade(sc, 0.75));
                    }
                    r(wx + 2.8, wy, 0.5, 10.0, shade(sc, 0.6));
                } else {
                    r(wx, wy, 6.0, 10.0, mix(rgb(52, 66, 92), rgb(250, 200, 110), dusk * (hash(i * 53 + floor * 7 + k) % 2) as f32 * 0.8));
                    tri((wx, wy + 6.0), (wx + 4.0, wy), (wx, wy), Color::new(1.0, 1.0, 1.0, 0.16));
                    r(wx + 2.75, wy, 0.5, 10.0, shade(wall, 1.1));
                    r(wx, wy + 4.8, 6.0, 0.5, shade(wall, 1.1));
                    // Volets ouverts de chaque côté.
                    r(wx - 2.6, wy, 2.4, 10.0, sc);
                    r(wx + 6.2, wy, 2.4, 10.0, sc);
                    r(wx - 2.6, wy, 0.6, 10.0, shade(sc, 0.72));
                    r(wx + 8.0, wy, 0.6, 10.0, shade(sc, 0.72));
                }
                if balcony && floor % 2 == 1 {
                    r(wx - 3.0, wy + 10.0, 12.0, 1.0, rgb(50, 52, 60));
                    r(wx - 3.0, wy + 5.5, 12.0, 0.6, rgb(50, 52, 60));
                    for l in 0..5 {
                        r(wx - 3.0 + l as f32 * 2.85, wy + 5.5, 0.5, 4.6, rgb(50, 52, 60));
                    }
                }
            }
            wy += 17.0;
            floor += 1;
        }
    }
}

/// Profondeur d'une tuile sous la surface (pour assombrir les fondations).
fn depth(lv: &Level, c: i32, row: i32) -> i32 {
    (1..10).find(|&k| !matches!(lv.get(c, row - k), Tile::Solid | Tile::Top)).unwrap_or(10)
}

fn tiles(lv: &Level, cam: f32) {
    let c0 = (cam / TILE).floor() as i32 - 1;
    let stone = rgb(190, 160, 120);
    let joint = rgb(138, 110, 82);
    for c in c0..c0 + 33 {
        // Deux rangées de plus sous l'écran, pour les secousses de caméra.
        for row in 0..ROWS as i32 + 2 {
            let (x, y) = (c as f32 * TILE, row as f32 * TILE);
            let h = hash(c * 71 + row * 13);
            match lv.get(c, row.min(ROWS as i32 - 1)) {
                Tile::Empty => {}
                Tile::Top if row < ROWS as i32 => {
                    r(x, y, TILE, TILE, stone);
                    // Dalle de quai en pierre claire, avec son rebord.
                    r(x, y, TILE, 5.5, rgb(228, 212, 182));
                    r(x, y, TILE, 1.2, rgb(252, 244, 222));
                    r(x, y + 4.2, TILE, 1.3, rgb(196, 178, 148));
                    r(x, y + 5.5, TILE, 1.0, rgb(120, 96, 72));
                    r(x, y + 6.5, TILE, 2.0, Color::new(0.0, 0.0, 0.0, 0.14));
                    if c % 2 == 0 {
                        r(x, y + 0.6, 0.7, 4.6, rgb(176, 158, 130));
                    }
                    if h % 5 == 0 {
                        r(x + 4.0 + (h % 7) as f32, y + 2.2, 2.0, 0.6, rgb(200, 184, 156));
                    }
                    r(x + if row % 2 == 0 { 4.0 } else { 12.0 }, y + 8.5, 0.8, 7.5, joint);
                    // Bords verticaux exposés.
                    if !matches!(lv.get(c - 1, row), Tile::Solid | Tile::Top) {
                        r(x, y, 1.2, TILE, rgb(240, 226, 198));
                    }
                    if !matches!(lv.get(c + 1, row), Tile::Solid | Tile::Top) {
                        r(x + TILE - 1.5, y, 1.5, TILE, Color::new(0.0, 0.0, 0.0, 0.25));
                    }
                }
                Tile::Solid | Tile::Top => {
                    if c < 0 || c >= COLS as i32 {
                        continue;
                    }
                    let k = 1.0 - (h % 9) as f32 * 0.012;
                    r(x, y, TILE, TILE, shade(stone, k));
                    // Deux assises de pierre par tuile, joints décalés, relief léger.
                    for half in 0..2 {
                        let yy = y + half as f32 * 8.0;
                        let o = if (row * 2 + half) % 2 == 0 { 4.0 } else { 12.0 };
                        r(x, yy, TILE, 0.8, shade(stone, 1.12));
                        r(x, yy + 7.2, TILE, 0.8, joint);
                        r(x + o, yy, 0.8, 7.6, joint);
                        r(x + o + 0.8, yy + 0.8, 0.6, 6.4, shade(stone, 1.1));
                    }
                    if h % 11 == 0 {
                        r(x + 3.0 + (h % 8) as f32, y + 3.0, 2.5, 1.2, shade(stone, 0.88));
                    }
                    let d = depth(lv, c, row.min(ROWS as i32 - 1)) + (row - ROWS as i32 + 1).max(0);
                    r(x, y, TILE, TILE, Color::new(0.1, 0.05, 0.1, (d as f32 * 0.035).min(0.4)));
                    if !matches!(lv.get(c - 1, row), Tile::Solid | Tile::Top) {
                        r(x, y, 1.2, TILE, Color::new(1.0, 0.95, 0.85, 0.3));
                    }
                    if !matches!(lv.get(c + 1, row), Tile::Solid | Tile::Top) {
                        r(x + TILE - 1.5, y, 1.5, TILE, Color::new(0.0, 0.0, 0.0, 0.25));
                    }
                }
                Tile::Plat => {
                    // Auvent rayé de terrasse, avec lambrequin festonné.
                    r(x, y + 5.0, TILE, 4.0, Color::new(0.0, 0.0, 0.0, 0.12));
                    for k in 0..4 {
                        let red = (k + c * 4) % 2 == 0;
                        let col = if red { rgb(212, 56, 52) } else { rgb(250, 246, 234) };
                        let xx = x + k as f32 * 4.0;
                        r(xx, y, 4.0, 5.0, col);
                        r(xx, y, 4.0, 1.0, shade(col, 1.12));
                        draw_ellipse(xx + 2.0, y + 5.0, 2.0, 1.8, 0.0, shade(col, 0.9));
                    }
                    r(x, y - 0.8, TILE, 1.0, rgb(92, 84, 86));
                    if c % 2 == 0 {
                        r(x + 7.2, y + 5.0, 1.2, 5.0, rgb(92, 84, 86));
                    }
                }
            }
        }
    }
}

fn decos(lv: &Level, cam: f32, time: f32, dusk: f32) {
    for &(k, x, y) in &lv.decos {
        if x < cam - 50.0 || x > cam + VW + 50.0 {
            continue;
        }
        draw_ellipse(x, y + 0.5, 9.0, 1.6, 0.0, Color::new(0.0, 0.0, 0.0, 0.18));
        if k == 0 {
            // Palmier : tronc annelé légèrement courbe, palmes qui se balancent.
            let top = (x + 3.0, y - 44.0);
            for i in 0..11 {
                let u = i as f32 / 10.0;
                let px = x + (u * 1.6).sin() * 3.0;
                let py = y - u * 43.0;
                let w = 5.4 - u * 1.8;
                draw_ellipse(px, py, w / 2.0 + 0.6, 2.9, 0.0, OUT);
                draw_ellipse(px, py, w / 2.0, 2.4, 0.0, if i % 2 == 0 { rgb(150, 108, 74) } else { rgb(124, 88, 62) });
            }
            let sway = (time * 1.3 + x * 0.05).sin();
            for (i, a) in [-2.75f32, -2.2, -1.57, -0.95, -0.4, 0.25, 2.9].iter().enumerate() {
                let len = 22.0 + (i % 3) as f32 * 3.0;
                let droop = 9.0 + (i % 2) as f32 * 3.0;
                let a = a + sway * 0.05;
                let mut prev = top;
                for s in 1..=6 {
                    let u = s as f32 / 6.0;
                    let pt = (top.0 + a.cos() * len * u + sway * 1.5 * u, top.1 + a.sin() * len * u * 0.6 + droop * u * u);
                    let w = 4.6 * (1.0 - u * 0.75);
                    cap(prev, pt, w + 1.0, rgb(30, 86, 50));
                    cap(prev, pt, w, if i % 2 == 0 { rgb(58, 150, 78) } else { rgb(80, 172, 90) });
                    prev = pt;
                }
            }
            draw_circle(top.0 - 1.5, top.1 + 2.0, 2.0, rgb(150, 100, 50));
            draw_circle(top.0 + 2.0, top.1 + 2.5, 1.8, rgb(170, 115, 55));
        } else {
            // Lampadaire à deux lanternes.
            let iron = rgb(44, 54, 64);
            r(x - 2.2, y - 3.0, 4.4, 3.0, iron);
            r(x - 1.0, y - 42.0, 2.0, 40.0, iron);
            r(x - 0.4, y - 42.0, 0.6, 40.0, rgb(84, 98, 112));
            cap((x - 7.0, y - 41.0), (x + 7.0, y - 41.0), 1.4, iron);
            for s in [-1.0f32, 1.0] {
                let lx = x + s * 7.0;
                draw_circle(lx, y - 37.0, 7.0 + dusk * 5.0, Color::new(1.0, 0.9, 0.5, 0.10 + dusk * 0.15));
                r(lx - 0.4, y - 41.0, 0.8, 2.0, iron);
                draw_ellipse(lx, y - 36.5, 2.6, 3.2, 0.0, iron);
                draw_ellipse(lx, y - 36.5, 2.0, 2.6, 0.0, rgb(255, 242, 190));
                r(lx - 2.4, y - 39.8, 4.8, 1.0, iron);
            }
        }
    }
    for &(x, y, _) in &lv.signs {
        r(x - 1.8, y - 30.0, 3.6, 30.0, OUT);
        r(x - 1.2, y - 30.0, 2.4, 30.0, rgb(120, 88, 64));
        r(x - 37.0, y - 45.0, 74.0, 18.0, OUT);
        r(x - 36.0, y - 44.0, 72.0, 16.0, rgb(244, 240, 228));
        r(x - 34.5, y - 42.5, 69.0, 13.0, rgb(34, 82, 160));
        r(x - 34.5, y - 42.5, 69.0, 2.0, rgb(60, 112, 190));
    }
}

// ---------------------------------------------------------------- objets

fn weapon_icon(w: Weapon, x: f32, y: f32) {
    match w {
        Weapon::Olive => {
            draw_ellipse(x, y, 2.6, 3.3, 0.0, rgb(58, 78, 38));
            draw_ellipse(x - 0.7, y - 1.0, 0.9, 1.2, 0.0, rgb(160, 190, 100));
        }
        Weapon::Pastis => {
            r(x - 2.0, y - 1.5, 4.0, 5.6, rgb(250, 250, 235));
            r(x - 0.9, y - 5.0, 1.8, 3.6, rgb(250, 250, 235));
            r(x - 2.0, y + 0.6, 4.0, 2.0, rgb(250, 205, 70));
        }
        Weapon::Sardine => {
            draw_ellipse(x - 0.5, y, 4.6, 2.0, 0.0, rgb(226, 236, 246));
            tri((x + 3.0, y), (x + 6.2, y - 2.6), (x + 6.2, y + 2.6), rgb(226, 236, 246));
            draw_circle(x - 3.0, y - 0.4, 0.7, BLACK);
        }
        Weapon::Petanque => {
            draw_circle(x, y, 3.9, rgb(86, 92, 104));
            draw_circle(x, y, 3.0, rgb(150, 158, 170));
            draw_circle(x - 1.0, y - 1.2, 1.2, rgb(236, 240, 246));
        }
        Weapon::Flamme => {
            // Bonbonne rouge, buse et petite flamme.
            r(x - 4.4, y - 2.6, 4.4, 6.0, rgb(196, 40, 36));
            r(x - 4.4, y - 2.6, 1.2, 6.0, rgb(240, 110, 90));
            r(x - 3.4, y - 3.6, 2.4, 1.2, rgb(70, 70, 80));
            r(x, y - 0.6, 3.6, 1.6, rgb(70, 70, 80));
            draw_circle(x + 4.8, y + 0.2, 1.8, rgb(255, 140, 30));
            draw_circle(x + 4.6, y + 0.2, 0.9, rgb(255, 236, 120));
        }
    }
}

fn pick_icon(kind: PickKind, x: f32, y: f32, time: f32) {
    match kind {
        PickKind::Olive => outlined(0.6, false, |p| {
            p.ell(x, y, 3.2, 4.0, rgb(62, 84, 42));
            if p.fill() {
                draw_ellipse(x + 0.6, y + 0.8, 2.2, 2.8, 0.0, rgb(48, 66, 34));
                draw_ellipse(x - 0.9, y - 1.3, 1.0, 1.5, 0.0, rgb(170, 200, 110));
                cap((x, y - 4.0), (x + 1.2, y - 5.6), 0.6, rgb(90, 70, 40));
            }
        }),
        PickKind::Joint => {
            outlined(0.6, false, |p| {
                p.line((x - 5.5, y + 3.0), (x + 4.5, y - 2.6), 2.6, rgb(250, 250, 240));
                if p.fill() {
                    cap((x - 5.5, y + 3.0), (x - 3.4, y + 1.8), 2.6, rgb(226, 196, 146));
                    draw_circle(x + 5.0, y - 2.9, 1.5, rgb(255, 120, 30));
                    draw_circle(x + 5.2, y - 3.0, 0.7, rgb(255, 230, 120));
                }
            });
            for i in 0..4 {
                let u = (time * 0.7 + i as f32 * 0.25).fract();
                let sx = x + 6.0 + (time * 3.0 + i as f32 * 2.0).sin() * 2.0 * u;
                draw_circle(sx, y - 4.0 - u * 13.0, 1.0 + u * 2.2, Color::new(0.9, 0.95, 0.9, 0.5 * (1.0 - u)));
            }
        }
        PickKind::Bouteille => outlined(0.6, false, |p| {
            p.rect(x - 3.0, y - 3.0, 6.0, 10.0, rgb(40, 132, 72));
            p.rect(x - 1.2, y - 8.0, 2.4, 6.0, rgb(40, 132, 72));
            p.rect(x - 1.6, y - 9.2, 3.2, 1.6, rgb(206, 172, 60));
            if p.fill() {
                r(x - 3.0, y - 0.5, 6.0, 4.6, rgb(250, 222, 92));
                r(x - 3.0, y + 0.8, 6.0, 1.0, rgb(40, 90, 170));
                r(x - 2.2, y - 2.4, 1.0, 9.0, Color::new(1.0, 1.0, 1.0, 0.4));
                r(x + 1.6, y - 3.0, 1.4, 10.0, Color::new(0.0, 0.0, 0.0, 0.18));
            }
        }),
        PickKind::PanBagnat => outlined(0.6, false, |p| {
            p.ell(x, y + 2.2, 7.0, 3.4, rgb(214, 160, 92));
            p.rect(x - 6.6, y - 0.8, 13.2, 2.4, rgb(92, 172, 72));
            p.ell(x, y - 3.0, 7.0, 4.0, rgb(232, 182, 108));
            if p.fill() {
                r(x - 5.2, y - 1.2, 3.6, 1.6, rgb(222, 60, 50));
                r(x + 0.8, y - 1.2, 3.2, 1.6, rgb(250, 246, 222));
                draw_circle(x - 0.4, y - 0.4, 0.9, rgb(40, 40, 50));
                draw_ellipse(x - 2.0, y - 4.6, 3.0, 1.2, 0.0, rgb(248, 214, 156));
            }
        }),
        PickKind::Arme(w) => {
            let c = match w {
                Weapon::Pastis => rgb(240, 200, 50),
                Weapon::Sardine => rgb(70, 140, 220),
                Weapon::Flamme => rgb(236, 110, 40),
                _ => rgb(170, 175, 185),
            };
            outlined(0.7, false, |p| {
                p.rect(x - 7.0, y - 6.0, 14.0, 12.0, c);
                if p.fill() {
                    r(x - 7.0, y - 6.0, 14.0, 2.0, Color::new(1.0, 1.0, 1.0, 0.45));
                    r(x - 7.0, y + 4.0, 14.0, 2.0, Color::new(0.0, 0.0, 0.0, 0.22));
                    r(x - 7.0, y - 6.0, 1.4, 12.0, Color::new(1.0, 1.0, 1.0, 0.25));
                    for (cx, cy) in [(-5.6, -4.6), (5.6, -4.6), (-5.6, 4.6), (5.6, 4.6)] {
                        draw_circle(x + cx, y + cy, 0.6, rgb(50, 50, 60));
                    }
                }
            });
            weapon_icon(w, x, y + 0.5);
        }
        PickKind::Trott => {}
    }
}

/// Trottinette autour de l'origine locale (roues posées en y = 0). `spin` : angle des roues.
fn scooter(deck_sx: f32, spin: f32) {
    let w = 9.0 * deck_sx;
    let teal = rgb(56, 204, 192);
    outlined(0.6, false, |p| {
        p.line((w * 0.86, -3.0), (w * 0.86 + 2.2, -18.0), 1.4, rgb(196, 202, 212));
        p.line((w * 0.86 + 0.4, -18.6), (w * 0.86 + 4.6, -18.2), 1.5, rgb(44, 44, 50));
        p.line((-w * 0.9, -2.6), (w * 0.8, -2.6), 1.8, teal);
        p.line((-w, -3.6), (-w * 0.6, -2.8), 1.4, teal);
        for s in [-1.0f32, 1.0] {
            p.ell(w * s, -2.0, 2.1, 2.1, rgb(40, 40, 46));
            if p.fill() {
                draw_circle(w * s, -2.0, 1.1, rgb(230, 232, 236));
                for k in 0..3 {
                    let a = spin + k as f32 * TAU / 3.0;
                    draw_line(w * s, -2.0, w * s + a.cos() * 1.8, -2.0 + a.sin() * 1.8, 0.4, rgb(90, 90, 100));
                }
            }
        }
        if p.fill() {
            r(-w.abs() * 0.7, -3.4, w.abs() * 1.2, 0.5, Color::new(1.0, 1.0, 1.0, 0.5));
        }
    });
}

/// Étoile scintillante à quatre branches.
fn sparkle(x: f32, y: f32, s: f32, c: Color) {
    tri((x - s, y), (x + s, y), (x, y - s * 0.28), c);
    tri((x - s, y), (x + s, y), (x, y + s * 0.28), c);
    tri((x, y - s), (x, y + s), (x - s * 0.28, y), c);
    tri((x, y - s), (x, y + s), (x + s * 0.28, y), c);
}

fn pickups(g: &Game) {
    for k in &g.picks {
        if k.x < g.cam_x - 20.0 || k.x > g.cam_x + VW + 20.0 {
            continue;
        }
        let ph = g.time * 4.0 + k.x * 0.1;
        let bob = if k.fall { 0.0 } else { ph.sin() * 1.6 };
        if !k.fall {
            draw_ellipse(k.x, k.y + 9.5, 4.5 - bob * 0.4, 1.2, 0.0, Color::new(0.0, 0.0, 0.0, 0.2));
        }
        if k.kind == PickKind::Trott {
            draw_circle(k.x, k.y + bob, 13.0, Color::new(1.0, 1.0, 0.8, 0.18));
            push(k.x, k.y + 9.0 + bob, 0.0, 1.0);
            scooter(1.0, g.time * 3.0);
            pop();
        } else {
            if k.kind != PickKind::Olive {
                let pulse = 9.0 + (g.time * 5.0).sin() * 1.2;
                draw_circle(k.x, k.y + bob, pulse + 3.0, Color::new(1.0, 1.0, 0.8, 0.10));
                draw_circle(k.x, k.y + bob, pulse, Color::new(1.0, 1.0, 0.8, 0.16));
            }
            pick_icon(k.kind, k.x, k.y + bob, g.time);
        }
        if k.kind != PickKind::Olive {
            let a = g.time * 2.0 + k.x;
            let s = 1.6 + (g.time * 6.0 + k.x).sin().abs() * 1.6;
            sparkle(k.x + a.cos() * 9.0, k.y + bob + a.sin() * 7.0, s, Color::new(1.0, 1.0, 0.9, 0.9));
        }
    }
    for &(x, y) in &g.tramps {
        outlined(0.7, false, |p| {
            p.tri((x - 10.0, y), (x + 9.0, y), (x + 9.0, y - 10.0), rgb(236, 124, 40));
            p.rect(x + 8.0, y - 10.0, 2.4, 10.0, rgb(120, 62, 30));
            if p.fill() {
                tri((x - 6.0, y), (x + 8.0, y), (x + 8.0, y - 7.0), rgb(252, 176, 64));
                for i in 0..3 {
                    let u = 0.25 + i as f32 * 0.25;
                    let (ax, ay) = (x - 10.0 + 19.0 * u, y - 10.0 * u);
                    cap((ax - 1.8, ay + 0.2), (ax + 1.6, ay - 2.0), 0.8, WHITE);
                }
            }
        });
    }
    for &(x, y, on) in &g.checks {
        let fy = if on { y - 37.0 } else { y - 20.0 };
        outlined(0.6, false, |p| {
            p.rect(x - 0.9, y - 38.0, 1.8, 38.0, rgb(224, 224, 230));
            p.ell(x, y - 39.0, 1.6, 1.6, rgb(250, 210, 70));
            p.rect(x - 3.0, y - 2.0, 6.0, 2.0, rgb(120, 120, 130));
            // Drapeau ondulant, rouge et noir une fois activé.
            let n = 6;
            for i in 0..n {
                let (u0, u1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                let wv = |u: f32| (g.time * 7.0 - u * 5.0).sin() * 1.8 * u;
                let (x0, x1) = (x + 1.0 + u0 * 16.0, x + 1.0 + u1 * 16.0);
                let col = if !on {
                    rgb(156, 156, 162)
                } else if i % 2 == 0 {
                    rgb(215, 40, 45)
                } else {
                    rgb(30, 28, 34)
                };
                p.tri((x0, fy + wv(u0)), (x1, fy + wv(u1)), (x1, fy + 10.0 + wv(u1)), col);
                p.tri((x0, fy + wv(u0)), (x1, fy + 10.0 + wv(u1)), (x0, fy + 10.0 + wv(u0)), col);
            }
        });
    }
}

// ---------------------------------------------------------------- personnages

/// Inscription du tee-shirt, tracée au trait et centrée en x (u = largeur d'une lettre).
fn tee_logo(text: &str, x: f32, y: f32, u: f32, col: Color) {
    let n = text.chars().count() as f32;
    let left = x - ((n - 1.0) * 1.36 + 1.0) * u / 2.0;
    for (i, ch) in text.chars().enumerate() {
        let l: &[(f32, f32)] = match ch {
            'G' => &[(1.0, 0.2), (0.55, 0.0), (0.0, 0.4), (0.0, 1.2), (0.5, 1.6), (1.0, 1.35), (1.0, 0.85), (0.55, 0.85)],
            'O' => &[(0.5, 0.0), (0.0, 0.4), (0.0, 1.2), (0.5, 1.6), (1.0, 1.2), (1.0, 0.4), (0.5, 0.0)],
            'P' => &[(0.0, 1.6), (0.0, 0.0), (0.7, 0.0), (1.0, 0.25), (1.0, 0.6), (0.7, 0.85), (0.0, 0.85)],
            'A' => &[(0.0, 1.6), (0.5, 0.0), (1.0, 1.6), (0.78, 1.05), (0.22, 1.05)],
            'L' => &[(0.0, 0.0), (0.0, 1.6), (1.0, 1.6)],
            'U' => &[(0.0, 0.0), (0.0, 1.2), (0.5, 1.6), (1.0, 1.2), (1.0, 0.0)],
            'C' => &[(1.0, 0.25), (0.55, 0.0), (0.0, 0.4), (0.0, 1.2), (0.5, 1.6), (1.0, 1.35)],
            _ => &[],
        };
        let x0 = left + i as f32 * u * 1.36;
        for w in l.windows(2) {
            cap((x0 + w[0].0 * u, y + w[0].1 * u), (x0 + w[1].0 * u, y + w[1].1 * u), u * 0.3, col);
        }
    }
}

/// Échelle d'affichage de Gopal par rapport à son squelette de base.

/// Dessine Gopal, ou Luc la Quenelle (`luc`) : même squelette, autre tenue.
fn gopal(p: &Player, time: f32, luc: bool) {
    if p.b.on_ground {
        draw_ellipse(p.b.cx(), p.b.bottom() + 0.5, if p.crouch { 21.0 } else { 10.5 }, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
    }
    if p.invuln > 0.0 && (time * 22.0) as i32 % 2 == 0 {
        return;
    }
    let (rot, body_rot, deck) = p.rots();
    let prone = p.crouch;
    let skin = rgb(228, 172, 128);
    let skin_d = rgb(196, 140, 100);
    // Pantalon noir, tee-shirt jaune, cheveux blonds aux épaules.
    // Luc : jean bleu, tee-shirt rouge, cheveux bruns courts.
    let pick = |a: Color, b: Color| if luc { b } else { a };
    let jean = pick(rgb(40, 38, 48), rgb(58, 84, 150));
    let jean_d = pick(rgb(24, 22, 30), rgb(42, 60, 112));
    let tee = pick(rgb(250, 208, 40), rgb(222, 52, 56));
    let tee_d = pick(rgb(214, 168, 24), rgb(176, 34, 42));
    let tee_l = pick(rgb(255, 232, 120), rgb(250, 120, 110));
    let ink = pick(rgb(22, 20, 26), rgb(250, 246, 236));
    let blond = pick(rgb(244, 214, 110), rgb(96, 62, 38));
    let blond_d = pick(rgb(206, 166, 66), rgb(66, 42, 26));
    let blond_l = pick(rgb(255, 238, 170), rgb(140, 98, 64));
    let long = !luc;
    let gun = match p.weapon {
        Weapon::Olive => rgb(84, 108, 60),
        Weapon::Pastis => rgb(240, 200, 50),
        Weapon::Sardine => rgb(90, 160, 230),
        Weapon::Petanque => rgb(150, 156, 168),
        Weapon::Flamme => rgb(196, 40, 36),
    };

    // Pivot au milieu du corps pour les rotations.
    push(p.b.cx(), p.b.bottom() - if prone { 6.5 } else { 17.0 }, rot * p.face, p.face);
    push(0.0, 17.0, 0.0, 1.0);
    push_scale(GS);
    let lift = if p.scooter { 4.0 } else { 0.0 };
    if p.scooter {
        scooter(deck, p.dist * 0.5);
    }
    push(0.0, -lift - 9.0, body_rot, 1.0);
    push(0.0, 9.0, 0.0, 1.0);

    // Pose : course, saut, accroupi, trottinette, repos.
    let (f1, f2, hip_y, lean): (P2, P2, f32, f32) = p.pose(time);
    let hip = (0.0, hip_y);
    let sh = (lean, hip_y - 9.2);
    let head = if prone { (sh.0 - 2.2, sh.1 - 3.4) } else { (lean + 0.8, sh.1 - 5.0) };
    // Visée dans le repère du corps ; le bout du canon est à GUN_REACH de l'épaule (voir `Player::muzzle`).
    let (ax, ay) = p.body_aim();
    let kick = if p.muzzle > 0.0 { 1.4 } else { 0.0 };
    let anchor = Player::arm_anchor(hip_y, lean);
    let hand = (anchor.0 + ax * (GUN_REACH - 9.0 - kick), anchor.1 + ay * (GUN_REACH - 9.0 - kick));
    let elbow = ik(anchor, hand, 4.2, 4.2, 1.0);
    let grip = (hand.0 + ax * 3.5, hand.1 + ay * 3.5);
    let tip = (hand.0 + ax * 9.0, hand.1 + ay * 9.0);

    outlined(0.5, false, |q| {
        // Jambe et bras du fond.
        let k2 = ik(hip, f2, 6.0, 6.0, -1.0);
        q.line(hip, k2, 3.4, jean_d);
        q.line(k2, (f2.0, f2.1 - 1.2), 3.0, jean_d);
        q.ell(f2.0 + 1.3, f2.1 - 1.1, 3.1, 1.4, rgb(214, 214, 220));
        q.line((sh.0 - 1.5, sh.1 + 2.4), lerp2((sh.0 - 1.5, sh.1 + 2.4), grip, 0.35), 2.6, tee_d);
        q.line((sh.0 - 1.5, sh.1 + 2.4), grip, 2.2, skin_d);
        // Torse : tee-shirt jaune.
        q.line((hip.0, hip.1 - 1.5), (sh.0, sh.1 + 2.0), 8.6, tee);
        if q.fill() {
            cap((hip.0 - 3.4, hip.1 - 1.0), (sh.0 - 3.4, sh.1 + 1.5), 1.6, tee_d);
            cap((hip.0 + 3.5, hip.1 - 1.2), (sh.0 + 3.5, sh.1 + 1.6), 0.7, tee_l);
            // Col rond et inscription GOPAL (toujours lisible, même tourné vers la gauche).
            cap((sh.0 - 0.9, sh.1 - 1.4), (sh.0 + 1.9, sh.1 - 1.2), 0.9, tee_d);
            let mid = lerp2(hip, sh, 0.42);
            push(mid.0, mid.1, 0.0, p.face);
            tee_logo(if luc { "LUC" } else { "GOPAL" }, 0.0, -1.1, if luc { 1.5 } else { 1.2 }, ink);
            pop();
            // Ceinture et boucle.
            r(hip.0 - 4.4, hip.1 - 1.5, 8.8, 0.5, rgb(70, 66, 80));
            r(hip.0 + 1.6, hip.1 - 1.3, 1.3, 1.2, rgb(214, 190, 96));
            r(hip.0 - 4.4, hip.1 - 1.4, 8.8, 1.6, jean);
        }
        // Jambe de devant.
        let k1 = ik(hip, f1, 6.0, 6.0, -1.0);
        q.line(hip, k1, 3.6, jean);
        q.line(k1, (f1.0, f1.1 - 1.2), 3.2, jean);
        q.ell(f1.0 + 1.3, f1.1 - 1.1, 3.2, 1.5, WHITE);
        if q.fill() {
            cap((hip.0 + 0.9, hip.1 + 0.6), (k1.0 + 0.9, k1.1 - 0.4), 0.6, rgb(74, 72, 88));
            r(f1.0 - 1.6, f1.1 - 0.55, 5.8, 0.55, rgb(40, 40, 48));
            r(f1.0 - 0.4, f1.1 - 1.5, 3.6, 0.45, rgb(215, 40, 45));
            cap((f1.0 + 0.4, f1.1 - 2.2), (f1.0 + 1.8, f1.1 - 1.9), 0.35, rgb(150, 150, 160));
        }
        // Tête : cheveux blonds aux épaules, lunettes de soleil. Couché, elle se redresse pour regarder devant.
        {
        if prone {
            push(head.0, head.1, -1.3, 1.0);
        }
        let (head, sh) = if prone { ((0.0f32, 0.0f32), (-0.8f32, 5.0f32)) } else { (head, sh) };
        let sway = (p.b.vx.abs() * 0.012).min(1.6);
        let tips = (sh.0 - 3.0 - sway, sh.1 + 2.2 + (p.b.vy * -0.006).clamp(-1.5, 0.5));
        if long {
            q.line((head.0 - 2.0, head.1 - 1.0), tips, 5.0, blond_d);
        }
        q.line((sh.0 + 0.3, sh.1), (head.0 - 0.3, head.1 + 2.0), 2.6, skin);
        q.ell(head.0, head.1, 4.3, 4.3, skin);
        q.ell(head.0 - 0.9, head.1 - 2.3, 4.5, 3.0, blond);
        if long {
            q.line((head.0 - 2.8, head.1 - 1.0), (tips.0 + 0.8, tips.1 - 0.4), 3.6, blond);
        }
        if q.fill() {
            if long {
                cap((head.0 - 3.6, head.1 - 2.6), (tips.0 + 0.2, tips.1 - 0.8), 0.8, blond_d);
            } else {
                draw_circle(head.0 - 1.6, head.1 + 0.6, 0.9, skin_d);
            }
            cap((head.0 - 2.4, head.1 - 4.2), (head.0 + 1.6, head.1 - 4.4), 0.8, blond_l);
            cap((head.0 + 1.6, head.1 - 3.6), (head.0 + 3.6, head.1 - 2.0), 1.4, blond);
            // Mèches.
            for (i, dx) in [-1.4f32, 0.0, 1.3].iter().enumerate() {
                if !long {
                    break;
                }
                let a = (head.0 - 3.0 + dx * 0.5, head.1 - 3.4 + i as f32 * 0.5);
                cap(a, (tips.0 + 0.6 + dx, tips.1 - 0.2), 0.35, if i == 1 { blond_l } else { blond_d });
            }
            cap((head.0 - 3.4, head.1 - 4.0), (head.0 + 0.6, head.1 - 4.9), 0.5, blond_l);
            // Nez, joue, sourire.
            draw_ellipse(head.0 + 4.3, head.1 + 0.9, 1.0, 0.8, 0.0, skin);
            draw_ellipse(head.0 + 1.4, head.1 + 2.9, 2.4, 1.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.07));
            cap((head.0 + 2.0, head.1 + 2.5), (head.0 + 3.6, head.1 + 2.3), 0.45, rgb(150, 80, 70));
            // Lunettes de soleil : branche, verre, reflet.
            cap((head.0 - 2.4, head.1 - 0.5), (head.0 + 0.8, head.1 - 0.5), 0.5, rgb(16, 16, 22));
            cap((head.0 + 1.3, head.1 - 0.4), (head.0 + 4.3, head.1 - 0.4), 2.1, rgb(16, 16, 22));
            cap((head.0 + 1.3, head.1 - 0.3), (head.0 + 4.1, head.1 - 0.3), 1.3, rgb(52, 46, 70));
            cap((head.0 + 1.5, head.1 - 0.8), (head.0 + 2.5, head.1 - 0.8), 0.4, Color::new(1.0, 1.0, 1.0, 0.7));
        }
        if prone {
            pop();
        }
        }
        // Bras de devant et arme, pointés dans la direction de visée.
        q.line((hand.0 - ax * 2.5, hand.1 - ay * 2.5), tip, 2.8, gun);
        q.line((hand.0 - ax * 3.0, hand.1 - ay * 3.0), (hand.0 + ax * 1.0, hand.1 + ay * 1.0), 3.6, rgb(44, 44, 52));
        q.line((sh.0 + 1.0, sh.1 + 2.2), lerp2((sh.0 + 1.0, sh.1 + 2.2), elbow, 0.6), 3.2, tee);
        q.line(elbow, hand, 2.6, skin);
        q.ell(hand.0, hand.1, 1.7, 1.7, skin);
        if q.fill() {
            cap(lerp2(hand, tip, 0.35), lerp2(hand, tip, 0.9), 0.8, Color::new(1.0, 1.0, 1.0, 0.45));
        }
    });
    if p.muzzle > 0.0 {
        let m = (tip.0 + ax * 1.5, tip.1 + ay * 1.5);
        sparkle(m.0, m.1, 5.5, rgb(255, 210, 80));
        draw_circle(m.0, m.1, 2.2, rgb(255, 250, 220));
    }
    pop();
    pop();
    pop();
    pop();
    pop();
}

fn enemy(e: &Enemy, time: f32, robo: bool) {
    let fl = e.flash > 0.0;
    // Niveau 2 : rats-robots et drones ; androïdes et cyber-poissonnières (couleurs changées plus bas).
    let pick = |a: Color, b: Color| if robo { b } else { a };
    if robo && e.kind == EKind::Rat {
        draw_ellipse(e.b.cx(), e.b.bottom() + 0.5, e.b.w * 0.6, 1.4, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
        futur::robo_rat(e);
        return;
    }
    if robo && matches!(e.kind, EKind::Gabian | EKind::Livreur) {
        futur::drone(e, time);
        return;
    }
    let aim = e.cd < 0.35;
    if !matches!(e.kind, EKind::Gabian | EKind::Livreur) {
        draw_ellipse(e.b.cx(), e.b.bottom() + 0.5, e.b.w * 0.6, 1.4, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
    }
    match e.kind {
        EKind::Rat => {
            push(e.b.cx(), e.b.bottom(), 0.0, e.dir);
            let fur = rgb(124, 114, 110);
            let pink = rgb(236, 156, 160);
            let t = e.t;
            outlined(0.6, fl, |p| {
                // Queue ondulante.
                let mut prev = (-6.5, -4.0);
                for i in 1..=5 {
                    let pt = (-6.5 - i as f32 * 2.6, -4.0 - (t * 11.0 + i as f32 * 0.9).sin() * 1.3 - i as f32 * 0.5);
                    p.line(prev, pt, 1.3 - i as f32 * 0.12, pink);
                    prev = pt;
                }
                // Pattes qui trottinent.
                for (x0, o) in [(-4.0f32, 0.0f32), (-1.5, PI), (3.0, PI * 0.5), (5.0, PI * 1.5)] {
                    let a = t * 24.0 + o;
                    p.line((x0, -3.0), (x0 + a.sin() * 2.6, -a.cos().max(0.0) * 1.6), 1.2, pink);
                }
                let bounce = (t * 24.0).sin() * 0.4;
                p.ell(0.0, -5.0 + bounce, 7.4, 4.3, fur);
                p.ell(6.4, -4.8 - bounce, 3.6, 3.1, rgb(138, 128, 122));
                p.tri((8.4, -6.4 - bounce), (8.4, -2.8 - bounce), (12.4, -3.8 - bounce), rgb(138, 128, 122));
                p.ell(4.6, -8.0 - bounce, 2.3, 2.3, pink);
                if p.fill() {
                    draw_ellipse(0.0, -3.4 + bounce, 5.6, 2.0, 0.0, rgb(160, 150, 146));
                    draw_ellipse(-1.5, -7.0 + bounce, 4.4, 1.4, 0.0, rgb(104, 96, 94));
                    draw_circle(4.6, -8.0 - bounce, 1.2, rgb(200, 120, 126));
                    draw_circle(12.3, -3.9 - bounce, 0.9, rgb(240, 130, 140));
                    draw_circle(7.8, -5.6 - bounce, 1.1, rgb(230, 30, 30));
                    draw_circle(8.0, -5.8 - bounce, 0.4, WHITE);
                    for d in [-1.2f32, 0.4] {
                        draw_line(10.6, -3.4 - bounce, 13.6, -3.4 + d - bounce, 0.25, rgb(230, 230, 230));
                    }
                }
            });
            pop();
        }
        EKind::Gabian | EKind::Livreur => {
            let (x, y) = (e.b.cx(), e.b.y + 4.5);
            if let Some(c) = e.cargo {
                let sw = (e.t * 3.0).sin() * 1.5;
                draw_line(x - 2.5, y + 3.0, x - 5.0 + sw, y + 8.5, 0.5, rgb(60, 50, 40));
                draw_line(x + 2.5, y + 3.0, x + 5.0 + sw, y + 8.5, 0.5, rgb(60, 50, 40));
                pick_icon(c, x + sw, y + 14.0, time);
            }
            push(x, y, (e.t * 3.0).cos() * 0.08, e.dir);
            let flap = (e.t * 11.0).sin();
            let white = rgb(250, 250, 250);
            let grey = rgb(158, 166, 180);
            outlined(0.6, fl, |p| {
                // Aile du fond, queue, corps, tête, aile de devant articulée.
                p.tri((-3.0, -1.0), (3.5, -1.0), (-4.0, -2.0 - flap * 9.0), rgb(128, 136, 150));
                p.tri((-6.5, -1.0), (-13.0, -2.6), (-12.0, 1.6), rgb(64, 66, 78));
                p.line((-1.0, 3.0), (-4.0, 4.4), 0.8, rgb(250, 190, 60));
                p.ell(0.0, 0.0, 8.0, 3.8, white);
                p.ell(7.0, -2.2, 3.2, 3.0, white);
                p.tri((9.4, -3.2), (9.4, -0.8), (14.6, -1.3), rgb(250, 196, 44));
                let el = (0.0, -1.5 - flap * 6.0);
                let tp = (-8.0, -1.0 - flap * 11.0 + flap.abs() * 3.0);
                p.tri((4.0, -1.0), (-4.5, -0.6), el, grey);
                p.tri((-4.5, -0.6), el, tp, grey);
                if p.fill() {
                    draw_ellipse(-0.5, 1.4, 6.5, 1.8, 0.0, rgb(226, 230, 236));
                    cap(el, tp, 1.0, rgb(52, 54, 64));
                    draw_circle(13.2, -1.4, 0.7, rgb(220, 60, 40));
                    draw_circle(8.0, -2.8, 0.9, rgb(20, 20, 24));
                    draw_circle(8.2, -3.0, 0.3, WHITE);
                }
            });
            pop();
        }
        EKind::Bouliste => {
            // Papy bouliste : casquette, marcel, moustache, lancer en trois temps.
            push(e.b.cx(), e.b.bottom(), 0.0, e.dir);
            let skin = pick(rgb(228, 168, 132), rgb(178, 188, 208));
            let skin_d = pick(rgb(200, 144, 110), rgb(140, 150, 172));
            let pants = pick(rgb(206, 186, 146), rgb(70, 76, 104));
            let shoes = pick(rgb(86, 54, 42), rgb(40, 44, 62));
            let top = pick(rgb(246, 246, 240), rgb(232, 238, 250));
            let top_d = pick(rgb(222, 222, 218), rgb(150, 220, 255));
            let capc = pick(rgb(62, 62, 74), rgb(30, 34, 52));
            let nose = pick(rgb(238, 150, 130), rgb(200, 210, 228));
            let ball = pick(rgb(128, 134, 146), rgb(255, 80, 200));
            let thrown = e.cd > 1.95;
            let sway = (e.t * 2.2).sin() * 0.5;
            let squat = if aim { 1.2 } else { 0.0 };
            let hand: P2 = if aim {
                let u = 1.0 - e.cd / 0.35;
                (-3.0 - u * 4.0, -20.0 - u * 6.0)
            } else if thrown {
                (9.5, -20.0)
            } else {
                (6.0, -10.5 + sway)
            };
            outlined(0.7, fl, |p| {
                p.line((-1.0, -17.0 + squat), (-5.5, -11.5 + squat), 2.4, skin_d);
                for s in [-2.6f32, 2.6] {
                    let kn = (s * 1.3 + 0.8, -5.5 + squat * 0.5);
                    p.line((s, -10.0 + squat), kn, 3.6, pants);
                    p.line(kn, (s, -1.5), 3.2, pants);
                    p.ell(s + 0.8, -1.0, 3.3, 1.4, shoes);
                }
                p.ell(0.4, -14.0 + squat, 6.4, 6.6, top);
                p.line((0.8, -19.5 + squat), (0.9, -21.0 + squat), 2.6, skin);
                p.ell(0.9, -22.6 + squat + sway * 0.4, 3.9, 3.9, skin);
                p.ell(4.6, -22.0 + squat + sway * 0.4, 1.3, 1.1, nose);
                p.ell(0.3, -25.6 + squat + sway * 0.4, 4.7, 2.1, capc);
                p.line((3.0, -25.0 + squat), (7.2, -24.3 + squat), 1.3, capc);
                let el = ik((1.0, -17.5 + squat), hand, 5.0, 5.0, if aim { -1.0 } else { 1.0 });
                p.line((1.0, -17.5 + squat), el, 2.8, skin);
                p.line(el, hand, 2.5, skin);
                if !thrown {
                    p.ell(hand.0 + 0.6, hand.1 - 0.6, 2.7, 2.7, ball);
                }
                if p.fill() {
                    draw_ellipse(-2.6, -13.0 + squat, 2.6, 5.4, 0.0, top_d);
                    if robo {
                        // Visière lumineuse et antenne.
                        let y = -23.4 + squat + sway * 0.4;
                        cap((0.4, y), (4.6, y), 1.6, Color::new(0.35, 0.92, 1.0, 0.95));
                        draw_line(-1.0, -27.0 + squat, -2.0, -31.0 + squat, 0.5, skin_d);
                        draw_circle(-2.0, -31.0 + squat, 0.9, rgb(255, 80, 90));
                    }
                    r(-3.0, -19.6 + squat, 1.6, 4.0, skin);
                    r(1.6, -19.6 + squat, 1.6, 4.0, skin);
                    cap((1.4, -20.8 + squat + sway * 0.4), (5.4, -20.6 + squat + sway * 0.4), 1.3, rgb(244, 244, 244));
                    draw_circle(3.0, -23.2 + squat + sway * 0.4, 0.6, rgb(30, 30, 30));
                    if !thrown {
                        draw_circle(hand.0, hand.1 - 1.4, 0.9, rgb(236, 240, 246));
                    }
                }
            });
            pop();
        }
        EKind::Poissonniere => {
            push(e.b.cx(), e.b.bottom(), 0.0, e.dir);
            let skin = pick(rgb(232, 178, 142), rgb(196, 204, 222));
            let skin_d = pick(rgb(204, 150, 116), rgb(150, 160, 182));
            let blue = pick(rgb(52, 112, 184), rgb(112, 60, 204));
            let hairc = pick(rgb(124, 62, 42), rgb(255, 90, 190));
            let fish = pick(rgb(196, 210, 226), Color::new(0.47, 0.9, 1.0, 0.85));
            let fish_d = pick(rgb(150, 170, 196), Color::new(0.35, 0.75, 1.0, 0.85));
            let thrown = e.cd > 1.65;
            let sw = (e.t * 2.6).sin();
            let hand: P2 = if aim {
                let u = 1.0 - e.cd / 0.35;
                (-2.0 - u * 3.0, -24.0 - u * 4.0)
            } else if thrown {
                (10.0, -19.0)
            } else {
                (7.0, -13.0 + sw * 0.6)
            };
            outlined(0.7, fl, |p| {
                p.line((-1.0, -18.0), (-5.0, -12.0 - sw * 0.5), 2.2, skin_d);
                p.ell(-2.0, -0.9, 2.6, 1.2, rgb(60, 40, 40));
                p.ell(3.0, -0.9, 2.6, 1.2, rgb(60, 40, 40));
                // Robe qui ondule.
                p.tri((-7.0 - sw * 0.8, -1.5), (7.0 - sw * 0.8, -1.5), (0.0, -19.0), blue);
                p.ell(0.2, -15.5, 4.7, 5.0, blue);
                p.line((0.5, -20.0), (0.6, -21.0), 2.4, skin);
                p.ell(0.6, -22.6, 3.8, 3.8, skin);
                p.ell(-1.6, -25.4, 3.2, 2.6, hairc);
                p.ell(-3.8, -27.2 + sw * 0.3, 2.1, 2.1, hairc);
                let el = ik((1.0, -18.0), hand, 5.0, 5.0, if aim { -1.0 } else { 1.0 });
                p.line((1.0, -18.0), el, 2.5, blue);
                p.line(el, hand, 2.3, skin);
                if !thrown {
                    let a = if aim { -0.9 } else { 0.5 + sw * 0.15 };
                    p.rell(hand.0 + 1.0, hand.1 - 1.0, 4.4, 1.9, a, fish);
                    let (s, c) = a.sin_cos();
                    let tl = (hand.0 + 1.0 - c * 4.0, hand.1 - 1.0 - s * 4.0);
                    p.tri(tl, (tl.0 - c * 3.0 - s * 2.4, tl.1 - s * 3.0 + c * 2.4), (tl.0 - c * 3.0 + s * 2.4, tl.1 - s * 3.0 - c * 2.4), fish_d);
                }
                if p.fill() {
                    tri((-3.6, -2.0), (4.2, -2.0), (0.4, -16.0), rgb(246, 246, 240));
                    r(-2.6, -16.0, 5.6, 5.0, rgb(246, 246, 240));
                    r(-4.6, -11.6, 9.6, 1.0, rgb(36, 80, 140));
                    draw_circle(2.6, -23.0, 0.6, rgb(30, 30, 30));
                    cap((2.0, -21.0), (4.0, -21.2), 0.8, rgb(206, 52, 64));
                    draw_circle(-0.8, -21.6, 1.0, rgb(240, 150, 140));
                }
            });
            pop();
        }
    }
}

fn shots(g: &Game) {
    let robo = g.level.stage == 2;
    for s in &g.shots {
        let ang = s.vy.atan2(s.vx);
        if s.foe && robo {
            match s.kind {
                ShotKind::Fiente => {
                    futur::plasma_drop(s.x, s.y);
                    continue;
                }
                ShotKind::BouleFoe => {
                    futur::plasma_orb(s.x, s.y, g.time);
                    continue;
                }
                ShotKind::Poisson => {
                    futur::holo_fish(s.x, s.y, ang, g.time);
                    continue;
                }
                _ => {}
            }
        }
        let back = |d: f32| (s.x - ang.cos() * d, s.y - ang.sin() * d);
        match s.kind {
            ShotKind::Olive => {
                cap(back(9.0), (s.x, s.y), 2.0, Color::new(0.7, 0.9, 0.4, 0.3));
                draw_circle(s.x, s.y, 2.9, OUT);
                draw_circle(s.x, s.y, 2.2, rgb(120, 160, 60));
                draw_circle(s.x - 0.6, s.y - 0.7, 0.9, rgb(214, 236, 150));
            }
            ShotKind::Pastis => {
                // Bouteille de pastis qui tournoie, goulot en avant.
                cap(back(11.0), back(3.0), 2.2, Color::new(1.0, 0.9, 0.4, 0.3));
                push(s.x, s.y, ang + (g.time * 16.0 + s.y * 0.05).sin() * 0.5, 1.0);
                outlined(0.6, false, |p| {
                    p.rect(-5.0, -2.2, 7.0, 4.4, rgb(250, 214, 70));
                    p.rect(2.0, -1.0, 3.2, 2.0, rgb(250, 214, 70));
                    p.rect(5.0, -1.3, 1.4, 2.6, rgb(206, 44, 48));
                    if p.fill() {
                        r(-5.0, -2.2, 1.2, 4.4, rgb(214, 170, 40));
                        r(-3.0, -2.2, 3.4, 4.4, rgb(250, 248, 240));
                        r(-3.0, -0.5, 3.4, 1.0, rgb(40, 84, 170));
                        r(-5.0, -1.9, 7.0, 0.6, Color::new(1.0, 1.0, 1.0, 0.55));
                    }
                });
                pop();
            }
            ShotKind::Sardine => {
                cap(back(18.0), back(6.0), 1.6, Color::new(0.6, 0.85, 1.0, 0.4));
                push(s.x, s.y, ang, 1.0);
                outlined(0.6, false, |p| {
                    p.tri((-4.5, 0.0), (-9.0, -3.2), (-9.0, 3.2), rgb(120, 170, 230));
                    p.ell(0.0, 0.0, 6.0, 2.3, rgb(204, 226, 250));
                    if p.fill() {
                        draw_ellipse(0.0, 0.9, 5.0, 1.0, 0.0, rgb(246, 250, 255));
                        draw_circle(3.6, -0.5, 0.8, rgb(20, 20, 30));
                    }
                });
                pop();
            }
            ShotKind::Boule | ShotKind::BouleFoe => {
                let c = if s.foe { rgb(150, 96, 80) } else { rgb(132, 140, 154) };
                draw_circle(s.x, s.y, 4.2, OUT);
                draw_circle(s.x, s.y, 3.5, c);
                draw_circle(s.x + 0.8, s.y + 0.9, 2.4, shade(c, 0.8));
                draw_circle(s.x - 1.1, s.y - 1.2, 1.2, rgb(240, 244, 250));
                let a = g.time * 12.0;
                draw_line(s.x - a.cos() * 3.0, s.y - a.sin() * 3.0, s.x + a.cos() * 3.0, s.y + a.sin() * 3.0, 0.4, shade(c, 0.6));
            }
            ShotKind::Fiente => {
                draw_ellipse(s.x, s.y, 2.6, 3.8, 0.0, OUT);
                draw_ellipse(s.x, s.y, 2.0, 3.2, 0.0, rgb(250, 250, 245));
                draw_circle(s.x, s.y + 1.4, 1.2, rgb(196, 206, 176));
            }
            ShotKind::Poisson => {
                push(s.x, s.y, ang + (g.time * 22.0).sin() * 0.3, 1.0);
                outlined(0.6, false, |p| {
                    p.tri((-4.0, 0.0), (-8.5, -3.4), (-8.5, 3.4), rgb(224, 92, 82));
                    p.ell(0.0, 0.0, 5.2, 2.7, rgb(244, 134, 112));
                    if p.fill() {
                        draw_ellipse(0.0, 1.0, 4.2, 1.2, 0.0, rgb(252, 196, 176));
                        draw_circle(2.8, -0.6, 0.8, rgb(20, 20, 30));
                    }
                });
                pop();
            }
            ShotKind::Poil => {
                draw_ellipse(s.x, FLOOR + 1.0, 6.0, 1.3, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
                draw_circle(s.x, s.y, 7.0, OUT);
                draw_circle(s.x, s.y, 6.2, rgb(214, 124, 48));
                draw_circle(s.x - 1.0, s.y - 1.0, 4.2, rgb(238, 150, 66));
                let a = g.time * 7.0 + s.x * 0.06;
                for i in 0..7 {
                    let b = a + i as f32 * 0.9;
                    let col = if i % 3 == 0 { rgb(250, 242, 228) } else { rgb(176, 92, 34) };
                    cap((s.x + b.cos() * 3.0, s.y + b.sin() * 3.0), (s.x + b.cos() * 7.6, s.y + b.sin() * 7.6), 0.9, col);
                }
            }
            // Invisibles : le jet est dessiné en cône par `flame_cone`.
            ShotKind::Flamme => {}
            ShotKind::Crotte | ShotKind::CrotteXL => {
                if s.vy > 0.0 {
                    futur::crotte_shadow(s.x, s.y);
                }
                let k = if s.kind == ShotKind::CrotteXL { 1.9 } else { 1.0 };
                futur::crotte(s.x, s.y, k, (g.time * 5.0 + s.x * 0.05).sin() * 0.6, g.time);
            }
            ShotKind::Onde => {
                let d = s.vx.signum();
                for i in 0..3 {
                    let h = (12.0 - i as f32 * 3.5) * (0.8 + 0.2 * (g.time * 30.0 + i as f32).sin());
                    let x = s.x - d * i as f32 * 7.0;
                    let col = [rgb(244, 228, 196), rgb(214, 194, 162), rgb(180, 160, 132)][i];
                    tri((x - d * 6.0, FLOOR), (x + d * 6.0, FLOOR), (x + d * 3.0, FLOOR - h), col);
                }
            }
        }
    }
}

/// Jet du lance-flammes : trois couches (rouge, orange, cœur jaune) aux bords qui ondulent.
/// Chaque point du jet suit la direction qu'avait la buse quand ce feu est sorti : quand
/// Gopal change de visée, le bout du jet finit sa course et le jet se courbe comme un tuyau.
fn flame_cone(p: &Player, level: &Level, time: f32) {
    let hist = &p.flame_hist;
    if p.flame <= 0.0 || p.flame_len <= 1.0 || hist.is_empty() {
        return;
    }
    // Centre du jet à la distance `x` de la buse.
    let at = |x: f32| -> Vec2 {
        let age = x / FLAME_SPEED;
        let i = hist.iter().position(|s| s.4 >= age).unwrap_or(hist.len() - 1);
        let b = hist[i];
        let a = if i > 0 { hist[i - 1] } else { b };
        let k = if b.4 > a.4 { ((age - a.4) / (b.4 - a.4)).clamp(0.0, 1.0) } else { 0.0 };
        let pos = vec2(a.0, a.1).lerp(vec2(b.0, b.1), k);
        let dir = vec2(a.2, a.3).lerp(vec2(b.2, b.3), k).normalize_or_zero();
        pos + dir * x
    };
    // Coupé au premier mur rencontré.
    let mut len = 0.0;
    while len < p.flame_len {
        let c = at(len);
        if level.solid_at(c.x, c.y) {
            break;
        }
        len += 3.0;
    }
    let len = len.min(p.flame_len);
    if len <= 1.0 {
        return;
    }
    let normal = |x: f32| -> Vec2 {
        let t = (at(x + 2.0) - at((x - 2.0).max(0.0))).normalize_or_zero();
        vec2(-t.y, t.x)
    };
    let fade = p.flame;
    const N: usize = 18;
    // (échelle de largeur, part de la longueur, couleur)
    let layers = [
        (1.15, 1.0, Color::new(0.85, 0.12, 0.04, 0.45 * fade)),
        (0.8, 0.94, Color::new(1.0, 0.45, 0.06, 0.8 * fade)),
        (0.42, 0.7, Color::new(1.0, 0.86, 0.35, 0.9 * fade)),
        (0.18, 0.45, Color::new(1.0, 0.98, 0.85, 0.9 * fade)),
    ];
    for (li, &(ws, ls, col)) in layers.iter().enumerate() {
        let l = len * ls;
        let edge = |i: usize, side: f32| -> Vec2 {
            let t = i as f32 / N as f32;
            let x = l * t;
            // Ouverture en cône, bord ondulant qui défile vers l'avant, bout arrondi.
            let wave = 1.0 + 0.22 * (time * 34.0 - x * 0.25 + side * 1.3 + li as f32 * 2.1).sin();
            let w = (1.5 + x * FLAME_SPREAD.tan()) * ws * wave;
            let tip = (1.0 - t * t * t).max(0.0).sqrt();
            at(x) + normal(x) * side * w * tip
        };
        for i in 0..N {
            let (a, b) = (edge(i, -1.0), edge(i + 1, -1.0));
            let (c, d) = (edge(i + 1, 1.0), edge(i, 1.0));
            draw_triangle(a, b, c, col);
            draw_triangle(a, c, d, col);
        }
    }
    // Braises qui s'échappent du jet.
    for i in 0..10 {
        let u = (time * 2.2 + i as f32 * 0.618).fract();
        let x = len * u;
        let side = ((i * 7) % 5) as f32 / 2.0 - 1.0;
        let c = at(x) + normal(x) * side * x * FLAME_SPREAD.tan() * 1.1 - vec2(0.0, u * u * 10.0);
        draw_circle(c.x, c.y, 0.9 * (1.0 - u) + 0.3, Color::new(1.0, 0.75, 0.3, (1.0 - u) * fade));
    }
}

// ---------------------------------------------------------------- boss

const CAT: Color = Color::new(0.92, 0.51, 0.18, 1.0);
const CAT_D: Color = Color::new(0.74, 0.35, 0.11, 1.0);
const CAT_W: Color = Color::new(0.985, 0.965, 0.93, 1.0);
const CAT_P: Color = Color::new(0.96, 0.6, 0.64, 1.0);

/// Une patte avant : épaule fixe, coude par cinématique inverse, patte blanche et griffes.
fn cat_arm(p: &Pen, b: &Boss, paw: &Paw, far: bool, time: f32) {
    let bx = b.ax + b.off();
    let tone = |c: Color| if far { shade(c, 0.84) } else { c };
    let sh: P2 = if far { (bx + 368.0, 150.0) } else { (bx + 390.0, 156.0) };
    let mut px = paw.x;
    if paw.mode == PawMode::Lock {
        px += (time * 70.0).sin() * 2.0;
    }
    let flat = paw.flat();
    let wrist: P2 = if flat { (px + 22.0, paw.y - 13.0) } else { (px + 6.0, paw.y - 22.0) };
    let d = ((wrist.0 - sh.0).powi(2) + (wrist.1 - sh.1).powi(2)).sqrt();
    let l = (d * 0.515).max(46.0);
    let el = ik(sh, wrist, l, l, 1.0);
    p.line(sh, el, 40.0, tone(CAT));
    p.line(el, wrist, 30.0, tone(CAT));
    if p.fill() {
        // Rayures tigrées sur l'avant-bras et le bras.
        for (a, bb, w, n) in [(sh, el, 36.0, 3), (el, wrist, 27.0, 3)] {
            let (dx, dy) = (bb.0 - a.0, bb.1 - a.1);
            let ln = (dx * dx + dy * dy).sqrt().max(0.01);
            let (nx, ny) = (-dy / ln, dx / ln);
            for i in 0..n {
                let c = lerp2(a, bb, 0.25 + i as f32 * 0.25);
                tri((c.0 + nx * w / 2.0 - dx / ln * 4.0, c.1 + ny * w / 2.0 - dy / ln * 4.0), (c.0 + nx * w / 2.0 + dx / ln * 4.0, c.1 + ny * w / 2.0 + dy / ln * 4.0), (c.0 - nx * w * 0.1, c.1 - ny * w * 0.1), tone(CAT_D));
            }
        }
    }
    // Patte blanche, doigts vers la gauche.
    let white = tone(CAT_W);
    if flat {
        p.ell(px, paw.y - 13.0, 30.0, 13.0, white);
        for i in 0..3 {
            let ty = paw.y - 20.0 + i as f32 * 7.0;
            p.ell(px - 25.0, ty, 8.0, 5.0, white);
            if paw.claws() {
                p.tri((px - 31.0, ty - 2.2), (px - 31.0, ty + 2.2), (px - 43.0, ty + 1.0), rgb(236, 236, 242));
            }
        }
    } else {
        p.ell(px, paw.y - 14.0, 27.0, 14.0, white);
        for i in 0..3 {
            let tx = px - 20.0 + i as f32 * 13.0;
            p.ell(tx, paw.y - 6.5, 8.5, 6.5, white);
            if paw.claws() {
                p.tri((tx - 5.0, paw.y - 2.0), (tx - 0.5, paw.y - 1.0), (tx - 6.0, paw.y + 9.0), rgb(236, 236, 242));
            }
        }
        if p.fill() {
            draw_ellipse(px + 4.0, paw.y - 20.0, 18.0, 5.0, 0.0, Color::new(1.0, 1.0, 1.0, 0.5));
        }
    }
}

/// Acab vu de profil, assis à droite, tourné vers la gauche.
fn cat(b: &Boss, time: f32) {
    let bx = b.ax + b.off();
    let (hx, hy, _) = b.head();
    let dying = b.state == BState::Dying;
    let (hx, hy) = if dying { (hx + (time * 60.0).sin() * 3.0, hy + (time * 47.0).cos() * 2.0) } else { (hx, hy) };
    let fl = b.flash > 0.0;
    let breath = (time * 1.8).sin() * 2.0;
    let m = b.mouth;

    // Ombres des coups de patte : c'est là que ça va tomber.
    for paw in &b.paws {
        if matches!(paw.mode, PawMode::Track | PawMode::Lock | PawMode::Fall) {
            let k = ((paw.y - 40.0) / (FLOOR - 40.0)).clamp(0.0, 1.0);
            draw_ellipse(paw.x, FLOOR + 3.0, 22.0 + 10.0 * k, 4.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3 + 0.2 * k));
            if paw.mode != PawMode::Track {
                draw_ellipse(paw.x, FLOOR + 3.0, 31.0, 4.2, 0.0, Color::new(1.0, 0.15, 0.1, 0.45));
            }
        }
    }
    draw_ellipse(bx + 420.0, FLOOR + 2.0, 120.0, 6.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));

    outlined(1.4, fl, |p| {
        // Queue qui fouette l'air.
        let mut prev = (bx + 462.0, FLOOR - 26.0);
        for i in 1..=12 {
            let u = i as f32 / 12.0;
            let pt = (bx + 462.0 + u * 14.0 + (u * 3.2 + time * 2.4).sin() * 20.0 * u, FLOOR - 26.0 - u * 150.0);
            p.line(prev, pt, 24.0 - u * 9.0, if i > 9 { CAT_W } else { CAT });
            prev = pt;
        }
        // Corps assis, cuisse, patte arrière.
        p.ell(bx + 452.0, 150.0 + breath * 0.5, 104.0, 112.0, CAT);
        p.ell(bx + 474.0, FLOOR - 46.0, 82.0, 54.0, CAT);
        p.ell(bx + 428.0, FLOOR - 9.0, 38.0, 10.0, CAT_W);
        // Poitrail blanc et cou.
        p.ell(bx + 372.0, 164.0 + breath, 34.0, 60.0, CAT_W);
        p.line((bx + 392.0, 132.0), (hx + 26.0, hy + 14.0), 64.0, CAT);
        if p.fill() {
            // Rayures tigrées sur le dos.
            let (cx, cy, rx, ry) = (bx + 452.0, 150.0 + breath * 0.5, 104.0, 112.0);
            for i in 0..7 {
                let a = -2.55 + i as f32 * 0.3;
                let (ex, ey) = (cx + a.cos() * rx, cy + a.sin() * ry);
                let (tx, ty) = (-a.sin() * 9.0, a.cos() * 9.0);
                tri((ex - tx, ey - ty), (ex + tx, ey + ty), (cx + a.cos() * rx * 0.55, cy + a.sin() * ry * 0.55), CAT_D);
            }
            for i in 0..3 {
                let y = FLOOR - 70.0 + i as f32 * 20.0;
                tri((bx + 500.0, y - 7.0), (bx + 500.0, y + 7.0), (bx + 440.0, y + 4.0), CAT_D);
            }
            draw_ellipse(bx + 366.0, 150.0 + breath, 20.0, 34.0, 0.0, Color::new(1.0, 1.0, 1.0, 0.5));
            for i in 0..4 {
                let y = 190.0 + breath + i as f32 * 8.0;
                tri((bx + 350.0 + i as f32 * 4.0, y), (bx + 362.0 + i as f32 * 4.0, y - 3.0), (bx + 358.0 + i as f32 * 4.0, y + 9.0), CAT_W);
            }
        }
        // Patte du fond.
        cat_arm(p, b, &b.paws[1], true, time);

        // --- Tête de profil ---
        // Oreille du fond.
        p.tri((hx + 2.0, hy - 32.0), (hx + 24.0, hy - 34.0), (hx + 20.0, hy - 66.0), shade(CAT, 0.82));
        // Crâne et joue touffue.
        p.ell(hx + 2.0, hy, 45.0, 40.0, CAT);
        p.tri((hx + 14.0, hy + 26.0), (hx + 44.0, hy + 10.0), (hx + 46.0, hy + 44.0), CAT);
        p.tri((hx + 4.0, hy + 32.0), (hx + 34.0, hy + 24.0), (hx + 28.0, hy + 52.0), CAT);
        // Mâchoire inférieure (s'ouvre pour cracher).
        p.rell(hx - 22.0, hy + 27.0 + m * 9.0, 22.0, 8.5, -0.12 - m * 0.3, CAT_W);
        if p.fill() && m > 0.03 {
            draw_ellipse(hx - 22.0, hy + 24.0 + m * 4.0, 19.0, 2.0 + m * 8.0, -0.1, rgb(96, 22, 34));
            draw_ellipse(hx - 24.0, hy + 27.0 + m * 8.0, 12.0, 1.0 + m * 4.0, -0.2, CAT_P);
            tri((hx - 36.0, hy + 27.0 + m * 9.0), (hx - 31.0, hy + 27.0 + m * 9.0), (hx - 34.0, hy + 20.0 + m * 6.0), WHITE);
        }
        // Museau blanc, truffe, croc.
        p.ell(hx - 30.0, hy + 12.0, 25.0, 15.0, CAT_W);
        p.ell(hx - 54.0, hy + 5.0, 5.0, 4.0, CAT_P);
        p.tri((hx - 44.0, hy + 22.0), (hx - 38.0, hy + 23.0), (hx - 42.0, hy + 31.0 + m * 4.0), WHITE);
        // Oreille de devant.
        p.tri((hx + 8.0, hy - 30.0), (hx + 38.0, hy - 20.0), (hx + 38.0, hy - 72.0), CAT);
        if p.fill() {
            tri((hx + 17.0, hy - 31.0), (hx + 33.0, hy - 26.0), (hx + 34.0, hy - 60.0), CAT_P);
            // Chanfrein blanc et rayures du front.
            tri((hx - 46.0, hy + 2.0), (hx - 24.0, hy - 2.0), (hx - 30.0, hy - 34.0), CAT_W);
            for (i, dx) in [-12.0f32, 2.0, 16.0].iter().enumerate() {
                tri((hx + dx - 5.0, hy - 38.0 + i as f32 * 1.5), (hx + dx + 5.0, hy - 38.5 + i as f32 * 1.5), (hx + dx - 3.0, hy - 18.0), CAT_D);
            }
            for dy in [-6.0f32, 8.0] {
                tri((hx + 46.0, hy + dy - 5.0), (hx + 46.0, hy + dy + 5.0), (hx + 20.0, hy + dy + 2.0), CAT_D);
            }
            draw_ellipse(hx - 34.0, hy + 8.0, 16.0, 7.0, 0.0, Color::new(1.0, 1.0, 1.0, 0.6));
            if m < 0.03 {
                cap((hx - 53.0, hy + 10.0), (hx - 46.0, hy + 20.0), 0.9, rgb(110, 60, 50));
                cap((hx - 46.0, hy + 20.0), (hx - 14.0, hy + 23.0), 0.9, rgb(110, 60, 50));
            }
            for (i, pos) in [(-40.0f32, 9.0f32), (-34.0, 14.0), (-41.0, 16.0), (-33.0, 8.0)].iter().enumerate() {
                draw_circle(hx + pos.0, hy + pos.1, 0.8, rgb(150, 110, 100));
                let wy = hy + pos.1 + (i as f32 - 1.5) * 7.0 + (time * 3.0 + i as f32).sin() * 1.5;
                draw_line(hx + pos.0, hy + pos.1, hx + pos.0 - 46.0, wy, 0.7, Color::new(1.0, 1.0, 1.0, 0.9));
            }
            // Œil jaune à pupille fendue, sourcil de méchant.
            let (ex, ey) = (hx - 16.0, hy - 9.0);
            if dying {
                cap((ex - 9.0, ey - 8.0), (ex + 9.0, ey + 8.0), 3.4, rgb(50, 24, 24));
                cap((ex - 9.0, ey + 8.0), (ex + 9.0, ey - 8.0), 3.4, rgb(50, 24, 24));
            } else if (time * 0.37).fract() < 0.03 {
                cap((ex - 12.0, ey), (ex + 11.0, ey - 1.0), 2.4, rgb(60, 30, 24));
            } else {
                draw_ellipse(ex, ey, 14.0, 11.5, 0.0, rgb(50, 24, 18));
                draw_ellipse(ex, ey, 12.2, 9.8, 0.0, rgb(252, 212, 36));
                draw_ellipse(ex, ey + 3.0, 10.0, 6.0, 0.0, rgb(255, 238, 120));
                let (px, py) = (ex - 2.0 + b.eye.0 * 4.0, ey + b.eye.1 * 2.5);
                draw_ellipse(px, py, 2.6 + m * 3.0, 8.6, 0.0, rgb(16, 10, 10));
                draw_circle(px - 2.4, py - 4.4, 1.9, WHITE);
                tri((ex - 16.0, ey - 14.0), (ex + 15.0, ey - 15.0), (ex - 16.0, ey - 1.0), CAT);
                cap((ex - 16.0, ey - 2.5), (ex + 14.0, ey - 13.5), 3.0, CAT_D);
            }
        }
        // Patte de devant, par-dessus tout.
        cat_arm(p, b, &b.paws[0], false, time);
    });
}

// ---------------------------------------------------------------- scène

fn heart(x: f32, y: f32, c: Color, s: f32) {
    draw_circle(x - 2.2 * s, y - 1.0 * s, 2.8 * s, c);
    draw_circle(x + 2.2 * s, y - 1.0 * s, 2.8 * s, c);
    tri((x - 4.8 * s, y + 0.2 * s), (x + 4.8 * s, y + 0.2 * s), (x, y + 5.6 * s), c);
}

fn hud(g: &Game) {
    let p = &g.p;
    for i in 0..12 {
        r(0.0, i as f32 * 3.0, VW, 3.0, Color::new(0.0, 0.0, 0.05, 0.42 * (1.0 - i as f32 / 12.0)));
    }
    for i in 0..p.hearts.max(3) {
        let x = 12.0 + i as f32 * 12.5;
        let beat = if i < p.hearts && p.hearts == 1 { 1.0 + (g.time * 9.0).sin().max(0.0) * 0.15 } else { 1.0 };
        heart(x, 9.0, OUT, 1.22);
        heart(x, 9.0, rgb(70, 36, 44), 1.0);
        if i < p.hearts {
            heart(x, 9.0, rgb(232, 46, 62), beat);
            draw_circle(x - 2.4, 7.2, 1.0, Color::new(1.0, 1.0, 1.0, 0.8));
        }
    }
    // Vies : la tête de Gopal.
    cap((167.6, 8.5), (166.6, 13.6), 5.4, OUT);
    draw_circle(170.0, 9.5, 4.8, OUT);
    draw_ellipse(169.2, 7.0, 5.2, 3.6, 0.0, OUT);
    cap((167.6, 8.5), (166.6, 13.6), 4.0, rgb(206, 166, 66));
    draw_circle(170.0, 9.5, 4.1, rgb(228, 172, 128));
    draw_ellipse(169.2, 7.0, 4.5, 2.9, 0.0, rgb(244, 214, 110));
    cap((167.2, 8.5), (166.8, 13.0), 2.8, rgb(244, 214, 110));
    r(170.2, 8.3, 4.6, 1.9, rgb(16, 16, 22));
    pick_icon(PickKind::Olive, 232.0, 9.5, 0.0);
    // Arme courante.
    r(5.4, 18.4, 16.2, 14.2, OUT);
    r(6.4, 19.4, 14.2, 12.2, rgb(84, 96, 118));
    r(6.4, 19.4, 14.2, 2.0, Color::new(1.0, 1.0, 1.0, 0.25));
    weapon_icon(p.weapon, 13.5, 25.8);
    // Seconde arme portée, en plus petit.
    r(7.4, 34.0, 12.2, 10.4, OUT);
    r(8.2, 34.8, 10.6, 8.8, rgb(60, 68, 84));
    if let Some(o) = p.other {
        push(13.5, 39.2, 0.0, 1.0);
        push_scale(0.75);
        weapon_icon(o, 0.0, 0.0);
        pop();
        pop();
    }
    if p.scooter {
        push(455.0, 32.0, 0.0, 1.0);
        scooter(1.0, 0.0);
        pop();
    }
    // Jauges des bonus.
    let mut y = 42.0;
    for (v, c) in [(p.fumette / 8.0, rgb(110, 220, 90)), (p.glouglou / 8.0, rgb(250, 200, 50))] {
        if v > 0.0 {
            r(5.4, y - 0.6, 73.2, 7.2, OUT);
            r(6.4, y + 0.4, 71.2, 5.2, rgb(40, 40, 50));
            r(6.4, y + 0.4, 71.2 * v, 5.2, c);
            r(6.4, y + 0.4, 71.2 * v, 1.6, Color::new(1.0, 1.0, 1.0, 0.4));
            y += 9.0;
        }
    }
    // Barre de vie du boss : Acab (orange) ou Camille (rose).
    let bar = g
        .boss
        .as_ref()
        .filter(|b| b.state != BState::Dead)
        .map(|b| (b.hp, b.max, b.flash, rgb(240, 130, 40), rgb(70, 30, 20)))
        .or_else(|| {
            g.camille.as_ref().filter(|c| c.state != BState::Dead).map(|c| (c.hp, c.max, c.flash, rgb(255, 100, 190), rgb(64, 20, 52)))
        });
    if let Some((hp, max, flash, col, back)) = bar {
        {
            r(88.0, 252.0, 304.0, 11.0, OUT);
            r(90.0, 254.0, 300.0, 7.0, back);
            let v = hp as f32 / max as f32;
            r(90.0, 254.0, 300.0 * v, 7.0, if flash > 0.0 { WHITE } else { col });
            r(90.0, 254.0, 300.0 * v, 2.2, Color::new(1.0, 1.0, 1.0, 0.35));
            r(90.0 + 99.0, 254.0, 1.0, 7.0, OUT);
            r(90.0 + 198.0, 254.0, 1.0, 7.0, OUT);
        }
    }
}

/// `sway` : tangage du bon-glouglou (0 = caméra droite).
fn set_cam(rt: &RenderTarget, x: f32, y: f32, sway: f32) {
    let mut cam = Camera2D::from_display_rect(Rect::new(x, y, VW, VH));
    if sway != 0.0 {
        cam.rotation = sway;
        cam.zoom *= 1.0 + sway.abs() * 0.035 + 0.01;
    }
    cam.render_target = Some(rt.clone());
    set_camera(&cam);
}

/// Dessine toute la scène dans la texture de rendu.
pub fn draw_scene(g: &Game, rt: &RenderTarget) {
    let cam = g.cam_x;
    let dusk = g.boss.as_ref().map(|b| b.rise).unwrap_or(0.0);
    let futur = g.level.stage == 2;
    let alert = g.camille.as_ref().map(|c| c.rise * 0.6).unwrap_or(0.0);
    let sway = if g.state == State::Play { (g.time * 2.2).sin() * 1.8 * g.p.glouglou.min(1.0) } else { 0.0 };
    set_cam(rt, 0.0, 0.0, sway);
    clear_background(BLACK);
    if futur {
        futur::background(cam, g.time, alert);
    } else {
        background(cam, g.time, dusk);
    }

    let (sx, sy) = if g.fx.shake > 0.0 {
        (rand::gen_range(-1.0, 1.0) * g.fx.shake, rand::gen_range(-1.0, 1.0) * g.fx.shake)
    } else {
        (0.0, 0.0)
    };
    set_cam(rt, cam + sx, 2.0 + sy, sway);
    if futur {
        futur::decos(&g.level, cam, g.time);
        futur::tiles(&g.level, cam, g.time);
    } else {
        decos(&g.level, cam, g.time, dusk);
        tiles(&g.level, cam);
    }
    if let Some(c) = &g.camille {
        if c.state != BState::Dead {
            futur::camille(c, g.time);
        }
    }
    if let Some(b) = &g.boss {
        if b.state != BState::Dead {
            cat(b, g.time);
        }
    }
    pickups(g);
    for e in &g.enemies {
        if e.b.x > cam - 40.0 && e.b.x < cam + VW + 40.0 {
            enemy(e, g.time, futur);
        }
    }
    if let Some(l) = &g.luc {
        gopal(l, g.time, true);
    }
    if g.state != State::Dead && g.state != State::GameOver {
        gopal(&g.p, g.time, false);
    }
    shots(g);
    if let Some(l) = &g.luc {
        flame_cone(l, &g.level, g.time);
    }
    flame_cone(&g.p, &g.level, g.time);
    for p in &g.fx.parts {
        let a = (p.life / p.max).clamp(0.0, 1.0);
        let s = p.size * (0.5 + 0.5 * a);
        draw_circle(p.x, p.y, s * 0.9, Color::new(p.col.r, p.col.g, p.col.b, p.col.a * a * 0.35));
        draw_circle(p.x, p.y, s * 0.55, Color::new(p.col.r, p.col.g, p.col.b, p.col.a * a));
    }

    set_cam(rt, 0.0, 0.0, 0.0);
    if !g.on_title() {
        hud(g);
    }
    if g.flash > 0.0 {
        r(0.0, 0.0, VW, VH, Color::new(1.0, 0.1, 0.1, g.flash * 1.5));
    }
    if matches!(g.state, State::Title | State::Pause | State::GameOver | State::Victory | State::StageClear | State::Cheats) {
        r(0.0, 0.0, VW, VH, rgba(0, 0, 20, 140));
    }
}

/// Textes en pleine résolution par-dessus la scène.
pub fn draw_texts(g: &Game, t: &Txt) {
    let cam = g.cam_x;
    let gold = rgb(255, 215, 60);
    for &(x, y, s) in &g.level.signs {
        if !g.on_title() && x > cam - 60.0 && x < cam + VW + 60.0 {
            t.put(s, x - cam, y - 35.0, 7.5, WHITE, true);
        }
    }
    if !g.on_title() {
        if let Some(l) = &g.luc {
            t.put("Luc", l.b.cx() - cam, l.b.y - 5.0, 6.0, WHITE, true);
        }
        for p in &g.fx.pops {
            let a = (1.4 - p.t).clamp(0.0, 1.0);
            t.put(&p.text, p.x - cam, p.y, 8.0, Color::new(p.col.r, p.col.g, p.col.b, a), true);
        }
        if let Some(b) = &g.boss {
            for pw in &b.paws {
                if pw.mode == PawMode::SwipeWarn && (g.time * 10.0) as i32 % 2 == 0 {
                    t.put("!", pw.x - cam - 62.0, FLOOR - 8.0, 34.0, rgb(255, 60, 50), true);
                }
            }
            if b.state != BState::Dead {
                t.put("ACAB LE DESTRUCTEUR", VW / 2.0, 249.0, 8.0, WHITE, true);
            }
        }
        if let Some(c) = &g.camille {
            if c.state != BState::Dead {
                t.put("CAMILLE LA GÉANTE", VW / 2.0, 249.0, 8.0, WHITE, true);
            }
        }
        let p = &g.p;
        t.put(&format!("x{}", p.lives), 179.0, 13.0, 10.0, WHITE, false);
        t.put(&format!("{}", g.olives), 239.0, 13.0, 10.0, WHITE, false);
        t.put(&format!("SCORE {:06}", g.score), 366.0, 13.0, 10.0, WHITE, false);
        let ammo = |w: Weapon| if w == Weapon::Olive || g.cheat_lock { "∞".to_string() } else { p.ammo[w.idx()].to_string() };
        t.put(&format!("{}  {}", p.weapon.name(), ammo(p.weapon)), 25.0, 29.0, 8.0, WHITE, false);
        if let Some(o) = p.other {
            t.put(&format!("{}  {}", o.name(), ammo(o)), 22.0, 42.0, 6.0, rgb(190, 196, 210), false);
        }
        let mut y = 48.0;
        if p.fumette > 0.0 {
            t.put("FUMETTE : ralenti, planeur, score x2", 82.0, y, 6.5, rgb(160, 255, 140), false);
            y += 9.0;
        }
        if p.glouglou > 0.0 {
            t.put("BON-GLOUGLOU : invincible !", 82.0, y, 6.5, gold, false);
        }
        if p.scooter && !p.combo.is_empty() {
            t.put(&format!("{} figure(s) en l'air...", p.combo.len()), VW / 2.0, 60.0, 8.0, gold, true);
        }
        if g.banner.1 > 0.0 {
            let a = g.banner.1.min(1.0);
            t.put(&g.banner.0, VW / 2.0, 100.0, 22.0, Color::new(1.0, 0.9, 0.3, a), true);
        }
    }
    let blink = (g.time * 3.0) as i32 % 2 == 0;
    // Petit « C » discret : le menu des cheats.
    if matches!(g.state, State::Title | State::Play) {
        t.put("C", 5.0, 266.0, 6.5, Color::new(1.0, 1.0, 1.0, 0.45), false);
    }
    match g.state {
        State::Cheats => {
            let (pw, ph) = (250.0, 168.0);
            let (px, py) = ((VW - pw) / 2.0, 46.0);
            draw_rectangle(t.ox + px * t.s, t.oy + py * t.s, pw * t.s, ph * t.s, Color::new(0.03, 0.03, 0.1, 0.88));
            draw_rectangle_lines(t.ox + px * t.s, t.oy + py * t.s, pw * t.s, ph * t.s, 2.0 * t.s, gold);
            t.put("CHEATS", VW / 2.0, py + 24.0, 20.0, gold, true);
            let yn = |b: bool| if b { "OUI" } else { "NON" };
            let rows = [
                format!("Niveau : {}", if g.cheat_stage == 2 { "2 — Marseille 2099" } else { "1 — Le Vieux-Port" }),
                format!("Invincibilité : {}", yn(g.invincible)),
                format!("Luc la Quenelle : {}", yn(g.cheat_luc)),
                format!("Arme 1 : {}", g.cheat_w1.map_or("normale", |w| w.name())),
                match g.cheat_w1 {
                    Some(_) => format!("Arme 2 : {}", g.cheat_w2.map_or("aucune", |w| w.name())),
                    None => "Arme 2 : —".to_string(),
                },
                format!("Armes verrouillées : {}", yn(g.cheat_lock)),
            ];
            for (i, row) in rows.iter().enumerate() {
                let sel = i == g.cheat_sel;
                let txt = if sel { format!(">  {}  <", row) } else { row.clone() };
                t.put(&txt, VW / 2.0, py + 48.0 + i as f32 * 15.0, 10.5, if sel { WHITE } else { rgb(170, 176, 196) }, true);
            }
            let hint = match g.cheat_sel {
                0 if g.cheat_from == State::Play => "Gauche / Droite : changer de niveau (en refermant, ou Entrée tout de suite)",
                0 => "Gauche / Droite : niveau de départ      Entrée : le lancer tout de suite",
                1 => "Entrée : activer / désactiver (Gopal et Luc)",
                2 => "Entrée : un coéquipier IA vient aider Gopal",
                3 => "Gauche / Droite : arme de départ (« normale » = sans cheat)",
                4 if g.cheat_w1.is_none() => "Choisis d'abord une arme 1",
                4 => "Gauche / Droite : seconde arme portée",
                _ => "Munitions illimitées, les armes ramassées sont refusées",
            };
            t.put(hint, VW / 2.0, py + 144.0, 7.0, rgb(190, 255, 170), true);
            let close = match pad::kind() {
                Some(_) => format!("Haut / Bas : choisir      C, Échap ou {} : fermer", pad::name(B::Circle)),
                None => "Haut / Bas : choisir      C ou Échap : fermer".to_string(),
            };
            t.put(&close, VW / 2.0, py + 158.0, 6.5, WHITE, true);
        }
        State::Title => {
            let ink = rgb(22, 18, 0);
            t.put("de Nice", 262.0, 203.0, 30.0, ink, true);
            t.put(&format!("Record : {}", g.hiscore), VW / 2.0, 16.0, 9.0, ink, true);
            if blink {
                let start = match pad::kind() {
                    Some(_) => format!("APPUIE SUR ENTRÉE (ou {})", pad::name(B::Cross)),
                    None => "APPUIE SUR ENTRÉE".to_string(),
                };
                t.put(&start, VW / 2.0, 224.0, 13.0, WHITE, true);
            }
            let pad_line = format!(
                "Manette : stick = bouger   •   {} = sauter   •   {}/{} = tirer   •   {} = arme   •   {} = figure   •   {}/{} = viser   •   {} = pause",
                pad::name(B::Cross),
                pad::name(B::Square),
                pad::name(B::R2),
                pad::name(B::Circle),
                pad::name(B::Triangle),
                pad::name(B::L1),
                pad::name(B::R1),
                pad::name(B::Start),
            );
            let mut lines = vec![
                "Flèches : courir et viser (8 directions)   —   Bas : se coucher   —   Maj : viser sur place   —   X : tirer   —   B : changer d'arme",
                "ESPACE : sauter (2 fois = double saut)   —   Bas + saut : descendre d'un auvent",
                "V : figure en trottinette (seul, + Haut, + Bas)   —   Trottinette : écrase les ennemis   —   P : pause   —   M : son   —   F : plein écran",
                "Joint = bonus fumette   •   Bouteille = bonus bon-glouglou   •   Pan bagnat = cœur",
            ];
            if pad::kind().is_some() {
                lines.insert(3, &pad_line);
            }
            for (i, l) in lines.iter().enumerate() {
                t.put(l, VW / 2.0, 234.5 + i as f32 * 8.0, 6.0, WHITE, true);
            }
        }
        State::Pause => {
            t.put("PAUSE", VW / 2.0, 120.0, 34.0, WHITE, true);
            let txt = match pad::kind() {
                Some(_) => format!(
                    "P ou Échap ({}) : reprendre   —   Q ({}) : retour au titre",
                    pad::name(B::Start),
                    pad::name(B::Triangle)
                ),
                None => "P ou Échap : reprendre   —   Q : retour au titre".to_string(),
            };
            t.put(&txt, VW / 2.0, 150.0, 9.0, WHITE, true);
        }
        State::GameOver => {
            t.put("PERDU, FADA !", VW / 2.0, 110.0, 36.0, rgb(230, 45, 50), true);
            t.put(&format!("Score : {}", g.score), VW / 2.0, 140.0, 14.0, WHITE, true);
            if g.new_record {
                t.put("NOUVEAU RECORD !", VW / 2.0, 160.0, 12.0, gold, true);
            }
            if blink {
                t.put("ENTRÉE pour revenir au titre", VW / 2.0, 200.0, 11.0, WHITE, true);
            }
        }
        State::StageClear => {
            t.put("ACAB EST VAINCU !", VW / 2.0, 86.0, 34.0, gold, true);
            t.put("Il ronronne... mais une faille temporelle s'ouvre au-dessus du Vieux-Port !", VW / 2.0, 112.0, 9.0, WHITE, true);
            t.put("Direction : MARSEILLE 2099", VW / 2.0, 136.0, 16.0, rgb(110, 235, 255), true);
            t.put(&format!("Score : {}", g.score), VW / 2.0, 160.0, 12.0, WHITE, true);
            if blink && g.state_t > 1.5 {
                let go = match pad::kind() {
                    Some(_) => format!("ENTRÉE ou {} pour continuer", pad::name(B::Cross)),
                    None => "ENTRÉE pour continuer".to_string(),
                };
                t.put(&go, VW / 2.0, 205.0, 11.0, WHITE, true);
            }
        }
        State::Victory => {
            t.put("CAMILLE EST VAINCUE !", VW / 2.0, 90.0, 34.0, gold, true);
            t.put("Elle a rétréci et file se cacher. Gopal peut enfin rentrer à Nice.", VW / 2.0, 116.0, 10.0, WHITE, true);
            t.put(&format!("Score final : {}", g.score), VW / 2.0, 146.0, 16.0, WHITE, true);
            if g.new_record {
                t.put("NOUVEAU RECORD !", VW / 2.0, 168.0, 12.0, gold, true);
            }
            if blink {
                t.put("ENTRÉE pour revenir au titre", VW / 2.0, 210.0, 11.0, WHITE, true);
            }
        }
        _ => {}
    }
}
