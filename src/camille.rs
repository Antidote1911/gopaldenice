//! Camille : géante en guenilles, boss du niveau 2 (Marseille 2099).
//! Debout à droite de l'arène, tournée vers Gopal, elle lui jette des crottes :
//! lancers visés, pluie de crottes, piétinement (onde de choc) et crotte géante qui éclate.
//! Son point faible est la tête ; le corps encaisse sans dégâts.

use crate::boss::BState;
use crate::game::{Fx, Shot, ShotKind};
use crate::level::FLOOR;
use macroquad::prelude::*;
use std::f32::consts::PI;

/// Gravité appliquée aux crottes (voir `Game::update_shots`).
pub const CROTTE_GRAV: f32 = 400.0;
pub const CROTTE_RADIUS: f32 = 14.0;
pub const CROTTE_XL_RADIUS: f32 = 30.0;

/// Angles du bras lanceur (radians, repère écran) : pendant, armé en arrière le long du corps,
/// lâcher par en dessous vers l'avant (lancer en cloche, le bras ne passe jamais devant le visage).
const ARM_REST: f32 = PI / 2.0 + 0.25;
const ARM_BACK: f32 = 0.35;
const ARM_RELEASE: f32 = 3.45;
const ARM_FOLLOW: f32 = 3.95;
/// Longueur épaule → main.
pub const ARM_LEN: f32 = 64.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    Idle,
    /// Lancer visé : `n` crottes en éventail.
    Throw(u8),
    /// Bras levés, puis pluie de crottes autour de Gopal.
    Rain,
    /// Pied levé puis écrasé : onde de choc vers la gauche.
    Stomp,
    /// Crotte géante à deux mains, qui éclate en touchant le sol.
    Big,
}

pub struct Camille {
    /// Bord gauche de l'arène.
    pub ax: f32,
    pub hp: i32,
    pub max: i32,
    pub state: BState,
    pub t: f32,
    pub clock: f32,
    pub flash: f32,
    /// Matérialisation à l'arrivée (0 → 1).
    pub rise: f32,
    /// Taille : elle rétrécit quand elle est vaincue.
    pub scale: f32,
    pub drop_t: f32,
    pub act: Act,
    pub act_t: f32,
    pub done: bool,
    next: f32,
    /// Angle du bras lanceur.
    pub arm: f32,
    /// Bras levés (0..1) pour la pluie et la crotte géante.
    pub arms_up: f32,
    /// Penché vers l'avant (0..1) au moment du lancer : la tête descend à portée.
    pub lean: f32,
    /// Pied avant levé (0..1).
    pub foot: f32,
    /// Bouche ouverte (0..1).
    pub mouth: f32,
    /// Direction du regard (-1..1).
    pub eye: (f32, f32),
    /// Crottes de la pluie encore à lâcher : (délai, x).
    rain: Vec<(f32, f32)>,
}

impl Camille {
    pub fn new(ax: f32) -> Camille {
        Camille {
            ax,
            hp: 300,
            max: 300,
            state: BState::Intro,
            t: 0.0,
            clock: 0.0,
            flash: 0.0,
            rise: 0.0,
            scale: 1.0,
            drop_t: 7.0,
            act: Act::Idle,
            act_t: 0.0,
            done: false,
            next: 1.2,
            arm: ARM_REST,
            arms_up: 0.0,
            lean: 0.0,
            foot: 0.0,
            mouth: 0.0,
            eye: (0.0, 0.0),
            rain: Vec::new(),
        }
    }

    /// Position des pieds (centre).
    pub fn feet(&self) -> (f32, f32) {
        (self.ax + 400.0, FLOOR)
    }

    /// Passe un point du repère de Camille (origine entre les pieds, y vers le haut négatif,
    /// taille normale) en coordonnées du monde, avec l'inclinaison du buste et la taille.
    pub fn to_world(&self, x: f32, y: f32) -> (f32, f32) {
        let (fx, fy) = self.feet();
        // Le buste pivote aux hanches pour se pencher vers Gopal.
        let (x, y) = if y < -66.0 {
            let a = -self.lean * 0.32;
            let (px, py) = (0.0, -66.0);
            let (dx, dy) = (x - px, y - py);
            let (s, c) = a.sin_cos();
            (px + dx * c - dy * s, py + dx * s + dy * c)
        } else {
            (x, y)
        };
        (fx + x * self.scale, fy + y * self.scale)
    }

