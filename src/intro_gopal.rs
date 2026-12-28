//! La promenade de Gopal. Les temps sont ceux du mixage en secondes.
use super::*;

const DIRECT: f32 = 4.95;
const SIDE_KICK: f32 = 6.27;
const KNEE: f32 = 7.60;
const LANDING: f32 = 8.18;
const LINE: f32 = 9.0;
const RIDE: f32 = 13.40;

pub(super) struct Art {
    seafront: Texture2D,
    stroll: Texture2D,
    friends: Texture2D,
    steps: Texture2D,
    fight: Texture2D,
    face: Texture2D,
    scooter: Texture2D,
    fire: Texture2D,
}

// Les huit dessins de Gopal avant le combat et les réactions de ses amies.
const STROLL: [Frame; 8] = [
    (41, 4, 329, 456), (469, 4, 197, 456), (755, 4, 338, 456), (1176, 4, 197, 456),
    (67, 470, 214, 539), (439, 470, 214, 539), (804, 470, 230, 539), (1197, 470, 213, 539),
];
const FRIENDS: [Frame; 9] = [
    (47, 6, 264, 488), (362, 3, 269, 492), (701, 10, 279, 485),
    (38, 520, 274, 457), (365, 511, 251, 466), (715, 588, 291, 384),
    (54, 1004, 206, 526), (354, 986, 287, 543), (715, 1009, 267, 520),
];
const STEPS: [Frame; 9] = [
    (67, 6, 193, 490), (391, 2, 175, 496), (697, 11, 221, 488),
    (25, 517, 311, 469), (354, 510, 306, 476), (691, 527, 315, 459),
    (51, 1003, 224, 523), (381, 1003, 209, 524), (700, 1009, 258, 520),
];

// Les parcours sont continus même entre deux dessins successifs.
fn arc(t: f32, start: f32, end: f32) -> f32 {
    let u = unit(t, start, end);
    4.0 * u * (1.0 - u)
}

fn walk_x(t: f32) -> f32 {
    200.0 - (2.05 - t).max(0.0) * 81.0
}

fn stance(t: f32) -> (f32, f32) {
    let mut x = walk_x(t);
    for (a, b, delta) in [
        (4.11, 4.51, 21.0), (4.53, 4.69, -11.0), (4.69, DIRECT, 52.0),
        (5.14, 5.51, -30.0), (5.51, 5.73, 12.0), (5.73, SIDE_KICK, 103.0),
        (6.42, 6.79, -47.0), (6.94, KNEE, 50.0), (7.72, LANDING, -101.0),
        (8.34, 8.64, -11.0),
    ] {
        x += ease(t, a, b) * delta;
    }
    let y = GROUND - 43.0 * arc(t, 5.73, 6.79) - 93.0 * arc(t, 6.99, LANDING);
    (x, y)
}

impl Art {
    pub(super) fn load(png: fn(&[u8]) -> Texture2D) -> Self {
        Self {
            seafront: png(include_bytes!("../assets/intro/azur.png")),
            stroll: png(include_bytes!("../assets/intro/balade.png")),
            friends: png(include_bytes!("../assets/intro/amies.png")),
            steps: png(include_bytes!("../assets/intro/pas.png")),
            fight: png(include_bytes!("../assets/intro/combat.png")),
            face: png(include_bytes!("../assets/intro/replique.png")),
            scooter: png(include_bytes!("../assets/intro/vol.png")),
            fire: png(include_bytes!("../assets/intro/feu.png")),
        }
    }

    fn backdrop(&self, t: f32, scroll: f32) {
        draw_texture_ex(&self.seafront, -scroll, 0.0, WHITE, DrawTextureParams {
            dest_size: Some(vec2(VW, VH)), ..Default::default()
        });
        // Reflets intermittents sur la mer.
        for i in 0..55 {
            let k = (t * 3.2 + i as f32 * 2.4).sin().max(0.0).powi(5);
            let x = 33.0 + 269.0 * noise(i) - scroll;
            let y = 126.0 + 15.0 * noise(i + 81);
            sparkle(x, y, (0.6 + noise(i + 3) * 2.0) * k, WHITE);
        }
    }

