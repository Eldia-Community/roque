#!/bin/sh
# Compile Roque et l'installe pour l'utilisateur courant, sans sudo.
# ./install.sh          installe ou met à jour
# ./install.sh --retirer désinstalle (la connexion à chess.com reste dans ~/.local/share/roque)
set -eu
cd "$(dirname "$0")"

bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
donnees="${XDG_DATA_HOME:-$HOME/.local/share}"
lanceur="$donnees/applications/io.github.atheon006.Roque.desktop"
icone="$donnees/icons/hicolor/scalable/apps/io.github.atheon006.Roque.svg"
fiche="$donnees/metainfo/io.github.atheon006.Roque.metainfo.xml"

if [ "${1:-}" = "--retirer" ]; then
  rm -f "$bin/roque" "$lanceur" "$icone" "$fiche"
  echo "Roque est désinstallé."
  exit 0
fi

cargo build --release
install -Dm755 target/release/roque "$bin/roque"
install -Dm644 assets/roque.svg "$icone"
install -Dm644 assets/io.github.atheon006.Roque.metainfo.xml "$fiche"
mkdir -p "$(dirname "$lanceur")"
sed "s|^Exec=roque|Exec=$bin/roque|" assets/io.github.atheon006.Roque.desktop > "$lanceur"
update-desktop-database "$donnees/applications" 2>/dev/null || true
gtk-update-icon-cache -q -t "$donnees/icons/hicolor" 2>/dev/null || true
echo "Roque est installé : cherchez « roque » ou « chess » dans vos applications, ou lancez $bin/roque."
