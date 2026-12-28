//! Décors et sprites générés, animations articulées, effets et interface.

use crate::boss::{BState, Boss, Paw, PawMode};
use crate::game::*;
use crate::level::*;
use crate::pad::{self, B};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

#[path = "gfx_futur.rs"]
mod futur;
#[path = "intro.rs"]
mod intro;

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

pub struct Art {
    backgrounds: [Texture2D; 2],
    sprites: Texture2D,
    heroes: Texture2D,
    luc: Texture2D,
    intro: intro::Art,
    acab: Texture2D,
    camille: Texture2D,
    walls: Texture2D,
}

impl Art {
    pub fn load() -> Self {
        let png = |bytes: &[u8]| {
            let texture = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
            texture.set_filter(FilterMode::Linear);
            texture
        };
        Self {
            intro: intro::Art::load(png),
            backgrounds: [png(include_bytes!("../assets/port.png")), png(include_bytes!("../assets/futur.png"))],
            walls: png(include_bytes!("../assets/murs.png")),
            sprites: png(include_bytes!("../assets/ennemis.png")),
            camille: png(include_bytes!("../assets/camille.png")),
            acab: png(include_bytes!("../assets/acab.png")),
            heroes: png(include_bytes!("../assets/heros.png")),
            luc: png(include_bytes!("../assets/luc.png")),
        }
    }

    fn background(&self, cam: f32, futur: bool, dusk: f32, alert: f32) {
        // Marge pour le roulis et défilement lent jusqu'à l'arène.
        let x = -10.0 - 120.0 * (cam / (ARENA_COL as f32 * TILE)).clamp(0.0, 1.0);
        let tint = mix(rgb(207, 212, 225), rgb(142, 106, 154), dusk);
        draw_texture_ex(&self.backgrounds[futur as usize], x, -12.0, mix(tint, rgb(255, 96, 100), alert),
            DrawTextureParams { dest_size: Some(vec2(VW + 140.0, VH + 24.0)), ..Default::default() });
    }

    fn wall(&self, c: i32, row: i32, futur: bool) {
        // Chaque matériau occupe quatre colonnes sur deux rangées.
        let u = c.rem_euclid(4) as f32 * 128.0;
        let v = (row % 2 + if futur { 2 } else { 0 }) as f32 * 128.0;
        draw_texture_ex(&self.walls, c as f32 * TILE, row as f32 * TILE, WHITE, DrawTextureParams {
            source: Some(Rect::new(u, v, 128.0, 128.0)),
            dest_size: Some(vec2(TILE, TILE)),
            ..Default::default()
        });
    }

    // Cases de 256 px, centrées sur les pieds, avec 240 px utiles sur le grand axe.
    fn sprite(&self, index: usize, x: f32, bottom: f32, size: f32, flip: bool, tint: Color) {
        let side = size * 256.0 / 240.0;
        let src = Rect::new((index % 4 * 256) as f32, (index / 4 * 256) as f32, 256.0, 256.0);
        draw_texture_ex(&self.sprites, x - side * 0.5, bottom - side, tint, DrawTextureParams {
            source: Some(src), dest_size: Some(vec2(side, side)), flip_x: flip, ..Default::default()
        });
    }
}

/// Profondeur d'une tuile sous la surface (pour assombrir les fondations).
fn depth(lv: &Level, c: i32, row: i32) -> i32 {
    (1..10).find(|&k| !matches!(lv.get(c, row - k), Tile::Solid | Tile::Top)).unwrap_or(10)
}

