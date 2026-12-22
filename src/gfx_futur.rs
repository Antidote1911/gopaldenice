//! Rendu du niveau 2, Marseille 2099 : ciel synthwave, tours néon, voitures volantes,
//! gouffre quadrillé, ennemis robotisés, crottes et Camille la géante.

use super::*;
use crate::boss::BState;
use crate::camille::{Act, Camille, ARM_LEN};

const NEON: Color = Color::new(0.35, 0.92, 1.0, 1.0);
const PINK: Color = Color::new(1.0, 0.36, 0.78, 1.0);
const VIOLET: Color = Color::new(0.62, 0.38, 1.0, 1.0);

fn glow(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

// ---------------------------------------------------------------- décor

/// Ciel et lointains. `alert` (0..1) rougit tout à l'arrivée de Camille.
pub(super) fn background(cam: f32, time: f32, alert: f32) {
    let top = mix(rgb(10, 8, 34), rgb(36, 4, 22), alert);
    let mid = mix(rgb(66, 24, 108), rgb(116, 18, 52), alert);
    let bot = mix(rgb(255, 96, 140), rgb(255, 92, 60), alert);
    for i in 0..68 {
        let t = i as f32 / 67.0;
        let c = if t < 0.55 { mix(top, mid, t / 0.55) } else { mix(mid, bot, (t - 0.55) / 0.45) };
        r(0.0, i as f32 * 3.0, VW, 3.2, c);
    }
    // Étoiles qui scintillent.
    for i in 0..70 {
        let x = ((hash(i) % 480) as f32 - cam * 0.01).rem_euclid(VW);
        let y = (hash(i * 7) % 110) as f32;
        let tw = 0.5 + 0.5 * (time * (1.0 + (i % 3) as f32) + i as f32).sin();
        r(x, y, 1.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.25 + 0.5 * tw));
    }
    // Soleil rayé façon synthwave, à l'horizon.
    let (sx, sy, sr) = (300.0 - cam * 0.02, 132.0, 46.0);
    for i in 0..6 {
        draw_circle(sx, sy, sr + 28.0 - i as f32 * 5.0, glow(PINK, 0.05));
    }
    let mut dy = -sr;
    while dy < sr {
        let w = (sr * sr - dy * dy).max(0.0).sqrt();
        let k = (dy + sr) / (2.0 * sr);
        // Bandes vides qui descendent lentement dans la moitié basse.
        let band = ((dy * 0.5 - time * 3.0).rem_euclid(6.0)) < 1.0 + k * 2.4;
        if dy < 0.0 || !band {
            r(sx - w, sy + dy, 2.0 * w, 2.0, mix(rgb(255, 236, 120), rgb(255, 70, 160), k));
        }
        dy += 2.0;
    }
    towers(cam, time, 0.07, 34.0, 60.0, 70, 0.55, alert);
    bonne_mere(cam, time);
    towers(cam, time, 0.16, 44.0, 80.0, 95, 1.0, alert);
    traffic(cam, time);
    monorail(cam, time);
    abyss(cam, time);
}

/// Rangée de gratte-ciel : `par` parallaxe, `w` largeur, hauteur de base `h0` + variation `hv`.
fn towers(cam: f32, time: f32, par: f32, w: f32, h0: f32, hv: u32, light: f32, alert: f32) {
    let off = cam * par;
    let step = w + 4.0;
    let i0 = (off / step).floor() as i32 - 1;
    let n = (VW / step) as i32 + 3;
    let body = mix(rgb(22, 18, 50), rgb(40, 12, 30), alert);
    for i in i0..i0 + n {
        let seed = i * 31 + (par * 100.0) as i32;
        let x = i as f32 * step - off;
        let h = h0 + (hash(seed) % hv) as f32;
        let y0 = 200.0 - h;
        let col = shade(body, 0.7 + 0.3 * light);
        let neon = [NEON, PINK, VIOLET][(hash(seed * 3) % 3) as usize];
        // Gradin au sommet.
        if hash(seed * 5) % 2 == 0 {
            r(x + 6.0, y0 - 10.0, w - 12.0, 10.0, col);
            r(x + 6.0, y0 - 10.0, w - 12.0, 1.0, glow(neon, 0.5 * light));
        }
        r(x, y0, w, h + 10.0, col);
        r(x, y0, 1.2, h + 10.0, glow(neon, 0.55 * light));
        r(x, y0, w, 1.0, glow(neon, 0.4 * light));
        // Fenêtres allumées.
        let mut wy = y0 + 5.0;
        let mut row = 0;
        while wy < 196.0 {
            for k in 0..((w - 6.0) / 5.0) as i32 {
                if hash(seed * 7 + row * 13 + k) % 4 == 0 {
                    let c = if hash(seed + row + k * 3) % 3 == 0 { PINK } else { NEON };
                    r(x + 4.0 + k as f32 * 5.0, wy, 2.4, 1.6, glow(c, 0.75 * light));
                }
            }
            wy += 5.0;
            row += 1;
        }
        // Antenne et balise rouge qui clignote.
        let ax = x + w / 2.0;
        r(ax - 0.5, y0 - 26.0, 1.0, 16.0, col);
        if (time * 1.5 + i as f32 * 0.37).fract() < 0.5 {
            draw_circle(ax, y0 - 26.0, 2.6, Color::new(1.0, 0.2, 0.2, 0.3));
            draw_circle(ax, y0 - 26.0, 1.1, rgb(255, 80, 80));
        }
        // Panneau publicitaire holographique.
        if light > 0.9 && hash(seed * 13) % 3 == 0 {
            let (bx, by, bw, bh) = (x + 5.0, y0 + 14.0, w - 10.0, 15.0);
            let hue = [NEON, PINK, rgb(255, 220, 90)][((time * 0.5) as i32 + i).rem_euclid(3) as usize];
            r(bx - 1.0, by - 1.0, bw + 2.0, bh + 2.0, glow(hue, 0.25));
            r(bx, by, bw, bh, rgba(10, 8, 30, 220));
            for l in 0..3 {
                let lw = bw * (0.4 + (hash(seed + l * 9) % 50) as f32 / 100.0);
                r(bx + 3.0, by + 3.0 + l as f32 * 4.0, lw - 6.0, 1.6, glow(hue, 0.9));
            }
        }
    }
}

