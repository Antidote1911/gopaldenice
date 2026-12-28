//! Cinématiques des héros. Tous les plans dépendent du temps de la bande-son,
//! sans simulation du niveau ni tirage dans le générateur aléatoire du jeu.
use super::*;

#[path = "intro_gopal.rs"]
mod gopal;
#[path = "intro_sony.rs"]
mod sony;

const GROUND: f32 = 221.0;
const POWER: f32 = 4.30;
const PUNCH: f32 = 6.05;
const KICK: f32 = 6.93;
const UPPERCUT: f32 = 8.22;
const LAND: f32 = 9.05;
const CRY: f32 = 9.45;
const ORIGIN: f32 = 190.0;

pub(super) struct Art {
    gopal: gopal::Art,
    pub(super) sony: sony::Art,
    duo: Texture2D,
    village: Texture2D,
    walk: Texture2D,
    skinny: Texture2D,
    luc: Texture2D,
    left: Texture2D,
    combo: Texture2D,
    cast: Texture2D,
    portrait: Texture2D,
}

// Cadres au plus près des silhouettes pour garder les pieds au sol.
type Frame = (u16, u16, u16, u16);
const RUN: [Frame; 4] = [
    (27, 555, 389, 428), (461, 554, 249, 434), (775, 557, 402, 424), (1235, 554, 226, 434),
];
const SKINNY: [Frame; 8] = [
    (41, 11, 311, 470), (485, 12, 126, 467), (781, 30, 328, 447), (1248, 13, 171, 467),
    (101, 510, 194, 507), (466, 523, 179, 492), (789, 553, 263, 464), (1177, 514, 288, 503),
];
const LUC: [Frame; 8] = [
    (64, 10, 241, 488), (398, 60, 331, 440), (809, 6, 335, 494), (1195, 16, 310, 483),
    (18, 655, 329, 324), (355, 576, 401, 417), (769, 553, 374, 444), (1233, 501, 232, 498),
];
const COMBO: [Frame; 8] = [
    (17, 46, 333, 431), (404, 30, 308, 444), (748, 108, 377, 349), (1133, 64, 397, 408),
    (56, 523, 244, 484), (383, 533, 307, 467), (772, 620, 286, 369), (1108, 545, 412, 364),
];
// Dessins dédiés aux attaques vers la gauche pour ne pas inverser le L sur la poitrine.
const LEFT: [Frame; 3] = [
    (716, 6, 439, 614), (160, 637, 290, 616), (670, 637, 527, 617),
];
const CAST: [Frame; 12] = [
    (6, 14, 349, 310), (404, 19, 305, 308), (734, 29, 349, 295), (1139, 24, 268, 306),
    (6, 374, 350, 315), (402, 381, 308, 309), (734, 385, 349, 302), (1130, 385, 277, 310),
    (40, 730, 273, 352), (373, 739, 320, 327), (733, 744, 340, 337), (1076, 730, 350, 345),
];

fn cel(tex: &Texture2D, frame: Frame, x: f32, feet: f32, height: f32, flip: bool, tint: Color) {
    let (u, v, w, h) = frame;
    let width = height * w as f32 / h as f32;
    draw_texture_ex(tex, x - width * 0.5, feet - height, tint, DrawTextureParams {
        source: Some(Rect::new(u as f32, v as f32, w as f32, h as f32)),
        dest_size: Some(vec2(width, height)), flip_x: flip, ..Default::default()
    });
}

fn unit(t: f32, begin: f32, end: f32) -> f32 {
    ((t - begin) / (end - begin)).clamp(0.0, 1.0)
}

fn ease(t: f32, begin: f32, end: f32) -> f32 {
    let u = unit(t, begin, end);
    u * u * (3.0 - 2.0 * u)
}

fn noise(i: i32) -> f32 {
    hash(i) as f32 / u32::MAX as f32
}

fn shadow(x: f32, y: f32, w: f32) {
    draw_ellipse(x, y, w, w * 0.16, 0.0, rgba(42, 16, 37, 90));
    draw_ellipse(x, y, w * 0.75, w * 0.08, 0.0, rgba(42, 16, 37, 96));
}

fn flash(amount: f32) {
    r(0.0, 0.0, VW, VH, Color::new(1.0, 0.95, 0.73, amount));
}