fn tiles(art: &Art, lv: &Level, cam: f32) {
    let c0 = (cam / TILE).floor() as i32 - 1;
    for c in c0..c0 + 33 {
        // Deux rangées de plus sous l'écran, pour les secousses de caméra.
        for row in 0..ROWS as i32 + 2 {
            let (x, y) = (c as f32 * TILE, row as f32 * TILE);
            let h = hash(c * 71 + row * 13);
            match lv.get(c, row.min(ROWS as i32 - 1)) {
                Tile::Empty => {}
                Tile::Top if row < ROWS as i32 => {
                    art.wall(c, row, false);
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
                    art.wall(c, row, false);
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
        r(x - 1.8, y - 52.0, 3.6, 52.0, OUT);
        r(x - 1.2, y - 52.0, 2.4, 52.0, rgb(120, 88, 64));
        let y = y - 22.0;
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

fn cannabis_leaf(x: f32, y: f32, time: f32) {
    // Sept folioles dentées partent du même point, en haut de la tige.
    push(x, y + 3.2, 0.09 * (time * 2.8 + x).sin(), 1.0);
    outlined(0.55, false, |p| {
        p.line((0.0, 0.0), (-0.4, 4.3), 1.1, rgb(142, 223, 52));
        for i in -3i32..=3 {
            let (len, width) = [(12.6, 2.0), (11.4, 1.8), (9.5, 1.6), (6.6, 1.3)][i.unsigned_abs() as usize];
            push(0.0, 0.0, i as f32 * 0.64, 1.0);
            let spine = (0.0, -len * 0.43);
            for (side, color) in [(-1.0, rgb(127, 238, 50)), (1.0, rgb(17, 166, 56))] {
                let mut prev = (0.0, 0.0);
                for (u, w) in [(0.36, 1.0), (0.38, 0.61), (0.60, 0.94), (0.59, 0.53),
                               (0.79, 0.65), (0.75, 0.32), (1.0, 0.0)] {
                    let pt = (side * (width + p.grow()) * w, -(len + p.grow()) * u);
                    tri(spine, prev, pt, p.col(color));
                    prev = pt;
                }
            }
            if p.fill() {
                tri((-0.31, 0.0), (0.0, -len * 0.84), (0.31, 0.0), rgb(215, 255, 104));
            }
            pop();
        }
    });
    pop();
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
        PickKind::Fumette => cannabis_leaf(x, y, time),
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

// Le G suit l'inclinaison du buste et reste lisible quand le joueur se retourne.
fn monogram_g(x: f32, y: f32, height: f32, angle: f32, aspect: f32) {
    push(x, y, angle, aspect);
    push_scale(height * 0.5);
    let edge = |a: f32, d: f32| (a.cos() * d, a.sin() * d);
    for i in 0..28 {
        let a = i as f32 * 0.2;
        tri(edge(a, 1.0), edge(a + 0.2, 1.0), edge(a, 0.56), BLACK);
        tri(edge(a + 0.2, 1.0), edge(a + 0.2, 0.56), edge(a, 0.56), BLACK);
    }
    r(0.0, -0.10, 1.0, 0.35, BLACK);
    r(0.58, 0.0, 0.42, 0.67, BLACK);
    pop();
    pop();
}

// Les deux personnages partagent les baskets de la première planche.
fn hero_part(art: &Art, hero: Hero, col: usize, left: bool) -> (&Texture2D, Rect) {
    if hero == Hero::Luc && col != 3 {
        let src = match col {
            0 if left => Rect::new(555.0, 6.0, 472.0, 856.0),
            0 => Rect::new(32.0, 6.0, 469.0, 860.0),
            1 => Rect::new(1075.0, 96.0, 366.0, 755.0),
            _ => Rect::new(1485.0, 100.0, 276.0, 761.0),
        };
        (&art.luc, src)
    } else {
        (&art.heroes, Rect::new(col as f32 * 192.0 + 0.5, 0.5, 191.0, 319.0))
    }
}

// La bande extérieure suit le genou sans coupure, même pendant les figures.
fn gopal_trousers(hip: P2, knee: P2, ankle: P2, near: bool) {
    let yellow = if near { rgb(255, 203, 15) } else { rgb(220, 147, 9) };
    let fold = if near { rgb(199, 116, 5) } else { rgb(159, 83, 7) };
    let calf = lerp2(knee, ankle, 0.55);
    let (x, y) = (ankle.0 - 0.25, ankle.1 - 1.05);
    outlined(0.26, false, |q| {
        q.line(hip, knee, 5.6, yellow);
        q.line(knee, calf, 5.0, yellow);
        q.ell(x, y, 3.1, 1.45, yellow);
    });
    // Plis du tissu au genou et au-dessus de la basket.
    tri((hip.0 + 0.75, hip.1), (hip.0 + 1.55, hip.1),
        (knee.0 + 0.5, knee.1 - 1.2), fold);
    tri((knee.0 + 2.4, knee.1 - 0.7), (knee.0 + 1.7, knee.1 + 0.6),
        (knee.0 - 1.6, knee.1 + 1.1), fold);
    tri((x - 2.7, y + 0.3), (x + 1.8, y - 0.9), (x + 2.7, y + 0.2), fold);
    tri((x + 1.3, y - 0.2), (x + 2.5, y + 0.5), (x - 1.2, y + 1.1), fold);
    if near {
        let seam = (knee.0 - 0.75, knee.1);
        cap((hip.0 - 1.3, hip.1), seam, 1.1, BLACK);
        cap(seam, (x - 1.0, y + 0.74), 1.1, BLACK);
    }
}

fn player(art: &Art, p: &Player, time: f32) {
    if p.b.on_ground {
        draw_ellipse(p.b.cx(), p.b.bottom() + 0.5, if p.crouch { 21.0 } else { 10.5 }, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
    }
    if p.invuln > 0.0 && (time * 22.0) as i32 % 2 == 0 {
        return;
    }
    let (rot, body_rot, deck) = p.rots();
    let prone = p.crouch;
    let skin = rgb(228, 172, 128);
    let witch = p.hero == Hero::Sony;
    let tracksuit = p.hero == Hero::Luc;
    let tee = if tracksuit { rgb(36, 34, 41) } else { rgb(250, 208, 40) };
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
    let lift = if p.scooter && !p.flying { 4.0 } else { 0.0 };
    if p.scooter && !p.flying {
        scooter(deck, p.dist * 0.5);
    }
    push(0.0, -lift - 9.0, body_rot, 1.0);
    push(0.0, 9.0, 0.0, 1.0);

    let (near, far, hip_y, lean) = p.pose(time);
    let hip = (0.0, hip_y);
    // Le buste gauche de Luc est déjà orienté. Annuler le miroir pour garder le L lisible.
    let part = |col: usize, x: f32, y: f32, w: f32, h: f32, tint: Color| {
        let flip_x = tracksuit && col == 0 && p.face < 0.0;
        let (tex, src) = hero_part(art, p.hero, col, flip_x);
        draw_texture_ex(tex, x, y, tint, DrawTextureParams {
            source: Some(src), dest_size: Some(vec2(w, h)), flip_x, ..Default::default()
        });
    };
    let leg = |foot: P2, foreground: bool| {
        let tint = if foreground { WHITE } else { rgb(160, 165, 185) };
        let ankle = (foot.0, foot.1 - 1.4);
        let knee = ik(hip, ankle, 5.8, 5.8, -1.0);
        if tracksuit {
            let segment = |col: usize, a: P2, b: P2, width: f32| {
                let v = vec2(b.0 - a.0, b.1 - a.1);
                push(a.0, a.1, (-v.x).atan2(v.y), 1.0);
                part(col, -width * 0.5, -1.1, width, v.length() + 2.0, tint);
                pop();
            };
            segment(2, knee, ankle, 3.2);
            segment(1, hip, knee, 4.2);
        } else {
            gopal_trousers(hip, knee, ankle, foreground);
        }
        let tilt = (-foot.1 * 0.18).min(1.0) * (0.5 - foot.0 * 0.09);
        push(ankle.0, ankle.1, tilt, 1.0);
        part(3, -1.6, -1.3, 5.6, 2.7, tint);
        pop();
    };
    if witch {
        art.intro.sony.player(p, time);
    } else {
        leg(far, false);
        leg(near, true);
    }
    // Visée dans le repère du corps ; le bout du canon est à GUN_REACH de l'épaule (voir `Player::muzzle`).
    let (ax, ay) = p.body_aim();
    let kick = if p.muzzle > 0.0 { 1.4 } else { 0.0 };
    let anchor = Player::arm_anchor(hip_y, lean);
    let hand = (anchor.0 + ax * (GUN_REACH - 9.0 - kick), anchor.1 + ay * (GUN_REACH - 9.0 - kick));
    let shoulder = (lean * 0.45 - 2.5, hip_y - 7.0);
    // Les héros tiennent la poignée sous le canon pour dégager leurs initiales.
    let palm = (hand.0 - 2.8 * ay - ax, hand.1 + 2.8 * ax - ay);
    let elbow = ik(shoulder, palm, 5.7, 5.7, 1.0);
    let tip = (hand.0 + ax * 9.0, hand.1 + ay * 9.0);

    if witch {
        // Sony dirige son arme par magie, y compris les mains sur le balai.
        for i in 0..5 {
            let a = time * 5.0 + i as f32 * TAU / 5.0;
            sparkle(hand.0 + 3.3 * a.cos(), hand.1 + 3.3 * a.sin(), 1.1, rgb(232, 147, 255));
        }
    } else {
        // Le bras arrière soutient le canon. Le buste masque son épaule.
        let grip = (hand.0 + ax * 3.0, hand.1 + ay * 3.0);
        let back = (lean * 0.45 + 2.0, hip_y - 7.0);
        let joint = ik(back, grip, 5.5, 5.5, 1.0);
        outlined(0.45, false, |q| {
            q.line(back, joint, 2.8, shade(tee, 0.7));
            q.line(joint, grip, 2.4, shade(if tracksuit { tee } else { skin }, 0.78));
        });
        push(0.0, hip_y, lean.atan2(16.0), 1.0);
        part(0, -5.6, -18.8, 10.4, 19.8, WHITE);
        if !tracksuit {
            monogram_g(1.48, -7.43, 3.52, -0.10, 0.84 * p.face);
        }
        pop();
    }

    outlined(0.5, false, |q| {
        // Bras de devant et arme, pointés dans la direction de visée.
        q.line((hand.0 - ax * 2.5, hand.1 - ay * 2.5), tip, 2.8, gun);
        q.line((hand.0 - ax * 3.0, hand.1 - ay * 3.0), (hand.0 + ax * 1.0, hand.1 + ay * 1.0), 3.6, rgb(44, 44, 52));
        if witch {
            q.ell(hand.0, hand.1, 1.6, 1.6, rgb(208, 121, 255));
            if q.fill() { sparkle(hand.0, hand.1, 1.2, WHITE); }
            return;
        }
        q.line(hand, palm, 2.3, rgb(44, 44, 52));
        if tracksuit {
            q.line(shoulder, elbow, 3.6, tee);
            q.line(elbow, palm, 3.0, tee);
            if q.fill() {
                cap(shoulder, elbow, 0.55, WHITE);
                cap(elbow, palm, 0.55, WHITE);
            }
        } else {
            q.line(shoulder, elbow, 2.6, skin);
            q.line(shoulder, lerp2(shoulder, elbow, 0.52), 3.6, tee);
            q.line(elbow, palm, 2.6, skin);
        }
        q.ell(palm.0, palm.1, 1.7, 1.7, skin);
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

fn enemy(art: &Art, e: &Enemy, time: f32, robo: bool) {
    let (index, size) = match e.kind {
        EKind::Rat => (if robo { 5 } else { 0 }, 22.0),
        EKind::Gabian => (if robo { 6 } else { 1 }, 20.0),
        EKind::Livreur => (if robo { 6 } else { 4 }, 23.0),
        EKind::Bouliste => (if robo { 7 } else { 2 }, 26.0),
        EKind::Poissonniere => (3, 27.0),
    };
    let flying = matches!(e.kind, EKind::Gabian | EKind::Livreur);
    let mut bottom = e.b.bottom();
    if flying {
        bottom += (time * 9.0).sin() + if robo { 0.0 } else { 2.0 };
    } else {
        draw_ellipse(e.b.cx(), bottom, e.b.w * 0.6, 1.4, 0.0, rgba(0, 0, 0, 64));
        bottom -= (e.b.x * 0.32).sin().abs();
    }
    let tint = if e.flash > 0.0 { rgb(255, 90, 90) }
        else if robo && index == 3 { rgb(115, 224, 255) }
        else { WHITE };
    art.sprite(index, e.b.cx(), bottom, size, e.dir < 0.0, tint);
}

fn shots(art: &Art, g: &Game) {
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
                    futur::crotte_shadow(s.x, s.y, s.r);
                }
                futur::crotte(art, s.x, s.y, s.r, (g.time * 5.0 + s.x * 0.05).sin() * 0.6, g.time);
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
/// Le joueur change de visée, le bout du jet finit sa course et le jet se courbe comme un tuyau.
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

/// Planche d'Acab : expressions, corps et membres, poses des pattes.
#[derive(Clone, Copy)]
enum CatPart {
    Idle, Snarl, Roar, Hurt,
    Body, Tail, Limb, Ruff,
    Paw, Slam, Swipe, Flat,
}

impl Art {
    fn cat_part(&self, part: CatPart, center: P2, size: P2, angle: f32, tint: Color) {
        let i = part as usize;
        let src = Rect::new((i % 4 * 452 + 2) as f32, (i / 4 * 452 + 2) as f32, 448.0, 448.0);
        draw_texture_ex(&self.acab, center.0 - size.0 * 0.5, center.1 - size.1 * 0.5, tint,
            DrawTextureParams {
                source: Some(src), dest_size: Some(vec2(size.0, size.1)),
                rotation: angle, ..Default::default()
            });
    }
}

fn cat_arm(art: &Art, b: &Boss, paw: &Paw, far: bool, tint: Color) {
    let bx = b.ax + b.off();
    let sh = if far { (bx + 325.0, 131.0) } else { (bx + 354.0, 130.0) };
    let tint = if far { shade(tint, 0.72) } else { tint };
    let tremor = paw.tremor(b.clock);
    let px = paw.x + tremor;
    let wrist = if paw.flat() { (px + 21.0, paw.y - 17.0) } else { (px + 10.0, paw.y - 27.0) };
    let d = (wrist.0 - sh.0).hypot(wrist.1 - sh.1);
    let len = (d * 0.505).max(42.0);
    let mut elbow = ik(sh, wrist, len, len, -1.0);
    // Le coude reste au-dessus du quai pendant les longues extensions.
    elbow.1 = elbow.1.min(FLOOR - 23.0);
    // Les deux segments se recouvrent au coude, même en extension maximale.
    for (a, end, width) in [(sh, elbow, 49.0), (elbow, wrist, 39.0)] {
        let v = vec2(end.0 - a.0, end.1 - a.1);
        art.cat_part(CatPart::Limb, lerp2(a, end, 0.5), (v.length() + width * 0.78, width), v.y.atan2(v.x), tint);
    }
}

/// Les doigts restent au premier plan quand le poignet passe derrière le museau.
fn cat_paw(art: &Art, b: &Boss, paw: &Paw, tint: Color) {
    let tremor = paw.tremor(b.clock);
    let px = paw.x + tremor;
    // L'impact comprime les doigts puis la patte reprend son appui.
    let impact = if paw.resting() { (-13.0 * paw.t).exp() * (paw.t * 25.0).cos() } else { 0.0 };
    let rect = paw.rect();
    let (pose, extra, offset) = match (paw.flat(), paw.claws()) {
        (false, false) => (CatPart::Paw, 0.0, 0.0),
        (false, true) => (CatPart::Slam, 0.0, 0.0),
        (true, false) => (CatPart::Flat, 0.0, 0.0),
        (true, true) => (CatPart::Swipe, 8.0, -4.0),
    };
    let w = rect.w * (1.0 + 0.12 * impact) + extra;
    let h = rect.h * (1.0 - 0.19 * impact);
    let tilt = match paw.mode {
        PawMode::Track => (b.clock * 8.0).sin() * 0.12,
        PawMode::Lock => tremor * 0.035,
        PawMode::Lift => (paw.t * PI).sin() * 0.32,
        _ => 0.0,
    };
    art.cat_part(pose, (px + offset, paw.y - h * 0.5), (w, h), tilt, tint);
}

fn cat(art: &Art, b: &Boss) {
    use CatPart::*;
    let bx = b.ax + b.off();
    let time = b.clock;
    let (hx, hy, _) = b.head();
    let dying = b.state == BState::Dying;
    let breath = (time * 2.4).sin();
    let tint = mix(WHITE, rgb(255, 115, 105), (b.flash * 10.0).clamp(0.0, 1.0));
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

    // La queue pivote à la base, derrière le dos. Le bassin reste au sol.
    let swing = 0.15 + 0.28 * (time * 2.7).sin();
    push(bx + 450.0, FLOOR - 53.0, swing, 1.0);
    art.cat_part(Tail, (0.0, -69.0), (78.0, 141.0), 0.0, tint);
    pop();
    let height = 160.0 + 3.2 * breath;
    art.cat_part(Body, (bx + 401.0, FLOOR - height * 0.5), (204.0, height), 0.0, tint);
    art.cat_part(Ruff, (hx + 46.0, hy + 33.0), (106.0, 111.0), -0.15, tint);
    cat_arm(art, b, &b.paws[1], true, tint);
    cat_paw(art, b, &b.paws[1], shade(tint, 0.72));

    // Garde le museau près du point d'émission pendant chaque crachat.
    let face = if dying {
        Hurt
    } else if b.jaw_open() {
        Roar
    } else if b.mouth > 0.12 || b.paws.iter().any(|p| p.claws()) {
        Snarl
    } else if b.flash > 0.055 {
        Hurt
    } else {
        Idle
    };
    let tilt = if dying {
        0.09 * (time * 43.0).sin() - 0.4 * b.t.min(1.0)
    } else {
        (-0.14 * b.eye.1 + 0.024 * breath) * (1.0 - b.mouth)
    };
    let jaw = if matches!(face, Roar) { 3.0 } else { 0.0 };
    art.cat_part(face, (hx, hy + jaw * 0.5), (143.0, 124.0 + jaw), tilt, tint);
    cat_arm(art, b, &b.paws[0], false, tint);
    cat_paw(art, b, &b.paws[0], tint);
}

// ---------------------------------------------------------------- scène

fn heart(x: f32, y: f32, c: Color, s: f32) {
    draw_circle(x - 2.2 * s, y - 1.0 * s, 2.8 * s, c);
    draw_circle(x + 2.2 * s, y - 1.0 * s, 2.8 * s, c);
    tri((x - 4.8 * s, y + 0.2 * s), (x + 4.8 * s, y + 0.2 * s), (x, y + 5.6 * s), c);
}

pub fn draw_title(art: &Art, logo: &Texture2D, time: f32, x: f32, y: f32, scale: f32) {
    push(x, y, 0.0, 1.0);
    push_scale(scale);
    draw_texture_ex(logo, 0.0, 0.0, WHITE, DrawTextureParams {
        dest_size: Some(vec2(VW, VH)), ..Default::default()
    });
    art.intro.title(time);
    pop();
    pop();
}

// La quatrième carte annonce Nolanouille sans l'ajouter aux héros jouables.
fn hero_cards() -> impl Iterator<Item = (Option<Hero>, f32)> {
    Hero::PLAYABLE.into_iter().map(Some).chain([None]).enumerate()
        .map(|(i, hero)| (hero, 69.0 + i as f32 * 114.0))
}

fn hero_selection(art: &Art, g: &Game) {
    r(0.0, 0.0, VW, VH, rgba(4, 12, 38, 158));
    let ink = rgb(12, 19, 40);
    let gold = rgb(255, 215, 60);
    for (hero, x) in hero_cards() {
        let selected = Some(g.p.hero) == hero;
        let (base, ray) = match hero {
            Some(Hero::Gopal) => (rgb(242, 141, 23), rgb(255, 194, 44)),
            Some(Hero::Luc) => (rgb(177, 27, 46), rgb(233, 54, 51)),
            Some(Hero::Sony) => (rgb(88, 30, 151), rgb(172, 80, 222)),
            None => (rgb(51, 65, 92), rgb(69, 89, 122)),
        };
        // Rayons de bande dessinée derrière le portrait.
        let (left, right) = (x - 52.0, x + 52.0);
        r(left - 5.0, 52.0, 114.0, 173.0, ink);
        if selected {
            r(left - 3.0, 54.0, 110.0, 167.0, gold);
        }
        r(left, 57.0, 104.0, 115.0, base);
        let center = (x, 118.0);
        for y in [57.0, 172.0] {
            for i in 0..8 {
                let xx = left + i as f32 * 13.0;
                tri(center, (xx, y), (xx + 6.5, y), ray);
            }
        }
        for xx in [left, right] {
            for i in 0..5 {
                let y = 57.0 + i as f32 * 23.0;
                tri(center, (xx, y), (xx, y + 11.5), ray);
            }
        }
        if let Some(hero) = hero {
            art.intro.selection_portrait(hero, x);
        }
        r(left, 172.0, 104.0, 46.0, ink);
        if selected {
            let y = 42.0 + (g.time * 5.0).sin() * 1.8;
            tri((x - 10.0, y - 2.0), (x + 10.0, y - 2.0), (x, y + 10.0), ink);
            tri((x - 7.0, y), (x + 7.0, y), (x, y + 8.0), gold);
        } else {
            r(left, 57.0, 104.0, 115.0, rgba(9, 17, 44, 92));
        }
    }
}

fn hud(art: &Art, g: &Game) {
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
    // Vies : portrait du personnage choisi.
    if p.hero == Hero::Sony {
        art.intro.sony.portrait(0, 168.0, 17.0, 16.0);
    } else {
        let (tex, mut head) = hero_part(art, p.hero, 0, false);
        head.h = if p.hero == Hero::Luc { 298.0 } else { 136.0 };
        draw_texture_ex(tex, 159.0, 2.0, WHITE, DrawTextureParams {
            source: Some(head), dest_size: Some(vec2(19.0, 13.5)), ..Default::default()
        });
    }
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
pub fn draw_scene(art: &Art, g: &Game, rt: &RenderTarget) {
    let cam = g.cam_x;
    let dusk = g.boss.as_ref().map(|b| b.rise).unwrap_or(0.0);
    let futur = g.level.stage == 2;
    let alert = g.camille.as_ref().map(|c| c.rise * 0.6).unwrap_or(0.0);
    let sway = if g.state == State::Play { (g.time * 2.2).sin() * 1.8 * g.p.glouglou.min(1.0) } else { 0.0 };
    set_cam(rt, 0.0, 0.0, sway);
    clear_background(BLACK);
    if g.state == State::Intro {
        art.intro.draw(g.p.hero, g.state_t);
        return;
    }
    if g.state == State::SelectHero {
        art.background(0.0, g.cheat_stage == 2, 0.0, 0.0);
        hero_selection(art, g);
        return;
    }
    art.background(cam, futur, dusk, alert);

    let (sx, sy) = if g.fx.shake > 0.0 {
        (rand::gen_range(-1.0, 1.0) * g.fx.shake, rand::gen_range(-1.0, 1.0) * g.fx.shake)
    } else {
        (0.0, 0.0)
    };
    set_cam(rt, cam + sx, 2.0 + sy, sway);
    if futur {
        futur::decos(&g.level, cam, g.time);
        futur::tiles(art, &g.level, cam, g.time);
    } else {
        decos(&g.level, cam, g.time, dusk);
        tiles(art, &g.level, cam);
    }
    if let Some(c) = &g.camille {
        if c.state != BState::Dead {
            futur::camille(art, c, g.time);
        }
    }
    if let Some(b) = &g.boss {
        if b.state != BState::Dead {
            cat(art, b);
        }
    }
    pickups(g);
    for e in &g.enemies {
        if e.b.x > cam - 40.0 && e.b.x < cam + VW + 40.0 {
            enemy(art, e, g.time, futur);
        }
    }
    if g.state != State::Dead && g.state != State::GameOver {
        player(art, &g.p, g.time);
    }
    shots(art, g);
    flame_cone(&g.p, &g.level, g.time);
    for p in &g.fx.parts {
        let a = (p.life / p.max).clamp(0.0, 1.0);
        let s = p.size * (0.5 + 0.5 * a);
        draw_circle(p.x, p.y, s * 0.9, Color::new(p.col.r, p.col.g, p.col.b, p.col.a * a * 0.35));
        draw_circle(p.x, p.y, s * 0.55, Color::new(p.col.r, p.col.g, p.col.b, p.col.a * a));
    }

    set_cam(rt, 0.0, 0.0, 0.0);
    if !g.on_title() {
        hud(art, g);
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
    if g.state == State::Intro {
        intro::texts(t, g.p.hero, g.state_t);
        return;
    }
    let cam = g.cam_x;
    let gold = rgb(255, 215, 60);
    if g.state == State::SelectHero {
        t.put("CHOISIS TON PERSONNAGE", VW / 2.0, 32.0, 22.0, gold, true);
        for (hero, x) in hero_cards() {
            let (name, ability) = match hero {
                Some(Hero::Gopal) => ("GOPAL DE NICE", "Saute très haut"),
                Some(Hero::Luc) => ("LUC LA QUENELLE", "Tire 50 % plus vite"),
                Some(Hero::Sony) => ("SONY", "Vole sur un balai"),
                None => {
                    t.put("?", x, 148.0, 94.0, rgb(197, 211, 240), true);
                    ("NOLANOUILLE", "A venir...")
                }
            };
            let accent = if Some(g.p.hero) == hero { gold } else { rgb(192, 204, 227) };
            t.put(name, x, 191.0, 10.0, WHITE, true);
            t.put(ability, x, 208.0, 9.0, accent, true);
        }
        return;
    }
    for &(x, y, s) in &g.level.signs {
        if !g.on_title() && x > cam - 60.0 && x < cam + VW + 60.0 {
            t.put(s, x - cam, y - 57.0, 7.5, WHITE, true);
        }
    }
    if !g.on_title() {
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
    if g.state == State::Play {
        t.put("C", 5.0, 266.0, 6.5, Color::new(1.0, 1.0, 1.0, 0.45), false);
    }
    match g.state {
        State::Cheats => {
            let (pw, ph) = (250.0, 153.0);
            let (px, py) = ((VW - pw) / 2.0, (VH - ph) / 2.0);
            draw_rectangle(t.ox + px * t.s, t.oy + py * t.s, pw * t.s, ph * t.s, Color::new(0.03, 0.03, 0.1, 0.88));
            draw_rectangle_lines(t.ox + px * t.s, t.oy + py * t.s, pw * t.s, ph * t.s, 2.0 * t.s, gold);
            t.put("CHEATS", VW / 2.0, py + 24.0, 20.0, gold, true);
            let yn = |b: bool| if b { "OUI" } else { "NON" };
            let rows: [String; CHEATS] = [
                format!("Niveau : {}", if g.cheat_stage == 2 { "2 — Marseille 2099" } else { "1 — Le Vieux-Port" }),
                format!("Invincibilité : {}", yn(g.invincible)),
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
                0 => "Gauche / Droite pour le niveau, Entrée pour choisir le personnage",
                1 => "Entrée pour activer ou désactiver l'invincibilité",
                2 => "Gauche / Droite pour changer d'arme de départ",
                3 if g.cheat_w1.is_none() => "Choisis d'abord une arme 1",
                3 => "Gauche / Droite pour changer de seconde arme",
                _ => "Munitions illimitées, les armes ramassées sont refusées",
            };
            t.put(hint, VW / 2.0, py + 129.0, 7.0, rgb(190, 255, 170), true);
            let close = match pad::kind() {
                Some(_) => format!("Haut / Bas : choisir      C, Échap ou {} : fermer", pad::name(B::Circle)),
                None => "Haut / Bas : choisir      C ou Échap : fermer".to_string(),
            };
            t.put(&close, VW / 2.0, py + 143.0, 6.5, WHITE, true);
        }
        State::Title => {
            let ink = rgb(22, 18, 0);
            t.put("de Nice", 262.0, 203.0, 30.0, ink, true);
            t.put(&format!("Record : {}", g.hiscore), VW / 2.0, 16.0, 9.0, ink, true);
            t.put(concat!("v", env!("CARGO_PKG_VERSION")), VW / 2.0, VH - 10.0, 8.0, ink, true);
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
            let ending = match g.p.hero {
                Hero::Gopal => "Elle a rétréci et file se cacher. Gopal peut enfin rentrer à Nice.",
                Hero::Luc => "Elle a rétréci et file se cacher. Luc peut enfin rentrer à Nice.",
                Hero::Sony => "Elle a rétréci et file se cacher. Sony peut enfin rentrer chez elle !",
            };
            t.put(ending, VW / 2.0, 116.0, 10.0, WHITE, true);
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