    fn group(&self, t: f32) {
        for (i, offset, safe, y, h) in [
            (0, -104.0, 52.0, 213.0, 106.0),
            (2, 58.0, 152.0, 212.0, 109.0),
            (1, -52.0, 102.0, 219.0, 110.0),
        ] {
            let time = t + i as f32 * 0.075;
            let retreat = ease(time, 2.13, 2.85);
            let x = (walk_x(t) + offset) * (1.0 - retreat) + safe * retreat
                + 12.0 * ease(time, 7.97, 8.59);
            let phase = time * 1.36;
            let step = (phase * 4.0) as usize % 4;
            let (sheet, frame, height, lift) = if time < 2.13 {
                let (sheet, frame) = if step == 0 {
                    (&self.friends, FRIENDS[i])
                } else {
                    (&self.steps, STEPS[(step - 1) * 3 + i])
                };
                (sheet, frame, h + 2.4 * (phase * TAU).sin().abs(), 0.0)
            } else if time < 7.97 {
                let recoil = 8.0 * arc(time, 2.13, 2.50);
                let height = h * [0.94, 0.91, 0.74][i] + (time * 9.0).sin();
                (&self.friends, FRIENDS[i + 3], height, recoil)
            } else {
                let jump = 9.0 * arc(time, 7.97, 8.38) + 5.0 * arc(time, 8.53, 8.89);
                (&self.friends, FRIENDS[i + 6], h + if i == 1 { 7.0 } else { 0.0 }, jump)
            };
            shadow(x, y, 20.0);
            cel(sheet, frame, x, y - lift, height, false, WHITE);
        }
    }

    fn glasses(&self, t: f32) {
        let x = walk_x(t);
        shadow(x, GROUND, 32.0);
        let phase = t * 1.12;
        // Réaligner l'épaule pendant que la main remonte jusqu'à la tempe.
        let (index, dx, height) = if t < 2.05 {
            let step = (phase * 4.0) as usize % 4;
            (step, [0.0, 4.0, 0.0, 4.0][step], 117.0 + 3.0 * (phase * TAU).sin().abs())
        } else if t < 2.85 {
            (4, 0.0, 120.0)
        } else if t < 3.06 {
            (5, 0.0, 120.0)
        } else if t < 3.46 {
            (6, 2.2, 120.0)
        } else {
            (7, 0.0, 120.0)
        };
        cel(&self.stroll, STROLL[index], x + dx, GROUND, height, false, WHITE);
        if (3.06..3.92).contains(&t) {
            let shine = arc(t, 3.06, 3.24) + 1.14 * arc(t, 3.46, 3.71);
            let u = unit(t, 3.06, 3.24) + unit(t, 3.46, 3.71) - if t > 3.35 { 1.0 } else { 0.0 };
            let xx = x + 3.0 + 5.2 * u;
            sparkle(xx, 111.36, shine * 3.8, WHITE);
            draw_line(xx - 21.0, 111.4, xx + 21.0, 111.4, shine * 0.32, rgba(247, 252, 255, 164));
        }
    }

    fn fighter(&self, t: f32) {
        const MOVES: [Frame; 8] = [
            (35, 9, 315, 411), (440, 104, 397, 316), (889, 12, 458, 411), (1424, 122, 298, 295),
            (68, 438, 241, 425), (420, 463, 470, 287), (987, 453, 238, 338), (1390, 566, 327, 299),
        ];
        let (x, y) = stance(t);
        shadow(x, GROUND, 32.0 - 0.13 * (GROUND - y));
        if t >= 8.53 {
            cel(&self.stroll, STROLL[7], x, y, 119.0 + (t * 9.0).sin(), false, WHITE);
            return;
        }
        let poses = [
            (4.39, 0, 109.0), (4.55, 1, 88.0), (4.69, 0, 104.0),
            (4.88, 1, 85.0), (5.18, 2, 110.0), (5.46, 0, 108.0),
            (5.62, 1, 89.0), (5.73, 3, 73.0), (5.95, 4, 103.0),
            (6.15, 0, 97.0), (6.47, 5, 76.0), (6.64, 4, 97.0),
            (6.84, 7, 75.0), (6.99, 3, 75.0), (7.18, 1, 81.0),
            (7.40, 0, 92.0), (7.71, 4, 100.0), (8.10, 6, 82.0),
            (8.36, 7, 73.0), (8.53, 0, 106.0),
        ];
        let (_, i, h) = poses.into_iter().find(|&(end, ..)| t < end).unwrap();
        let angle = if i == 6 { PI - TAU * unit(t, 7.71, 8.10) } else { 0.0 };
        let draw = |x: f32, y: f32, col| {
            push(x, y - h * 0.5, angle, 1.0);
            cel(&self.fight, MOVES[i], 0.0, h * 0.5, h, false, col);
            pop();
        };
        if [DIRECT, SIDE_KICK, KNEE].iter().any(|hit| (-0.2..0.09).contains(&(t - hit))) {
            for j in (1..=4).rev() {
                let (px, py) = stance(t - j as f32 * 0.046);
                draw(px, py, rgba(255, 202, 34, 121 - 23 * j));
            }
        }
        draw(x, y, WHITE);
    }