/// La Bonne Mère, version hologramme doré, perchée sur une tour.
fn bonne_mere(cam: f32, time: f32) {
    let x = (430.0 - cam * 0.12).rem_euclid(1500.0) - 200.0;
    if x < -60.0 || x > VW + 60.0 {
        return;
    }
    let base = 92.0;
    r(x - 14.0, base, 28.0, 120.0, rgb(28, 22, 58));
    r(x - 14.0, base, 28.0, 1.2, glow(NEON, 0.6));
    for i in 0..6 {
        draw_circle(x, base - 30.0, 30.0 - i as f32 * 4.0, Color::new(1.0, 0.85, 0.3, 0.04));
    }
    let flick = 0.75 + 0.25 * (time * 23.0).sin().abs();
    let gold = Color::new(1.0, 0.84, 0.3, 0.75 * flick);
    tri((x - 7.0, base), (x + 7.0, base), (x, base - 30.0), gold);
    draw_circle(x, base - 33.0, 4.2, gold);
    draw_circle(x + 3.5, base - 22.0, 2.6, gold);
    draw_ellipse(x, base - 38.0, 6.0, 1.4, 0.0, glow(rgb(255, 240, 160), 0.6 * flick));
    // Lignes de balayage de l'hologramme.
    for k in 0..12 {
        let y = base - 40.0 + ((k as f32 * 3.4 + time * 20.0) % 40.0);
        r(x - 8.0, y, 16.0, 0.5, Color::new(1.0, 1.0, 0.8, 0.25));
    }
}

/// Voies de voitures volantes, avec leurs traînées lumineuses.
fn traffic(cam: f32, time: f32) {
    for lane in 0..3 {
        let y = 62.0 + lane as f32 * 26.0;
        let dir = if lane % 2 == 0 { 1.0 } else { -1.0 };
        let speed = 50.0 + lane as f32 * 35.0;
        let par = 0.2 + lane as f32 * 0.08;
        for k in 0..5 {
            let x = (k as f32 * 131.0 + time * speed * dir - cam * par).rem_euclid(VW + 80.0) - 40.0;
            let yy = y + (time * 2.0 + k as f32).sin() * 1.5;
            let c = [PINK, NEON, rgb(255, 210, 90)][((k + lane) % 3) as usize];
            for t in 0..8 {
                r(x - dir * (6.0 + t as f32 * 3.0), yy - 0.5, 3.0, 1.0, glow(c, 0.35 * (1.0 - t as f32 / 8.0)));
            }
            draw_ellipse(x, yy, 7.0, 2.4, 0.0, rgb(40, 40, 70));
            draw_ellipse(x + dir * 1.5, yy - 1.4, 3.2, 1.6, 0.0, glow(NEON, 0.8));
            draw_circle(x + dir * 6.0, yy, 0.9, rgb(255, 250, 220));
            draw_circle(x - dir * 6.0, yy, 0.9, c);
        }
    }
}

/// Monorail sur pylônes, et sa rame qui passe de temps en temps.
fn monorail(cam: f32, time: f32) {
    let off = cam * 0.42;
    let y = 168.0;
    r(0.0, y, VW, 4.0, rgb(34, 30, 64));
    r(0.0, y, VW, 0.8, glow(NEON, 0.6));
    let i0 = (off / 96.0).floor() as i32 - 1;
    for i in i0..i0 + 7 {
        let x = i as f32 * 96.0 - off;
        r(x - 3.0, y + 4.0, 6.0, 40.0, rgb(30, 26, 58));
        r(x - 3.0, y + 4.0, 1.0, 40.0, glow(VIOLET, 0.5));
    }
    // Rame : trois voitures sombres aux fenêtres éclairées, nez profilé.
    let tx = (time * 260.0).rem_euclid(3000.0) - 400.0;
    if tx > -300.0 && tx < VW + 20.0 {
        for k in 0..3 {
            let x = tx + k as f32 * 84.0;
            r(x, y - 11.0, 80.0, 10.0, rgb(58, 54, 96));
            r(x, y - 11.0, 80.0, 1.0, glow(NEON, 0.7));
            r(x, y - 2.4, 80.0, 1.0, glow(PINK, 0.8));
            for w in 0..7 {
                r(x + 4.0 + w as f32 * 11.0, y - 8.6, 7.0, 3.4, glow(rgb(255, 230, 160), 0.8));
            }
        }
        tri((tx + 252.0, y - 11.0), (tx + 252.0, y - 1.0), (tx + 272.0, y - 1.0), rgb(58, 54, 96));
        draw_circle(tx + 266.0, y - 3.0, 1.2, rgb(255, 250, 220));
    }
}