// Ondes de choc, étincelles et poussière. Les débris suivent une trajectoire balistique.
fn impact(x: f32, y: f32, age: f32, size: f32) {
    if !(0.0..0.64).contains(&age) { return; }
    let u = unit(age, 0.0, 0.3);
    let radius = size * (1.0 - (1.0 - u).powi(3));
    if u < 1.0 {
        draw_circle_lines(x, y, radius + 1.0, (1.0 - u) * 4.0, rgba(255, 246, 180, 190));
        for i in 0..15 {
            let a = TAU * i as f32 / 15.0;
            let q = radius * (0.45 + noise(i));
            let w = 0.14 * (1.0 - u);
            let at = |angle: f32, d: f32| (x + d * angle.cos(), y + d * angle.sin());
            tri(at(a, q), at(a - w, q * u), at(a + w, q * u), if i % 2 == 0 { WHITE } else { GOLD });
        }
    }
    for i in 0..32 {
        let a = TAU * noise(i + 32);
        let speed = size * (1.0 + 2.5 * noise(i));
        let at = |t: f32| (x + speed * a.cos() * t, y + (speed * a.sin() - 70.0) * t + 280.0 * t * t);
        let p = at(age);
        if p.1 < GROUND + 4.0 {
            let q = at((age - 0.04).max(0.0));
            draw_line(p.0, p.1, q.0, q.1, 2.2 * (1.0 - age / 0.64), if i % 3 == 0 { WHITE } else { GOLD });
        }
    }
}

fn aura(x: f32, feet: f32, t: f32, strength: f32) {
    if strength <= 0.0 { return; }
    // Trois couronnes de flammes, avec des pointes qui remontent le long du corps.
    for i in (0..10).rev() {
        let k = i as f32;
        draw_ellipse(x, feet - 52.0, 35.0 + k * 5.0, 55.0 + k * 5.0, 0.0, Color::new(1.0, 0.46, 0.0, 0.07 * strength));
    }
    if strength > 0.26 {
        for (scale, color) in [(1.0, rgb(255, 91, 0)), (0.87, GOLD), (0.65, rgb(255, 253, 195))] {
            let c = Color::new(color.r, color.g, color.b, (strength - 0.26) * 0.87);
            for i in 0..21 {
                let d = i as f32 / 10.0 - 1.0;
                let rise = (noise(i) + t * (1.8 + noise(i + 99))).fract();
                let h = (1.0 - 0.7 * d.abs().powi(3)) * (110.0 + 51.0 * (rise * PI).sin()) * scale * strength;
                let bx = x + d * 39.0 * scale;
                let by = feet - 7.0 + 8.0 * (1.0 - d * d);
                let mut last = (bx, by);
                let mut width = 8.0;
                for k in 1..=6 {
                    let u = k as f32 / 6.0;
                    let curl = (t * 15.0 - u * 7.0 + i as f32).sin() * 7.0 * u;
                    let (px, py) = (bx + curl + d * 13.0 * (u * PI).sin(), by - h * u);
                    let w = 8.0 * (1.0 - u * u);
                    let left = (last.0 - width, last.1);
                    let right = (px + w, py);
                    tri(left, (last.0 + width, last.1), right, c);
                    tri(left, (px - w, py), right, c);
                    last = (px, py);
                    width = w;
                }
            }
        }
    }
    for i in 0..54 {
        let u = (noise(i) + t * (0.7 + noise(i + 3))).fract();
        let px = x + (noise(i + 123) - 0.5) * (120.0 + 35.0 * u);
        let y = feet - 180.0 * u;
        let s = 1.4 * (PI * u).sin() * strength;
        tri((px - s, y), (px + s, y), (px + 3.0, y - 10.0 * s), if i % 3 == 0 { WHITE } else { GOLD });
    }
}

fn lightning(x: f32, t: f32) {
    for side in [-1.0, 1.0] {
        let mut last = (x + side * 8.0, GROUND - 91.0);
        for i in 0..19 {
            let n = 20 * (t * 12.0) as i32 + i + 70 * side as i32;
            let xx = x + side * (28.0 + 10.0 * (i as f32 * 0.35).sin() + 30.0 * noise(n));
            let y = GROUND - 124.0 + i as f32 * 6.8 + 9.0 * noise(n + 11);
            if i % 4 == 1 {
                let tip = (xx + side * 15.0, y - 6.0);
                draw_line(xx, y, tip.0, tip.1, 0.8, GOLD);
                tri(tip, (tip.0, tip.1 + 1.0), (xx + side * 26.0, y + 9.0), WHITE);
            }
            draw_line(last.0, last.1, xx, y, 4.0, rgba(255, 158, 20, 128));
            draw_line(last.0, last.1, xx, y, 0.95, WHITE);
            last = (xx, y);
        }
    }
}

