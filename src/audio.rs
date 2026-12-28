//! Musiques du jeu et des cinématiques, bruitages et thèmes des boss synthétisés au lancement.

use crate::game::Hero;
use macroquad::audio::{load_sound_from_bytes, play_sound, stop_sound, PlaySoundParams, Sound};
use std::collections::HashMap;
use std::f32::consts::TAU;

const SR: f32 = 44100.0;

#[derive(Clone, Copy)]
enum W {
    Sq,
    Tri,
    Saw,
    Sin,
    Noise,
}

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 8388608.0 - 1.0
    }
}

struct Syn {
    buf: Vec<f32>,
    rng: Rng,
}

impl Syn {
    fn new() -> Syn {
        Syn { buf: Vec::new(), rng: Rng(12345) }
    }

    /// Ajoute une note (glissando f0 -> f1) à l'instant t0.
    fn note(&mut self, t0: f32, w: W, f0: f32, f1: f32, dur: f32, vol: f32) {
        let s0 = (t0 * SR) as usize;
        let n = (dur * SR) as usize;
        if self.buf.len() < s0 + n {
            self.buf.resize(s0 + n, 0.0);
        }
        let mut ph = 0.0f32;
        for i in 0..n {
            let k = i as f32 / n as f32;
            ph += (f0 + (f1 - f0) * k) / SR;
            let p = ph.fract();
            let v = match w {
                W::Sq => {
                    if p < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                W::Tri => 4.0 * (p - 0.5).abs() - 1.0,
                W::Saw => 2.0 * p - 1.0,
                W::Sin => (p * TAU).sin(),
                W::Noise => self.rng.f(),
            };
            let env = (1.0 - k).powf(1.5) * (i as f32 / 150.0).min(1.0);
            self.buf[s0 + i] += v * env * vol;
        }
    }

    /// Suite de notes enchaînées.
    fn seq(&mut self, w: W, freqs: &[f32], dur: f32, vol: f32) {
        for (i, &f) in freqs.iter().enumerate() {
            self.note(i as f32 * dur * 0.9, w, f, f, dur * 1.3, vol);
        }
    }

    fn wav(&self) -> Vec<u8> {
        let n = self.buf.len() as u32;
        let mut out = Vec::with_capacity(44 + n as usize * 2);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + n * 2).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&(SR as u32).to_le_bytes());
        out.extend_from_slice(&(SR as u32 * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(n * 2).to_le_bytes());
        for &s in &self.buf {
            out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
        }
        out
    }
}

fn midi(m: i32) -> f32 {
    440.0 * 2f32.powf((m - 69) as f32 / 12.0)
}