    fn rescue(&self, cast: &super::Art, t: f32) {
        // Le premier barre la route au groupe, le dernier bondit sur Gopal.
        for (start, ready, hit, end, tint) in [
            (1.39, 2.26, DIRECT, 328.0, WHITE),
            (5.20, 6.07, SIDE_KICK, 417.0, rgb(255, 158, 163)),
            (6.54, 7.20, KNEE, 384.0, rgb(164, 213, 255)),
        ] {
            let age = t - hit;
            if t < start || age > 0.97 { continue; }
            let leap = if hit == KNEE { 78.0 * arc(t.min(hit), 7.20, 8.04) } else { 0.0 };
            let (mut x, mut y) = (end, GROUND - leap);
            let mut rotation = 0.0;
            let (tex, frame) = if age >= 0.0 {
                let a = (age - 0.08).max(0.0);
                x += 405.0 * a;
                y += -285.0 * a + 320.0 * a * a;
                rotation = 7.5 * a;
                (&cast.cast, CAST[11])
            } else if t < ready {
                let stride = (t - start) * 2.92;
                x += (565.0 - end) * (1.0 - unit(t, start, ready)) + 36.0;
                y -= (stride * TAU).sin().abs() * 4.0;
                (&cast.walk, RUN[(stride * 4.0) as usize % 4])
            } else {
                x += 36.0 * (1.0 - ease(age, -0.22, 0.0));
                y += (t * 9.0).sin() * 1.1;
                (&cast.cast, CAST[if age > -0.19 { 10 } else { 8 }])
            };
            shadow(x, GROUND, 26.0);
            push(x, y - 53.0, rotation, 1.0);
            cel(tex, frame, 0.0, 53.0, 106.0, false, tint);
            pop();
        }
        if t < 4.08 { self.glasses(t); } else { self.fighter(t); }
        for (hit, x, y, size) in [
            (DIRECT, 318.0, 138.0, 57.0), (SIDE_KICK, 408.0, 138.0, 73.0),
            (KNEE, 374.0, 70.0, 81.0), (LANDING, 249.0, GROUND, 43.0),
        ] {
            impact(x, y, t - hit, size);
        }
    }

    fn promenade(&self, cast: &super::Art, t: f32) {
        let close = ease(t, 2.37, 2.84) - ease(t, 3.86, 4.25);
        let pursue = ease(t, 4.25, 6.29) - ease(t, 7.85, 8.48);
        let high = arc(t, 6.94, LANDING);
        let mut shake = 0.0;
        for hit in [DIRECT, SIDE_KICK, KNEE, LANDING] {
            if t >= hit { shake += 1.0 - ease(t, hit, hit + 0.22); }
        }
        let zoom = 1.11 + 0.18 * pursue + 3.72 * close + shake * 0.13 + high * 0.17;
        let x = 149.0 + 74.0 * ease(t, 0.0, 2.3) - 19.0 * close + 98.0 * pursue;
        let y = 143.0 - 19.0 * close + 10.0 * pursue - 53.0 * high;
        // Parallaxe du front de mer et suivi des combattants au premier plan.
        push(240.0, 135.0, 0.0, 1.0);
        push_scale(1.16 + close * 0.74 + 0.13 * pursue);
        push(-240.0, -135.0 + high * 16.0, 0.0, 1.0);
        self.backdrop(t, (x - 240.0) * 0.31);
        pop();
        pop();
        pop();
        r(0.0, 0.0, VW, VH, Color::new(0.06, 0.05, 0.21, 0.28 * close + 0.18 * pursue));
        push(240.0 + 3.7 * shake * (t * 126.0).sin(), 135.0 + 3.4 * shake * (t * 169.0).cos(), 0.0, 1.0);
        push_scale(zoom);
        push(-x, -y, 0.0, 1.0);
        push(-18.0 * close, 0.0, 0.0, 1.0);
        self.group(t);
        pop();
        self.rescue(cast, t);
        pop();
        pop();
        pop();
        flash(0.37 * shake.powi(3));
    }

    pub(super) fn portrait(&self, mouth: u16, x: f32, y: f32, h: f32) {
        cel(&self.face, (724 * mouth, 0, 724, 724), x, y, h, false, WHITE);
        monogram_g(x + 0.214 * h, y - 0.104 * h, h * 0.151, -0.10, 0.87);
    }

