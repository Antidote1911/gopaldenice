//! Sony et son chat sur les quais de Bordeaux. Le balai sert aussi en partie.
use super::*;

const TAKEOFF: f32 = 2.67;
const SHOUT: f32 = 9.72;
const SPRINT: f32 = 12.48;
const SONY: [Frame; 8] = [
    (108, 3, 181, 541), (428, 42, 317, 501), (822, 10, 285, 534), (1163, 4, 292, 481),
    (18, 555, 371, 457), (465, 555, 219, 462), (759, 561, 408, 438), (1263, 554, 188, 464),
];
const CAT: [Frame; 6] = [
    (13, 103, 437, 396), (490, 49, 549, 409), (1041, 94, 453, 404),
    (7, 591, 466, 335), (493, 625, 502, 292), (1007, 644, 524, 251),
];
const BROOM: [Frame; 4] = [
    (17, 5, 678, 564), (745, 8, 738, 485), (6, 620, 748, 390), (798, 493, 723, 527),
];

pub(in crate::gfx) struct Art {
    quay: Texture2D,
    tram: Texture2D,
    cat: Texture2D,
    face: Texture2D,
    witch: Texture2D,
    broom: Texture2D,
}

impl Art {
    pub(super) fn load(png: fn(&[u8]) -> Texture2D) -> Self {
        Self {
            quay: png(include_bytes!("../assets/intro/quais.png")),
            tram: png(include_bytes!("../assets/intro/tram.png")),
            cat: png(include_bytes!("../assets/intro/rouquin.png")),
            face: png(include_bytes!("../assets/intro/visage.png")),
            witch: png(include_bytes!("../assets/intro/sorciere.png")),
            broom: png(include_bytes!("../assets/intro/balai.png")),
        }
    }

    pub(in crate::gfx) fn portrait(&self, face: u16, x: f32, bottom: f32, h: f32) {
        cel(&self.face, (724 * face, 0, 724, 724), x, bottom, h, false, WHITE);
    }

    // Même repère que les bras et le canon des autres héros.
    pub(in crate::gfx) fn player(&self, p: &Player, time: f32) {
        if p.flying {
            let lean = p.face * p.b.vx > 60.0;
            let index = if lean { 1 } else { 0 };
            let bob = (time * 6.0).sin() * 0.62;
            let x = if lean { -1.6 } else { 0.0 };
            let h = if lean { 27.0 } else { 29.0 };
            push(x, -14.0 + bob, (p.b.vy / 1380.0).clamp(-0.15, 0.12), 1.0);
            let tail = if lean { -21.0 } else { -17.0 };
            glitter(tail, 4.0, time, 0.22, 1.0);
            cel(&self.broom, BROOM[index], 0.0, h * 0.5, h, false, WHITE);
            pop();
        } else {
            let run = p.b.on_ground && p.b.vx.abs() > 12.0 && !p.scooter;
            let phase = p.dist / 48.0;
            let (i, dx, dy, h) = if run {
                let step = (phase * 4.0) as usize % 4;
                (4 + step, [-1.6, 0.0, -0.8, 0.0][step], 0.0, 28.0 + (phase * TAU).sin().abs())
            } else if !p.b.on_ground && !p.scooter {
                (3, 0.0, -1.8, 26.0)
            } else {
                (0, 0.0, 0.0, 29.4 + (time * 3.2).sin() * 0.25)
            };
            cel(&self.witch, SONY[i], dx, dy, h, false, WHITE);
        }
    }