/// Boucle musicale : mélodie (croches), basses par mesure, batterie.
fn song(bpm: f32, melody: &[i32], roots: &[i32], lead: W) -> Syn {
    let e = 30.0 / bpm; // durée d'une croche
    let mut s = Syn::new();
    let total = melody.len() as f32 * e;
    s.buf.resize((total * SR) as usize, 0.0);
    for (i, &m) in melody.iter().enumerate() {
        let t = i as f32 * e;
        if m > 0 {
            s.note(t, lead, midi(m), midi(m), e * 1.6, 0.16);
            s.note(t, W::Tri, midi(m - 12), midi(m - 12), e * 1.2, 0.08);
        }
        let root = roots[(i / 8) % roots.len()];
        let step = [0, 0, 12, 0, 0, 12, 0, 7][i % 8];
        s.note(t, W::Tri, midi(root + step), midi(root + step), e * 0.9, 0.3);
        s.note(t, W::Noise, 0.0, 0.0, 0.03, 0.05);
        if i % 4 == 0 {
            s.note(t, W::Sin, 130.0, 40.0, 0.12, 0.5);
        }
        if i % 8 == 4 {
            s.note(t, W::Noise, 0.0, 0.0, 0.1, 0.16);
        }
    }
    s.buf.truncate((total * SR) as usize);
    s
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Music {
    Menu,
    Level,
    Acab,
    Camille,
    Intro(Hero),
}

impl Music {
    fn volume(self, muted: bool) -> f32 {
        if muted { return 0.0; }
        match self {
            Self::Menu => 0.48,
            Self::Level => 0.37,
            Self::Intro(_) => 0.55,
            Self::Acab | Self::Camille => 0.30,
        }
    }
}

#[derive(Default)]
pub struct Sfx {
    sounds: HashMap<&'static str, Sound>,
    musics: HashMap<Music, Sound>,
    current: Option<Music>,
    muted: bool,
    /// Mode test : aucun son.
    pub silent: bool,
}

impl Sfx {
    pub async fn load(silent: bool) -> Sfx {
        let mut out = Sfx { silent, ..Default::default() };
        if silent {
            return out;
        }
        for (track, bytes) in [
            (Music::Menu, include_bytes!("../assets/musique/accueil.ogg").as_slice()),
            (Music::Level, include_bytes!("../assets/musique/jeu.ogg").as_slice()),
            (Music::Intro(Hero::Luc), include_bytes!("../assets/intro/luc.ogg").as_slice()),
            (Music::Intro(Hero::Gopal), include_bytes!("../assets/intro/gopal.ogg").as_slice()),
            (Music::Intro(Hero::Sony), include_bytes!("../assets/intro/sony.ogg").as_slice()),
        ] {
            if let Ok(sound) = load_sound_from_bytes(bytes).await {
                out.musics.insert(track, sound);
            }
        }
        let mut defs: Vec<(&'static str, Syn)> = Vec::new();
        let mut def = |name: &'static str, f: &dyn Fn(&mut Syn)| {
            let mut s = Syn::new();
            f(&mut s);
            defs.push((name, s));
        };
        def("jump", &|s| s.note(0.0, W::Sq, 300.0, 620.0, 0.12, 0.2));
        def("shoot", &|s| s.note(0.0, W::Sq, 950.0, 320.0, 0.06, 0.12));
        def("pastis", &|s| {
            s.note(0.0, W::Noise, 0.0, 0.0, 0.05, 0.15);
            s.note(0.0, W::Saw, 700.0, 200.0, 0.08, 0.12);
        });
        def("sardine", &|s| s.note(0.0, W::Saw, 1200.0, 1900.0, 0.1, 0.12));
        def("flamme", &|s| {
            s.note(0.0, W::Noise, 0.0, 0.0, 0.18, 0.12);
            s.note(0.0, W::Saw, 90.0, 60.0, 0.18, 0.06);
        });
        def("boule", &|s| s.note(0.0, W::Tri, 220.0, 110.0, 0.14, 0.3));
        def("boom", &|s| {
            s.note(0.0, W::Noise, 0.0, 0.0, 0.35, 0.45);
            s.note(0.0, W::Sin, 120.0, 40.0, 0.35, 0.5);
        });
        def("hit", &|s| {
            s.note(0.0, W::Noise, 0.0, 0.0, 0.04, 0.15);
            s.note(0.0, W::Sq, 220.0, 110.0, 0.05, 0.12);
        });
        def("kill", &|s| {
            s.note(0.0, W::Sq, 520.0, 90.0, 0.16, 0.2);
            s.note(0.0, W::Noise, 0.0, 0.0, 0.1, 0.15);
        });
        def("stomp", &|s| {
            s.note(0.0, W::Tri, 320.0, 140.0, 0.1, 0.4);
            s.note(0.0, W::Noise, 0.0, 0.0, 0.05, 0.12);
        });
        def("hurt", &|s| s.note(0.0, W::Saw, 420.0, 70.0, 0.3, 0.3));
        def("olive", &|s| {
            s.note(0.0, W::Sq, 988.0, 988.0, 0.05, 0.12);
            s.note(0.05, W::Sq, 1319.0, 1319.0, 0.1, 0.12);
        });
        def("pick", &|s| s.seq(W::Sq, &[523.0, 659.0, 784.0, 1047.0], 0.07, 0.16));
        def("fumette", &|s| {
            s.note(0.0, W::Sin, 200.0, 620.0, 0.6, 0.3);
            s.note(0.1, W::Tri, 300.0, 930.0, 0.6, 0.2);
        });
        def("glou", &|s| s.seq(W::Sin, &[300.0, 420.0, 350.0, 520.0, 450.0, 680.0], 0.07, 0.35));
        def("trick", &|s| s.note(0.0, W::Sq, 660.0, 1320.0, 0.1, 0.15));
        def("combo", &|s| s.seq(W::Sq, &[659.0, 784.0, 988.0, 1319.0, 1568.0], 0.06, 0.16));
        def("crash", &|s| {
            s.note(0.0, W::Noise, 0.0, 0.0, 0.3, 0.3);
            s.note(0.0, W::Saw, 300.0, 60.0, 0.3, 0.2);
        });
        def("tramp", &|s| s.note(0.0, W::Sin, 200.0, 950.0, 0.22, 0.3));
        def("slam", &|s| {
            s.note(0.0, W::Noise, 0.0, 0.0, 0.4, 0.5);
            s.note(0.0, W::Sin, 90.0, 30.0, 0.5, 0.7);
        });
        def("miaou", &|s| {
            s.note(0.0, W::Saw, 480.0, 900.0, 0.25, 0.25);
            s.note(0.22, W::Saw, 900.0, 330.0, 0.55, 0.25);
            s.note(0.0, W::Sin, 240.0, 450.0, 0.25, 0.2);
            s.note(0.22, W::Sin, 450.0, 165.0, 0.55, 0.2);
        });
        def("lance", &|s| {
            s.note(0.0, W::Noise, 0.0, 0.0, 0.18, 0.12);
            s.note(0.0, W::Sin, 300.0, 700.0, 0.18, 0.15);
        });
        def("splat", &|s| {
            s.note(0.0, W::Noise, 0.0, 0.0, 0.12, 0.3);
            s.note(0.0, W::Sin, 180.0, 60.0, 0.15, 0.4);
            s.note(0.05, W::Sq, 120.0, 70.0, 0.08, 0.08);
        });
        def("teleport", &|s| {
            s.note(0.0, W::Saw, 120.0, 1600.0, 1.2, 0.12);
            s.note(0.0, W::Sin, 240.0, 2400.0, 1.2, 0.15);
            s.note(1.0, W::Noise, 0.0, 0.0, 0.3, 0.2);
        });
        def("camille", &|s| {
            // « Noooon ! » qui descend dans les graves en rétrécissant.
            s.note(0.0, W::Saw, 660.0, 880.0, 0.3, 0.18);
            s.note(0.28, W::Saw, 880.0, 160.0, 1.4, 0.2);
            s.note(0.0, W::Sin, 330.0, 440.0, 0.3, 0.2);
            s.note(0.28, W::Sin, 440.0, 80.0, 1.4, 0.2);
        });
        def("check", &|s| s.seq(W::Sq, &[784.0, 1047.0], 0.1, 0.16));
        def("die", &|s| s.seq(W::Sq, &[600.0, 500.0, 400.0, 300.0, 200.0, 120.0], 0.11, 0.2));
        def("win", &|s| s.seq(W::Sq, &[523.0, 659.0, 784.0, 1047.0, 784.0, 1047.0, 1319.0, 1568.0], 0.13, 0.2));
        for (name, s) in &defs {
            if let Ok(snd) = load_sound_from_bytes(&s.wav()).await {
                out.sounds.insert(name, snd);
            }
        }

        #[rustfmt::skip]
        let boss: [i32; 64] = [
            76, 0, 76, 79, 0, 76, 75, 76,   72, 0, 72, 76, 0, 72, 71, 72,
            74, 0, 74, 78, 0, 74, 73, 74,   71, 75, 78, 83, 0, 82, 83, 0,
            83, 0, 79, 76, 0, 79, 83, 0,    84, 0, 79, 76, 0, 79, 84, 0,
            86, 0, 81, 78, 0, 81, 86, 0,    87, 0, 83, 78, 75, 78, 83, 87,
        ];
        #[rustfmt::skip]
        let camille: [i32; 64] = [
            81, 0, 81, 84, 0, 81, 80, 81,     77, 0, 77, 81, 0, 77, 76, 77,
            79, 0, 79, 82, 0, 79, 77, 79,     76, 80, 83, 88, 0, 87, 88, 0,
            86, 0, 81, 77, 0, 81, 86, 0,      84, 0, 79, 76, 0, 79, 84, 0,
            82, 0, 77, 74, 0, 77, 82, 0,      81, 0, 76, 73, 76, 81, 85, 88,
        ];
        for (track, theme) in [
            (Music::Acab, song(172.0, &boss, &[40, 36, 38, 35], W::Saw)),
            (Music::Camille, song(176.0, &camille, &[41, 41, 43, 40], W::Sq)),
        ] {
            if let Ok(sound) = load_sound_from_bytes(&theme.wav()).await {
                out.musics.insert(track, sound);
            }
        }
        out
    }

    pub fn play(&self, name: &str) {
        if self.silent || self.muted {
            return;
        }
        if let Some(s) = self.sounds.get(name) {
            play_sound(s, PlaySoundParams { looped: false, volume: 0.55 });
        }
    }

    /// Une seule piste à la fois, y compris si on passe une cinématique.
    pub fn music(&mut self, next: Option<Music>) {
        if next == self.current {
            return;
        }
        if let Some(sound) = self.current.and_then(|m| self.musics.get(&m)) {
            stop_sound(sound);
        }
        self.current = next;
        if let Some(track) = next {
            if let Some(sound) = self.musics.get(&track) {
                let looped = !matches!(track, Music::Intro(_));
                play_sound(sound, PlaySoundParams { looped, volume: track.volume(self.muted) });
            }
        }
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        // La lecture continue à volume nul pour conserver la synchronisation.
        if let Some(track) = self.current {
            if let Some(sound) = self.musics.get(&track) {
                macroquad::audio::set_sound_volume(sound, track.volume(self.muted));
            }
        }
    }

    #[cfg(test)]
    pub fn current_music(&self) -> Option<Music> {
        self.current
    }
}
