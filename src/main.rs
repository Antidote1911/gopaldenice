//! Gopal de Nice — Panique à Marseille.
//! Jeu d'action/plateforme : on court, on saute, on tire, on fait du freestyle en trottinette.

mod audio;
mod boss;
mod camille;
mod game;
mod gfx;
mod level;
mod pad;

use game::{Game, VH, VW};
use macroquad::prelude::*;

/// Finesse du rendu interne : pixels de texture par unité de jeu (480x270).
/// 6 = image lissée par suréchantillonnage ; 2 ou 1 avec `SMOOTH = false` = look pixel rétro.
const PIX: u32 = 6;
const SMOOTH: bool = true;

// Affichage final de la texture sans tenir compte de son canal alpha : sinon les
// zones dessinées en transparence (ombres, halos, nuages) ressortent assombries.
const VERT: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
varying lowp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
}";
const FRAG: &str = "#version 100
precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
void main() {
    gl_FragColor = vec4(texture2D(Texture, uv).rgb, 1.0);
}";

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("Gopal de Nice {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // Les captures automatiques gardent une fenêtre de taille fixe.
    let test_dir = std::env::var("GOPAL_TEST").ok();
    let fullscreen = test_dir.is_none();
    let config = Conf {
        window_title: "Gopal de Nice — Panique à Marseille".to_string(),
        window_width: 1440,
        window_height: 810,
        fullscreen,
        ..Default::default()
    };
    macroquad::Window::from_config(config, run(test_dir, fullscreen));
}

async fn run(test_dir: Option<String>, mut fullscreen: bool) {
    // Mode test : GOPAL_TEST=<dossier> joue un scénario, enregistre des captures et quitte.
    let test = test_dir.is_some();
    rand::srand(if test { 7 } else { macroquad::miniquad::date::now() as u64 });

    let art = gfx::Art::load();
    let font = load_ttf_font_from_bytes(include_bytes!("../assets/font.ttf")).expect("police");
    let titre = Texture2D::from_file_with_format(include_bytes!("../assets/titre.png"), Some(ImageFormat::Png));
    titre.set_filter(FilterMode::Linear);
    let rt = render_target(VW as u32 * PIX, VH as u32 * PIX);
    rt.texture.set_filter(if SMOOTH { FilterMode::Linear } else { FilterMode::Nearest });

    let opaque = load_material(ShaderSource::Glsl { vertex: VERT, fragment: FRAG }, MaterialParams::default()).expect("shader");

    clear_background(BLACK);
    draw_text("Chargement...", 40.0, 60.0, 40.0, WHITE);
    next_frame().await;

    let sfx = audio::Sfx::load(test).await;
    let mut game = Game::new(sfx, test);
    game.invincible = std::env::args().any(|a| a == "--invincible");
    if std::env::args().any(|a| a == "--boss") {
        game.start_at_boss(1);
    }
    if std::env::args().any(|a| a == "--boss2") {
        game.start_at_boss(2);
    }
    show_mouse(false);
    let mut frame = 0u32;

    loop {
        frame += 1;
        let dt = if test {
            1.0 / 60.0
        } else if game.state == game::State::Intro {
            // Le temps de la cinématique suit la musique même sur une machine lente.
            get_frame_time()
        } else {
            get_frame_time().min(1.0 / 30.0)
        };
        let shot = if test { game.test_script(frame) } else { None };
        if is_key_pressed(KeyCode::F) || is_key_pressed(KeyCode::F11) {
            fullscreen = !fullscreen;
            set_fullscreen(fullscreen);
        }
        pad::update();
        game.update(dt);
        gfx::draw_scene(&art, &game, &rt);

        // Mise à l'échelle vers la fenêtre, avec les effets des bonus.
        set_default_camera();
        clear_background(BLACK);
        let s = (screen_width() / VW).min(screen_height() / VH);
        let (ox, oy) = ((screen_width() - VW * s) / 2.0, (screen_height() - VH * s) / 2.0);
        let (tw, th) = (rt.texture.width(), rt.texture.height());
        let playing = game.state == game::State::Play;
        gl_use_material(&opaque);
        if game.p.fumette > 0.0 && playing {
            // Fumette : l'image ondule par bandes.
            let amt = game.p.fumette.min(1.0) * 3.0 * s;
            let n = 54;
            let (sh, dh) = (th / n as f32, VH * s / n as f32);
            for i in 0..n {
                let off = (game.time * 3.0 + i as f32 * 0.3).sin() * amt;
                draw_texture_ex(
                    &rt.texture,
                    ox + off - amt,
                    oy + i as f32 * dh,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(VW * s + 2.0 * amt, dh + 1.0)),
                        source: Some(Rect::new(0.0, th - (i + 1) as f32 * sh, tw, sh)),
                        flip_y: true,
                        ..Default::default()
                    },
                );
            }
        } else {
            draw_texture_ex(&rt.texture, ox, oy, WHITE, DrawTextureParams { dest_size: Some(vec2(VW * s, VH * s)), flip_y: true, ..Default::default() });
        }
        gl_use_default_material();
        if game.p.fumette > 0.0 && playing {
            draw_rectangle(ox, oy, VW * s, VH * s, Color::new(0.3, 1.0, 0.3, 0.10 * game.p.fumette.min(1.0)));
        } else if game.p.glouglou > 0.0 && playing {
            draw_rectangle(ox, oy, VW * s, VH * s, Color::new(1.0, 0.8, 0.1, 0.08 * game.p.glouglou.min(1.0)));
        }
        if game.on_title() {
            gfx::draw_title(&art, &titre, game.time, ox, oy, s);
        }
        gfx::draw_texts(&game, &gfx::Txt { font: &font, ox, oy, s });
        // Bandes noires si la fenêtre n'est pas en 16:9.
        draw_rectangle(0.0, 0.0, ox, screen_height(), BLACK);
        draw_rectangle(ox + VW * s, 0.0, ox + 1.0, screen_height(), BLACK);
        draw_rectangle(0.0, 0.0, screen_width(), oy, BLACK);
        draw_rectangle(0.0, oy + VH * s, screen_width(), oy + 1.0, BLACK);

        if let (Some(name), Some(dir)) = (shot, &test_dir) {
            if name == "FIN" {
                break;
            }
            get_screen_data().export_png(&format!("{}/{}.png", dir, name));
        }
        if game.quit {
            break;
        }
        next_frame().await;
    }
}