    fn line(&self, t: f32) {
        let age = t - LINE;
        let entry = 1.0 - ease(age, 0.0, 0.31);
        let accent = ease(age, 3.28, 3.57);
        self.backdrop(t, 0.0);
        r(0.0, 0.0, VW, VH, rgba(11, 61, 93, 52));
        // Découpe oblique comme une case de BD.
        let edge = 212.0 + 212.0 * entry;
        for (delta, col) in [(0.0, GOLD), (5.0, rgb(10, 24, 55))] {
            let x = edge + delta;
            tri((x + 56.0, 0.0), (x, VH), (VW, VH), col);
            tri((x + 56.0, 0.0), (VW, 0.0), (VW, VH), col);
        }
        for i in 0..44 {
            let u = (noise(i) + age * 0.37).fract();
            let x = 279.0 + 220.0 * noise(i + 8) - u * 52.0;
            let y = u * VH;
            sparkle(x, y, 1.9 * (u * PI).sin(), rgba(91, 187, 217, 96));
        }
        // Les pauses du doublage gardent le sourire fermé entre les répliques.
        let mouth = match (age * 20.0) as u16 {
            12..=14 | 17 | 20..=21 | 23..=27 | 31 | 44 | 47 | 50..=51 | 54 | 66 | 69 | 73..=75 | 78..=79 => 1,
            15..=16 | 18..=19 | 22 | 28..=30 | 45..=46 | 48..=49 | 52..=53 | 70..=72 | 76..=77 => 2,
            _ => 0,
        };
        let h = 232.0 + 6.0 * age + accent * 9.0;
        let x = 113.0 - 120.0 * entry - 6.0 * accent;
        let y = 259.0 + 1.05 * (age * 7.0).cos();
        self.portrait(mouth, x, y, h);
        let gleam = arc(age, 1.69, 2.18) + arc(age, 3.97, 4.39);
        sparkle(x + 0.146 * h, y - 0.693 * h, 22.0 * gleam, WHITE);
        flash(entry * 0.78);
    }

    fn departure(&self, t: f32) {
        const RIDER: [Frame; 4] = [
            (40, 29, 530, 582), (723, 2, 424, 609), (75, 755, 473, 474), (667, 634, 545, 592),
        ];
        let age = t - RIDE;
        let thrust = ease(age, 0.75, 2.26);
        let rise = ease(age, 2.32, 4.12);
        let launch = unit(age, 2.91, 4.0).powi(2);
        let scroll = ease(age, 0.0, 4.16);
        let camera = 640.0 * scroll;
        let x = 132.0 + 92.0 * ease(age, 0.0, 1.37) + 60.0 * thrust + 335.0 * launch;
        let y = 228.0 - 20.0 * thrust - 83.0 * rise - 37.0 * launch + 2.0 * (age * 11.0).sin();
        push(240.0, 135.0, 0.0, 1.0);
        push_scale(1.23);
        push(-240.0, -135.0, 0.0, 1.0);
        self.backdrop(t, -43.0 + scroll * 86.0);
        pop();
        pop();
        pop();
        // La caméra accompagne le départ, les marques au sol défilent plus vite que la baie.
        for i in 0..6 {
            r(i as f32 * 198.0 - camera, 249.0, 105.0, 3.0, rgba(255, 242, 207, 176));
        }
        let speed = thrust * (1.0 - ease(age, 3.41, 4.0));
        for i in 0..39 {
            let px = (noise(i) * 625.0 - camera * 2.0).rem_euclid(625.0) - 105.0;
            let py = 26.0 + noise(66 + i) * 235.0;
            draw_line(px, py, px + 110.0 * noise(i + 100) * speed, py, 1.15, rgba(255, 253, 225, 96));
        }
        shadow(x, 229.0, 73.0 - 44.0 * rise);
        let (pose, mut h, dx, dy) = if age < 0.60 {
            (0, 172.0, -0.224, -0.103)
        } else if age < 1.40 {
            (1, 180.0, -0.316, -0.097)
        } else if age < 2.47 {
            (2, 139.0, -0.463, -0.132)
        } else {
            (3, 174.0, -0.343, -0.083)
        };
        h *= 1.0 - 0.42 * rise;
        let (ex, ey) = (x + dx * h, y + dy * h);
        let heat = ease(age, 1.18, 1.89);
        if heat > 0.0 {
            let front = x - 56.0 + 75.0 * rise;
            road_fire(&self.fire, age, front, camera, heat);
            // Les deux tuyères basculent vers le sol au décollage.
            push(ex, ey, -0.37 * ease(age, 2.37, 2.64), 1.0);
            for offset in [-0.031, 0.031] {
                let v = offset * h;
                let len = (63.0 + 87.0 * thrust + (age * 72.0).sin() * 14.0) * heat;
                for (width, length, col) in [
                    (11.0, 1.05, rgba(6, 166, 255, 110)), (7.0, 0.81, rgb(5, 226, 255)), (4.0, 0.65, WHITE),
                ] {
                    let w = width * heat;
                    tri((2.0, v - w), (2.0, v + w), (-len * length, v), col);
                }
            }
            pop();
        }
        cel(&self.scooter, RIDER[pose], x, y, h, false, WHITE);
        sparkle(ex, ey, 7.0 + heat * 10.0, rgba(219, 255, 255, 210));
        impact(215.0, 225.0, age - 2.40, 60.0);
        flash(0.61 * arc(age, 2.28, 2.59) + 0.47 * arc(age, 3.13, 3.36));
    }