    fn backdrop(&self, t: f32) {
        // Les reflets, les rails et les pavés défilent à des vitesses différentes.
        let u = unit(t, 0.0, 16.0);
        let pan = 54.0 + u * 210.0 + ease(t, TAKEOFF, 15.3) * 55.0;
        draw_texture_ex(&self.quay, -pan, -4.0, WHITE, DrawTextureParams {
            dest_size: Some(vec2(810.0, 270.0)), ..Default::default()
        });
        for i in 0..52 {
            let a = (t * 3.4 + 30.0 * noise(i + 8)).cos().max(0.0).powi(5);
            let x = (noise(i) * 820.0 - pan).rem_euclid(820.0);
            sparkle(x, 12.0 + noise(i + 16) * 74.0, a * 1.6, WHITE);
            draw_line(x, 200.0 + 14.0 * noise(i), x + 7.0, 200.0 + 14.0 * noise(i), a, GOLD);
        }
        let scroll = (t - TAKEOFF).max(0.0) * 294.0 * ease(t, TAKEOFF, 4.2);
        r(0.0, 214.0, VW, 51.0, rgb(55, 39, 72));
        for row in 0..4 {
            let y = 216.0 + row as f32 * 10.0;
            for k in -1..=12 {
                let x = k as f32 * 44.0 - (scroll + 22.0 * row as f32) % 44.0;
                r(x, y, 42.8, 9.0, rgb(84, 64, 102));
                r(x, y, 42.8, 1.0, rgb(166, 115, 129));
            }
        }
        for y in [222.0, 234.0] {
            r(0.0, y, VW, 4.5, rgb(30, 27, 55));
            r(0.0, y + 0.5, VW, 1.2, rgb(211, 170, 172));
        }
        for i in 0..4 {
            let x = (i as f32 * 192.0 - 22.0 - scroll * 0.73).rem_euclid(768.0) - 145.0;
            lamp(x, 216.0);
        }
    }

    fn summon(&self, t: f32) {
        let age = ease(t, 1.75, TAKEOFF);
        let x = 214.0 + 3.0 * age;
        let y = 234.0;
        let (pose, dx, h) = if t < 0.72 { (0, 0.0, 165.0) }
            else if t < 1.64 { (1, 17.0, 149.0) }
            else if t < 2.41 { (2, 14.0, 165.0) }
            else { (3, 0.0, 151.0) };
        let lift = 42.0 * ease(t, 2.41, TAKEOFF);
        shadow(x, y, 32.0);
        cel(&self.witch, SONY[pose], x + dx, y - lift, h + (t * 5.0).sin(), false, WHITE);
        let cat_x = 145.0 + ease(t, 1.15, TAKEOFF) * 9.0;
        let cat_lift = 76.0 * ease(t, 2.24, TAKEOFF);
        let cat = if t < 0.87 { 0 } else if t < 2.24 { 2 } else { 1 };
        shadow(cat_x, y, 29.0);
        cel(&self.cat, CAT[cat], cat_x, y - cat_lift, 59.0 + (t * 7.0).sin(), false, WHITE);
        if age > 0.0 {
            for i in 0..15 {
                let a = TAU * i as f32 / 15.0 + t * 5.0;
                let radius = 15.0 + age * 32.0;
                sparkle(cat_x + radius * a.cos(), y - cat_lift - 24.0 + radius * a.sin(),
                    age * 3.3, rgb(244, 181, 255));
            }
            let cy = 76.0 + age * 67.0;
            let cx = 264.0 - age * 46.0;
            for i in 0..28 {
                let a = t * 5.2 + i as f32 * 2.4;
                let d = age * (31.0 + noise(i) * 80.0);
                sparkle(cx + a.cos() * d, cy + a.sin() * d * 0.82, 5.3 * age, if i % 2 == 0 { GOLD } else { WHITE });
            }
            sparkle(cx, cy, 9.0 + age * 21.0, WHITE);
        }
    }

    fn train(&self, t: f32) {
        let nose = -18.0 + 352.0 * ease(t, 2.75, 4.98) - 105.0 * ease(t, 5.0, 6.83)
            + 178.0 * ease(t, 6.95, 9.43) - 217.0 * ease(t, 12.79, 15.13);
        let y = 234.0 + (t * 28.0).sin() * 0.48;
        let w = 542.0;
        r(nose - w, y - 6.0, w - 24.0, 8.0, rgba(27, 9, 47, 150));
        cel(&self.tram, (9, 193, 2154, 374), nose - w * 0.5, y, 94.0, false, WHITE);
        tri((nose - 13.0, y - 29.0), (nose + 142.0, y - 34.0), (nose + 142.0, y + 12.0), rgba(255, 237, 165, 49));
        sparkle(nose - 14.0, y - 31.0, 7.5, rgb(255, 249, 191));
        for i in 0..13 {
            let u = (noise(i) + t * 3.5).fract();
            let x = nose - 94.0 - 57.0 * u;
            let py = y - 30.0 * u * (1.0 - u);
            draw_line(x, py, x - 5.0, py - 1.0, 1.0 - u, GOLD);
        }
    }

