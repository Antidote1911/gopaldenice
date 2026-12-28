#!/usr/bin/env bash
# Depuis la racine du dépôt, après cargo build --release --locked.
set -euo pipefail

bin=target/release/gopal-de-nice
version=$("$bin" --version)
version=${version##* }
dist=target/dist
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app="$work/Gopal.AppDir"
mkdir -p "$dist"
install -Dm755 "$bin" "$app/usr/bin/gopal-de-nice"
install -Dm644 assets/LICENSE-Liberation.txt "$app/usr/share/licenses/gopaldenice/LICENSE-Liberation.txt"
install -Dm644 packaging/gopaldenice.desktop "$app/usr/share/applications/gopaldenice.desktop"
install -Dm644 packaging/gopaldenice.svg "$app/usr/share/icons/hicolor/scalable/apps/gopaldenice.svg"
ln -s usr/bin/gopal-de-nice "$app/AppRun"
ln -s usr/share/applications/gopaldenice.desktop "$app/gopaldenice.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/gopaldenice.svg "$app/gopaldenice.svg"
ln -s gopaldenice.svg "$app/.DirIcon"

tool="$work/appimagetool"
curl -fsSL --retry 3 https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage -o "$tool"
echo "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0  $tool" | sha256sum --check
chmod +x "$tool"
# Réutiliser le runtime x86_64 de l’outil vérifié pour figer aussi sa version.
head -c "$("$tool" --appimage-offset)" "$tool" > "$work/runtime"
out="$dist/gopal-de-nice-$version-linux-x86_64.AppImage"
ARCH=x86_64 VERSION="$version" "$tool" --appimage-extract-and-run \
    --runtime-file "$work/runtime" "$app" "$out"
test "$("$out" --appimage-extract-and-run --version)" = "Gopal de Nice $version"