    /// Respiration et balancement, dans le repère de Camille.
    pub fn sway(&self) -> (f32, f32) {
        ((self.clock * 0.8).sin() * 2.0, (self.clock * 1.6).sin() * 1.5)
    }

    /// Tête : (centre x, centre y, rayon). C'est le point faible.
    pub fn head(&self) -> (f32, f32, f32) {
        let (sx, sy) = self.sway();
        let recoil = if self.flash > 0.0 { 3.0 } else { 0.0 };
        let (x, y) = self.to_world(sx + recoil, -160.0 + sy);
        (x, y, 28.0 * self.scale)
    }

    /// Épaule et main dans le repère du buste, avant son inclinaison.
    pub fn arm_pose(&self, back: bool) -> (Vec2, Vec2) {
        let (sx, sy) = self.sway();
        let shoulder = vec2(sx + if back { 20.0 } else { -24.0 }, sy - 120.0);
        let base = if back { PI / 2.0 - 0.15 } else { self.arm };
        let up = 1.5 * PI - 0.6;
        let angle = base + (up - base) * self.arms_up + self.lean * 0.32
            + if back { 0.25 * self.arms_up } else { 0.0 };
        (shoulder, shoulder + Vec2::from_angle(angle) * ARM_LEN)
    }

    /// Même centre pour le sprite tenu et le départ du tir.
    pub fn held(&self, back: bool) -> Vec2 {
        let (_, hand) = self.arm_pose(back);
        hand + if self.act == Act::Big { vec2(-19.0, -4.0) } else { vec2(0.0, -9.0) }
    }

    fn release(&self, back: bool) -> (f32, f32) {
        let local = self.held(back);
        let v = Vec2::from_angle(-self.lean * 0.32).rotate(local + vec2(0.0, 66.0));
        let (x, y) = self.feet();
        (x + v.x * self.scale, y + (v.y - 66.0) * self.scale)
    }

    /// Gopal ne peut pas aller plus à droite : les jambes de Camille font mur.
    pub fn wall_x(&self) -> f32 {
        self.ax + 345.0
    }

    /// Le corps encaisse les tirs sans dégâts.
    pub fn body_hit(&self, x: f32, y: f32) -> bool {
        let (fx, _) = self.feet();
        x > fx - 42.0 * self.scale && y > FLOOR - 132.0 * self.scale
    }

    pub fn phase(&self) -> u8 {
        let r = self.hp as f32 / self.max as f32;
        if r > 0.66 {
            1
        } else if r > 0.33 {
            2
        } else {
            3
        }
    }

    pub fn reset_attacks(&mut self) {
        self.act = Act::Idle;
        self.act_t = 0.0;
        self.rain.clear();
        self.next = 1.5;
    }

    pub fn hit(&mut self, dmg: i32, fx: &mut Fx) {
        if self.state != BState::Fight {
            return;
        }
        self.hp -= dmg;
        self.flash = 0.1;
        if self.hp <= 0 {
            self.hp = 0;
            self.state = BState::Dying;
            self.t = 0.0;
            self.reset_attacks();
            fx.play("camille");
        }
    }

    pub fn update(&mut self, dt: f32, px: f32, py: f32, shots: &mut Vec<Shot>, fx: &mut Fx) {
        self.t += dt;
        self.clock += dt;
        self.flash -= dt;
        let (hx, hy, _) = self.head();
        self.eye = (((px - hx) / 200.0).clamp(-1.0, 1.0), ((py - hy) / 120.0).clamp(-1.0, 1.0));
        match self.state {
            BState::Intro => {
                self.rise = (self.t / 2.2).min(1.0);
                if self.t > 3.0 {
                    self.state = BState::Fight;
                    self.t = 0.0;
                }
            }
            BState::Fight => self.fight(dt, px, shots, fx),
            BState::Dying => {
                // Elle rétrécit jusqu'à disparaître, dans un feu d'artifice d'étincelles.
                self.mouth = 1.0;
                self.arms_up = (self.arms_up + dt * 3.0).min(1.0);
                self.scale = (1.0 - (self.t - 1.0).max(0.0) / 2.2).max(0.08);
                fx.shake = fx.shake.max(2.0);
                if rand::gen_range(0.0, 1.0) < dt * 12.0 {
                    let x = hx + rand::gen_range(-60.0, 60.0) * self.scale;
                    let y = hy + rand::gen_range(-30.0, 150.0) * self.scale;
                    fx.burst(x, y, 10, Color::from_rgba(120, 240, 255, 255), 120.0);
                    if rand::gen_range(0, 3) == 0 {
                        fx.play("boom");
                    }
                }
                if self.t > 3.6 {
                    self.state = BState::Dead;
                }
            }
            BState::Dead => {}
        }
    }

