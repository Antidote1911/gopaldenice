//! Logique de jeu : Gopal, ennemis, tirs, bonus, trottinette, enchaînement des états.

use crate::audio::Sfx;
use crate::boss::{BState, Boss};
use crate::camille::{Camille, CROTTE_GRAV};
use crate::level::*;
use crate::pad::{self, B};
use macroquad::prelude::*;
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

pub const VW: f32 = 480.0;
pub const VH: f32 = 270.0;
pub const GRAV: f32 = 800.0;
/// Taille de Gopal (boîte de collision).
pub const PW: f32 = 14.0;
pub const PH: f32 = 41.0;
/// Figures de trottinette : (nom, points, durée).
pub const TRICKS: [(&str, i32, f32); 3] = [("TAILWHIP", 200, 0.3), ("SUPERMAN", 350, 0.45), ("BACKFLIP", 500, 0.55)];
const FUMETTE: f32 = 8.0;
const GLOUGLOU: f32 = 8.0;

pub struct Part {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max: f32,
    pub size: f32,
    pub col: Color,
    pub grav: f32,
}

pub struct Pop {
    pub x: f32,
    pub y: f32,
    pub t: f32,
    pub text: String,
    pub col: Color,
}

/// Effets partagés : particules, textes flottants, secousses, sons.
pub struct Fx {
    pub parts: Vec<Part>,
    pub pops: Vec<Pop>,
    pub shake: f32,
    pub sfx: Sfx,
}

