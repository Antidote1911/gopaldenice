//! Niveaux : grille de tuiles, collisions et placement des entités.
//! Niveau 1 : du Vieux-Port jusqu'à l'antre d'Acab. Niveau 2 : Marseille 2099 jusqu'à Camille.

pub const TILE: f32 = 16.0;
pub const ROWS: usize = 17;
pub const COLS: usize = 330;
/// Première colonne de l'arène du boss (30 colonnes = un écran).
pub const ARENA_COL: usize = 300;
pub const BASE_H: usize = 4;
/// Hauteur (y) du sol de base.
pub const FLOOR: f32 = (ROWS - BASE_H) as f32 * TILE;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weapon {
    Olive,
    Pastis,
    Sardine,
    Petanque,
    Flamme,
}

impl Weapon {
    pub const ALL: [Weapon; 5] = [Weapon::Olive, Weapon::Pastis, Weapon::Sardine, Weapon::Petanque, Weapon::Flamme];
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        match self {
            Weapon::Olive => "Lance-olives",
            Weapon::Pastis => "Fusil à pastis",
            Weapon::Sardine => "Sardines perforantes",
            Weapon::Petanque => "Boules explosives",
            Weapon::Flamme => "Lance-flammes",
        }
    }
    /// Munitions gagnées par ramassage.
    pub fn pack(self) -> i32 {
        match self {
            Weapon::Olive => 0,
            Weapon::Pastis => 50,
            Weapon::Sardine => 40,
            Weapon::Petanque => 14,
            Weapon::Flamme => 160,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PickKind {
    Olive,
    Fumette,
    Bouteille,
    PanBagnat,
    Arme(Weapon),
    Trott,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SpawnKind {
    Rat,
    Gabian,
    Bouliste,
    Poissonniere,
    Livreur(PickKind),
    Pick(PickKind),
    Tremplin,
    Checkpoint,
}

#[derive(Clone, Copy)]
pub struct Spawn {
    pub kind: SpawnKind,
    /// Centre horizontal.
    pub x: f32,
    /// Pieds pour les entités au sol, centre pour les volants et les bonus.
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tile {
    Empty,
    Solid,
    Top,
    /// Plateforme traversable par le dessous (auvent).
    Plat,
}

#[derive(Clone, Copy, Default)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub vx: f32,
    pub vy: f32,
    pub on_ground: bool,
    pub hit_wall: bool,
}

impl Body {
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

pub struct Level {
    /// 1 = Vieux-Port, 2 = Marseille 2099.
    pub stage: u8,
    pub tiles: Vec<Tile>,
    pub spawns: Vec<Spawn>,
    /// (type, x, y sol) : 0 = palmier, 1 = lampadaire (niveau 1) ; 2 = borne néon, 3 = antenne holo (niveau 2).
    pub decos: Vec<(u8, f32, f32)>,
    pub signs: Vec<(f32, f32, &'static str)>,
}

fn cx(c: usize) -> f32 {
    c as f32 * TILE + TILE / 2.0
}

/// Description d'un niveau : tout est en colonnes / lignes de tuiles.
struct Data {
    /// Zones surélevées (début, fin, hauteur en tuiles).
    raised: &'static [(usize, usize, usize)],
    /// Trous (début, fin).
    gaps: &'static [(usize, usize)],
    /// Plateformes traversables (colonne, ligne, longueur).
    plats: &'static [(usize, usize, usize)],
    /// Entités posées au sol.
    ground: &'static [(SpawnKind, usize)],
    /// Ennemis perchés sur une plateforme (colonne, ligne).
    perched: &'static [(SpawnKind, usize, usize)],
    /// Volants (gabians ou drones).
    flyers: &'static [usize],
    /// Livreurs d'armes.
    couriers: &'static [(usize, Weapon)],
    /// Bonus au sol.
    picks_ground: &'static [(PickKind, usize)],
    /// Bonus sur plateforme (colonne, ligne).
    picks_plat: &'static [(PickKind, usize, usize)],
    /// Rangées d'olives (colonne de départ, nombre, hauteur au-dessus du sol).
    olive_rows: &'static [(usize, usize, f32)],
    /// Arcs d'olives au-dessus des trous et des tremplins (colonne, nombre, sommet).
    olive_arcs: &'static [(usize, usize, f32)],
    signs: &'static [(usize, &'static str)],
}

use PickKind as P;
use SpawnKind::*;
use Weapon as W;

const VIEUX_PORT: Data = Data {
    raised: &[(34, 42, 6), (64, 72, 6), (72, 80, 8), (100, 110, 6), (135, 146, 6), (146, 152, 7), (175, 186, 6), (215, 226, 6), (255, 262, 6)],
    gaps: &[(22, 25), (50, 53), (88, 92), (120, 124), (156, 159), (200, 204), (240, 243), (268, 271)],
    plats: &[
        (28, 10, 4), (44, 10, 4), (46, 7, 3), (57, 10, 4), (84, 10, 3), (112, 10, 4), (116, 7, 4), (121, 13, 2), (128, 10, 4),
        (160, 10, 5), (165, 7, 4), (190, 10, 4), (200, 11, 4), (230, 10, 4), (234, 7, 4), (246, 10, 4), (275, 10, 4), (280, 7, 4),
        (285, 10, 4),
    ],
    ground: &[
        (Rat, 30), (Bouliste, 38), (Rat, 56), (Rat, 60), (Checkpoint, 66), (Bouliste, 76), (Tremplin, 86), (Rat, 95), (Rat, 97),
        (Tremplin, 98), (Rat, 126), (Rat, 130), (Rat, 132), (Checkpoint, 134), (Bouliste, 140), (Poissonniere, 149), (Rat, 168),
        (Rat, 170), (Rat, 173), (Bouliste, 180), (Tremplin, 196), (Rat, 208), (Rat, 211), (Poissonniere, 220), (Bouliste, 224),
        (Rat, 247), (Rat, 251), (Bouliste, 258), (Rat, 274), (Rat, 277), (Checkpoint, 288),
    ],
    perched: &[(Poissonniere, 59, 10), (Poissonniere, 118, 7), (Poissonniere, 162, 10), (Poissonniere, 248, 10), (Poissonniere, 282, 7)],
    flyers: &[46, 70, 104, 143, 183, 228, 236, 264],
    couriers: &[(27, W::Pastis), (108, W::Sardine), (154, W::Petanque), (182, W::Flamme), (212, W::Sardine), (250, W::Pastis), (293, W::Petanque)],
    picks_ground: &[(P::Bouteille, 62), (P::Trott, 82), (P::Trott, 188), (P::PanBagnat, 232), (P::PanBagnat, 291), (P::Bouteille, 296)],
    picks_plat: &[(P::Fumette, 47, 7), (P::Fumette, 113, 10), (P::PanBagnat, 122, 13), (P::Bouteille, 166, 7), (P::Fumette, 235, 7), (P::PanBagnat, 286, 10)],
    olive_rows: &[
        (8, 5, 10.0), (28, 4, 58.0), (35, 6, 10.0), (44, 4, 58.0), (66, 5, 10.0), (73, 6, 10.0), (101, 8, 10.0), (128, 4, 58.0),
        (136, 8, 10.0), (160, 5, 58.0), (176, 8, 10.0), (190, 4, 58.0), (216, 8, 10.0), (230, 4, 58.0), (256, 5, 10.0), (275, 4, 58.0),
    ],
    olive_arcs: &[(22, 3, 60.0), (87, 6, 110.0), (98, 4, 110.0), (197, 7, 105.0), (240, 3, 60.0)],
    signs: &[(3, "VIEUX-PORT"), (102, "LA CANEBIÈRE"), (206, "LE PANIER"), (296, "CHAT MÉCHANT")],
};

/// Niveau 2 : Marseille en 2099. Plus de vide, plus de plateformes flottantes.
const MARSEILLE_2099: Data = Data {
    raised: &[
        (30, 38, 6), (52, 60, 7), (60, 66, 9), (90, 100, 6), (118, 124, 7), (124, 130, 9), (130, 136, 7), (160, 172, 6), (195, 205, 7),
        (205, 210, 9), (232, 242, 6), (262, 270, 7), (278, 284, 6),
    ],
    gaps: &[(20, 23), (44, 48), (76, 86), (110, 114), (145, 149), (180, 183), (215, 219), (250, 254), (288, 291)],
    plats: &[
        // Plots flottants au ras du vide.
        (45, 13, 2), (78, 13, 2), (82, 12, 2), (216, 13, 2),
        // Passerelles holographiques.
        (26, 10, 4), (40, 9, 3), (48, 7, 4), (68, 10, 4), (72, 7, 3), (86, 10, 3), (104, 9, 4), (108, 6, 3), (140, 10, 4),
        (150, 8, 4), (176, 10, 4), (186, 8, 3), (212, 10, 3), (222, 7, 4), (246, 10, 3), (256, 8, 4), (272, 10, 4), (285, 7, 4),
        (292, 10, 4),
    ],
    ground: &[
        (Rat, 28), (Bouliste, 34), (Rat, 40), (Rat, 42), (Checkpoint, 50), (Bouliste, 56), (Tremplin, 74), (Rat, 92), (Rat, 95),
        (Bouliste, 98), (Checkpoint, 116), (Rat, 120), (Poissonniere, 127), (Rat, 138), (Rat, 141), (Tremplin, 143), (Checkpoint, 152),
        (Bouliste, 165), (Rat, 168), (Rat, 186), (Rat, 190), (Bouliste, 200), (Poissonniere, 207), (Tremplin, 213), (Rat, 225),
        (Rat, 228), (Bouliste, 238), (Rat, 245), (Checkpoint, 258), (Rat, 266), (Rat, 274), (Rat, 276), (Bouliste, 281),
        (Checkpoint, 294),
    ],
    perched: &[(Poissonniere, 70, 10), (Poissonniere, 151, 8), (Poissonniere, 224, 7), (Poissonniere, 258, 8), (Poissonniere, 286, 7)],
    flyers: &[36, 62, 96, 128, 170, 205, 240, 270],
    couriers: &[(25, W::Pastis), (100, W::Flamme), (147, W::Sardine), (192, W::Petanque), (230, W::Flamme), (268, W::Sardine), (293, W::Pastis)],
    picks_ground: &[(P::Trott, 41), (P::PanBagnat, 121), (P::Trott, 170), (P::PanBagnat, 240), (P::Bouteille, 275), (P::PanBagnat, 297)],
    picks_plat: &[(P::Fumette, 49, 7), (P::PanBagnat, 109, 6), (P::Bouteille, 151, 8), (P::Fumette, 223, 7), (P::PanBagnat, 286, 7)],
    olive_rows: &[
        (6, 6, 10.0), (26, 4, 58.0), (31, 6, 10.0), (53, 6, 10.0), (61, 4, 10.0), (86, 3, 58.0), (91, 8, 10.0), (104, 4, 74.0),
        (119, 10, 10.0), (140, 4, 58.0), (161, 10, 10.0), (176, 4, 58.0), (196, 8, 10.0), (233, 8, 10.0), (263, 6, 10.0),
        (272, 4, 58.0), (279, 4, 10.0),
    ],
    olive_arcs: &[(20, 3, 60.0), (44, 4, 70.0), (76, 10, 125.0), (110, 4, 70.0), (145, 4, 70.0), (180, 3, 60.0), (250, 4, 70.0), (288, 3, 60.0)],
    signs: &[(3, "MARSEILLE 2099"), (87, "HYPERLOOP"), (154, "QUARTIER NÉON"), (296, "DANGER : CAMILLE")],
};

impl Level {
    pub fn build(stage: u8) -> Level {
        let d = if stage == 2 { &MARSEILLE_2099 } else { &VIEUX_PORT };
        let mut h = vec![BASE_H; COLS];
        for &(a, b, hh) in d.raised {
            for c in a..b {
                h[c] = hh;
            }
        }
        for &(a, b) in d.gaps {
            for c in a..b {
                h[c] = 0;
            }
        }
        let mut tiles = vec![Tile::Empty; ROWS * COLS];
        for c in 0..COLS {
            for r in (ROWS - h[c])..ROWS {
                tiles[r * COLS + c] = if r == ROWS - h[c] { Tile::Top } else { Tile::Solid };
            }
        }
        for &(c, r, n) in d.plats {
            for i in 0..n {
                tiles[r * COLS + c + i] = Tile::Plat;
            }
        }

        let gnd = |c: usize| (ROWS - h[c]) as f32 * TILE;
        let mut spawns = Vec::new();
        for &(k, c) in d.ground {
            spawns.push(Spawn { kind: k, x: cx(c), y: gnd(c) });
        }
        for &(k, c, r) in d.perched {
            spawns.push(Spawn { kind: k, x: cx(c), y: r as f32 * TILE });
        }
        for &c in d.flyers {
            spawns.push(Spawn { kind: Gabian, x: cx(c), y: gnd(c).min(FLOOR) - 62.0 });
        }
        for &(c, w) in d.couriers {
            spawns.push(Spawn { kind: Livreur(P::Arme(w)), x: cx(c), y: FLOOR - 105.0 });
        }
        for &(k, c) in d.picks_ground {
            spawns.push(Spawn { kind: Pick(k), x: cx(c), y: gnd(c) - 9.0 });
        }
        for &(k, c, r) in d.picks_plat {
            spawns.push(Spawn { kind: Pick(k), x: cx(c), y: r as f32 * TILE - 9.0 });
        }
        for &(c0, n, up) in d.olive_rows {
            for i in 0..n {
                let c = c0 + i;
                spawns.push(Spawn { kind: Pick(P::Olive), x: cx(c), y: gnd(c).min(FLOOR) - up });
            }
        }
        for &(c0, n, top) in d.olive_arcs {
            for i in 0..n {
                let k = i as f32 / (n - 1).max(1) as f32;
                let arc = 1.0 - (2.0 * k - 1.0).powi(2);
                spawns.push(Spawn { kind: Pick(P::Olive), x: cx(c0 + i), y: FLOOR - 30.0 - (top - 30.0) * arc });
            }
        }

        // Décor sur les sols plats : palmiers et lampadaires, ou bornes néon et antennes.
        let mut decos = Vec::new();
        let mut n = 0u8;
        let first = if stage == 2 { 2 } else { 0 };
        for c in (4..ARENA_COL - 3).step_by(9) {
            if h[c] > 0 && h[c - 1] == h[c] && h[c + 1] == h[c] {
                decos.push((first + n % 2, cx(c), gnd(c)));
                n += 1;
            }
        }
        let signs = d.signs.iter().map(|&(c, t)| (cx(c), gnd(c), t)).collect();
        Level { stage, tiles, spawns, decos, signs }
    }

    pub fn get(&self, c: i32, r: i32) -> Tile {
        if c < 0 || c >= COLS as i32 {
            return Tile::Solid;
        }
        if r < 0 || r >= ROWS as i32 {
            return Tile::Empty;
        }
        self.tiles[r as usize * COLS + c as usize]
    }

    pub fn at(&self, x: f32, y: f32) -> Tile {
        self.get((x / TILE).floor() as i32, (y / TILE).floor() as i32)
    }

    /// Mur ou sol plein (les auvents ne comptent pas).
    pub fn solid_at(&self, x: f32, y: f32) -> bool {
        matches!(self.at(x, y), Tile::Solid | Tile::Top)
    }

    /// N'importe quoi sur lequel on peut se tenir.
    pub fn floor_at(&self, x: f32, y: f32) -> bool {
        self.at(x, y) != Tile::Empty
    }

    fn solid(&self, c: i32, r: i32) -> bool {
        matches!(self.get(c, r), Tile::Solid | Tile::Top)
    }

    /// Déplace un corps et résout les collisions avec la grille.
    pub fn step(&self, b: &mut Body, dt: f32, drop: bool) {
        b.hit_wall = false;
        b.x += b.vx * dt;
        let r0 = (b.y / TILE).floor() as i32;
        let r1 = ((b.y + b.h - 0.01) / TILE).floor() as i32;
        if b.vx > 0.0 {
            let c = ((b.x + b.w - 0.01) / TILE).floor() as i32;
            if (r0..=r1).any(|r| self.solid(c, r)) {
                b.x = c as f32 * TILE - b.w;
                b.vx = 0.0;
                b.hit_wall = true;
            }
        } else if b.vx < 0.0 {
            let c = (b.x / TILE).floor() as i32;
            if (r0..=r1).any(|r| self.solid(c, r)) {
                b.x = (c + 1) as f32 * TILE;
                b.vx = 0.0;
                b.hit_wall = true;
            }
        }

        let old_bottom = b.y + b.h;
        b.y += b.vy * dt;
        b.on_ground = false;
        let c0 = (b.x / TILE).floor() as i32;
        let c1 = ((b.x + b.w - 0.01) / TILE).floor() as i32;
        if b.vy >= 0.0 {
            let ra = ((old_bottom - 0.01) / TILE).floor() as i32;
            let rb = ((b.y + b.h - 0.01) / TILE).floor() as i32;
            'rows: for r in ra..=rb {
                for c in c0..=c1 {
                    let hit = match self.get(c, r) {
                        Tile::Solid | Tile::Top => true,
                        Tile::Plat => !drop && old_bottom <= r as f32 * TILE + 0.01,
                        Tile::Empty => false,
                    };
                    if hit {
                        b.y = r as f32 * TILE - b.h;
                        b.vy = 0.0;
                        b.on_ground = true;
                        break 'rows;
                    }
                }
            }
        } else {
            let r = (b.y / TILE).floor() as i32;
            if (c0..=c1).any(|c| self.solid(c, r)) {
                b.y = (r + 1) as f32 * TILE;
                b.vy = 0.0;
            }
        }
    }
}