// Déplacement continu en marche, puis changements d'appui et temps d'arrêt sur les impacts.
fn luc_x(t: f32) -> f32 {
    let mut x = ORIGIN - (2.68 - t).max(0.0) * 81.0;
    for (a, b, delta) in [
        (5.55, 5.81, -12.0), (5.81, PUNCH, 117.0), (6.2, 6.48, -22.0),
        (6.64, KICK, -92.0), (7.12, 7.48, 15.0), (7.83, UPPERCUT, 69.0),
        (8.34, LAND, -20.0),
    ] {
        x += ease(t, a, b) * delta;
    }
    x
}

impl Art {
    pub(super) fn load(png: fn(&[u8]) -> Texture2D) -> Self {
        Self {
            gopal: gopal::Art::load(png),
            sony: sony::Art::load(png),
            duo: png(include_bytes!("../assets/intro/duo.png")),
            village: png(include_bytes!("../assets/intro/forcalquier.png")),
            skinny: png(include_bytes!("../assets/intro/maigre.png")),
            left: png(include_bytes!("../assets/intro/gauche.png")),
            luc: png(include_bytes!("../assets/intro/luc.png")),
            combo: png(include_bytes!("../assets/intro/combo.png")),
            walk: png(include_bytes!("../assets/intro/marche.png")),
            cast: png(include_bytes!("../assets/intro/compagnie.png")),
            portrait: png(include_bytes!("../assets/intro/portrait.png")),
        }
    }

    pub(super) fn title(&self, t: f32) {
        for (x, frame, phase, lens) in [
            (66.0, (50, 8, 646, 1006), 0.0, 3.0),
            (414.0, (816, 8, 684, 1000), 2.0, -6.0),
        ] {
            let h = 171.0 + 1.2 * (t * 3.0 + phase).sin();
            shadow(x, 208.0, 52.0);
            cel(&self.duo, frame, x, 209.0, h, false, WHITE);
            let shine = ((t * 1.7 + phase).cos().max(0.0)).powi(38);
            sparkle(x + lens, 209.0 - 0.917 * h, 6.0 * shine, WHITE);
        }
    }

    pub(super) fn selection_portrait(&self, hero: Hero, x: f32) {
        match hero {
            Hero::Gopal => self.gopal.portrait(0, x, 173.0, 103.0),
            Hero::Sony => self.sony.portrait(0, x, 173.0, 111.0),
            Hero::Luc => cel(&self.left, (153, 6, 362, 502), x, 172.0, 108.0, false, WHITE),
        }
    }

    fn cats(&self, t: f32, front: bool) {
        for (i, (dx, dy, h)) in [
            (-108.0, -9.0, 27.0), (-47.0, -12.0, 33.0), (46.0, -8.0, 32.0),
            (-70.0, 13.0, 35.0), (-17.0, 16.0, 30.0), (94.0, 10.0, 36.0),
        ].into_iter().enumerate() {
            if front != (dy > 0.0) { continue; }
            let delay = i as f32 * 0.08;
            let arrive = 2.65 + 0.5 * delay;
            let run = ease(t, POWER + delay + 0.2, 5.92 + delay);
            let x = ORIGIN + dx - (arrive - t).max(0.0) * 85.0 - run * 320.0;
            let y = GROUND + dy;
            let phase = (t + delay) * 3.1;
            let walk = t < arrive || run > 0.0;
            let step = if walk { [0, 1, 2, 1][(phase * 4.0) as usize % 4] } else { 3 };
            let u = unit(t, POWER + delay * 0.4, POWER + 0.4 + delay * 0.4);
            let jump = u * (1.0 - u) * 74.0;
            let bob = if walk { (phase * TAU).sin().abs() * 2.5 } else { (t * 4.0 + dx).sin() * 0.5 };
            shadow(x, y, h * 0.46);
            cel(&self.cast, CAST[(i % 2) * 4 + step], x, y - bob - jump, h, dx > 0.0 && !walk || run > 0.0, WHITE);
        }
    }

