//! Acab le destructeur : chat roux et blanc géant vu de profil, assis à droite de l'arène.
//! Il frappe avec ses pattes avant (écrasement, balayage) et crache des boules de poils.

use crate::game::{Fx, Shot, ShotKind};
use crate::level::FLOOR;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum PawMode {
    /// Au repos, posée devant le chat.
    Hidden,
    /// Levée, elle suit Gopal.
    Track,
    /// Verrouillée, elle tremble juste avant de tomber.
    Lock,
    Fall,
    /// Écrasée au sol : vulnérable, on peut lui sauter dessus.
    Rest,
    /// Retour vers la position de repos.
    Lift,
    SwipeWarn,
    Swipe,
    SwipeRest,
}

pub struct Paw {
    /// Centre horizontal.
    pub x: f32,
    /// Bas de la patte.
    pub y: f32,
    pub mode: PawMode,
    pub t: f32,
    pub delay: f32,
    /// Décalage de la position de repos par rapport au bord gauche de l'arène.
    pub home: f32,
    from: (f32, f32),
}

impl Paw {
    fn new(home: f32) -> Paw {
        Paw { x: 0.0, y: FLOOR, mode: PawMode::Hidden, t: 0.0, delay: 0.0, home, from: (0.0, 0.0) }
    }
    fn advance(&self, ax: f32) -> f32 {
        if self.visible() { (ax + 285.0 - self.x).clamp(0.0, 255.0) * 0.72 } else { 0.0 }
    }
    pub fn flat(&self) -> bool {
        matches!(self.mode, PawMode::SwipeWarn | PawMode::Swipe | PawMode::SwipeRest)
    }
    pub fn rect(&self) -> Rect {
        if self.flat() {
            Rect::new(self.x - 30.0, self.y - 26.0, 60.0, 26.0)
        } else {
            Rect::new(self.x - 27.0, self.y - 36.0, 54.0, 36.0)
        }
    }
    pub fn dangerous(&self) -> bool {
        matches!(self.mode, PawMode::Fall | PawMode::Swipe)
    }
    pub fn resting(&self) -> bool {
        matches!(self.mode, PawMode::Rest | PawMode::SwipeRest)
    }
    /// Patte en action (donc attaquable) ; faux quand elle est au repos.
    pub fn visible(&self) -> bool {
        self.mode != PawMode::Hidden
    }
    pub fn tremor(&self, clock: f32) -> f32 {
        if self.mode == PawMode::Lock { (clock * 70.0).sin() * 1.5 } else { 0.0 }
    }
    pub fn claws(&self) -> bool {
        matches!(self.mode, PawMode::Lock | PawMode::Fall | PawMode::Swipe | PawMode::SwipeWarn)
    }
    /// Après un coup de savate sur la patte : elle se retire tout de suite.
    pub fn flee(&mut self) {
        self.mode = PawMode::Lift;
        self.from = (self.x, self.y);
        self.t = 0.0;
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum BState {
    Intro,
    Fight,
    Dying,
    Dead,
}

pub struct Boss {
    /// Bord gauche de l'arène.
    pub ax: f32,
    pub hp: i32,
    pub max: i32,
    pub state: BState,
    pub t: f32,
    /// Horloge continue pour les animations.
    pub clock: f32,
    /// Patte 0 : la plus proche (écrasements). Patte 1 : celle du fond (balayages).
    pub paws: [Paw; 2],
    pub flash: f32,
    /// 0 = hors champ à droite, 1 = entièrement entré.
    pub rise: f32,
    pub mouth: f32,
    /// Direction du regard (-1..1).
    pub eye: (f32, f32),
    pub drop_t: f32,
    next: f32,
    spit_n: i32,
    spit_t: f32,
}

impl Boss {
    pub fn new(ax: f32) -> Boss {
        let mut b = Boss {
            ax,
            hp: 260,
            max: 260,
            state: BState::Intro,
            t: 0.0,
            clock: 0.0,
            paws: [Paw::new(350.0), Paw::new(318.0)],
            flash: 0.0,
            rise: 0.0,
            mouth: 0.0,
            eye: (0.0, 0.0),
            drop_t: 6.0,
            next: 1.0,
            spit_n: 0,
            spit_t: 0.0,
        };
        b.park_paws();
        b
    }

    /// Acab accompagne la patte la plus avancée avec tout son poids.
    /// Les appuis au repos suivent le corps et ne pilotent jamais son déplacement.
    fn advance(&self) -> f32 {
        self.paws[0].advance(self.ax).max(self.paws[1].advance(self.ax))
    }

    /// Même décalage pour le rendu, le point faible et la limite de déplacement.
    pub fn off(&self) -> f32 {
        let k = 1.0 - self.rise;
        k * k * 300.0 - self.advance()
    }

    /// Tête : (centre x, centre y, rayon). C'est le point faible.
    pub fn head(&self) -> (f32, f32, f32) {
        let recoil = if self.flash > 0.0 { 3.0 } else { 0.0 };
        let lunge = self.mouth * 8.0;
        (
            self.ax + self.off() + 290.0 + recoil - lunge + (self.clock * 0.9).sin() * 2.0,
            96.0 + (self.clock * 1.7).sin() * 3.0 + self.mouth * 4.0,
            44.0,
        )
    }

    /// La mâchoire se referme entre les tirs sans déplacer le point faible.
    pub fn jaw_open(&self) -> bool {
        self.mouth > 0.4 && (self.spit_t < 0.12 || self.spit_t > 0.28)
    }

    /// Gopal ne peut pas aller plus à droite : le corps du chat fait mur.
    pub fn wall_x(&self) -> f32 {
        self.ax + self.off() + 300.0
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

    fn park_paws(&mut self) {
        let base = self.ax + self.off();
        for p in self.paws.iter_mut() {
            if p.mode == PawMode::Hidden {
                p.x = base + p.home;
                p.y = FLOOR;
            }
        }
    }

    pub fn reset_attacks(&mut self) {
        for p in self.paws.iter_mut() {
            p.mode = PawMode::Hidden;
            p.delay = 0.0;
        }
        self.park_paws();
        self.spit_n = 0;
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
            fx.play("miaou");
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
                if self.t < 2.2 {
                    fx.shake = fx.shake.max(2.0);
                }
                if self.t > 3.0 {
                    self.state = BState::Fight;
                    self.t = 0.0;
                }
            }
            BState::Fight => self.fight(dt, px, shots, fx),
            BState::Dying => {
                self.rise = (1.0 - (self.t - 1.5).max(0.0) / 2.0).max(0.0);
                self.mouth = 1.0;
                fx.shake = fx.shake.max(3.0);
                if rand::gen_range(0.0, 1.0) < dt * 14.0 {
                    let x = hx + rand::gen_range(-50.0, 150.0);
                    let y = hy + rand::gen_range(-50.0, 100.0);
                    fx.burst(x, y, 10, Color::from_rgba(255, 170, 60, 255), 120.0);
                    if rand::gen_range(0, 3) == 0 {
                        fx.play("boom");
                    }
                }
                if self.t > 3.5 {
                    self.state = BState::Dead;
                }
            }
            BState::Dead => {}
        }
        self.park_paws();
    }

    fn fight(&mut self, dt: f32, px: f32, shots: &mut Vec<Shot>, fx: &mut Fx) {
        let ph = self.phase();
        let ax = self.ax;
        let speed = match ph {
            1 => 1.0,
            2 => 1.25,
            _ => 1.5,
        };
        // Crachat de boules de poils, depuis la gueule.
        if self.spit_n > 0 {
            self.mouth = (self.mouth + dt * 4.0).min(1.0);
            self.spit_t -= dt;
            if self.spit_t <= 0.0 {
                self.spit_n -= 1;
                self.spit_t = 0.4;
                let (hx, hy, _) = self.head();
                shots.push(Shot::new(ShotKind::Poil, hx - 21.0, hy + 24.0, -rand::gen_range(50.0, 210.0), -rand::gen_range(20.0, 110.0)));
                fx.play("boule");
            }
        } else {
            self.mouth = (self.mouth - dt * 3.0).max(0.0);
        }

        // Pendant une double frappe, la première patte revient sous l'épaule
        // déplacée par la seconde, sans tirer le corps en arrière.
        let offsets = self.paws.each_ref().map(|p| p.advance(ax));
        for (i, paw) in self.paws.iter_mut().enumerate() {
            let home = ax + paw.home - offsets[1 - i];
            match paw.mode {
                PawMode::Hidden => {
                    if paw.delay > 0.0 {
                        paw.delay -= dt;
                        if paw.delay <= 0.0 {
                            paw.mode = PawMode::Track;
                            paw.t = 0.0;
                        }
                    }
                }
                PawMode::Track => {
                    paw.t += dt * speed;
                    let tx = px.clamp(ax + 30.0, ax + 285.0);
                    paw.x += (tx - paw.x) * (dt * 5.0).min(1.0);
                    let ty = 54.0 + (paw.t * 9.0).sin() * 2.0;
                    paw.y += (ty - paw.y) * (dt * 9.0).min(1.0);
                    if paw.t > 1.0 {
                        paw.mode = PawMode::Lock;
                        paw.t = 0.0;
                    }
                }
                PawMode::Lock => {
                    paw.t += dt * speed;
                    paw.y -= 30.0 * dt;
                    if paw.t > 0.32 {
                        paw.mode = PawMode::Fall;
                    }
                }
                PawMode::Fall => {
                    paw.y += 760.0 * dt;
                    if paw.y >= FLOOR {
                        paw.y = FLOOR;
                        paw.mode = PawMode::Rest;
                        paw.t = 0.0;
                        fx.shake = 7.0;
                        fx.play("slam");
                        fx.burst(paw.x - 26.0, FLOOR - 2.0, 12, Color::from_rgba(220, 200, 170, 255), 100.0);
                        fx.burst(paw.x + 26.0, FLOOR - 2.0, 12, Color::from_rgba(220, 200, 170, 255), 100.0);
                        if ph >= 2 {
                            shots.push(Shot::new(ShotKind::Onde, paw.x - 30.0, FLOOR - 6.0, -150.0, 0.0));
                            shots.push(Shot::new(ShotKind::Onde, paw.x + 30.0, FLOOR - 6.0, 150.0, 0.0));
                        }
                    }
                }
                PawMode::Rest => {
                    paw.t += dt;
                    if paw.t > if ph == 3 { 1.0 } else { 1.5 } {
                        paw.flee();
                    }
                }
                PawMode::Lift => {
                    paw.t += dt * 1.7;
                    let u = paw.t.min(1.0);
                    let e = u * u * (3.0 - 2.0 * u);
                    paw.x = paw.from.0 + (home - paw.from.0) * e;
                    paw.y = paw.from.1 + (FLOOR - paw.from.1) * e - (u * std::f32::consts::PI).sin() * 46.0;
                    if u >= 1.0 {
                        paw.mode = PawMode::Hidden;
                    }
                }
                PawMode::SwipeWarn => {
                    paw.t += dt * speed;
                    paw.x = home + 10.0 * paw.t.min(1.0) + (paw.t * 26.0).sin() * 2.5;
                    paw.y = FLOOR;
                    if paw.t > 0.9 {
                        paw.mode = PawMode::Swipe;
                        fx.play("crash");
                    }
                }
                PawMode::Swipe => {
                    paw.x -= 340.0 * speed * dt;
                    if rand::gen_range(0.0, 1.0) < dt * 40.0 {
                        fx.burst(paw.x + 20.0, FLOOR - 2.0, 2, Color::from_rgba(220, 200, 170, 255), 60.0);
                    }
                    if paw.x <= ax + 48.0 {
                        paw.x = ax + 48.0;
                        paw.mode = PawMode::SwipeRest;
                        paw.t = 0.0;
                    }
                }
                PawMode::SwipeRest => {
                    paw.t += dt;
                    if paw.t > 1.2 {
                        paw.flee();
                    }
                }
            }
        }

        let idle = self.spit_n == 0 && self.paws.iter().all(|p| p.mode == PawMode::Hidden && p.delay <= 0.0);
        if idle {
            self.next -= dt;
            if self.next <= 0.0 {
                let r = rand::gen_range(0, 100);
                let (slam, swipe) = match ph {
                    1 => (60, 100),
                    2 => (42, 74),
                    _ => (38, 68),
                };
                if r < slam {
                    self.paws[0].delay = 0.01;
                    if ph == 3 {
                        self.paws[1].delay = 0.6;
                    }
                } else if r < swipe {
                    let p = &mut self.paws[1];
                    p.mode = PawMode::SwipeWarn;
                    p.t = 0.0;
                } else {
                    self.spit_n = if ph == 2 { 4 } else { 6 };
                    self.spit_t = 0.5;
                    fx.play("miaou");
                }
                self.next = match ph {
                    1 => 1.1,
                    2 => 0.8,
                    _ => 0.5,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slam_moves_body_and_weak_point_together() {
        let mut b = Boss::new(4800.0);
        b.rise = 1.0;
        b.park_paws();
        let head = b.head().0;
        let wall = b.wall_x();
        b.paws[0].mode = PawMode::Fall;
        b.paws[0].x = b.ax + 30.0;
        b.park_paws();
        let shift = head - b.head().0;
        assert!(shift > 170.0 && shift < 190.0);
        assert!((wall - b.wall_x() - shift).abs() < 0.01);
        assert!((b.paws[1].x - b.ax - b.paws[1].home + shift).abs() < 0.01);
        b.reset_attacks();
        assert_eq!(b.head().0, head);
        assert_eq!(b.wall_x(), wall);
    }

    #[test]
    fn double_slam_uses_the_farthest_paw_only() {
        let mut b = Boss::new(4800.0);
        b.rise = 1.0;
        b.paws[0].mode = PawMode::Rest;
        b.paws[0].x = b.ax + 80.0;
        let offset = b.off();
        b.paws[1].mode = PawMode::Track;
        b.paws[1].x = b.ax + 120.0;
        assert_eq!(b.off(), offset);
        b.paws.swap(0, 1);
        assert_eq!(b.off(), offset);
    }
}
