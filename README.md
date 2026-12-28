# Gopal de Nice — Panique à Marseille

Gopal voulait juste rentrer à Nice. Il a pris une trottinette, un lance-olives et, à un moment, la sortie pour Marseille 2099. Le GPS refuse de témoigner.

![Gopal traverse le Vieux-Port en trottinette avec un lance-flammes](docs/vieux-port.png)

## Jouer

[Télécharger la dernière version](https://github.com/Antidote1911/gopaldenice/releases/latest) pour PC 64 bits.

- **Windows** — Décompresse le ZIP et lance `gopal-de-nice.exe`.
- **Linux** — Rends l’AppImage exécutable avec `chmod +x gopal-de-nice-*.AppImage`, puis ouvre-la.
- **Packarch** — Installe le jeu avec `sudo pacman -Syu gopaldenice`.

Appuie sur **Entrée**, choisis ton personnage avec **← →** et valide avec **Entrée**. Gopal saute très haut, Luc tire 50 % plus vite et Sony vole sur un balai. Nolanouille travaille encore son entrée.

Le jeu démarre en plein écran. **F** ou **F11** permet de passer en mode fenêtre et de revenir en plein écran.

Les **flèches** servent à courir et à viser. **Espace** pour sauter, **X** pour tirer, **B** pour changer d’arme et **V** pour les figures en trottinette. Avec Sony, maintiens **Espace** et ajuste l’altitude avec **↑ ↓**. **P** met en pause et **M** coupe le son. La manette fonctionne aussi.

## Compiler et publier

Avec Rust stable, lance `cargo run --release --locked`. Sous Ubuntu, installe d’abord `build-essential pkg-config libasound2-dev libudev-dev`.

Pour sortir une version, mets à jour `Cargo.toml` et `Cargo.lock`, puis pousse le tag correspondant, par exemple `v0.2.0`. GitHub Actions teste les deux plateformes et publie le ZIP Windows, l’AppImage Linux et leurs empreintes SHA-256.

Police intégrée [Liberation Sans Bold](assets/LICENSE-Liberation.txt).