    fn foes(&self, t: f32) {
        for (strike, start, end, dir, tint) in [
            (PUNCH, 2.42, 330.0, 1.0, WHITE),
            (KICK, 5.44, 143.0, -1.0, rgb(255, 169, 180)),
            (UPPERCUT, 7.10, 284.0, 1.0, rgb(161, 206, 255)),
        ] {
            let age = t - strike;
            if t < start || age > 1.06 { continue; }
            let flip = dir < 0.0;
            let h = 98.0;
            if age >= 0.0 {
                // Arrêt sur l'impact, puis projection avec rotation autour du bassin.
                let a = (age - 0.08).max(0.0);
                let high = strike == UPPERCUT;
                let x = end + dir * a * if high { 240.0 } else { 385.0 };
                let y = GROUND - a * if high { 570.0 } else { 264.0 } + a * a * 315.0;
                shadow(x, GROUND, 25.0);
                push(x, y - h * 0.5, dir * a * 5.7, 1.0);
                cel(&self.cast, CAST[11], 0.0, h * 0.5, h, flip, tint);
                pop();
            } else {
                let approach = if strike == PUNCH { 3.27 } else { strike - 0.24 };
                let u = unit(t, start, approach);
                let x = end + dir * (28.0 + 180.0 * (1.0 - u) - 28.0 * ease(age, -0.26, 0.0));
                let stride = (t - start) * 3.4;
                shadow(x, GROUND, 28.0);
                if u < 1.0 {
                    let step = (stride * 4.0) as usize % 4;
                    cel(&self.walk, RUN[step], x, GROUND - (stride * TAU).sin().abs() * 5.0, h, flip, tint);
                } else {
                    let attack = age > -0.16;
                    cel(&self.cast, CAST[if attack { 10 } else { 8 }], x, GROUND, h + (t * 9.0).sin(), flip, tint);
                }
            }
        }
    }

    fn warrior(&self, t: f32) {
        let x = luc_x(t);
        shadow(x, GROUND, 34.0);
        if t < 2.68 {
            let stride = t * 1.08;
            let step = (stride * 4.0) as usize % 4;
            cel(&self.skinny, SKINNY[step], x, GROUND, 96.0 + 2.0 * (stride * TAU).sin().abs(), false, WHITE);
            return;
        }

        let charge = ease(t, 3.03, POWER);
        let power = charge * (1.0 - 0.76 * ease(t, 5.12, 5.55));
        let s = unit(t, UPPERCUT, LAND);
        let jump = 4.0 * s * (1.0 - s) * 67.0;
        aura(x, GROUND - jump, t, power);
        if (3.94..5.25).contains(&t) { lightning(x, t); }

        // Chaque pose est calée sur l'appui ou la frappe qui la termine.
        let l = &self.luc;
        let c = &self.combo;
        let poses = [
            (2.96, &self.skinny, SKINNY[4], 96.0),
            (3.28, &self.skinny, SKINNY[5], 94.0),
            (POWER - 0.15, &self.skinny, SKINNY[6], 90.0 - charge * 5.0),
            (POWER, &self.skinny, SKINNY[7], 98.0),
            (5.27, l, LUC[2], 112.0),
            (5.42, c, COMBO[0], 94.0),
            (5.62, l, LUC[3], 104.0),
            (5.81, c, COMBO[1], 100.0),   // Esquive, démarrage puis direct.
            (5.95, c, COMBO[2], 81.0),
            (PUNCH - 0.05, c, COMBO[3], 94.0),
            (6.28, l, LUC[5], 96.0),
            (6.38, c, COMBO[3], 94.0),
            (6.53, c, COMBO[5], 101.0),   // Demi-tour puis coup de pied.
            (6.67, &self.left, LEFT[0], 104.0),
            (6.84, &self.left, LEFT[1], 106.0),
            (7.21, &self.left, LEFT[2], 105.0),
            (7.36, &self.left, LEFT[1], 106.0),
            (7.57, c, COMBO[5], 101.0),
            (7.72, l, LUC[3], 104.0),
            (7.96, c, COMBO[6], 78.0),   // Appui au sol, uppercut, réception.
            (8.18, c, COMBO[2], 81.0),
            (8.70, l, LUC[7], 116.0),
            (LAND, c, COMBO[7], 78.0),
            (9.24, l, LUC[4], 74.0),
            (CRY, c, COMBO[0], 94.0),
        ];
        let (_, tex, pose, height) = poses.into_iter().find(|&(end, ..)| t < end).unwrap();
        let flip = pose == COMBO[5] && (6.45..7.46).contains(&t);
        for strike in [PUNCH, KICK, UPPERCUT] {
            if (strike - 0.22..strike + 0.14).contains(&t) {
                for j in (1..=4).rev() {
                    let last = luc_x(t - j as f32 * 0.04);
                    cel(tex, pose, last, GROUND - jump, height, flip, rgba(255, 140, 27, 115 - 22 * j));
                }
            }
        }
        let breath = if pose == LUC[3] || pose == LUC[2] { (t * 12.0).sin() * 1.1 } else { 0.0 };
        cel(tex, pose, x, GROUND - jump, height + breath, flip, WHITE);
        if pose == LUC[2] {
            sparkle(x + 2.0, GROUND - 102.0, 5.0 + 3.0 * (t * 17.0).sin(), WHITE);
        }
    }