/// Le gouffre sous la ville : grille néon en perspective, visible par les trous.
fn abyss(cam: f32, time: f32) {
    let y0 = 196.0;
    r(0.0, y0, VW, VH - y0 + 10.0, rgb(14, 6, 30));
    r(0.0, y0, VW, 2.0, glow(PINK, 0.6));
    for k in 0..9 {
        let u = ((k as f32 + time * 0.8) % 9.0) / 9.0;
        let y = y0 + u * u * 80.0;
        r(0.0, y, VW, 0.8, glow(PINK, 0.15 + 0.5 * u));
    }
    let vx = VW / 2.0;
    let shift = (cam * 1.0).rem_euclid(40.0);
    for j in -14..15 {
        let xb = vx + j as f32 * 40.0 - shift;
        draw_line(vx + (xb - vx) * 0.12, y0, xb, VH + 10.0, 0.8, glow(VIOLET, 0.45));
    }
}

/// Dalles métalliques à liseré néon, blocs techniques et passerelles holographiques.
pub(super) fn tiles(lv: &Level, cam: f32, time: f32) {
    let c0 = (cam / TILE).floor() as i32 - 1;
    let steel = rgb(50, 56, 84);
    let dark = rgb(30, 33, 54);
    let pulse = 0.7 + 0.3 * (time * 3.0).sin();
    let solid = |c: i32, row: i32| matches!(lv.get(c, row), Tile::Solid | Tile::Top);
    for c in c0..c0 + 33 {
        for row in 0..ROWS as i32 + 2 {
            let (x, y) = (c as f32 * TILE, row as f32 * TILE);
            let h = hash(c * 71 + row * 13);
            match lv.get(c, row.min(ROWS as i32 - 1)) {
                Tile::Empty => {}
                Tile::Top if row < ROWS as i32 => {
                    r(x, y, TILE, TILE, steel);
                    r(x, y, TILE, 4.0, rgb(98, 108, 146));
                    r(x, y, TILE, 0.8, rgb(170, 180, 214));
                    r(x, y + 4.0, TILE, 1.2, glow(NEON, pulse));
                    r(x, y + 5.2, TILE, 2.0, glow(NEON, 0.15));
                    r(x, y + 7.2, TILE, 1.0, shade(steel, 0.6));
                    draw_circle(x + 3.0, y + 11.0, 0.8, shade(steel, 1.4));
                    draw_circle(x + 13.0, y + 11.0, 0.8, shade(steel, 1.4));
                    if c % 2 == 0 {
                        r(x, y + 8.0, 0.8, 8.0, shade(steel, 0.7));
                    }
                    if h % 7 == 0 {
                        // Bandes de danger jaunes et noires.
                        for k in 0..4 {
                            tri((x + k as f32 * 4.0, y + 15.0), (x + k as f32 * 4.0 + 2.0, y + 15.0), (x + k as f32 * 4.0 + 4.0, y + 9.0), rgb(250, 210, 40));
                        }
                    }
                    if !solid(c - 1, row) {
                        r(x, y, 1.2, TILE, glow(NEON, 0.7));
                    }
                    if !solid(c + 1, row) {
                        r(x + TILE - 1.2, y, 1.2, TILE, glow(PINK, 0.6));
                    }
                }
                Tile::Solid | Tile::Top => {
                    if c < 0 || c >= COLS as i32 {
                        continue;
                    }
                    r(x, y, TILE, TILE, shade(dark, 1.0 - (h % 7) as f32 * 0.02));
                    r(x + 1.0, y + 1.0, TILE - 2.0, 0.6, shade(dark, 1.4));
                    r(x + 1.0, y + TILE - 1.6, TILE - 2.0, 0.6, shade(dark, 0.6));
                    r(x + 1.0, y + 1.0, 0.6, TILE - 2.0, shade(dark, 1.3));
                    if h % 5 == 0 {
                        // Voyant qui clignote.
                        let on = (time * 2.0 + (h % 10) as f32 * 0.3).fract() < 0.5;
                        let c = if h % 2 == 0 { rgb(90, 255, 140) } else { rgb(255, 80, 90) };
                        draw_circle(x + 4.0 + (h % 8) as f32, y + 8.0, 0.9, if on { c } else { shade(c, 0.3) });
                    } else if h % 5 == 1 {
                        for k in 0..3 {
                            r(x + 4.0, y + 4.0 + k as f32 * 2.5, 8.0, 0.8, shade(dark, 0.7));
                        }
                    }
                    let d = depth(lv, c, row.min(ROWS as i32 - 1)) + (row - ROWS as i32 + 1).max(0);
                    r(x, y, TILE, TILE, Color::new(0.05, 0.0, 0.1, (d as f32 * 0.04).min(0.45)));
                    if !solid(c - 1, row) {
                        r(x, y, 1.2, TILE, glow(NEON, 0.5));
                    }
                    if !solid(c + 1, row) {
                        r(x + TILE - 1.2, y, 1.2, TILE, glow(PINK, 0.45));
                    }
                }
                Tile::Plat => {
                    // Passerelle holographique : lame translucide, halo et réacteurs.
                    draw_ellipse(x + 8.0, y + 6.0, 10.0, 3.0, 0.0, glow(NEON, 0.12));
                    r(x, y, TILE, 4.0, glow(NEON, 0.45));
                    r(x, y, TILE, 1.0, glow(rgb(220, 255, 255), 0.95));
                    r(x, y + 3.2, TILE, 0.8, glow(NEON, 0.9));
                    for k in 0..4 {
                        r(x + 1.0 + k as f32 * 4.0, y + 1.4, 2.0, 1.2, glow(WHITE, 0.25));
                    }
                    if c % 2 == 0 {
                        let f = 0.5 + 0.5 * (time * 30.0 + c as f32).sin();
                        draw_circle(x + 8.0, y + 5.5, 1.4, rgb(70, 80, 110));
                        draw_ellipse(x + 8.0, y + 8.0 + f, 1.2, 2.0 + f, 0.0, glow(PINK, 0.7));
                    }
                }
            }
        }
    }
}

