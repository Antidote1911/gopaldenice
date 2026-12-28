//! Plateformes, accessoires, projectiles et Camille dans Marseille 2099.

use super::*;
use crate::boss::BState;
use crate::camille::{Act, Camille, CROTTE_RADIUS, CROTTE_XL_RADIUS};

const NEON: Color = Color::new(0.35, 0.92, 1.0, 1.0);
const PINK: Color = Color::new(1.0, 0.36, 0.78, 1.0);

fn glow(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

// ---------------------------------------------------------------- décor

pub(super) fn tiles(art: &Art, lv: &Level, cam: f32, time: f32) {
    let c0 = (cam / TILE).floor() as i32 - 1;
    let steel = rgb(50, 56, 84);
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
                    art.wall(c, row, true);
                    if h % 5 == 0 {
                        // Voyant qui clignote.
                        let on = (time * 2.0 + (h % 10) as f32 * 0.3).fract() < 0.5;
                        let c = if h % 2 == 0 { rgb(90, 255, 140) } else { rgb(255, 80, 90) };
                        draw_circle(x + 4.0 + (h % 8) as f32, y + 8.0, 0.9, if on { c } else { shade(c, 0.3) });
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
        r(x - 1.2, y - 52.0, 2.4, 52.0, rgb(52, 58, 88));
        let y = y - 22.0;
        r(x - 39.0, y - 47.0, 78.0, 22.0, glow(NEON, 0.12 * f));
        r(x - 37.0, y - 45.0, 74.0, 18.0, rgba(10, 14, 40, 225));
        r(x - 37.0, y - 45.0, 74.0, 1.0, glow(NEON, f));
        r(x - 37.0, y - 28.0, 74.0, 1.0, glow(NEON, f));
        r(x - 37.0, y - 45.0, 1.0, 18.0, glow(PINK, f));
        r(x + 36.0, y - 45.0, 1.0, 18.0, glow(PINK, f));
    }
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

fn camille_part(art: &Art, id: usize, pos: P2, size: P2, angle: f32, color: Color) {
    let src = Rect::new((id % 4 * 256 + 2) as f32, (id / 4 * 256 + 2) as f32, 252.0, 252.0);
    draw_texture_ex(&art.camille, pos.0 - size.0 * 0.5, pos.1 - size.1 * 0.5, color,
        DrawTextureParams {
            source: Some(src), dest_size: Some(vec2(size.0, size.1)),
            rotation: angle, ..Default::default()
        });
}

pub(super) fn crotte(art: &Art, x: f32, y: f32, radius: f32, rot: f32, time: f32) {
    camille_part(art, 13, (x, y), (radius * 2.0, radius * 2.0), rot, WHITE);
    let s = radius / 10.0;
    // Lignes d'odeur (toujours verticales).
    for i in 0..2 {
        let ox = x + (i as f32 * 2.0 - 1.0) * 3.0 * s;
        let mut prev = (ox, y - radius);
        for k in 1..5 {
            let pt = (ox + (time * 8.0 + k as f32 * 1.3 + i as f32).sin() * 1.2 * s, y - radius - k as f32 * 2.4 * s);
            cap(prev, pt, 0.6 * s, Color::new(0.6, 0.8, 0.3, 0.55 - k as f32 * 0.1));
            prev = pt;
        }
    }
}

/// Ombre au sol sous une crotte qui tombe : prévient de la pluie.
pub(super) fn crotte_shadow(x: f32, y: f32, radius: f32) {
    let h = (FLOOR - y).max(0.0);
    if h < radius {
        return;
    }
    let k = (1.0 - h / 240.0).clamp(0.15, 1.0);
    draw_ellipse(x, FLOOR + 1.0, radius * (0.5 + 0.5 * k), 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.35 * k));
}

// ---------------------------------------------------------------- Camille

/// Camille, la géante châtain clair, tournée vers la gauche (vers Gopal).
/// Origine entre ses pieds ; le buste pivote aux hanches comme dans `Camille::to_world`.
pub(super) fn camille(art: &Art, c: &Camille, time: f32) {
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

    let tint = if fl { rgb(255, 170, 170) } else { WHITE };
    let far = shade(tint, 0.75);
    // Expressions, corsage, manche, avant-bras, cuisse, mollet, botte,
    // poing, main ouverte, jupe en guenilles et projectile.
    let part = |id, pos, size, angle, color| camille_part(art, id, pos, size, angle, color);
    let segment = |id, a: P2, b: P2, width, color| {
        let v = vec2(b.0 - a.0, b.1 - a.1);
        part(id, lerp2(a, b, 0.5), (width, v.length() + 8.0), (-v.x).atan2(v.y), color);
    };
    let (sx, sy) = c.sway();
    let angry = c.phase() >= 3 || !matches!(c.act, Act::Idle);

    push(fx0, fy0, 0.0, 1.0);
    push_scale(c.scale);

    // Jambes (non inclinées).
    let hip_f = (-11.0, -64.0);
    let hip_b = (11.0, -64.0);
    let foot_b = (14.0, 0.0);
    let foot_f = (-16.0 - c.foot * 8.0, -c.foot * 38.0);
    for (hip, foot, color) in [(hip_b, foot_b, far), (hip_f, foot_f, tint)] {
        let ankle = (foot.0, foot.1 - 10.0);
        let knee = ik(hip, ankle, 30.0, 30.0, 1.0);
        segment(8, knee, ankle, 14.0, color);
        segment(7, hip, knee, 19.0, color);
        part(9, (foot.0 - 4.0, foot.1 - 10.0), (25.0, 22.0), 0.0, color);
    }
    part(12, (-4.0 * c.foot, -51.0 - c.foot * 5.0), (76.0, 61.0), c.foot * 0.21, tint);

    // Buste incliné vers Gopal, pivot aux hanches.
    push(0.0, -66.0, -c.lean * 0.32, 1.0);
    let u = |x: f32, y: f32| (x + sx, y + 66.0 + sy);
    let local = |v: Vec2| (v.x, v.y + 66.0);
    let (front_sh, front_hand) = c.arm_pose(false);
    let (back_sh, back_hand) = c.arm_pose(true);
    let (front_sh, front_hand) = (local(front_sh), local(front_hand));
    let (back_sh, back_hand) = (local(back_sh), local(back_hand));
    let front_el = ik(front_sh, front_hand, 33.0, 33.0, -1.0);
    let back_el = ik(back_sh, back_hand, 33.0, 33.0, -1.0);
    let arm = |shoulder, elbow: P2, hand: P2, open: bool, color| {
        segment(6, elbow, hand, 12.0, color);
        segment(5, shoulder, elbow, 18.0, color);
        let angle = (elbow.0 - hand.0).atan2(hand.1 - elbow.1);
        if open {
            part(11, lerp2(elbow, hand, 1.16), (13.0, 19.0), angle, color);
        } else {
            part(10, hand, (14.0, 16.0), angle, color);
        }
    };
    arm(back_sh, back_el, back_hand, c.arms_up < 0.3, far);
    part(4, u(0.0, -107.0), (63.0, 85.0), 0.0, tint);
    let face = if fl || c.state == BState::Dying { 3 }
        else if c.mouth > 0.3 { 1 } else if angry { 2 } else { 0 };
    let recoil = if fl { 3.0 } else { 0.0 };
    let (hx, hy) = u(recoil, -160.0);
    push(hx, hy, -0.13 * c.eye.1 + (time * 2.2).sin() * 0.035, 1.0);
    part(face, (5.0, -2.0), (83.0, 80.0), 0.0, tint);
    pop();
    if !c.done {
        let held = |back, radius| {
            let (x, y) = local(c.held(back));
            crotte(art, x, y, radius, 0.0, time);
        };
        match c.act {
            Act::Throw(_) => held(false, CROTTE_RADIUS),
            Act::Rain => {
                held(false, CROTTE_RADIUS);
                held(true, CROTTE_RADIUS);
            }
            Act::Big => held(false, CROTTE_XL_RADIUS * c.arms_up.max(0.4)),
            _ => {}
        }
    }
    // Bras lanceur, devant tout le reste.
    arm(u(-19.0, -120.0), front_el, front_hand, c.done && !matches!(c.act, Act::Idle), tint);
    pop();
    pop();
    pop();
}