impl Fx {
    pub fn burst(&mut self, x: f32, y: f32, n: usize, col: Color, sp: f32) {
        for _ in 0..n {
            let a = rand::gen_range(0.0, TAU);
            let s = rand::gen_range(0.3, 1.0) * sp;
            let life = rand::gen_range(0.25, 0.6);
            self.parts.push(Part {
                x,
                y,
                vx: a.cos() * s,
                vy: a.sin() * s - sp * 0.3,
                life,
                max: life,
                size: rand::gen_range(1.0, 2.6),
                col,
                grav: 300.0,
            });
        }
    }
    pub fn puff(&mut self, x: f32, y: f32, col: Color) {
        let life = rand::gen_range(0.4, 0.9);
        self.parts.push(Part {
            x,
            y,
            vx: rand::gen_range(-8.0, 8.0),
            vy: rand::gen_range(-25.0, -8.0),
            life,
            max: life,
            size: rand::gen_range(1.5, 3.5),
            col,
            grav: 0.0,
        });
    }
    pub fn pop(&mut self, x: f32, y: f32, text: &str, col: Color) {
        self.pops.push(Pop { x, y, t: 0.0, text: text.to_string(), col });
    }
    pub fn play(&self, name: &str) {
        self.sfx.play(name);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum ShotKind {
    Olive,
    Pastis,
    Sardine,
    Boule,
    Fiente,
    Poisson,
    BouleFoe,
    Poil,
    Onde,
    Flamme,
    /// Crotte lancée par Camille.
    Crotte,
    /// Crotte géante : elle éclate en quatre en touchant le sol.
    CrotteXL,
}

/// Portée du lance-flammes : un demi-écran.
pub const FLAME_RANGE: f32 = VW / 2.0;
/// Vitesse d'avancée du jet (et des particules de dégâts qu'il porte).
pub const FLAME_SPEED: f32 = 240.0;
/// Demi-ouverture du cône, en radians.
pub const FLAME_SPREAD: f32 = 0.13;
/// Échelle du dessin de Gopal (repère du corps → unités de jeu).
pub const GS: f32 = 1.45;
/// Longueur épaule → bout du canon, dans le repère du corps.
pub const GUN_REACH: f32 = 16.0;

pub struct Shot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub kind: ShotKind,
    pub life: f32,
    pub foe: bool,
    pub dmg: i32,
    pub r: f32,
    pub hit_cd: f32,
    pub dead: bool,
}

impl Shot {
    pub fn new(kind: ShotKind, x: f32, y: f32, vx: f32, vy: f32) -> Shot {
        use ShotKind::*;
        let (life, foe, dmg, r) = match kind {
            // Tirs de Gopal : aucune portée limite, ils filent jusqu'au bord de l'écran.
            Olive => (f32::INFINITY, false, 1, 2.0),
            Pastis => (f32::INFINITY, false, 1, 3.0),
            Sardine => (f32::INFINITY, false, 2, 3.5),
            Boule => (f32::INFINITY, false, 0, 3.5),
            Fiente => (3.0, true, 1, 2.5),
            Poisson => (3.0, true, 1, 3.5),
            BouleFoe => (4.0, true, 1, 3.5),
            Poil => (6.0, true, 1, 6.0),
            Onde => (1.8, true, 1, 6.0),
            // Durée de vie recalculée au tir pour que la flamme s'éteigne à un demi-écran.
            Flamme => (1.0, false, 1, 3.0),
            Crotte => (5.0, true, 1, 5.0),
            CrotteXL => (6.0, true, 1, 9.0),
        };
        Shot { x, y, vx, vy, kind, life, foe, dmg, r, hit_cd: 0.0, dead: false }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum EKind {
    Rat,
    Gabian,
    Bouliste,
    Poissonniere,
    Livreur,
}

pub struct Enemy {
    pub kind: EKind,
    pub b: Body,
    pub hp: i32,
    pub dir: f32,
    pub t: f32,
    pub cd: f32,
    pub flash: f32,
    pub dead: bool,
    pub active: bool,
    pub base_y: f32,
    pub home: f32,
    pub cargo: Option<PickKind>,
}

impl Enemy {
    pub fn new(kind: EKind, x: f32, y: f32) -> Enemy {
        let (w, h, hp) = match kind {
            EKind::Rat => (14.0, 8.0, 1),
            EKind::Gabian => (16.0, 9.0, 1),
            EKind::Livreur => (16.0, 17.0, 1),
            EKind::Bouliste => (12.0, 24.0, 3),
            EKind::Poissonniere => (12.0, 25.0, 3),
        };
        Enemy {
            kind,
            b: Body { x: x - w / 2.0, y: y - h, w, h, ..Default::default() },
            hp,
            dir: -1.0,
            t: rand::gen_range(0.0, 3.0),
            cd: rand::gen_range(0.8, 1.6),
            flash: 0.0,
            dead: false,
            active: false,
            base_y: y - h,
            home: x,
            cargo: None,
        }
    }
    pub fn rect(&self) -> Rect {
        Rect::new(self.b.x, self.b.y, self.b.w, self.b.h)
    }
}

pub struct Pickup {
    pub kind: PickKind,
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub fall: bool,
    pub dead: bool,
}

pub struct Player {
    pub b: Body,
    pub face: f32,
    pub aim: (f32, f32),
    pub crouch: bool,
    pub hearts: i32,
    pub lives: i32,
    pub invuln: f32,
    pub stun: f32,
    /// Armes verrouillées (cheat) : munitions illimitées, aucun ramassage ne les remplace.
    pub locked: bool,
    /// Compteur de jets du lance-flammes (le son ne part qu'un jet sur trois).
    pub flame_snd: u32,
    /// Lance-flammes : intensité du cône (1 en tirant, retombe à 0 au relâché) et longueur actuelle.
    pub flame: f32,
    pub flame_len: f32,
    /// Historique de la buse (x, y, direction x, direction y, âge) : le feu déjà sorti garde
    /// la trajectoire qu'il avait au départ, le jet se courbe donc quand on change de visée.
    pub flame_hist: VecDeque<(f32, f32, f32, f32, f32)>,
    /// Direction du jet (radians) : elle rattrape la visée en douceur pour que le jet se courbe.
    pub flame_ang: f32,
    /// Arme en main.
    pub weapon: Weapon,
    /// Seconde arme portée (deux armes au plus, Lance-olives compris).
    pub other: Option<Weapon>,
    pub ammo: [i32; 5],
    pub scooter: bool,
    /// Figure en cours : (index dans TRICKS, temps écoulé).
    pub trick: Option<(usize, f32)>,
    /// Figures réussies depuis le décollage.
    pub combo: Vec<usize>,
    pub fumette: f32,
    pub glouglou: f32,
    pub boost: f32,
    pub anim: f32,
    /// Distance parcourue (cycle de course, rotation des roues).
    pub dist: f32,
    /// Éclair de bouche de canon.
    pub muzzle: f32,
    pub check: (f32, f32),
    safe: (f32, f32),
    coyote: f32,
    jump_buf: f32,
    /// Double saut encore disponible (rechargé au sol).
    air_jump: bool,
    fire_cd: f32,
    drop_t: f32,
    launched: bool,
}

impl Player {
    fn new(x: f32, y: f32) -> Player {
        Player {
            b: Body { x, y, w: PW, h: PH, ..Default::default() },
            face: 1.0,
            aim: (1.0, 0.0),
            crouch: false,
            hearts: 3,
            lives: 3,
            invuln: 0.0,
            stun: 0.0,
            locked: false,
            flame_snd: 0,
            flame: 0.0,
            flame_len: 0.0,
            flame_hist: VecDeque::new(),
            flame_ang: 0.0,
            weapon: Weapon::Olive,
            other: None,
            ammo: [0; 5],
            scooter: false,
            trick: None,
            combo: Vec::new(),
            fumette: 0.0,
            glouglou: 0.0,
            boost: 0.0,
            anim: 0.0,
            dist: 0.0,
            muzzle: 0.0,
            check: (x, y),
            safe: (x, y),
            coyote: 0.0,
            jump_buf: 0.0,
            air_jump: true,
            fire_cd: 0.0,
            drop_t: 0.0,
            launched: false,
        }
    }
    /// Épaule d'où partent les tirs : à ras du sol quand Gopal est couché.
    /// Ramassage d'une arme : déjà portée, elle gagne des munitions ; sinon elle occupe
    /// l'emplacement libre, ou remplace l'arme en main si les deux sont pris.
    /// Renvoie `false` si les armes sont verrouillées.
    pub fn take_weapon(&mut self, w: Weapon) -> bool {
        if self.locked {
            return false;
        }
        if self.weapon == w || self.other == Some(w) {
            self.ammo[w.idx()] += w.pack();
            return true;
        }
        if self.other.is_none() {
            self.other = Some(self.weapon);
        } else {
            self.ammo[self.weapon.idx()] = 0;
        }
        self.weapon = w;
        self.ammo[w.idx()] = w.pack();
        true
    }

    /// Équipe exactement ces deux armes, munitions pleines.
    pub fn set_weapons(&mut self, w1: Weapon, w2: Option<Weapon>) {
        self.ammo = [0; 5];
        self.weapon = w1;
        self.other = w2;
        for w in [Some(w1), w2].into_iter().flatten() {
            self.ammo[w.idx()] = w.pack();
        }
    }

    /// Arme en main à sec : elle redevient un Lance-olives (sans doublon).
    fn drop_empty(&mut self) {
        self.ammo[self.weapon.idx()] = 0;
        if self.other == Some(Weapon::Olive) {
            self.other = None;
        }
        self.weapon = Weapon::Olive;
    }

    /// Rotations du dessin : (corps entier, buste, échelle de la planche de trottinette).
    pub fn rots(&self) -> (f32, f32, f32) {
        let (mut rot, mut body_rot, mut deck) = (0.0f32, 0.0f32, 1.0f32);
        if let Some((k, t)) = self.trick {
            let u = t / TRICKS[k].2;
            match k {
                0 => deck = (u * TAU).cos(),
                1 => body_rot = -1.35 * (u * PI).sin(),
                _ => rot = -u * TAU,
            }
        }
        if self.stun > 0.3 {
            rot = self.stun * 9.0;
        }
        // Couché à plat ventre : tout le corps bascule à l'horizontale, tête en avant.
        if self.crouch {
            rot = PI / 2.0;
        }
        (rot, body_rot, deck)
    }

    /// Pose dans le repère du corps : (pied avant, pied arrière, hauteur des hanches, inclinaison).
    pub fn pose(&self, time: f32) -> ((f32, f32), (f32, f32), f32, f32) {
        let run = self.b.on_ground && self.b.vx.abs() > 12.0 && !self.scooter;
        let ph = self.dist * 0.23;
        let foot = |a: f32| (a.sin() * 6.5, -(a.cos().max(0.0)) * 4.5);
        if self.scooter {
            ((-4.0, 0.0), (3.0, 0.0), -9.5 + (time * 9.0).sin() * 0.2, 1.2)
        } else if self.crouch {
            ((-1.7, 0.0), (1.7, -0.8), -11.0, 0.0)
        } else if !self.b.on_ground {
            if self.b.vy < 0.0 {
                ((-4.0, -3.5), (4.5, -6.5), -11.5, 1.0)
            } else {
                ((-3.5, -0.5), (3.0, -3.0), -11.0, 0.0)
            }
        } else if run {
            (foot(ph), foot(ph + PI), -10.6 - (ph * 2.0).cos() * 0.8, 1.8)
        } else {
            ((-3.0, 0.0), (3.0, 0.0), -11.0 + (time * 3.0).sin() * 0.35, 0.0)
        }
    }

    /// Visée dans le repère du corps (tourné d'un quart de tour quand il est couché).
    pub fn body_aim(&self) -> (f32, f32) {
        if self.crouch {
            (self.aim.1, -self.aim.0.abs())
        } else {
            (self.aim.0.abs(), self.aim.1)
        }
    }

    /// Point d'attache du bras armé (épaule), dans le repère du corps.
    pub fn arm_anchor(hip_y: f32, lean: f32) -> (f32, f32) {
        (lean + 1.0, hip_y - 9.2 + 2.2)
    }

    /// Passe un point du repère du corps en coordonnées du monde, avec les mêmes
    /// transformations que le dessin (pivot, figure, miroir, échelle, buste).
    pub fn body_to_world(&self, q: (f32, f32)) -> (f32, f32) {
        let (rot, body_rot, _) = self.rots();
        let lift = if self.scooter { 4.0 } else { 0.0 };
        let pivot = vec2(self.b.cx(), self.b.bottom() - if self.crouch { 6.5 } else { 17.0 });
        let mut v = vec2(q.0, q.1 + 9.0);
        v = Vec2::from_angle(body_rot).rotate(v);
        v.y += -lift - 9.0;
        v *= GS;
        v.y += 17.0;
        v.x *= self.face;
        v = Vec2::from_angle(rot * self.face).rotate(v);
        let w = pivot + v;
        (w.x, w.y)
    }

    /// Bout du canon, en coordonnées du monde : c'est de là que partent les tirs.
    pub fn muzzle(&self) -> (f32, f32) {
        let (_, _, hip_y, lean) = self.pose(0.0);
        let (ax, ay) = self.body_aim();
        let a = Self::arm_anchor(hip_y, lean);
        self.body_to_world((a.0 + ax * GUN_REACH, a.1 + ay * GUN_REACH))
    }
    pub fn hurt_rect(&self) -> Rect {
        if self.crouch {
            // Couché à plat ventre : bas et long.
            Rect::new(self.b.cx() - 18.0, self.b.bottom() - 12.0, 36.0, 12.0)
        } else {
            Rect::new(self.b.x, self.b.y + 2.0, self.b.w, self.b.h - 2.0)
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Title,
    Play,
    Pause,
    Dead,
    GameOver,
    Victory,
    /// Niveau terminé : bilan avant le niveau suivant.
    StageClear,
    /// Menu des cheats (le jeu est en pause derrière).
    Cheats,
}

/// Lignes du menu des cheats.
pub const CHEATS: usize = 6;

/// Commandes d'un personnage pour une image : clavier pour Gopal, IA pour Luc.
#[derive(Clone, Copy, Default)]
struct Input {
    l: bool,
    r: bool,
    u: bool,
    d: bool,
    jump_p: bool,
    jump_h: bool,
    fire: bool,
    trick: bool,
    swap: bool,
    /// Visée imposée (IA) : permet de tirer en diagonale sans bouger.
    aim: Option<(f32, f32)>,
    ai: bool,
}

impl Input {
    /// Clavier, visée à la Contra III : les flèches orientent le tir sur 8 directions.
    /// Maj maintenue bloque Gopal sur place pour viser librement (diagonales à l'arrêt).
    fn keys() -> Input {
        let (l, r, u, d) = (
            is_key_down(KeyCode::Left) || pad::down(B::Left),
            is_key_down(KeyCode::Right) || pad::down(B::Right),
            is_key_down(KeyCode::Up) || pad::down(B::Up),
            is_key_down(KeyCode::Down) || pad::down(B::Down),
        );
        let mut inp = Input {
            l,
            r,
            u,
            d,
            jump_p: is_key_pressed(KeyCode::Space) || pad::pressed(B::Cross),
            jump_h: is_key_down(KeyCode::Space) || pad::down(B::Cross),
            fire: is_key_down(KeyCode::X) || pad::down(B::Square) || pad::down(B::R2),
            trick: is_key_pressed(KeyCode::V) || pad::pressed(B::Triangle),
            swap: is_key_pressed(KeyCode::B) || is_key_pressed(KeyCode::Tab) || pad::pressed(B::Circle),
            aim: None,
            ai: false,
        };
        let lock = is_key_down(KeyCode::LeftShift)
            || is_key_down(KeyCode::RightShift)
            || pad::down(B::L1)
            || pad::down(B::R1)
            || pad::down(B::L2);
        if lock {
            let dx = (r as i32 - l as i32) as f32;
            let dy = (d as i32 - u as i32) as f32;
            if dx != 0.0 || dy < 0.0 {
                let v = vec2(dx, dy).normalize();
                inp.aim = Some((v.x, v.y));
                inp.d = false;
            }
            inp.l = false;
            inp.r = false;
            inp.u = false;
        }
        inp
    }
}

pub struct Game {
    pub state: State,
    pub state_t: f32,
    pub level: Level,
    pub p: Player,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub picks: Vec<Pickup>,
    pub tramps: Vec<(f32, f32)>,
    pub checks: Vec<(f32, f32, bool)>,
    pub boss: Option<Boss>,
    /// Boss du niveau 2.
    pub camille: Option<Camille>,
    /// Niveau en cours (1 ou 2).
    pub stage: u8,
    pub fx: Fx,
    pub cam_x: f32,
    pub time: f32,
    pub score: i32,
    pub olives: i32,
    pub hiscore: i32,
    pub new_record: bool,
    pub banner: (String, f32),
    pub flash: f32,
    pub test: bool,
    pub invincible: bool,
    pub quit: bool,
    /// Cheat « Luc la Quenelle » : un second joueur piloté par l'IA.
    pub cheat_luc: bool,
    pub luc: Option<Player>,
    /// Temps avant le retour de Luc après un K.O.
    luc_ko: f32,
    luc_hit: bool,
    luc_jcd: f32,
    pub cheat_sel: usize,
    /// Cheat : niveau à lancer.
    pub cheat_stage: u8,
    /// Cheat armes : arme 1 imposée (`None` = jeu normal) et arme 2 (`None` = aucune).
    pub cheat_w1: Option<Weapon>,
    pub cheat_w2: Option<Weapon>,
    /// Cheat : armes verrouillées (munitions illimitées, ramassages refusés).
    pub cheat_lock: bool,
    test_prone: bool,
    /// Mode test : tir continu droit devant (lance-flammes).
    test_fire: Option<(f32, f32)>,
    /// État à retrouver en fermant le menu des cheats.
    pub cheat_from: State,
}

fn approach(v: f32, target: f32, d: f32) -> f32 {
    if v < target {
        (v + d).min(target)
    } else {
        (v - d).max(target)
    }
}

fn hiscore_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")))?;
    Some(base.join("gopal-de-nice").join("record.txt"))
}

const ARENA_X: f32 = ARENA_COL as f32 * TILE;
const GOLD: Color = Color::new(1.0, 0.85, 0.2, 1.0);
/// Couleur des éclaboussures de crotte.
const CROTTE: Color = Color::new(0.45, 0.28, 0.12, 1.0);
const GREEN: Color = Color::new(0.5, 1.0, 0.45, 1.0);

impl Game {
    pub fn new(sfx: Sfx, test: bool) -> Game {
        let hiscore = hiscore_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        let mut g = Game {
            state: State::Title,
            state_t: 0.0,
            level: Level::build(1),
            p: Player::new(40.0, FLOOR - PH),
            enemies: Vec::new(),
            shots: Vec::new(),
            picks: Vec::new(),
            tramps: Vec::new(),
            checks: Vec::new(),
            boss: None,
            camille: None,
            stage: 1,
            fx: Fx { parts: Vec::new(), pops: Vec::new(), shake: 0.0, sfx },
            cam_x: 0.0,
            time: 0.0,
            score: 0,
            olives: 0,
            hiscore,
            new_record: false,
            banner: (String::new(), 0.0),
            flash: 0.0,
            test,
            invincible: false,
            quit: false,
            cheat_luc: false,
            luc: None,
            luc_ko: 0.0,
            luc_hit: false,
            luc_jcd: 0.0,
            cheat_sel: 0,
            cheat_stage: 1,
            cheat_w1: None,
            cheat_w2: None,
            cheat_lock: false,
            test_prone: false,
            test_fire: None,
            cheat_from: State::Title,
        };
        g.populate();
        g
    }

    fn populate(&mut self) {
        self.enemies.clear();
        self.picks.clear();
        self.tramps.clear();
        self.checks.clear();
        for s in &self.level.spawns {
            match s.kind {
                SpawnKind::Rat => self.enemies.push(Enemy::new(EKind::Rat, s.x, s.y)),
                SpawnKind::Bouliste => self.enemies.push(Enemy::new(EKind::Bouliste, s.x, s.y)),
                SpawnKind::Poissonniere => self.enemies.push(Enemy::new(EKind::Poissonniere, s.x, s.y)),
                SpawnKind::Gabian => self.enemies.push(Enemy::new(EKind::Gabian, s.x, s.y + 4.5)),
                SpawnKind::Livreur(c) => {
                    let mut e = Enemy::new(EKind::Livreur, s.x, s.y + 8.0);
                    e.cargo = Some(c);
                    self.enemies.push(e);
                }
                SpawnKind::Pick(k) => self.picks.push(Pickup { kind: k, x: s.x, y: s.y, vy: 0.0, fall: false, dead: false }),
                SpawnKind::Tremplin => self.tramps.push((s.x, s.y)),
                SpawnKind::Checkpoint => self.checks.push((s.x, s.y, false)),
            }
        }
    }

    /// Retour à zéro complet (score, vies), au niveau 1.
    fn reset(&mut self) {
        self.p = Player::new(40.0, FLOOR - PH);
        self.score = 0;
        self.olives = 0;
        self.new_record = false;
        self.load_stage(1);
    }

    /// Charge un niveau : décor, ennemis, Gopal au départ. Le joueur garde ses vies et ses armes.
    fn load_stage(&mut self, stage: u8) {
        if self.stage != stage || self.level.stage != stage {
            self.level = Level::build(stage);
        }
        self.stage = stage;
        let p = &mut self.p;
        p.b.x = 40.0;
        p.b.y = FLOOR - PH;
        p.b.vx = 0.0;
        p.b.vy = 0.0;
        p.check = (p.b.x, p.b.y);
        p.safe = p.check;
        p.trick = None;
        p.flame = 0.0;
        p.flame_hist.clear();
        self.luc = None;
        self.luc_ko = 0.0;
        self.populate();
        self.shots.clear();
        self.fx.parts.clear();
        self.fx.pops.clear();
        self.boss = None;
        self.camille = None;
        self.cam_x = 0.0;
    }

    pub fn stage_name(stage: u8) -> &'static str {
        if stage == 2 {
            "NIVEAU 2 — MARSEILLE 2099"
        } else {
            "NIVEAU 1 — LE VIEUX-PORT"
        }
    }

    fn enter_stage(&mut self) {
        self.state = State::Play;
        self.state_t = 0.0;
        self.banner = (Self::stage_name(self.stage).to_string(), 3.0);
        self.fx.sfx.music(Some(if self.stage == 2 { 2 } else { 0 }));
    }

    /// Nouvelle partie, au niveau de départ choisi dans les cheats (1 par défaut).
    pub fn start(&mut self) {
        self.start_stage(self.cheat_stage);
    }

    /// Nouvelle partie directement au niveau voulu (menu des cheats).
    pub fn start_stage(&mut self, stage: u8) {
        self.reset();
        self.load_stage(stage);
        self.apply_cheat_arms();
        self.enter_stage();
    }

    /// Niveau suivant, en gardant score, vies, cœurs et armes.
    fn next_stage(&mut self) {
        self.switch_stage(self.stage + 1);
    }

    /// Saute au niveau voulu en cours de partie (score, vies, cœurs et armes conservés).
    fn switch_stage(&mut self, stage: u8) {
        self.load_stage(stage);
        self.enter_stage();
    }

    /// Équipe Gopal des armes choisies dans les cheats (si une arme 1 est imposée).
    fn apply_cheat_arms(&mut self) {
        if let Some(w1) = self.cheat_w1 {
            self.p.set_weapons(w1, self.cheat_w2);
        }
    }

    /// Fait défiler une arme du menu des cheats. `none` : libellé de l'absence d'arme
    /// (gardée en tête de liste) ; `skip` : arme exclue (déjà dans l'autre emplacement).
    fn cycle_weapon(cur: Option<Weapon>, step: i32, skip: Option<Weapon>) -> Option<Weapon> {
        let list: Vec<Option<Weapon>> =
            std::iter::once(None).chain(Weapon::ALL.iter().copied().filter(|&w| Some(w) != skip).map(Some)).collect();
        let i = list.iter().position(|&w| w == cur).unwrap_or(0) as i32;
        list[(i + step).rem_euclid(list.len() as i32) as usize]
    }

    /// Raccourci d'entraînement (options --boss et --boss2) : démarre aux portes de l'arène, armé.
    pub fn start_at_boss(&mut self, stage: u8) {
        self.start_stage(stage);
        let p = &mut self.p;
        p.b.x = ARENA_X - 60.0;
        p.b.y = FLOOR - PH;
        p.check = (p.b.x, p.b.y);
        p.safe = p.check;
        p.weapon = Weapon::Pastis;
        p.other = Some(Weapon::Flamme);
        p.ammo = [0, 50, 0, 0, 160];
        self.cam_x = ARENA_X - 260.0;
        self.banner.1 = 0.0;
    }

    fn save_record(&mut self) {
        if self.score > self.hiscore {
            self.hiscore = self.score;
            self.new_record = true;
            if !self.test {
                if let Some(p) = hiscore_path() {
                    if let Some(dir) = p.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(p, self.score.to_string());
                }
            }
        }
    }

    fn mult(&self) -> i32 {
        if self.p.fumette > 0.0 {
            2
        } else {
            1
        }
    }

    /// Vrai sur l'écran-titre, y compris quand le menu des cheats est ouvert par-dessus.
    pub fn on_title(&self) -> bool {
        self.state == State::Title || (self.state == State::Cheats && self.cheat_from == State::Title)
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        self.state_t += dt;
        if is_key_pressed(KeyCode::M) {
            self.fx.sfx.toggle_mute();
        }
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        let esc = is_key_pressed(KeyCode::Escape);
        // Manette : Croix / Options valident dans les menus, Rond y fait retour, Options met en pause.
        let pad_ok = pad::pressed(B::Cross) || pad::pressed(B::Start);
        let pad_back = pad::pressed(B::Circle);
        if (is_key_pressed(KeyCode::C) || pad::pressed(B::Select)) && matches!(self.state, State::Title | State::Play) {
            self.cheat_from = self.state;
            self.state = State::Cheats;
            self.cheat_sel = 0;
            if self.cheat_from == State::Play {
                // En partie, la ligne « Niveau » part du niveau en cours.
                self.cheat_stage = self.stage;
            }
            return;
        }
        match self.state {
            State::Cheats => {
                if esc || is_key_pressed(KeyCode::C) || pad_back || pad::pressed(B::Select) {
                    self.state = self.cheat_from;
                    // En partie : un autre niveau choisi s'applique en refermant le menu.
                    if self.cheat_from == State::Play && self.cheat_stage != self.stage {
                        self.switch_stage(self.cheat_stage);
                    }
                    return;
                }
                let enter = enter || pad_ok;
                if is_key_pressed(KeyCode::Down) || pad::pressed(B::Down) {
                    self.cheat_sel = (self.cheat_sel + 1) % CHEATS;
                }
                if is_key_pressed(KeyCode::Up) || pad::pressed(B::Up) {
                    self.cheat_sel = (self.cheat_sel + CHEATS - 1) % CHEATS;
                }
                let left = is_key_pressed(KeyCode::Left) || pad::pressed(B::Left);
                let right = is_key_pressed(KeyCode::Right) || pad::pressed(B::Right);
                let side = left || right;
                // Gauche recule dans la liste, Droite et Entrée avancent.
                let step = if left { -1 } else if right || enter { 1 } else { 0 };
                let in_game = self.cheat_from == State::Play;
                match self.cheat_sel {
                    // Choix du niveau : Gauche / Droite le choisit, Entrée le lance.
                    0 => {
                        if side {
                            self.cheat_stage = 3 - self.cheat_stage;
                        }
                        if enter {
                            if in_game {
                                self.switch_stage(self.cheat_stage);
                            } else {
                                self.start_stage(self.cheat_stage);
                            }
                        }
                    }
                    1 => {
                        if enter || side {
                            self.invincible = !self.invincible;
                        }
                    }
                    2 => {
                        if enter || side {
                            self.cheat_luc = !self.cheat_luc;
                        }
                    }
                    3 => {
                        if step != 0 {
                            self.cheat_w1 = Self::cycle_weapon(self.cheat_w1, step, None);
                            if self.cheat_w1.is_some() && self.cheat_w1 == self.cheat_w2 {
                                self.cheat_w2 = None;
                            }
                            if in_game {
                                self.apply_cheat_arms();
                            }
                        }
                    }
                    4 => {
                        if step != 0 && self.cheat_w1.is_some() {
                            self.cheat_w2 = Self::cycle_weapon(self.cheat_w2, step, self.cheat_w1);
                            if in_game {
                                self.apply_cheat_arms();
                            }
                        }
                    }
                    _ => {
                        if enter || side {
                            self.cheat_lock = !self.cheat_lock;
                        }
                    }
                }
            }
            State::Title => {
                if enter || pad_ok {
                    self.start();
                } else if esc {
                    self.quit = true;
                }
            }
            State::Pause => {
                if esc || is_key_pressed(KeyCode::P) || enter || pad_ok || pad_back {
                    self.state = State::Play;
                } else if is_key_pressed(KeyCode::Q) || pad::pressed(B::Triangle) {
                    self.fx.sfx.music(None);
                    self.reset();
                    self.state = State::Title;
                }
            }
            State::StageClear => {
                self.update_fx(dt);
                if ((enter || pad_ok) && self.state_t > 1.5) || self.state_t > 7.0 {
                    self.next_stage();
                }
            }
            State::GameOver | State::Victory => {
                self.update_fx(dt);
                if (enter || pad_ok) && self.state_t > 1.0 {
                    self.reset();
                    self.state = State::Title;
                }
            }
            State::Dead => {
                self.update_fx(dt);
                if self.state_t > 1.6 {
                    self.p.lives -= 1;
                    if self.p.lives <= 0 {
                        self.state = State::GameOver;
                        self.state_t = 0.0;
                        self.fx.sfx.music(None);
                        self.save_record();
                    } else {
                        self.respawn();
                        self.state = State::Play;
                    }
                }
            }
            State::Play => {
                if esc || is_key_pressed(KeyCode::P) || pad::pressed(B::Start) {
                    self.state = State::Pause;
                    return;
                }
                self.step(dt);
            }
        }
    }

    fn respawn(&mut self) {
        let p = &mut self.p;
        p.b.x = p.check.0;
        p.b.y = p.check.1;
        p.b.vx = 0.0;
        p.b.vy = 0.0;
        p.hearts = 3;
        p.invuln = 2.0;
        p.stun = 0.0;
        p.scooter = false;
        p.trick = None;
        p.combo.clear();
        p.fumette = 0.0;
        p.glouglou = 0.0;
        p.safe = p.check;
        self.shots.clear();
        if let Some(b) = &mut self.boss {
            b.reset_attacks();
        }
        if let Some(c) = &mut self.camille {
            c.reset_attacks();
        }
    }

    fn step(&mut self, dt: f32) {
        // La fumette ralentit le monde, pas Gopal.
        let wdt = if self.p.fumette > 0.0 { dt * 0.5 } else { dt };
        self.p.locked = self.cheat_lock;
        let mut inp = Input::keys();
        if self.test_prone {
            // Mode test : pose couchée, tir droit devant.
            inp.d = true;
            inp.fire = true;
            inp.aim = Some((1.0, 0.0));
        }
        if let Some(aim) = self.test_fire {
            inp.fire = true;
            inp.aim = Some(aim);
        }
        self.update_player(dt, inp);
        self.update_luc(dt);
        self.update_enemies(wdt);
        let mut hurt = self.update_shots(dt, wdt);
        hurt |= self.contacts();
        self.update_picks(dt);
        hurt |= self.update_boss(wdt);
        self.reap();
        if hurt {
            self.hurt_player();
        }
        if std::mem::take(&mut self.luc_hit) {
            self.hurt_luc();
        }
        self.update_fx(dt);

        // Caméra.
        let target = if self.boss.is_some() || self.camille.is_some() {
            ARENA_X
        } else {
            (self.p.b.cx() - VW * 0.42 + self.p.face * 30.0).clamp(0.0, ARENA_X)
        };
        self.cam_x += (target - self.cam_x) * (dt * 6.0).min(1.0);
        self.banner.1 -= dt;
        self.flash -= dt;
    }

    fn update_fx(&mut self, dt: f32) {
        let fx = &mut self.fx;
        for p in fx.parts.iter_mut() {
            p.life -= dt;
            p.vy += p.grav * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        fx.parts.retain(|p| p.life > 0.0);
        for p in fx.pops.iter_mut() {
            p.t += dt;
            p.y -= 18.0 * dt;
        }
        fx.pops.retain(|p| p.t < 1.4);
        fx.shake = (fx.shake - dt * 14.0).max(0.0);
    }

    fn update_player(&mut self, dt: f32, inp: Input) {
        let mult = self.mult();
        let Game { p, fx, level, shots, tramps, checks, score, boss, camille, .. } = self;
        let (l, r, u, d) = (inp.l, inp.r, inp.u, inp.d);
        let (jump_p, jump_h) = (inp.jump_p, inp.jump_h);
        let dx = (r as i32 - l as i32) as f32;

        for t in [&mut p.fumette, &mut p.glouglou, &mut p.invuln, &mut p.stun, &mut p.boost, &mut p.fire_cd, &mut p.drop_t] {
            *t = (*t - dt).max(0.0);
        }
        p.anim += dt;
        p.muzzle = (p.muzzle - dt).max(0.0);
        let stunned = p.stun > 0.0;
        if dx != 0.0 && !stunned {
            p.face = dx;
        }
        p.crouch = p.b.on_ground && d && dx == 0.0 && !p.scooter && !stunned;
        p.aim = if u {
            if dx != 0.0 {
                (p.face * 0.707, -0.707)
            } else {
                (0.0, -1.0)
            }
        } else if d && dx != 0.0 {
            (p.face * 0.707, 0.707)
        } else if d && !p.b.on_ground {
            (0.0, 1.0)
        } else {
            (p.face, 0.0)
        };
        if let Some(a) = inp.aim {
            p.aim = a;
            if a.0 != 0.0 && !stunned {
                p.face = a.0.signum();
            }
        }

        // Déplacement horizontal.
        let mut maxv = if p.scooter { 175.0 } else { 105.0 };
        if p.glouglou > 0.0 {
            maxv *= 1.25;
        }
        if p.boost > 0.0 {
            maxv *= 1.25;
        }
        if !stunned {
            let target = if p.crouch { 0.0 } else { dx * maxv };
            let acc = if p.b.on_ground { 900.0 } else { 600.0 };
            p.b.vx = approach(p.b.vx, target, acc * dt);
        }

        // Saut (avec tolérance au bord et mémoire d'appui).
        p.jump_buf = if jump_p { 0.12 } else { p.jump_buf - dt };
        p.coyote = if p.b.on_ground { 0.1 } else { p.coyote - dt };
        if p.jump_buf > 0.0 && p.coyote > 0.0 && !stunned {
            let on_plat = level.at(p.b.cx(), p.b.bottom() + 2.0) == Tile::Plat;
            if d && on_plat && !p.scooter {
                p.drop_t = 0.2;
            } else {
                p.b.vy = if p.scooter { -330.0 } else { -310.0 };
                fx.play("jump");
            }
            p.jump_buf = 0.0;
            p.coyote = 0.0;
        } else if jump_p && !p.b.on_ground && p.air_jump && !stunned {
            // Double saut : une seule impulsion en l'air, rechargée au sol.
            p.air_jump = false;
            p.launched = false;
            p.b.vy = if p.scooter { -300.0 } else { -280.0 };
            p.jump_buf = 0.0;
            fx.burst(p.b.cx(), p.b.bottom(), 6, WHITE, 50.0);
            fx.play("jump");
        }
        if !jump_h && p.b.vy < -120.0 && !p.launched {
            p.b.vy = -120.0;
        }
        let g = if p.fumette > 0.0 { GRAV * 0.6 } else { GRAV };
        p.b.vy = (p.b.vy + g * dt).min(420.0);
        let was_ground = p.b.on_ground;
        level.step(&mut p.b, dt, p.drop_t > 0.0);
        if (boss.is_some() || camille.is_some()) && p.b.x < ARENA_X {
            p.b.x = ARENA_X;
        }
        let wall_x = boss.as_ref().map(|b| b.wall_x()).or(camille.as_ref().map(|c| c.wall_x()));
        if let Some(wx) = wall_x {
            let wall = wx - p.b.w;
            if p.b.x > wall {
                p.b.x = wall;
                p.b.vx = p.b.vx.min(0.0);
            }
        }
        if p.b.on_ground {
            p.dist += p.b.vx.abs() * dt;
            p.air_jump = true;
        }
        if p.b.on_ground || p.b.vy >= 0.0 {
            p.launched = false;
        }

        // Tremplins.
        if p.b.on_ground {
            for &(tx, ty) in tramps.iter() {
                if (p.b.cx() - tx).abs() < 9.0 && (p.b.bottom() - ty).abs() < 4.0 {
                    p.b.vy = if p.scooter { -430.0 } else { -380.0 };
                    p.b.on_ground = false;
                    p.launched = true;
                    fx.play("tramp");
                }
            }
        }

        // Freestyle en trottinette.
        if p.scooter {
            if !p.b.on_ground && p.trick.is_none() && inp.trick && !stunned {
                let k = if d {
                    2
                } else if u {
                    1
                } else {
                    0
                };
                p.trick = Some((k, 0.0));
                fx.play("trick");
            }
            if let Some((k, t)) = p.trick {
                let t = t + dt;
                if t >= TRICKS[k].2 {
                    p.trick = None;
                    p.combo.push(k);
                    fx.pop(p.b.cx(), p.b.y - 6.0, TRICKS[k].0, WHITE);
                } else {
                    p.trick = Some((k, t));
                }
            }
            if p.b.on_ground && !was_ground {
                if p.trick.is_some() {
                    // Réception ratée : la trottinette part en vrille.
                    p.scooter = false;
                    p.trick = None;
                    p.combo.clear();
                    p.stun = 0.6;
                    p.invuln = 1.4;
                    p.b.vx *= 0.3;
                    fx.pop(p.b.cx(), p.b.y - 6.0, "GAMELLE !", RED);
                    fx.burst(p.b.cx(), p.b.bottom(), 14, GRAY, 110.0);
                    fx.play("crash");
                } else if !p.combo.is_empty() {
                    let n = p.combo.len() as i32;
                    let pts = p.combo.iter().map(|&k| TRICKS[k].1).sum::<i32>() * n * mult;
                    *score += pts;
                    let txt = if n > 1 { format!("COMBO x{} +{}", n, pts) } else { format!("+{}", pts) };
                    fx.pop(p.b.cx(), p.b.y - 16.0, &txt, GOLD);
                    fx.burst(p.b.cx(), p.b.bottom(), 10, GOLD, 80.0);
                    fx.play("combo");
                    p.boost = 1.5;
                    p.combo.clear();
                }
            }
        } else {
            p.trick = None;
            p.combo.clear();
        }

        // Changement d'arme.
        if inp.swap {
            if let Some(o) = p.other {
                p.other = Some(p.weapon);
                p.weapon = o;
            }
        }

        // Tir dans 8 directions.
        if inp.fire && p.fire_cd <= 0.0 && !stunned {
            let (ax, ay) = p.aim;
            let (mx, my) = p.muzzle();
            match p.weapon {
                Weapon::Olive => {
                    shots.push(Shot::new(ShotKind::Olive, mx, my, ax * 300.0, ay * 300.0));
                    p.fire_cd = 0.14;
                    fx.play("shoot");
                }
                Weapon::Pastis => {
                    let a0 = ay.atan2(ax);
                    for da in [-0.2f32, 0.0, 0.2] {
                        let a = a0 + da;
                        shots.push(Shot::new(ShotKind::Pastis, mx, my, a.cos() * 290.0, a.sin() * 290.0));
                    }
                    p.fire_cd = 0.2;
                    fx.play("pastis");
                }
                Weapon::Sardine => {
                    shots.push(Shot::new(ShotKind::Sardine, mx, my, ax * 340.0, ay * 340.0));
                    p.fire_cd = 0.18;
                    fx.play("sardine");
                }
                Weapon::Petanque => {
                    shots.push(Shot::new(ShotKind::Boule, mx, my, ax * 210.0 + p.b.vx * 0.3, ay * 210.0 - 110.0));
                    p.fire_cd = 0.42;
                    fx.play("boule");
                }
                Weapon::Flamme => {
                    // Particules invisibles qui portent les dégâts ; le cône est dessiné à part.
                    let a = if p.flame > 0.0 { p.flame_ang } else { ay.atan2(ax) } + rand::gen_range(-FLAME_SPREAD, FLAME_SPREAD) * 0.8;
                    let v = FLAME_SPEED;
                    let mut s = Shot::new(ShotKind::Flamme, mx, my, a.cos() * v, a.sin() * v);
                    s.life = FLAME_RANGE / v;
                    shots.push(s);
                    p.fire_cd = 0.05;
                    p.flame_snd += 1;
                    if p.flame_snd % 3 == 0 {
                        fx.play("flamme");
                    }
                }
            }
            p.muzzle = 0.07;
            if p.weapon != Weapon::Olive && !p.locked {
                let i = p.weapon.idx();
                p.ammo[i] -= 1;
                if p.ammo[i] <= 0 {
                    p.drop_empty();
                    fx.pop(p.b.cx(), p.b.y - 6.0, "Plus de munitions !", WHITE);
                }
            }
        }

        // Cône du lance-flammes : il s'allonge à la vitesse du jet (les murs le coupent au dessin).
        let flaming = inp.fire && p.weapon == Weapon::Flamme && !stunned;
        let target = p.aim.1.atan2(p.aim.0);
        if p.flame <= 0.0 {
            p.flame_ang = target;
        } else {
            let diff = (target - p.flame_ang + PI).rem_euclid(TAU) - PI;
            p.flame_ang += diff * (dt * 14.0).min(1.0);
        }
        if flaming {
            p.flame = 1.0;
        } else {
            p.flame = (p.flame - dt * 7.0).max(0.0);
        }
        if p.flame > 0.0 {
            let (ax, ay) = (p.flame_ang.cos(), p.flame_ang.sin());
            let o = p.muzzle();
            for s in p.flame_hist.iter_mut() {
                s.4 += dt;
            }
            p.flame_hist.push_front((o.0, o.1, ax, ay, 0.0));
            let keep = FLAME_RANGE / FLAME_SPEED + 0.05;
            while p.flame_hist.back().map_or(false, |s| s.4 > keep) {
                p.flame_hist.pop_back();
            }
            if flaming {
                p.flame_len = (p.flame_len + FLAME_SPEED * dt).min(FLAME_RANGE);
            }
        } else {
            p.flame_len = 0.0;
            p.flame_hist.clear();
        }

        // Dernière position sûre et points de passage.
        if p.b.on_ground && level.solid_at(p.b.cx(), p.b.bottom() + 2.0) {
            p.safe = (p.b.x, p.b.y);
        }
        for c in checks.iter_mut() {
            if !inp.ai && !c.2 && (p.b.cx() - c.0).abs() < 12.0 && (p.b.bottom() - c.1).abs() < 40.0 {
                c.2 = true;
                p.check = (c.0 - PW / 2.0, c.1 - PH);
                fx.pop(c.0, c.1 - 40.0, "POINT DE PASSAGE", WHITE);
                fx.play("check");
            }
        }

        // Traînées des bonus.
        if p.fumette > 0.0 && rand::gen_range(0.0, 1.0) < dt * 18.0 {
            fx.puff(p.b.cx() + p.face * 4.0, p.b.y + 4.0, Color::new(0.85, 0.95, 0.85, 0.7));
        }
        if p.glouglou > 0.0 && rand::gen_range(0.0, 1.0) < dt * 25.0 {
            fx.puff(p.b.cx() + rand::gen_range(-6.0, 6.0), p.b.y + rand::gen_range(0.0, PH - 2.0), GOLD);
        }

        // Plouf dans le port.
        if !inp.ai && p.b.y > VH + 10.0 {
            fx.burst(p.b.cx(), VH - 30.0, 16, Color::from_rgba(150, 200, 255, 255), 130.0);
            fx.play("crash");
            p.b.x = p.safe.0;
            p.b.y = p.safe.1;
            p.b.vx = 0.0;
            p.b.vy = 0.0;
            p.trick = None;
            p.combo.clear();
            if !self.test && !self.invincible {
                p.hearts -= 1;
                p.invuln = 1.5;
                if p.hearts <= 0 {
                    self.kill_player();
                }
            }
        }
    }

    /// Luc la Quenelle : apparition, synchronisation avec Gopal, IA puis même simulation que Gopal.
    fn update_luc(&mut self, dt: f32) {
        if !self.cheat_luc {
            self.luc = None;
            self.luc_ko = 0.0;
            return;
        }
        self.luc_jcd -= dt;
        let beside = (self.p.b.x - self.p.face * 24.0, self.p.b.y - 12.0);
        if self.luc.is_none() {
            self.luc_ko -= dt;
            if self.luc_ko > 0.0 {
                return;
            }
            let mut l = Player::new(beside.0, beside.1);
            l.invuln = 1.5;
            self.fx.burst(l.b.cx(), l.b.cy(), 14, WHITE, 90.0);
            self.fx.pop(l.b.cx(), l.b.y - 8.0, "Luc la Quenelle !", GOLD);
            self.luc = Some(l);
        }
        let mut l = self.luc.take().unwrap();
        // Luc partage l'arme, la trottinette et les bonus de Gopal (munitions offertes).
        l.weapon = self.p.weapon;
        l.other = None;
        l.ammo = [999; 5];
        l.scooter = self.p.scooter && l.stun <= 0.0;
        l.fumette = self.p.fumette;
        l.glouglou = self.p.glouglou;
        // Tombé à l'eau ou semé : il réapparaît à côté de Gopal.
        let lx = l.b.cx();
        if l.b.y > VH + 10.0 || lx < self.cam_x - 30.0 || lx > self.cam_x + VW + 30.0 {
            l.b.x = beside.0;
            l.b.y = beside.1;
            l.b.vx = 0.0;
            l.b.vy = 0.0;
            self.fx.burst(l.b.cx(), l.b.cy(), 10, WHITE, 80.0);
        }
        let inp = self.luc_think(&l);
        std::mem::swap(&mut self.p, &mut l);
        self.update_player(dt, inp);
        std::mem::swap(&mut self.p, &mut l);
        self.luc = Some(l);
    }

    /// IA de Luc : vise l'ennemi le plus proche (ou la tête du boss), sinon suit Gopal ;
    /// saute les trous, les murs et les ennemis au contact.
    fn luc_think(&mut self, l: &Player) -> Input {
        let g = &self.p;
        let (lx, ly) = (l.b.cx(), l.b.y + 15.0);
        let bottom = l.b.bottom();
        let mut tgt: Option<(f32, f32)> = None;
        let mut best = 230.0f32;
        let mut close = false;
        for e in &self.enemies {
            if e.dead || !e.active {
                continue;
            }
            let (ex, ey) = (e.b.cx(), e.b.cy());
            if ex < self.cam_x + 4.0 || ex > self.cam_x + VW - 4.0 {
                continue;
            }
            let d = vec2(ex - lx, ey - ly).length();
            if d < best {
                best = d;
                tgt = Some((ex, ey));
            }
            let walker = !matches!(e.kind, EKind::Gabian | EKind::Livreur);
            close |= walker && (ex - lx).abs() < 30.0 && (e.b.bottom() - bottom).abs() < 20.0;
        }
        if let Some(b) = &self.boss {
            if b.state == BState::Fight {
                let (hx, hy, _) = b.head();
                tgt = Some((hx, hy));
            }
        }
        if let Some(c) = &self.camille {
            if c.state == BState::Fight {
                let (hx, hy, _) = c.head();
                tgt = Some((hx, hy));
            }
        }

        let mut inp = Input { ai: true, jump_h: true, ..Default::default() };
        let mut want = g.b.cx() - g.face * 26.0;
        if let Some((tx, ty)) = tgt {
            let (dx, dy) = (tx - lx, ty - ly);
            let s = if dx < 0.0 { -1.0 } else { 1.0 };
            let (adx, ady) = (dx.abs(), dy.abs());
            if ady < 12.0 {
                inp.aim = Some((s, 0.0));
                inp.fire = true;
                want = tx - s * 90.0;
            } else if dy < 0.0 && adx < 10.0 {
                inp.aim = Some((0.0, -1.0));
                inp.fire = true;
                want = lx;
            } else {
                inp.aim = Some((s * 0.707, if dy < 0.0 { -0.707 } else { 0.707 }));
                inp.fire = (adx - ady).abs() < 14.0;
                want = tx - s * ady;
            }
        }
        // Reste près de Gopal et dans l'écran.
        want = want.clamp(g.b.cx() - 140.0, g.b.cx() + 140.0).clamp(self.cam_x + 14.0, self.cam_x + VW - 14.0);
        let level = &self.level;
        let floor_below = |x: f32, depth: f32| {
            let mut y = bottom + 2.0;
            while y < bottom + depth {
                if level.floor_at(x, y) {
                    return true;
                }
                y += 6.0;
            }
            false
        };
        let column_ok = |x: f32| (0..(VH as i32 / 8)).any(|i| level.floor_at(x, i as f32 * 8.0 + 4.0));
        let dxm = want - lx;
        let mut dir = if dxm > 8.0 {
            1.0
        } else if dxm < -8.0 {
            -1.0
        } else {
            0.0
        };
        if !column_ok(want) && column_ok(lx) && l.b.on_ground {
            // Ne va pas se poster au-dessus du vide.
            dir = 0.0;
        }
        inp.r = dir > 0.0;
        inp.l = dir < 0.0;

        let gopal_above = tgt.is_none() && g.b.on_ground && g.b.bottom() < bottom - 20.0;
        let mut jump = false;
        if l.b.on_ground {
            jump |= dir != 0.0 && (!floor_below(lx + dir * 12.0, 44.0) || l.b.hit_wall);
            jump |= gopal_above && (g.b.cx() - lx).abs() < 70.0;
            jump |= close;
        } else if l.b.vy > 40.0 && l.air_jump {
            jump |= !floor_below(lx, 260.0) || l.b.hit_wall || gopal_above;
        }
        inp.trick = l.scooter && !l.b.on_ground && l.b.vy < -200.0;
        if jump && self.luc_jcd <= 0.0 {
            inp.jump_p = true;
            self.luc_jcd = 0.3;
        }
        inp
    }

    fn hurt_luc(&mut self) {
        if self.test || self.invincible {
            return;
        }
        let Some(l) = &mut self.luc else { return };
        if l.invuln > 0.0 || l.glouglou > 0.0 {
            return;
        }
        l.invuln = 1.5;
        l.stun = 0.25;
        l.b.vy = -170.0;
        l.b.vx = -l.face * 90.0;
        l.launched = true;
        l.hearts -= 1;
        self.fx.play("hurt");
        if l.hearts <= 0 {
            self.fx.burst(l.b.cx(), l.b.cy(), 24, WHITE, 140.0);
            self.fx.pop(l.b.cx(), l.b.y - 8.0, "Luc est K.O. !", RED);
            self.luc = None;
            self.luc_ko = 8.0;
        }
    }

    fn kill_player(&mut self) {
        self.state = State::Dead;
        self.state_t = 0.0;
        self.fx.play("die");
        self.fx.burst(self.p.b.cx(), self.p.b.cy(), 30, RED, 160.0);
    }

    fn hurt_player(&mut self) {
        if self.test || self.invincible || self.state != State::Play {
            return;
        }
        let p = &mut self.p;
        if p.invuln > 0.0 || p.glouglou > 0.0 {
            return;
        }
        p.invuln = 1.5;
        p.b.vy = -170.0;
        p.launched = true;
        if p.scooter {
            // La trottinette encaisse le coup à la place de Gopal.
            p.scooter = false;
            p.trick = None;
            p.combo.clear();
            self.fx.pop(p.b.cx(), p.b.y - 6.0, "Trottinette cassée !", WHITE);
            self.fx.burst(p.b.cx(), p.b.bottom(), 14, GRAY, 110.0);
            self.fx.play("crash");
            return;
        }
        p.hearts -= 1;
        p.stun = 0.25;
        p.b.vx = -p.face * 90.0;
        self.fx.shake = self.fx.shake.max(3.0);
        self.flash = 0.2;
        self.fx.play("hurt");
        if p.hearts <= 0 {
            self.kill_player();
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let Game { enemies, shots, level, p, cam_x, fx, .. } = self;
        let (pcx, pcy) = (p.b.cx(), p.b.cy());
        for e in enemies.iter_mut() {
            if e.dead {
                continue;
            }
            let ex = e.b.cx();
            if !e.active {
                if ex > *cam_x - 40.0 && ex < *cam_x + VW + 24.0 {
                    e.active = true;
                } else {
                    continue;
                }
            }
            if ex < *cam_x - 260.0 || ex > *cam_x + VW + 260.0 {
                continue;
            }
            e.t += dt;
            e.flash -= dt;
            e.cd -= dt;
            let dist = (pcx - ex).abs();
            let on_screen = ex > *cam_x - 8.0 && ex < *cam_x + VW + 8.0;
            match e.kind {
                EKind::Rat => {
                    e.b.vx = e.dir * 55.0;
                    e.b.vy = (e.b.vy + GRAV * dt).min(400.0);
                    level.step(&mut e.b, dt, false);
                    if e.b.hit_wall {
                        e.dir = -e.dir;
                    } else if e.b.on_ground {
                        let front = if e.dir > 0.0 { e.b.x + e.b.w + 1.0 } else { e.b.x - 1.0 };
                        if !level.floor_at(front, e.b.bottom() + 2.0) {
                            e.dir = -e.dir;
                        }
                    }
                }
                EKind::Gabian | EKind::Livreur => {
                    e.b.x += e.dir * 45.0 * dt;
                    if (e.b.cx() - e.home).abs() > 70.0 {
                        e.dir = (e.home - e.b.cx()).signum();
                    }
                    e.b.y = e.base_y + (e.t * 3.0).sin() * 6.0;
                    if e.kind == EKind::Gabian && e.cd <= 0.0 && dist < 50.0 && pcy > e.b.y {
                        shots.push(Shot::new(ShotKind::Fiente, ex, e.b.bottom(), 0.0, 40.0));
                        e.cd = 1.7;
                    }
                }
                EKind::Bouliste | EKind::Poissonniere => {
                    e.b.vx = 0.0;
                    e.b.vy = (e.b.vy + GRAV * dt).min(400.0);
                    level.step(&mut e.b, dt, false);
                    e.dir = if pcx < ex { -1.0 } else { 1.0 };
                    if e.cd <= 0.0 && on_screen {
                        let (sx, sy) = (ex + e.dir * 6.0, e.b.y + 6.0);
                        if e.kind == EKind::Bouliste && dist < 230.0 {
                            // Tir en cloche calculé pour retomber sur Gopal.
                            let t = 0.9;
                            let vx = (pcx - sx) / t;
                            let vy = ((pcy - sy) - 0.5 * 400.0 * t * t) / t;
                            shots.push(Shot::new(ShotKind::BouleFoe, sx, sy, vx, vy));
                            e.cd = 2.2;
                            fx.play("boule");
                        } else if e.kind == EKind::Poissonniere && dist < 260.0 {
                            let d = vec2(pcx - sx, pcy - sy).normalize_or_zero() * 130.0;
                            shots.push(Shot::new(ShotKind::Poisson, sx, sy, d.x, d.y));
                            e.cd = 1.9;
                        } else {
                            e.cd = 0.4;
                        }
                    }
                }
            }
        }
    }

    /// Renvoie vrai si Gopal a été touché par un projectile.
    fn update_shots(&mut self, dt: f32, wdt: f32) -> bool {
        let Game { shots, enemies, boss, camille, fx, level, p, cam_x, luc, luc_hit, .. } = self;
        let pr = p.hurt_rect();
        let lr = luc.as_ref().map(|l| l.hurt_rect());
        let mut hurt = false;
        let mut booms: Vec<(f32, f32)> = Vec::new();
        // Crottes géantes qui éclatent au sol.
        let mut splits: Vec<(f32, f32)> = Vec::new();

        // Les tirs de Gopal détruisent les boules de poils et les crottes.
        for i in 0..shots.len() {
            if shots[i].foe || shots[i].dead {
                continue;
            }
            for j in 0..shots.len() {
                if !matches!(shots[j].kind, ShotKind::Poil | ShotKind::Crotte | ShotKind::CrotteXL) || shots[j].dead {
                    continue;
                }
                let (dx, dy) = (shots[i].x - shots[j].x, shots[i].y - shots[j].y);
                let rr = shots[i].r + shots[j].r + 1.0;
                if dx * dx + dy * dy < rr * rr {
                    shots[j].dead = true;
                    let col = if shots[j].kind == ShotKind::Poil { Color::from_rgba(230, 150, 70, 255) } else { CROTTE };
                    fx.burst(shots[j].x, shots[j].y, 8, col, 70.0);
                    fx.play("hit");
                    if shots[i].kind == ShotKind::Boule {
                        booms.push((shots[i].x, shots[i].y));
                    }
                    if shots[i].kind != ShotKind::Sardine {
                        shots[i].dead = true;
                        break;
                    }
                }
            }
        }

        for s in shots.iter_mut() {
            if s.dead {
                continue;
            }
            let sdt = if s.foe { wdt } else { dt };
            s.life -= sdt;
            s.hit_cd -= sdt;
            match s.kind {
                ShotKind::Boule => s.vy += 500.0 * sdt,
                ShotKind::BouleFoe => s.vy += 400.0 * sdt,
                ShotKind::Fiente => s.vy += 300.0 * sdt,
                ShotKind::Poil => s.vy += 500.0 * sdt,
                ShotKind::Crotte | ShotKind::CrotteXL => s.vy += CROTTE_GRAV * sdt,
                ShotKind::Flamme => {
                    // La flamme ralentit à peine et s'élargit en avançant.
                    s.vy -= 30.0 * sdt;
                    s.r = 3.0 + (1.0 - s.life * s.vx.hypot(s.vy) / FLAME_RANGE).clamp(0.0, 1.0) * 8.0;
                }
                _ => {}
            }
            s.x += s.vx * sdt;
            s.y += s.vy * sdt;
            if s.kind == ShotKind::Poil && s.y > FLOOR - s.r && s.vy > 0.0 {
                s.y = FLOOR - s.r;
                s.vy = -260.0;
            }
            let off = s.x < *cam_x - 40.0 || s.x > *cam_x + VW + 40.0 || s.y < -60.0 || s.y > VH + 20.0;
            if s.life <= 0.0 || off {
                s.dead = true;
                if s.kind == ShotKind::Boule && !off {
                    booms.push((s.x, s.y));
                }
                continue;
            }
            let crotte = matches!(s.kind, ShotKind::Crotte | ShotKind::CrotteXL);
            if crotte && s.vy > 0.0 && level.solid_at(s.x, s.y + s.r * 0.6) {
                // Splatch.
                s.dead = true;
                fx.burst(s.x, s.y, if s.kind == ShotKind::CrotteXL { 22 } else { 10 }, CROTTE, 90.0);
                fx.play("splat");
                if s.kind == ShotKind::CrotteXL {
                    splits.push((s.x, s.y - 6.0));
                }
                continue;
            }
            if !matches!(s.kind, ShotKind::Sardine | ShotKind::Poil | ShotKind::Onde | ShotKind::Crotte | ShotKind::CrotteXL)
                && level.solid_at(s.x, s.y)
            {
                s.dead = true;
                if s.kind == ShotKind::Boule {
                    booms.push((s.x, s.y));
                } else {
                    fx.burst(s.x, s.y, 3, WHITE, 40.0);
                }
                continue;
            }
            let pos = vec2(s.x, s.y);
            let grow = |r: Rect, m: f32| Rect::new(r.x - m, r.y - m, r.w + 2.0 * m, r.h + 2.0 * m);
            if s.foe {
                if grow(pr, s.r - 1.0).contains(pos) {
                    hurt = true;
                    if s.kind != ShotKind::Onde {
                        s.dead = true;
                    }
                } else if lr.map_or(false, |lr| grow(lr, s.r - 1.0).contains(pos)) {
                    *luc_hit = true;
                    if s.kind != ShotKind::Onde {
                        s.dead = true;
                    }
                }
                continue;
            }
            // Tirs du joueur contre les ennemis.
            for e in enemies.iter_mut() {
                if e.dead || !e.active || !grow(e.rect(), s.r).contains(pos) {
                    continue;
                }
                if s.kind == ShotKind::Boule {
                    booms.push((s.x, s.y));
                    s.dead = true;
                } else if s.hit_cd <= 0.0 {
                    e.hp -= s.dmg;
                    e.flash = 0.1;
                    if s.kind != ShotKind::Flamme {
                        fx.play("hit");
                    }
                    if s.kind == ShotKind::Sardine {
                        s.hit_cd = 0.12;
                    } else if s.kind == ShotKind::Flamme {
                        // Traverse : chaque langue de feu ne brûle qu'une fois par passage.
                        s.hit_cd = 0.3;
                    } else {
                        s.dead = true;
                    }
                }
                break;
            }
            if s.dead {
                continue;
            }
            // ... et contre le boss (tête ou pattes).
            if let Some(b) = boss {
                if b.state == BState::Fight {
                    let (hx, hy, hr) = b.head();
                    let mut hit = pos.distance(vec2(hx, hy)) < hr + s.r;
                    hit |= b.paws.iter().any(|pw| pw.visible() && grow(pw.rect(), s.r).contains(pos));
                    if !hit && s.x > b.wall_x() + 30.0 && s.y > 70.0 {
                        // Le corps du chat encaisse sans dégâts : il faut viser la tête ou les pattes.
                        s.dead = true;
                        if s.kind == ShotKind::Boule {
                            booms.push((s.x, s.y));
                        } else {
                            fx.burst(s.x, s.y, 2, GRAY, 40.0);
                        }
                    }
                    if hit {
                        if s.kind == ShotKind::Boule {
                            booms.push((s.x, s.y));
                            s.dead = true;
                        } else if s.hit_cd <= 0.0 {
                            b.hit(s.dmg, fx);
                            fx.burst(s.x, s.y, 2, Color::from_rgba(255, 200, 120, 255), 50.0);
                            if s.kind == ShotKind::Sardine {
                                s.hit_cd = 0.12;
                            } else if s.kind == ShotKind::Flamme {
                                s.hit_cd = 0.3;
                            } else {
                                s.dead = true;
                            }
                        }
                    }
                }
            }
            if s.dead {
                continue;
            }
            // ... et contre Camille : seule la tête prend des dégâts.
            if let Some(c) = camille {
                if c.state == BState::Fight {
                    let (hx, hy, hr) = c.head();
                    if pos.distance(vec2(hx, hy)) < hr + s.r {
                        if s.kind == ShotKind::Boule {
                            booms.push((s.x, s.y));
                            s.dead = true;
                        } else if s.hit_cd <= 0.0 {
                            c.hit(s.dmg, fx);
                            fx.burst(s.x, s.y, 2, Color::from_rgba(255, 200, 220, 255), 50.0);
                            if s.kind == ShotKind::Sardine {
                                s.hit_cd = 0.12;
                            } else if s.kind == ShotKind::Flamme {
                                s.hit_cd = 0.3;
                            } else {
                                s.dead = true;
                            }
                        }
                    } else if c.body_hit(s.x, s.y) {
                        s.dead = true;
                        if s.kind == ShotKind::Boule {
                            booms.push((s.x, s.y));
                        } else {
                            fx.burst(s.x, s.y, 2, GRAY, 40.0);
                        }
                    }
                }
            }
        }

        for (x, y) in splits {
            for vx in [-150.0f32, -70.0, 70.0, 150.0] {
                shots.push(Shot::new(ShotKind::Crotte, x, y, vx, -240.0 - vx.abs() * 0.4));
            }
        }

        // Explosions des boules de pétanque.
        for (x, y) in booms {
            fx.burst(x, y, 16, Color::from_rgba(255, 160, 50, 255), 130.0);
            fx.burst(x, y, 8, WHITE, 70.0);
            fx.shake = fx.shake.max(2.0);
            fx.play("boom");
            let c = vec2(x, y);
            for e in enemies.iter_mut() {
                if !e.dead && e.active && c.distance(vec2(e.b.cx(), e.b.cy())) < 28.0 {
                    e.hp -= 4;
                    e.flash = 0.1;
                }
            }
            if let Some(c) = camille {
                let (hx, hy, hr) = c.head();
                if c.state == BState::Fight && vec2(x, y).distance(vec2(hx, hy)) < hr + 14.0 {
                    c.hit(6, fx);
                }
            }
            if let Some(b) = boss {
                let (hx, hy, hr) = b.head();
                let near_paw = b.paws.iter().any(|pw| {
                    let r = pw.rect();
                    pw.visible() && Rect::new(r.x - 14.0, r.y - 14.0, r.w + 28.0, r.h + 28.0).contains(c)
                });
                if c.distance(vec2(hx, hy)) < hr + 14.0 || near_paw {
                    b.hit(6, fx);
                }
            }
        }
        shots.retain(|s| !s.dead);
        hurt
    }

    /// Contacts Gopal / ennemis : saut sur la tête, charge bon-glouglou ou blessure.
    fn contacts(&mut self) -> bool {
        let Game { enemies, p, fx, luc, luc_hit, .. } = self;
        if let Some(l) = luc {
            *luc_hit |= Self::touch(l, enemies, fx);
        }
        Self::touch(p, enemies, fx)
    }

    fn touch(p: &mut Player, enemies: &mut [Enemy], fx: &mut Fx) -> bool {
        let pr = p.hurt_rect();
        let mut hurt = false;
        for e in enemies.iter_mut() {
            if e.dead || !e.active || e.kind == EKind::Livreur || !pr.overlaps(&e.rect()) {
                continue;
            }
            if p.glouglou > 0.0 {
                e.hp = 0;
            } else if p.scooter && !p.b.on_ground && p.b.vy > 40.0 {
                // En trottinette, retomber sur un ennemi l'écrase net (avec rebond).
                e.hp = 0;
                p.b.vy = -260.0;
                p.launched = true;
                fx.burst(e.b.cx(), e.b.cy(), 8, WHITE, 90.0);
                fx.play("stomp");
            } else if p.scooter && p.b.on_ground && p.b.vx.abs() > 50.0 {
                // ... et lui rouler dessus aussi.
                e.hp = 0;
                fx.burst(e.b.cx(), e.b.cy(), 8, WHITE, 90.0);
                fx.shake = fx.shake.max(1.5);
                fx.play("stomp");
            } else if p.b.vy > 40.0 && p.b.bottom() < e.b.y + e.b.h * 0.6 + 3.0 {
                e.hp -= 2;
                e.flash = 0.1;
                p.b.vy = -240.0;
                p.launched = true;
                fx.play("stomp");
            } else {
                hurt = true;
            }
        }
        hurt
    }

    /// Retire les ennemis vaincus : points, particules, butin.
    fn reap(&mut self) {
        let mult = self.mult();
        let Game { enemies, picks, fx, score, .. } = self;
        for e in enemies.iter_mut() {
            if e.dead || e.hp > 0 {
                continue;
            }
            e.dead = true;
            let (cx, cy) = (e.b.cx(), e.b.cy());
            fx.burst(cx, cy, 12, Color::from_rgba(255, 230, 180, 255), 100.0);
            fx.play("kill");
            let pts = match e.kind {
                EKind::Rat => 100,
                EKind::Gabian => 150,
                EKind::Livreur => 50,
                _ => 300,
            } * mult;
            *score += pts;
            fx.pop(cx, e.b.y - 4.0, &format!("+{}", pts), WHITE);
            if let Some(c) = e.cargo {
                picks.push(Pickup { kind: c, x: cx, y: cy, vy: -60.0, fall: true, dead: false });
            } else if rand::gen_range(0, 100) < 20 {
                picks.push(Pickup { kind: PickKind::Olive, x: cx, y: cy, vy: -90.0, fall: true, dead: false });
            }
        }
        enemies.retain(|e| !e.dead);
    }

    fn update_picks(&mut self, dt: f32) {
        let Game { picks, p, fx, level, score, olives, luc, .. } = self;
        let pr = Rect::new(p.b.x - 4.0, p.b.y, p.b.w + 8.0, p.b.h);
        // Luc ramasse aussi : tout profite à Gopal.
        let lr = luc.as_ref().map(|l| Rect::new(l.b.x - 4.0, l.b.y, l.b.w + 8.0, l.b.h));
        let (cx, top) = (p.b.cx(), p.b.y - 8.0);
        for k in picks.iter_mut() {
            if k.fall {
                k.vy += 500.0 * dt;
                k.y += k.vy * dt;
                if k.vy > 0.0 && level.floor_at(k.x, k.y + 7.0) {
                    k.fall = false;
                    k.y = ((k.y + 7.0) / TILE).floor() * TILE - 9.0;
                }
                if k.y > VH + 30.0 {
                    k.dead = true;
                }
            }
            let at = vec2(k.x, k.y);
            if !pr.contains(at) && !lr.map_or(false, |r| r.contains(at)) {
                continue;
            }
            k.dead = true;
            match k.kind {
                PickKind::Olive => {
                    *olives += 1;
                    *score += 10;
                    fx.play("olive");
                    if *olives % 50 == 0 {
                        p.lives += 1;
                        fx.pop(cx, top, "VIE EN PLUS !", GREEN);
                        fx.play("pick");
                    }
                }
                PickKind::Joint => {
                    p.fumette = FUMETTE;
                    fx.pop(cx, top, "BONUS FUMETTE !", GREEN);
                    fx.play("fumette");
                }
                PickKind::Bouteille => {
                    p.glouglou = GLOUGLOU;
                    fx.pop(cx, top, "BONUS BON-GLOUGLOU !", GOLD);
                    fx.play("glou");
                }
                PickKind::PanBagnat => {
                    if p.hearts < 5 {
                        p.hearts += 1;
                        fx.pop(cx, top, "Pan bagnat : +1 cœur", WHITE);
                    } else {
                        *score += 500;
                        fx.pop(cx, top, "+500", WHITE);
                    }
                    fx.play("pick");
                }
                PickKind::Arme(w) => {
                    let txt = if p.take_weapon(w) { w.name() } else { "Armes verrouillées" };
                    fx.pop(cx, top, txt, WHITE);
                    fx.play("pick");
                }
                PickKind::Trott => {
                    p.scooter = true;
                    fx.pop(cx, top, "TROTTINETTE ! (V en l'air = figure)", WHITE);
                    fx.play("pick");
                }
            }
        }
        picks.retain(|k| !k.dead);
    }

    /// Renvoie vrai si Gopal a pris un coup de patte.
    fn update_boss(&mut self, wdt: f32) -> bool {
        if self.stage == 2 {
            return self.update_camille(wdt);
        }
        if self.boss.is_none() {
            if self.p.b.cx() > ARENA_X + 56.0 {
                self.boss = Some(Boss::new(ARENA_X));
                self.p.check = (ARENA_X + 40.0, FLOOR - PH);
                self.banner = ("ACAB LE DESTRUCTEUR".to_string(), 3.0);
                self.fx.sfx.music(Some(1));
                self.fx.play("miaou");
            }
            return false;
        }
        let mut hurt = false;
        let Game { boss, p, shots, fx, enemies, luc, luc_hit, .. } = self;
        let b = boss.as_mut().unwrap();
        b.update(wdt, p.b.cx(), p.b.cy(), shots, fx);
        if b.state == BState::Fight {
            let pr = p.hurt_rect();
            let mut stomp = false;
            for paw in b.paws.iter_mut() {
                let r = paw.rect();
                if paw.visible() && paw.dangerous() && luc.as_ref().map_or(false, |l| l.hurt_rect().overlaps(&r)) {
                    *luc_hit = true;
                }
                if !paw.visible() || !pr.overlaps(&r) {
                    continue;
                }
                if paw.dangerous() {
                    hurt = true;
                } else if paw.resting() && p.b.vy > 40.0 && p.b.bottom() < r.y + 14.0 {
                    paw.flee();
                    stomp = true;
                }
            }
            if stomp {
                b.hit(10, fx);
                p.b.vy = -320.0;
                p.launched = true;
                fx.pop(p.b.cx(), p.b.y - 8.0, "PAF ! -10", GOLD);
                fx.burst(p.b.cx(), p.b.bottom(), 10, WHITE, 90.0);
                fx.play("stomp");
            }
            // Ravitaillement par gabian pendant le combat.
            b.drop_t -= wdt;
            if b.drop_t <= 0.0 {
                b.drop_t = 12.0;
                Self::courier(enemies);
            }
        }
        if b.state == BState::Dead {
            // Niveau 1 terminé : bilan, puis Marseille 2099.
            self.score += 5000 + self.p.lives * 1000 + self.p.hearts * 200;
            self.state = State::StageClear;
            self.state_t = 0.0;
            self.shots.clear();
            self.fx.sfx.music(None);
            self.fx.play("win");
        }
        hurt
    }

    /// Livreur qui apporte une arme ou un pan bagnat pendant un combat de boss.
    fn courier(enemies: &mut Vec<Enemy>) {
        let cargo = match rand::gen_range(0, 5) {
            0 => PickKind::Arme(Weapon::Pastis),
            1 => PickKind::Arme(Weapon::Sardine),
            2 => PickKind::Arme(Weapon::Petanque),
            3 => PickKind::Arme(Weapon::Flamme),
            _ => PickKind::PanBagnat,
        };
        let mut e = Enemy::new(EKind::Livreur, ARENA_X + rand::gen_range(60.0, 250.0), 60.0);
        e.cargo = Some(cargo);
        e.active = true;
        enemies.push(e);
    }

    /// Combat contre Camille (niveau 2).
    fn update_camille(&mut self, wdt: f32) -> bool {
        if self.camille.is_none() {
            if self.p.b.cx() > ARENA_X + 56.0 {
                self.camille = Some(Camille::new(ARENA_X));
                self.p.check = (ARENA_X + 40.0, FLOOR - PH);
                self.banner = ("CAMILLE LA GÉANTE".to_string(), 3.0);
                self.fx.sfx.music(Some(3));
                self.fx.play("teleport");
            }
            return false;
        }
        let Game { camille, p, shots, fx, enemies, .. } = self;
        let c = camille.as_mut().unwrap();
        c.update(wdt, p.b.cx(), p.b.cy(), shots, fx);
        if c.state == BState::Fight {
            c.drop_t -= wdt;
            if c.drop_t <= 0.0 {
                c.drop_t = 11.0;
                Self::courier(enemies);
            }
        }
        if c.state == BState::Dead {
            let bonus = 8000 + self.p.lives * 1000 + self.p.hearts * 200;
            self.score += bonus;
            self.state = State::Victory;
            self.state_t = 0.0;
            self.shots.clear();
            self.fx.sfx.music(None);
            self.fx.play("win");
            self.save_record();
        }
        false
    }

    /// Mode test : force une attaque de Camille (réinitialise son déroulé).
    fn test_camille(&mut self, f: impl FnOnce(&mut Camille)) {
        if let Some(c) = &mut self.camille {
            f(c);
            c.act_t = 0.0;
            c.done = false;
        }
    }

    /// Scénario du mode test (captures d'écran automatiques).
    pub fn test_script(&mut self, f: u32) -> Option<&'static str> {
        self.p.hearts = self.p.hearts.max(4);
        let tp = |g: &mut Game, col: f32| {
            g.p.b.x = col * TILE;
            g.p.b.y = FLOOR - 120.0;
            g.cam_x = (g.p.b.x - 200.0).clamp(0.0, ARENA_X);
        };
        match f {
            10 => return Some("01-titre"),
            12 => self.start(),
            60 => self.test_prone = true,
            71 => self.test_prone = false,
            70 => return Some("02-debut"),
            72 => {
                tp(self, 44.0);
                self.p.fumette = 8.0;
                self.p.take_weapon(Weapon::Pastis);
            }
            100 | 112 | 124 => {
                // Salve de bouteilles de pastis : elles doivent traverser tout l'écran.
                let (x, y) = (self.p.b.cx() + 10.0, self.p.b.y + 11.0);
                for da in [-0.2f32, 0.0, 0.2] {
                    self.shots.push(Shot::new(ShotKind::Pastis, x, y, da.cos() * 290.0, da.sin() * 290.0));
                }
            }
            130 => return Some("03-fumette"),
            132 => {
                tp(self, 83.0);
                self.p.fumette = 0.0;
                self.p.scooter = true;
                self.p.glouglou = 8.0;
            }
            175 => {
                self.p.b.vy = -400.0;
                self.p.launched = true;
            }
            180 => self.p.trick = Some((2, 0.0)),
            192 => return Some("04-trottinette"),
            194 => {
                tp(self, 139.0);
                self.p.glouglou = 0.0;
                self.p.scooter = false;
                self.cheat_luc = true;
            }
            196 => {
                self.p.take_weapon(Weapon::Flamme);
                self.test_fire = Some((1.0, 0.0));
            }
            // Visée relevée en plein tir : le jet doit se courber, pas pivoter d'un bloc.
            250 => self.test_fire = Some((0.7071, -0.7071)),
            258 => return Some("05-flammes"),
            259 => self.test_fire = None,
            260 => return Some("05-ennemis"),
            262 => tp(self, 310.0),
            420 => return Some("06-boss-intro"),
            640 => return Some("07-boss"),
            760 => return Some("08-boss"),
            900 => return Some("09-boss"),
            901 => {
                self.cheat_from = self.state;
                self.state = State::Cheats;
                self.cheat_sel = 3;
                self.cheat_w1 = Some(Weapon::Flamme);
                self.cheat_w2 = Some(Weapon::Sardine);
                self.cheat_lock = true;
            }
            905 => return Some("10-cheats"),
            // Fin du niveau 1 puis Marseille 2099.
            906 => {
                self.state = State::StageClear;
                self.state_t = 2.0;
            }
            908 => return Some("11-fin-niveau1"),
            910 => self.next_stage(),
            960 => return Some("12-niveau2"),
            962 => tp(self, 96.0),
            1000 => return Some("13-neon"),
            1002 => tp(self, 160.0),
            1040 => return Some("14-robots"),
            1042 => {
                self.p.b.x = ARENA_X + 70.0;
                self.p.b.y = FLOOR - PH;
            }
            1100 => return Some("15-camille-arrivee"),
            1245 => self.test_camille(|c| c.act = crate::camille::Act::Throw(1)),
            1276 => return Some("16-camille-lancer"),
            1300 => return Some("17-crotte"),
            1302 => self.test_camille(|c| {
                c.hp = 90;
                c.act = crate::camille::Act::Big;
            }),
            1340 => return Some("18-grosse-crotte"),
            1380 => self.test_camille(|c| c.act = crate::camille::Act::Rain),
            1480 => return Some("19-pluie"),
            1482 => {
                let Game { camille, fx, .. } = self;
                if let Some(c) = camille {
                    c.hit(1000, fx);
                }
            }
            1520 => return Some("20-camille-ko"),
            1700 => return Some("21-victoire"),
            1702 => return Some("FIN"),
            _ => {}
        }
        None
    }
}