    fn landscape(&self, t: f32) {
        let charge = ease(t, 3.0, POWER) - ease(t, POWER, 5.6);
        let follow = ease(t, 5.5, 6.1);
        let mut shake = 1.8 * charge;
        let mut zoom = 1.03 + 0.08 * ease(t, 0.0, 3.0) + charge * 0.68 + 0.15 * follow;
        for hit in [POWER, PUNCH, KICK, UPPERCUT, LAND] {
            if t >= hit {
                let recoil = 1.0 - ease(t - hit, 0.0, 0.24);
                shake += 3.5 * recoil;
                zoom += 0.12 * recoil;
            }
        }
        let pan = 46.0 * charge + (240.0 - luc_x(t)) * 0.55 * follow;
        let tilt = -29.0 * charge + 26.0 * (ease(t, UPPERCUT, 8.53) - ease(t, 8.54, LAND));
        push(240.0 + pan + (t * 113.0).sin() * shake, 162.0 + tilt + (t * 151.0).cos() * shake, 0.0, 1.0);
        push_scale(zoom);
        push(-240.0, -162.0, 0.0, 1.0);
        draw_texture_ex(&self.village, -10.0 - pan * 0.3, -6.0, WHITE, DrawTextureParams {
            dest_size: Some(vec2(500.0, 282.0)), ..Default::default()
        });
        let dusk = 0.65 * charge + 0.24 * follow;
        r(-20.0, -20.0, 540.0, 320.0, Color::new(0.06, 0.03, 0.24, dusk));
        self.cats(t, false);
        self.foes(t);
        // Les arcs suivent le pied et le poing, puis se dissipent.
        for (hit, cx, cy, angle, radius) in [(KICK, 196.0, 176.0, 3.8, 63.0), (UPPERCUT, 229.0, 130.0, -0.5, 58.0)] {
            let u = unit(t - hit, -0.09, 0.17);
            if u > 0.0 && u < 1.0 {
                for j in 0..28 {
                    let k = j as f32 / 28.0;
                    let a = angle - 1.5 + 1.5 * k + u * 0.9;
                    let arc = |a: f32, r: f32| (cx + r * a.cos(), cy + r * a.sin());
                    let w = (PI * k).sin() * 8.0 * (1.0 - u);
                    tri(arc(a, radius - w), arc(a, radius), arc(a + 0.09, radius), GOLD);
                    let p = arc(a, radius + 1.0);
                    let q = arc(a + 0.06, radius + 1.0);
                    draw_line(p.0, p.1, q.0, q.1, w * 0.38, WHITE);
                }
            }
        }
        self.warrior(t);
        self.cats(t, true);
        impact(ORIGIN, GROUND - 53.0, t - POWER, 115.0);
        impact(338.0, 147.0, t - PUNCH, 65.0);
        impact(140.0, 143.0, t - KICK, 70.0);
        impact(281.0, 122.0, t - UPPERCUT, 85.0);
        impact(luc_x(LAND), GROUND, t - LAND, 36.0);
        pop();
        pop();
        pop();

        // Poussières dorées au premier plan, emportées par le vent.
        for i in 0..53 {
            let x = (noise(i) * VW + t * (7.0 + 26.0 * noise(i + 100))) % VW;
            let y = (noise(i + 103) * VH - t * 11.0 + (t * 2.0 + i as f32).sin() * 6.0).rem_euclid(VH);
            draw_circle(x, y, 0.3 + noise(i + 15), rgba(255, 219, 118, 148));
        }
        for hit in [POWER, PUNCH, KICK, UPPERCUT] {
            if t >= hit {
                flash((if hit == POWER { 0.83 } else { 0.32 }) * (1.0 - unit(t, hit, hit + 0.12)));
            }
        }
    }