/// Bornes néon, antennes à hologramme d'olive et panneaux holographiques.
pub(super) fn decos(lv: &Level, cam: f32, time: f32) {
    for &(k, x, y) in &lv.decos {
        if x < cam - 50.0 || x > cam + VW + 50.0 {
            continue;
        }
        draw_ellipse(x, y + 0.5, 8.0, 1.4, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
        if k == 2 {
            // Borne lumineuse : mât fin et tube néon rose.
            r(x - 3.0, y - 3.0, 6.0, 3.0, rgb(40, 44, 66));
            r(x - 1.0, y - 34.0, 2.0, 32.0, rgb(52, 58, 88));
            r(x - 0.4, y - 34.0, 0.6, 32.0, rgb(110, 120, 160));
            let f = 0.85 + 0.15 * (time * 17.0 + x).sin();
            for i in 0..4 {
                draw_circle(x, y - 42.0, 9.0 - i as f32 * 2.0, glow(PINK, 0.06 * f));
            }
            r(x - 1.8, y - 48.0, 3.6, 14.0, glow(PINK, f));
            r(x - 0.6, y - 47.0, 1.2, 12.0, glow(rgb(255, 220, 240), f));
        } else {
            // Antenne : socle, mât, olive holographique qui tourne.
            r(x - 4.0, y - 5.0, 8.0, 5.0, rgb(40, 44, 66));
            r(x - 4.0, y - 5.0, 8.0, 0.8, glow(NEON, 0.7));
            r(x - 0.8, y - 40.0, 1.6, 36.0, rgb(60, 66, 96));
            let (hx, hy) = (x, y - 50.0 + (time * 2.0 + x).sin() * 1.5);
            draw_ellipse(hx, y - 40.0, 5.0, 1.2, 0.0, glow(NEON, 0.5));
            tri((hx - 5.0, y - 40.0), (hx + 5.0, y - 40.0), (hx, hy), glow(NEON, 0.08));
            let w = 4.0 * (time * 2.2 + x * 0.1).cos().abs() + 0.6;
            draw_ellipse(hx, hy, w, 5.2, 0.0, glow(rgb(130, 255, 150), 0.55));
            draw_ellipse(hx - w * 0.3, hy - 1.6, w * 0.35, 1.4, 0.0, glow(WHITE, 0.5));
            for l in 0..4 {
                r(hx - 5.0, hy - 5.0 + ((l as f32 * 2.6 + time * 12.0) % 10.0), 10.0, 0.4, glow(WHITE, 0.3));
            }
        }
    }
    for &(x, y, _) in &lv.signs {
        let f = 0.85 + 0.15 * (time * 13.0 + x).sin();
        r(x - 1.2, y - 30.0, 2.4, 30.0, rgb(52, 58, 88));
        r(x - 39.0, y - 47.0, 78.0, 22.0, glow(NEON, 0.12 * f));
        r(x - 37.0, y - 45.0, 74.0, 18.0, rgba(10, 14, 40, 225));
        r(x - 37.0, y - 45.0, 74.0, 1.0, glow(NEON, f));
        r(x - 37.0, y - 28.0, 74.0, 1.0, glow(NEON, f));
        r(x - 37.0, y - 45.0, 1.0, 18.0, glow(PINK, f));
        r(x + 36.0, y - 45.0, 1.0, 18.0, glow(PINK, f));
    }
}

// ---------------------------------------------------------------- ennemis robotisés

/// Rat-robot : carcasse chromée, câble en guise de queue, œil laser.
pub(super) fn robo_rat(e: &Enemy) {
    let fl = e.flash > 0.0;
    push(e.b.cx(), e.b.bottom(), 0.0, e.dir);
    let t = e.t;
    let metal = rgb(150, 160, 186);
    outlined(0.6, fl, |p| {
        let mut prev = (-6.5, -4.0);
        for i in 1..=5 {
            let pt = (-6.5 - i as f32 * 2.6, -4.0 - (t * 9.0 + i as f32 * 0.9).sin() * 1.0 - i as f32 * 0.4);
            p.line(prev, pt, 1.2, rgb(60, 64, 84));
            prev = pt;
        }
        // Roues.
        p.ell(-4.0, -1.8, 2.0, 2.0, rgb(50, 54, 74));
        p.ell(4.0, -1.8, 2.0, 2.0, rgb(50, 54, 74));
        p.ell(0.0, -5.4, 7.4, 4.0, metal);
        p.ell(6.4, -5.0, 3.6, 3.1, shade(metal, 1.08));
        p.tri((8.4, -6.6), (8.4, -3.0), (12.4, -4.0), shade(metal, 1.08));
        p.ell(4.4, -8.6, 2.0, 2.4, rgb(90, 100, 130));
        if p.fill() {
            draw_circle(-6.5 - 13.0, -4.0 - 2.0, 1.2, glow(PINK, 0.9));
            r(-6.0, -6.0, 10.0, 0.8, glow(NEON, 0.9));
            draw_ellipse(-1.0, -7.4, 4.0, 1.0, 0.0, glow(WHITE, 0.4));
            let a = t * 30.0;
            draw_line(-4.0, -1.8, -4.0 + a.cos() * 1.6, -1.8 + a.sin() * 1.6, 0.5, metal);
            draw_line(4.0, -1.8, 4.0 + a.cos() * 1.6, -1.8 + a.sin() * 1.6, 0.5, metal);
            draw_circle(8.0, -5.8, 2.4, Color::new(1.0, 0.1, 0.1, 0.3));
            draw_circle(8.0, -5.8, 1.1, rgb(255, 50, 50));
            draw_circle(12.2, -4.0, 0.7, rgb(255, 220, 80));
        }
    });
    pop();
}

/// Drone quadrirotor (remplace les gabians), avec ou sans colis.
pub(super) fn drone(e: &Enemy, time: f32) {
    let fl = e.flash > 0.0;
    let (x, y) = (e.b.cx(), e.b.y + 4.5);
    if let Some(c) = e.cargo {
        let sw = (e.t * 3.0).sin() * 1.5;
        draw_line(x - 2.5, y + 3.0, x - 5.0 + sw, y + 8.5, 0.5, glow(NEON, 0.8));
        draw_line(x + 2.5, y + 3.0, x + 5.0 + sw, y + 8.5, 0.5, glow(NEON, 0.8));
        pick_icon(c, x + sw, y + 14.0, time);
    }
    push(x, y, (e.t * 3.0).cos() * 0.08, e.dir);
    outlined(0.6, fl, |p| {
        p.line((-10.0, -2.5), (10.0, -2.5), 1.4, rgb(70, 76, 104));
        p.rect(-11.5, -4.6, 3.0, 2.4, rgb(70, 76, 104));
        p.rect(8.5, -4.6, 3.0, 2.4, rgb(70, 76, 104));
        p.ell(0.0, 0.0, 7.6, 3.4, rgb(84, 92, 126));
        p.ell(0.0, -2.4, 4.0, 2.8, rgb(160, 226, 255));
        if p.fill() {
            for s in [-10.0f32, 10.0] {
                let w = 6.0 * (e.t * 40.0 + s).sin().abs() + 1.5;
                draw_ellipse(s, -5.2, w, 0.7, 0.0, glow(WHITE, 0.55));
            }
            draw_ellipse(-1.0, -3.4, 1.6, 0.8, 0.0, glow(WHITE, 0.7));
            let on = (e.t * 3.0).fract() < 0.5;
            draw_circle(-7.0, 1.0, 0.8, if on { rgb(255, 60, 60) } else { rgb(90, 20, 20) });
            draw_circle(7.0, 1.0, 0.8, if on { rgb(80, 20, 20) } else { rgb(255, 60, 60) });
            draw_circle(5.0, 0.6, 1.8, Color::new(1.0, 0.2, 0.3, 0.35));
            draw_circle(5.0, 0.6, 0.9, rgb(255, 70, 90));
            r(-5.0, 1.8, 10.0, 0.6, glow(NEON, 0.8));
        }
    });
    pop();
}

// ---------------------------------------------------------------- projectiles

/// Goutte de plasma lâchée par les drones.
pub(super) fn plasma_drop(x: f32, y: f32) {
    draw_circle(x, y, 4.0, Color::new(0.4, 1.0, 0.5, 0.25));
    draw_ellipse(x, y, 2.0, 3.0, 0.0, rgb(140, 255, 160));
    draw_circle(x, y + 0.8, 1.0, WHITE);
}

/// Orbe de plasma lancé par les androïdes.
pub(super) fn plasma_orb(x: f32, y: f32, time: f32) {
    let p = 0.8 + 0.2 * (time * 20.0).sin();
    draw_circle(x, y, 7.0 * p, glow(PINK, 0.2));
    draw_circle(x, y, 4.2, glow(PINK, 0.85));
    draw_circle(x, y, 2.4, rgb(255, 220, 245));
}

/// Poisson holographique lancé par les cyber-poissonnières.
pub(super) fn holo_fish(x: f32, y: f32, ang: f32, time: f32) {
    push(x, y, ang + (time * 22.0).sin() * 0.3, 1.0);
    draw_ellipse(0.0, 0.0, 8.0, 4.4, 0.0, glow(NEON, 0.15));
    tri((-4.0, 0.0), (-8.5, -3.4), (-8.5, 3.4), glow(NEON, 0.6));
    draw_ellipse(0.0, 0.0, 5.2, 2.7, 0.0, glow(NEON, 0.7));
    draw_ellipse(0.0, 0.0, 3.4, 1.4, 0.0, glow(WHITE, 0.6));
    draw_circle(2.8, -0.6, 0.8, rgb(20, 40, 60));
    for k in 0..3 {
        r(-6.0, -2.0 + k as f32 * 1.6, 11.0, 0.3, glow(WHITE, 0.35));
    }
    pop();
}

/// Crotte en spirale, qui tournoie, avec ses lignes d'odeur. `s` : échelle.
pub(super) fn crotte(x: f32, y: f32, s: f32, rot: f32, time: f32) {
    let c1 = rgb(118, 72, 34);
    let c2 = rgb(146, 94, 48);
    push(x, y, rot, 1.0);
    push_scale(s);
    outlined(0.6, false, |p| {
        p.ell(0.0, 2.2, 5.6, 2.6, c1);
        p.ell(0.3, -0.4, 4.3, 2.3, c2);
        p.ell(0.6, -2.8, 2.9, 1.9, c1);
        p.tri((-0.2, -4.0), (2.0, -4.2), (2.6, -6.8), c2);
        if p.fill() {
            draw_ellipse(-2.0, 1.4, 1.8, 0.6, 0.0, Color::new(1.0, 0.9, 0.7, 0.35));
            draw_ellipse(-1.2, -1.0, 1.4, 0.5, 0.0, Color::new(1.0, 0.9, 0.7, 0.35));
            draw_ellipse(-0.4, -3.2, 0.9, 0.4, 0.0, Color::new(1.0, 0.9, 0.7, 0.35));
        }
    });
    pop();
    pop();
    // Lignes d'odeur (toujours verticales).
    for i in 0..2 {
        let ox = x + (i as f32 * 2.0 - 1.0) * 3.0 * s;
        let mut prev = (ox, y - 6.0 * s);
        for k in 1..5 {
            let pt = (ox + (time * 8.0 + k as f32 * 1.3 + i as f32).sin() * 1.2 * s, y - (6.0 + k as f32 * 2.4) * s);
            cap(prev, pt, 0.6 * s, Color::new(0.6, 0.8, 0.3, 0.55 - k as f32 * 0.1));
            prev = pt;
        }
    }
}

/// Ombre au sol sous une crotte qui tombe : prévient de la pluie.
pub(super) fn crotte_shadow(x: f32, y: f32) {
    let h = (FLOOR - y).max(0.0);
    if h < 14.0 {
        return;
    }
    let k = (1.0 - h / 240.0).clamp(0.15, 1.0);
    draw_ellipse(x, FLOOR + 1.0, 4.0 + 6.0 * k, 1.6, 0.0, Color::new(0.0, 0.0, 0.0, 0.35 * k));
}

// ---------------------------------------------------------------- Camille

/// Camille, la géante châtain clair, tournée vers la gauche (vers Gopal).
/// Origine entre ses pieds ; le buste pivote aux hanches comme dans `Camille::to_world`.
pub(super) fn camille(c: &Camille, time: f32) {
    let (fx0, fy0) = c.feet();
    let fl = c.flash > 0.0;
    // Rayon de téléportation à l'arrivée.
    if c.state == BState::Intro {
        let a = 1.0 - ((c.t - 2.2) / 0.8).clamp(0.0, 1.0);
        r(fx0 - 56.0, 0.0, 112.0, FLOOR, glow(NEON, 0.18 * a));
        r(fx0 - 22.0, 0.0, 44.0, FLOOR, glow(WHITE, 0.25 * a));
        for i in 0..6 {
            let y = FLOOR - ((time * 140.0 + i as f32 * 36.0) % 210.0);
            draw_ellipse(fx0, y, 56.0, 6.0, 0.0, glow(NEON, 0.35 * a));
        }
    }
    draw_ellipse(fx0, FLOOR + 1.0, 62.0 * c.scale, 5.0 * c.scale, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));

    let skin = rgb(246, 208, 178);
    let skin_d = rgb(224, 172, 142);
    let hair = rgb(188, 140, 94);
    let hair_d = rgb(146, 102, 64);
    let hair_l = rgb(222, 180, 128);
    let jacket = rgb(244, 246, 252);
    let jacket_d = rgb(198, 206, 228);
    let legs = rgb(70, 50, 120);
    let legs_d = rgb(48, 32, 90);
    let shoe = rgb(250, 250, 255);
    let (sx, sy) = c.sway();
    let angry = c.phase() >= 3 || !matches!(c.act, Act::Idle);

    push(fx0, fy0, 0.0, 1.0);
    push_scale(c.scale);

    // Jambes (non inclinées).
    let hip_f = (-11.0, -64.0);
    let hip_b = (11.0, -64.0);
    let foot_b = (14.0, 0.0);
    let foot_f = (-16.0 - c.foot * 8.0, -c.foot * 38.0);
    let kb = ik(hip_b, foot_b, 34.0, 34.0, 1.0);
    let kf = ik(hip_f, foot_f, 34.0, 34.0, 1.0);
    outlined(0.9, fl, |p| {
        p.line(hip_b, kb, 15.0, legs_d);
        p.line(kb, (foot_b.0, foot_b.1 - 6.0), 13.0, legs_d);
        p.ell(foot_b.0 - 5.0, -5.0, 13.0, 6.0, shade(shoe, 0.88));
        p.line(hip_f, kf, 15.0, legs);
        p.line(kf, (foot_f.0, foot_f.1 - 6.0), 13.0, legs);
        p.ell(foot_f.0 - 5.0, foot_f.1 - 5.0, 13.0, 6.0, shoe);
        p.ell(0.0, -68.0, 24.0, 12.0, legs);
        if p.fill() {
            for (f, k) in [(foot_b, 0.7), (foot_f, 1.0)] {
                r(f.0 - 17.0, f.1 - 1.8, 24.0, 1.8, glow(NEON, k));
            }
            cap(hip_f, kf, 1.2, glow(NEON, 0.7));
            cap(kf, (foot_f.0, foot_f.1 - 6.0), 1.2, glow(NEON, 0.7));
            r(foot_f.0 - 14.0, foot_f.1 - 8.0, 10.0, 1.2, rgb(255, 120, 190));
        }
    });

    // Buste incliné vers Gopal, pivot aux hanches.
    push(0.0, -66.0, -c.lean * 0.32, 1.0);
    let u = |x: f32, y: f32| (x + sx, y + 66.0 + sy);
    // Bras : angle (repère écran) corrigé de l'inclinaison du buste.
    let arm_draw = |base: f32| {
        // Bras levés vers l'avant (en haut à gauche), pour rester dans l'écran.
        let up = if base > 0.0 { -PI / 2.0 - 0.6 + TAU } else { -PI / 2.0 - 0.6 };
        base + (up - base) * c.arms_up + c.lean * 0.32
    };
    let front_sh = u(-24.0, -120.0);
    let back_sh = u(20.0, -120.0);
    let fa = arm_draw(c.arm);
    let ba = arm_draw(PI / 2.0 - 0.15) + 0.25 * c.arms_up;
    let front_hand = (front_sh.0 + fa.cos() * ARM_LEN, front_sh.1 + fa.sin() * ARM_LEN);
    let back_hand = (back_sh.0 + ba.cos() * ARM_LEN, back_sh.1 + ba.sin() * ARM_LEN);
    let front_el = ik(front_sh, front_hand, 33.0, 33.0, -1.0);
    let back_el = ik(back_sh, back_hand, 33.0, 33.0, -1.0);
    let swing = (time * 2.2).sin() * 4.0;

    outlined(0.9, fl, |p| {
        // Queue de cheval qui se balance, et masse de cheveux derrière la tête.
        let pony = [u(26.0, -176.0), u(40.0, -156.0 + swing * 0.5), u(46.0, -132.0 + swing), u(40.0, -108.0 + swing * 1.5)];
        for k in 0..3 {
            p.line(pony[k], pony[k + 1], 16.0 - k as f32 * 3.5, hair_d);
        }
        let (hx, hy) = u(6.0, -160.0);
        p.ell(hx, hy, 33.0, 35.0, hair_d);
        // Bras du fond.
        p.line(back_sh, back_el, 11.0, jacket_d);
        p.line(back_el, back_hand, 9.0, skin_d);
        p.ell(back_hand.0, back_hand.1, 6.0, 6.0, skin_d);
        // Torse : veste blanche à liserés néon.
        let (tx, ty) = u(0.0, -98.0);
        p.ell(tx, ty, 26.0, 30.0, jacket);
        let (wx, wy) = u(-18.0, -84.0);
        p.rect(wx, wy, 36.0, 16.0, jacket);
        // Cou et tête.
        let (nx, ny) = u(-8.0, -136.0);
        p.rect(nx, ny, 12.0, 14.0, skin);
        let (hx, hy) = u(-2.0, -160.0);
        p.ell(hx, hy, 27.0, 29.0, skin);
        let (ex, ey) = u(15.0, -158.0);
        p.ell(ex, ey, 4.0, 6.0, skin_d);
        // Frange et mèches.
        let (bx, by) = u(-6.0, -182.0);
        p.ell(bx, by, 25.0, 11.0, hair);
        p.tri(u(-31.0, -178.0), u(-18.0, -188.0), u(-27.0, -156.0), hair);
        let (lx, ly) = u(17.0, -170.0);
        p.ell(lx, ly, 10.0, 17.0, hair);
        if p.fill() {
            // Liserés, fermeture éclair, ceinture lumineuse, badge.
            cap(u(-6.0, -124.0), u(-9.0, -72.0), 0.9, glow(NEON, 0.9));
            r(wx - 4.0, wy + 12.0, 44.0, 3.0, glow(PINK, 0.9));
            draw_circle(u(-15.0, -108.0).0, u(-15.0, -108.0).1, 3.2, glow(NEON, 0.95));
            draw_circle(u(-15.0, -108.0).0, u(-15.0, -108.0).1, 1.6, WHITE);
            cap(u(-24.0, -120.0), u(-25.0, -80.0), 1.0, glow(NEON, 0.6));
            // Reflets dans les cheveux, oreillette.
            cap(u(-16.0, -187.0), u(2.0, -189.0), 1.6, hair_l);
            cap(u(14.0, -180.0), u(19.0, -165.0), 1.2, hair_l);
            draw_circle(ex, ey + 1.0, 2.4, glow(NEON, 0.9));
            // Yeux qui suivent Gopal.
            let (gx, gy) = (c.eye.0 * 2.0, c.eye.1 * 2.0);
            for (x, y) in [(-16.0f32, -163.0f32), (-2.0, -164.0)] {
                let (x, y) = u(x, y);
                draw_ellipse(x, y, 4.4, 5.6, 0.0, WHITE);
                draw_circle(x + gx - 0.6, y + gy, 3.1, rgb(104, 140, 84));
                draw_circle(x + gx - 0.6, y + gy, 1.6, rgb(24, 20, 26));
                draw_circle(x + gx - 1.6, y + gy - 1.2, 0.8, WHITE);
                cap((x - 4.4, y - 5.0), (x + 4.0, y - 5.6), 1.0, rgb(60, 40, 30));
                // Sourcils : froncés quand elle attaque.
                let tilt = if angry { 2.2 } else { -0.6 };
                cap((x - 4.6, y - 9.0 - tilt * 0.3), (x + 3.6, y - 9.0 + tilt), 1.4, hair_d);
            }
            // Nez, joues, bouche.
            let (nx, ny) = u(-24.0, -155.0);
            tri((nx + 3.0, ny - 5.0), (nx, ny + 1.0), (nx + 3.4, ny + 1.4), skin_d);
            for (x, y) in [(-21.0f32, -151.0f32), (1.0, -151.0)] {
                let (x, y) = u(x, y);
                draw_circle(x, y, 3.6, Color::new(1.0, 0.45, 0.5, 0.3));
            }
            let (mx, my) = u(-13.0, -146.0);
            if c.mouth > 0.3 {
                draw_ellipse(mx, my, 4.8, 1.6 + 3.0 * c.mouth, 0.0, rgb(120, 30, 50));
                draw_ellipse(mx + 0.5, my + 1.2 * c.mouth, 2.6, 1.2 * c.mouth, 0.0, rgb(230, 110, 120));
            } else if angry {
                cap((mx - 3.5, my + 0.6), (mx + 3.5, my - 0.4), 1.2, rgb(170, 70, 80));
            } else {
                cap((mx - 4.0, my - 0.6), (mx, my + 0.8), 1.1, rgb(176, 72, 84));
                cap((mx, my + 0.8), (mx + 4.0, my - 0.6), 1.1, rgb(176, 72, 84));
            }
        }
    });
    // Ce qu'elle tient : une crotte prête à partir, ou la grosse au-dessus de la tête.
    match c.act {
        Act::Throw(_) if !c.done => crotte(front_hand.0, front_hand.1 - 5.0, 1.3, 0.0, time),
        Act::Rain if !c.done => {
            crotte(front_hand.0, front_hand.1 - 5.0, 1.3, 0.0, time);
            crotte(back_hand.0, back_hand.1 - 5.0, 1.3, 0.0, time);
        }
        Act::Big if !c.done => {
            // Brandie à bout de bras, devant le front.
            crotte(front_hand.0 - 4.0, front_hand.1 - 12.0, 2.4 * c.arms_up.max(0.3), 0.0, time);
        }
        _ => {}
    }
    // Bras lanceur, devant tout le reste.
    outlined(0.9, fl, |p| {
        p.line(front_sh, front_el, 12.0, jacket);
        p.line(front_el, front_hand, 9.5, skin);
        p.ell(front_hand.0, front_hand.1, 6.5, 6.5, skin);
        if p.fill() {
            cap(lerp2(front_sh, front_el, 0.85), front_el, 2.0, glow(NEON, 0.8));
        }
    });
    pop();
    pop();
    pop();
}
