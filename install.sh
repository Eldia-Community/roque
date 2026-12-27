#!/bin/sh
# Installe Roque pour l'utilisateur courant, sans sudo. Depuis les sources,
# le script compile d'abord. Depuis l'archive précompilée, il prend ./roque.
# ./install.sh              installe ou met à jour
# ./install.sh --uninstall  désinstalle (aussi --retirer ; la connexion à chess.com reste dans ~/.local/share/roque)
set -eu
cd "$(dirname "$0")"

bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
donnees="${XDG_DATA_HOME:-$HOME/.local/share}"
lanceur="$donnees/applications/io.github.atheon006.Roque.desktop"
icone="$donnees/icons/hicolor/scalable/apps/io.github.atheon006.Roque.svg"
fiche="$donnees/metainfo/io.github.atheon006.Roque.metainfo.xml"

case "${1:-}" in
  --uninstall|--retirer)
    rm -f "$bin/roque" "$lanceur" "$icone" "$fiche"
    echo "Roque was uninstalled. Your Chess.com login stays in $donnees/roque."
    exit 0
    ;;
esac

if [ -f Cargo.toml ]; then
  cargo build --release
  binaire=target/release/roque
else
  binaire=./roque
fi
install -Dm755 "$binaire" "$bin/roque"
install -Dm644 assets/roque.svg "$icone"
install -Dm644 assets/io.github.atheon006.Roque.metainfo.xml "$fiche"
mkdir -p "$(dirname "$lanceur")"
sed "s|^Exec=roque|Exec=$bin/roque|" assets/io.github.atheon006.Roque.desktop > "$lanceur"
update-desktop-database "$donnees/applications" 2>/dev/null || true
gtk-update-icon-cache -q -t "$donnees/icons/hicolor" 2>/dev/null || true
echo "Roque is installed: search for \"roque\" or \"chess\" in your app launcher, or run $bin/roque."