    pub(super) fn draw(&self, cast: &super::Art, t: f32) {
        if t < LINE {
            self.promenade(cast, t);
        } else if t < RIDE {
            self.line(t);
        } else {
            self.departure(t);
        }
    }
}

// Les deux traînées restent ancrées dans la chaussée quand la caméra se déplace.
// Chaque foyer parcourt les huit dessins de feu avec un déphasage différent.
fn road_fire(fire: &Texture2D, t: f32, front: f32, camera: f32, heat: f32) {
    for lane in 0..2 {
        let y = 221.0 + lane as f32 * 22.0;
        for i in 0..14 {
            let n = 20 * lane + i;
            let x = 278.0 + i as f32 * 68.0 - camera;
            if x < -85.0 || x > front + 54.0 || x > VW + 92.0 { continue; }
            let strength = heat * ease(front - x, -54.0, 60.0);
            let width = 103.0 + 39.0 * noise(n + 11);
            let scale = if lane == 0 { 1.0 } else { 0.72 };
            let h = width * 0.54 * scale * (0.65 + 0.35 * strength);
            // Reflet diffus de l'incendie, puis combustion au contact du bitume.
            for j in 1..=5 {
                let d = j as f32;
                draw_ellipse(x, y - 2.0, width * 0.55, d * 4.7, 0.0, Color::new(1.0, 0.27, 0.01, strength * 0.09));
            }
            let k = ((t * 15.0) as i32 + 3 * n) % 8;
            let src = Rect::new((k % 2 * 443) as f32, 142.0 + (k / 2 * 444) as f32, 443.0, 239.0);
            draw_texture_ex(fire, x - width * 0.5, y - h * 0.94, Color::new(1.0, 1.0, 1.0, strength), DrawTextureParams {
                source: Some(src), dest_size: Some(vec2(width, h)), ..Default::default()
            });
            for j in 0..10 {
                let seed = 10 * n + j;
                let u = (noise(seed) + t * (0.86 + noise(132 + seed))).fract();
                let sx = x + noise(12 + seed) * 80.0 - 29.0 - 45.0 * u;
                let sy = y - u * (49.0 + 48.0 * noise(392 + seed));
                let a = strength * (PI * u).sin();
                draw_line(sx, sy, sx + 2.4, sy + 3.2, 1.6, Color::new(1.0, 0.8, 0.32, a));
            }
        }
    }
}

pub(super) fn texts(txt: &Txt, t: f32) {
    if (0.28..2.24).contains(&t) {
        let u = ease(t, 0.28, 0.67);
        let a = u * (1.0 - ease(t, 1.93, 2.24));
        txt.put("NICE", 67.0 - 25.0 * (1.0 - u), 48.0, 22.0, Color::new(1.0, 0.93, 0.66, a), true);
    }
    if !(LINE..RIDE).contains(&t) { return; }
    for (cue, words, y, size, color) in [
        (0.49, "je fait une", 58.0, 20.0, WHITE),
        (0.85, "yellow", 100.0, 43.0, GOLD),
        (1.20, "ce soir.", 130.0, 23.0, WHITE),
        (2.16, "ca te dirait", 177.0, 21.0, WHITE),
        (3.26, "de pas venir ?", 211.0, 23.0, GOLD),
    ] {
        let age = t - LINE - cue;
        if age >= 0.0 {
            let pop = 1.0 - ease(age, 0.0, 0.15);
            txt.put(words, 358.0, y + 6.0 * pop, size * (1.0 + 0.08 * pop), color, true);
        }
    }
}