    /// Lancer en cloche qui retombe sur `tx` (au sol) en `time` secondes.
    fn lob(&self, kind: ShotKind, from: (f32, f32), tx: f32, time: f32) -> Shot {
        let ty = FLOOR - if kind == ShotKind::CrotteXL { CROTTE_XL_RADIUS } else { CROTTE_RADIUS };
        let vx = (tx - from.0) / time;
        let vy = (ty - from.1 - 0.5 * CROTTE_GRAV * time * time) / time;
        Shot::new(kind, from.0, from.1, vx, vy)
    }

    fn taunt(&self, fx: &mut Fx) {
        const WORDS: [&str; 6] = ["TIENS !", "CADEAU !", "ATTRAPE !", "BEURK !", "PRENDS ÇA !", "SURPRISE !"];
        let (hx, hy, _) = self.head();
        fx.pop(hx - 80.0, hy - 6.0, WORDS[rand::gen_range(0, WORDS.len())], Color::from_rgba(255, 170, 220, 255));
    }

    fn fight(&mut self, dt: f32, px: f32, shots: &mut Vec<Shot>, fx: &mut Fx) {
        let ph = self.phase();
        let speed = match ph {
            1 => 1.0,
            2 => 1.2,
            _ => 1.4,
        };
        self.act_t += dt * speed;
        let t = self.act_t;
        let ease = |k: f32| (k * dt * 60.0).min(1.0);

        // Pluie en cours : les crottes tombent du ciel l'une après l'autre.
        for r in self.rain.iter_mut() {
            r.0 -= dt;
            if r.0 <= 0.0 {
                let mut s = Shot::new(ShotKind::Crotte, r.1, -24.0, rand::gen_range(-15.0, 15.0), 70.0);
                s.life = 6.0;
                shots.push(s);
            }
        }
        self.rain.retain(|r| r.0 > 0.0);

        match self.act {
            Act::Idle => {
                self.arm += (ARM_REST - self.arm) * ease(0.12);
                self.arms_up += (0.0 - self.arms_up) * ease(0.1);
                self.lean += (0.0 - self.lean) * ease(0.1);
                self.foot += (0.0 - self.foot) * ease(0.2);
                self.mouth = (self.mouth - dt * 3.0).max(0.0);
                if self.rain.is_empty() {
                    self.next -= dt;
                }
                if self.next <= 0.0 {
                    let r = rand::gen_range(0, 100);
                    self.act = match ph {
                        1 => {
                            if r < 65 {
                                Act::Throw(1)
                            } else {
                                Act::Stomp
                            }
                        }
                        2 => {
                            if r < 40 {
                                Act::Throw(3)
                            } else if r < 75 {
                                Act::Rain
                            } else {
                                Act::Stomp
                            }
                        }
                        _ => {
                            if r < 25 {
                                Act::Throw(3)
                            } else if r < 55 {
                                Act::Rain
                            } else if r < 75 {
                                Act::Stomp
                            } else {
                                Act::Big
                            }
                        }
                    };
                    self.act_t = 0.0;
                    self.done = false;
                    self.next = match ph {
                        1 => 1.2,
                        2 => 0.9,
                        _ => 0.6,
                    };
                }
            }
            Act::Throw(n) => {
                // Armé (bras derrière la tête), lâcher en se penchant, puis retour.
                if t < 0.55 {
                    let k = t / 0.55;
                    self.arm = ARM_REST + (ARM_BACK - ARM_REST) * k * k * (3.0 - 2.0 * k);
                    self.lean = -0.25 * k;
                } else if t < 0.75 {
                    let k = (t - 0.55) / 0.2;
                    self.arm = ARM_BACK + (ARM_FOLLOW - ARM_BACK) * k;
                    self.lean = -0.25 + 1.25 * k;
                    self.mouth = 1.0;
                    if !self.done && self.arm >= ARM_RELEASE {
                        self.done = true;
                        let from = self.release(false);
                        for i in 0..n {
                            let spread = (i as f32 - (n as f32 - 1.0) / 2.0) * 46.0;
                            let time = 0.95 + i as f32 * 0.12;
                            shots.push(self.lob(ShotKind::Crotte, from, px + spread, time));
                        }
                        fx.play("lance");
                        self.taunt(fx);
                    }
                } else if t < 1.4 {
                    self.lean += (0.0 - self.lean) * ease(0.08);
                    self.arm += (ARM_REST - self.arm) * ease(0.1);
                } else {
                    self.act = Act::Idle;
                }
            }
            Act::Rain => {
                if t < 0.6 {
                    self.arms_up = (t / 0.6).min(1.0);
                    self.mouth = 0.6;
                } else if !self.done {
                    self.done = true;
                    let n = if ph >= 3 { 8 } else { 6 };
                    for i in 0..n {
                        let x = (px + rand::gen_range(-130.0, 130.0)).clamp(self.ax + 12.0, self.ax + 330.0);
                        self.rain.push((0.5 + i as f32 * 0.16, x));
                    }
                    // Une crotte dans chaque main, lancées vers le ciel pour le spectacle.
                    for d in [-1.0f32, 1.0] {
                        let (x, y) = self.release(d > 0.0);
                        let mut s = Shot::new(ShotKind::Crotte, x, y, d * 30.0, -520.0);
                        s.life = 1.2;
                        shots.push(s);
                    }
                    fx.play("lance");
                    self.taunt(fx);
                } else if t > 1.3 {
                    self.act = Act::Idle;
                }
            }
            Act::Stomp => {
                if t < 0.7 {
                    self.foot = (t / 0.7).min(1.0);
                    self.lean = -0.15 * self.foot;
                } else if !self.done {
                    self.done = true;
                    self.foot = 0.0;
                    fx.shake = 7.0;
                    fx.play("slam");
                    let (fxx, _) = self.feet();
                    fx.burst(fxx - 40.0, FLOOR - 2.0, 14, Color::from_rgba(120, 240, 255, 255), 110.0);
                    shots.push(Shot::new(ShotKind::Onde, fxx - 60.0, FLOOR - 6.0, -200.0, 0.0));
                    if ph >= 3 {
                        // Seconde onde plus lente : il faut enchaîner deux sauts.
                        shots.push(Shot::new(ShotKind::Onde, fxx - 60.0, FLOOR - 6.0, -130.0, 0.0));
                    }
                } else if t > 1.2 {
                    self.act = Act::Idle;
                }
            }
            Act::Big => {
                if t < 0.9 {
                    self.arms_up = (t / 0.6).min(1.0);
                    self.lean = -0.2 * self.arms_up;
                    self.mouth = 0.5;
                } else if !self.done {
                    self.done = true;
                    let from = self.release(false);
                    self.lean = 0.8;
                    self.arms_up = 0.3;
                    shots.push(self.lob(ShotKind::CrotteXL, from, px, 1.05));
                    fx.play("lance");
                    let (hx, hy, _) = self.head();
                    fx.pop(hx - 80.0, hy - 6.0, "LA GROSSE !", Color::from_rgba(255, 170, 220, 255));
                } else if t > 1.6 {
                    self.act = Act::Idle;
                } else {
                    self.lean += (0.0 - self.lean) * ease(0.06);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projectile_base_reaches_the_floor_at_the_target() {
        let mut c = Camille::new(0.0);
        for (act, kind, duration) in [
            (Act::Throw(1), ShotKind::Crotte, 0.95),
            (Act::Big, ShotKind::CrotteXL, 1.05),
        ] {
            c.act = act;
            c.arms_up = if act == Act::Big { 1.0 } else { 0.0 };
            c.arm = ARM_RELEASE;
            let shot = c.lob(kind, c.release(false), 80.0, duration);
            let y = shot.y + shot.vy * duration + 0.5 * CROTTE_GRAV * duration * duration;
            assert!((shot.x + shot.vx * duration - 80.0).abs() < 0.001);
            assert!((y + shot.r - FLOOR).abs() < 0.001);
        }
    }
}