    fn closeup(&self, t: f32) {
        // Contrechamp en gros plan. Le reflet des lunettes sert de point fixe entre les phonèmes.
        let age = t - CRY;
        let beat = 1.0 - ease(age, 0.0, 0.3);
        r(0.0, 0.0, VW, VH, rgb(145, 22, 24));
        for i in 0..80 {
            let a = TAU * noise(i);
            let d = (noise(i + 24) + age * 0.88).fract();
            let ray = |radius: f32, angle: f32| (138.0 + angle.cos() * radius, 129.0 + angle.sin() * radius);
            let col = if i % 2 == 0 { rgba(255, 161, 17, 200) } else { rgba(255, 86, 0, 205) };
            tri(ray(40.0 + 190.0 * d, a), ray(455.0, a - 0.025), ray(455.0, a + 0.025), col);
        }
        for (x, col) in [(210.0, GOLD), (214.0, rgb(31, 12, 31))] {
            tri((x + 64.0, 0.0), (x, VH), (VW, VH), col);
            tri((x + 64.0, 0.0), (VW, 0.0), (VW, VH), col);
        }
        let mouth = match (age * 10.0) as usize {
            0 | 1 | 6 | 7 | 10 | 12 | 15 | 17 | 22 | 25 | 34.. => 0,
            2 | 5 | 8 | 11 | 14 | 18 | 20 | 24 | 26 | 33 => 1,
            _ => 2,
        };
        let size = 247.0 + 17.0 * unit(age, 0.0, 4.0);
        let x = 103.0 - 140.0 * beat;
        let y = 259.0 + (age * 7.0).sin() * 1.7;
        cel(&self.portrait, (724 * mouth, 0, 724, 724), x, y, size, false, WHITE);
        let flare = 1.0 - unit((age - 2.7).abs(), 0.0, 0.38);
        sparkle(x + 0.15 * size, y - 0.68 * size, 6.0 + flare * 24.0, WHITE);
        for i in 0..30 {
            let u = (noise(i) + 0.4 * age).fract();
            let px = noise(i + 20) * 220.0 - 90.0 * u;
            let py = (1.0 - u) * VH;
            draw_line(px, py, px - 7.0, py - 4.0, 1.8, rgba(255, 213, 60, 180));
        }
        flash(beat * 0.75);
    }

    pub(super) fn draw(&self, hero: Hero, t: f32) {
        match hero {
            Hero::Gopal => self.gopal.draw(self, t),
            Hero::Sony => self.sony.draw(t),
            Hero::Luc if t < CRY => self.landscape(t),
            Hero::Luc => self.closeup(t),
        }
        r(0.0, 0.0, VW, 12.0, BLACK);
        r(0.0, VH - 14.0, VW, 14.0, BLACK);
        let fade = 1.0 - ease(t, 0.0, 0.27) + ease(t, hero.intro_duration() - 0.55, hero.intro_duration());
        r(0.0, 0.0, VW, VH, Color::new(0.0, 0.0, 0.0, fade));
    }
}

pub(super) fn texts(txt: &Txt, hero: Hero, t: f32) {
    let opacity = 1.0 - ease(t, hero.intro_duration() - 0.55, hero.intro_duration());
    match hero {
        Hero::Gopal => gopal::texts(txt, t),
        Hero::Sony => sony::texts(txt, t),
        Hero::Luc => luc_texts(txt, t, opacity),
    }
    let key = if pad::kind().is_some() { pad::name(B::Cross) } else { "Entrée" };
    txt.put(&format!("{}  •  Passer", key), 439.0, 265.5, 7.0, Color::new(0.9, 0.9, 0.94, opacity), true);
}

fn luc_texts(txt: &Txt, t: f32, opacity: f32) {
    if (0.25..3.0).contains(&t) {
        let u = ease(t, 0.25, 0.68);
        let a = u * (1.0 - ease(t, 2.55, 3.0));
        let x = 90.0 - 30.0 * (1.0 - u);
        txt.put("FORCALQUIER", x, 45.0, 17.0, Color::new(1.0, 0.93, 0.66, a), true);
    }
    if t >= CRY {
        for (start, words, y, size, col) in [
            (9.60, "Pour vaincre,", 69.0, 21.0, WHITE),
            (10.16, "utiliser la puissance", 103.0, 18.0, WHITE),
            (10.96, "de la", 129.0, 16.0, WHITE),
            (11.26, "Quenelle", 170.0, 37.0, GOLD),
            (12.10, "tu dois !", 214.0, 30.0, WHITE),
        ] {
            if t < start { continue; }
            let pulse = 1.0 - ease(t, start, start + 0.16);
            let c = Color::new(col.r, col.g, col.b, opacity);
            txt.put(words, 357.0, y, size * (1.0 + 0.09 * pulse), c, true);
        }
    }
}