    fn race(&self, t: f32) {
        let last = t >= SPRINT;
        let crouch = (5.16..6.91).contains(&t) || (SPRINT..14.19).contains(&t);
        let pose = if t >= 14.19 { 3 } else if crouch { 2 } else if t < 3.88 { 0 } else { 1 };
        let lift = ease(t, TAKEOFF, 4.12);
        let finish = ease(t, 14.2, 15.72);
        let x = 218.0 + 25.0 * lift - 79.0 * ease(t, 4.1, 5.06) + 145.0 * ease(t, 5.18, 6.94)
            - 153.0 * ease(t, 7.02, 9.60) + 188.0 * ease(t, SPRINT, 14.21) + 290.0 * finish;
        let y = 159.0 - 57.0 * lift + 21.0 * ease(t, 4.32, 5.3) - 24.0 * ease(t, 5.3, 6.6)
            + 11.0 * ease(t, 7.1, 9.55) - 30.0 * finish + 5.0 * (t * 4.18).sin();
        let size = 1.0 + 0.24 * (1.0 - lift) + if last { 0.14 - 0.37 * finish } else { 0.0 };
        let (height, seat, tail, cat_x, cat_y) = [
            (129.0, 83.0, -76.0, -47.0, -5.0),
            (104.0, 75.0, -78.0, -46.0, -4.0),
            (88.0, 50.0, -83.0, -47.0, -3.0),
            (121.0, 84.0, -78.0, -48.0, 1.0),
        ][pose];
        let tilt = (t * 3.5).sin() * 0.046 - 0.16 * ease(t, 14.21, 15.22);
        // Garder la pointe du chapeau dans le cadre pendant les changements d'assiette.
        let y = y.max(seat * size + 19.0);
        push(x, y, tilt, 1.0);
        push_scale(size);
        glitter(tail, 0.0, t, 1.0, if crouch { 1.7 } else { 1.0 });
        cel(&self.broom, BROOM[pose], 0.0, height - seat, height, false, WHITE);
        let (which, h) = if pose == 3 { (2, 43.0) } else if crouch { (5, 34.0) }
            else if t > 7.44 { (4, 39.0) } else { (3, 42.0) };
        let hop = 1.7 * (t * 8.0).sin() + 10.0 * (PI * unit(t, 7.54, 7.96)).sin();
        cel(&self.cat, CAT[which], cat_x, cat_y - hop, h, false, WHITE);
        pop();
        pop();
        let speed = if crouch { 1.0 } else { 0.36 };
        for i in 0..26 {
            let px = (noise(i) * 620.0 - 476.0 * t).rem_euclid(620.0) - 98.0;
            let py = 21.0 + 229.0 * noise(i + 61);
            draw_line(px, py, px + 97.0 * speed * noise(i + 13), py, 0.9, rgba(255, 239, 215, 91));
        }
        if t >= 14.19 {
            impact(329.0, 115.0, t - 14.19, 88.0);
        }
    }

    fn shout(&self, t: f32) {
        let age = t - SHOUT;
        let entry = 1.0 - ease(age, 0.0, 0.22);
        let x = 119.0 - 121.0 * entry;
        let mouth = match (age * 10.0) as i32 {
            0 | 7 | 15 | 25.. => 0,
            1 | 5 | 6 | 8 | 11 | 13 | 16 | 24 => 1,
            _ => 2,
        };
        r(0.0, 0.0, VW, VH, rgb(49, 16, 95));
        for i in 0..76 {
            let a = TAU * noise(i);
            let d = (noise(i + 82) + age * 0.65).fract();
            let point = |angle: f32, radius: f32| (173.0 + angle.cos() * radius, 130.0 + angle.sin() * radius);
            tri(point(a, 68.0 + d * 189.0), point(a - 0.024, 383.0), point(a + 0.024, 383.0), rgba(185, 71, 240, 150));
        }
        for (dx, color) in [(0.0, GOLD), (5.0, rgb(20, 12, 46))] {
            let edge = 212.0 + dx;
            tri((edge + 43.0, 0.0), (edge, VH), (VW, VH), color);
            tri((edge + 43.0, 0.0), (VW, VH), (VW, 0.0), color);
        }
        self.portrait(mouth, x, 259.0, 230.0 + 8.0 * age);
        let pop = ease(age, 1.65, 1.98);
        cel(&self.cat, CAT[4], 192.0, 263.0 + 77.0 * (1.0 - pop), 69.0, false, WHITE);
        flash(entry * 0.71);
    }

    pub(super) fn draw(&self, t: f32) {
        if (SHOUT..SPRINT).contains(&t) {
            self.shout(t);
            return;
        }
        self.backdrop(t);
        if t < TAKEOFF {
            self.summon(t);
        } else {
            self.train(t);
            self.race(t);
        }
        flash(0.94 * (1.0 - unit((t - TAKEOFF).abs(), 0.0, 0.22)));
        if t >= SPRINT { flash(0.6 * (1.0 - unit(t, SPRINT, SPRINT + 0.19))); }
    }
}

fn glitter(x: f32, y: f32, t: f32, scale: f32, speed: f32) {
    for i in 0..48 {
        let u = (noise(i) + t * (0.8 + noise(i + 13))).fract();
        let px = x - u * scale * 133.0 * speed;
        let py = y + ((u * 9.0 - t * 5.3).sin() * 5.0 + (noise(i + 117) - 0.5) * (18.0 + 27.0 * u)) * scale;
        let c = if i % 3 == 0 { GOLD } else if i % 3 == 1 { WHITE } else { rgb(222, 129, 255) };
        let radius = scale * (1.0 - u) * (2.1 + noise(i + 61) * 3.8);
        sparkle(px, py, radius, c);
        draw_line(px, py, px - radius * 4.0, py, radius * 0.52, Color::new(c.r, c.g, c.b, 0.55));
    }
}

fn lamp(x: f32, y: f32) {
    let ink = rgb(30, 18, 54);
    r(x - 1.4, y - 78.0, 2.8, 78.0, ink);
    r(x - 3.5, y - 8.0, 7.0, 8.0, ink);
    tri((x - 6.0, y - 78.0), (x + 6.0, y - 78.0), (x, y - 68.0), ink);
    r(x - 5.0, y - 90.0, 10.0, 13.0, ink);
    r(x - 3.3, y - 89.0, 6.6, 10.0, rgb(255, 242, 188));
    tri((x - 7.0, y - 90.0), (x + 7.0, y - 90.0), (x, y - 97.0), ink);
    for i in 1..=4 {
        draw_circle(x, y - 84.0, 5.0 * i as f32, rgba(255, 161, 52, 33));
    }
    sparkle(x, y - 84.0, 7.0, WHITE);
}

pub(super) fn texts(txt: &Txt, t: f32) {
    if (0.28..2.48).contains(&t) {
        let u = ease(t, 0.28, 0.63);
        let a = u * (1.0 - ease(t, 2.04, 2.48));
        txt.put("BORDEAUX", 82.0 - 25.0 * (1.0 - u), 47.0, 18.0, Color::new(1.0, 0.94, 0.68, a), true);
    }
    if !(SHOUT..SPRINT).contains(&t) { return; }
    for (cue, words, y, size, c) in [
        (0.08, "Vite,", 71.0, 40.0, GOLD),
        (0.62, "je veux", 109.0, 24.0, WHITE),
        (1.01, "rentrer", 146.0, 30.0, WHITE),
        (1.48, "chez moi !!!", 198.0, 29.0, GOLD),
    ] {
        let age = t - SHOUT - cue;
        if age >= 0.0 {
            let pulse = 1.0 - ease(age, 0.0, 0.14);
            txt.put(words, 358.0, y + 6.0 * pulse, size * (1.0 + 0.09 * pulse), c, true);
        }
    }
}
