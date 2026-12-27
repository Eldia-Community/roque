# Roque

**Chess.com en appli native pour Linux** : rapide, sans Chromium, avec ta partie en cours dans le statut Discord.

- Le vrai chess.com, dans sa propre fenêtre : parties en direct ou à la journée, problèmes, leçons, analyse…
- Écrite en Rust, avec le moteur WebKitGTK du système au lieu d'un Chromium embarqué : un binaire de 1,4 Mo.
- **Rapide** : pubs et traqueurs bloqués par WebKit avant même la requête (sur la page d'actus, chargement en 7 s au lieu de 11,6 s, deux tiers de requêtes tierces en moins), premier affichage en 0,4 s une fois le cache rempli.
- **Statut Discord** : « Blitz · 3 min — contre Hikaru (3427) », avec le chrono de la partie et un bouton « Regarder la partie » pour tes amis. Discord la reconnaît comme un jeu, sous le nom de la fiche « Chess.com ».
- La connexion à chess.com reste ouverte d'une fois sur l'autre.
- Les notifications de chess.com (défi reçu, à toi de jouer…) arrivent en bulles sur le bureau.
- Raccourcis d'une vraie appli : plein écran (F11), zoom (Ctrl + / Ctrl − / Ctrl 0, gardé pour la fois suivante), recharger (F5), précédent et suivant (Alt ← / Alt →, boutons de la souris, gestes du pavé tactile).
- Les liens vers d'autres sites s'ouvrent dans ton navigateur habituel.
- Pensée pour Hyprland : pas de barre de titre dans les gestionnaires en mosaïque (Hyprland, Sway, niri, i3), classe de fenêtre `io.github.atheon006.Roque`. Relancer l'appli ramène simplement la fenêtre déjà ouverte.

## Installer

Il faut Rust, WebKitGTK 4.1 et GStreamer (pour les sons de chess.com). WebKitGTK 4.1 existe sur toutes les grandes distributions :

```sh
# Arch, CachyOS, Manjaro
sudo pacman -S --needed rust webkit2gtk-4.1 gst-plugins-good gst-plugins-bad gst-libav
# Debian 12+, Ubuntu 22.04+, Linux Mint, Pop!_OS
sudo apt install cargo libwebkit2gtk-4.1-dev libgtk-3-dev gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
# Fedora
sudo dnf install cargo webkit2gtk4.1-devel gtk3-devel gstreamer1-plugins-good gstreamer1-plugins-bad-free
```

Puis, dans ce dossier :

```sh
./install.sh
```

L’appli apparaît sous le nom « Roque · Chess.com » dans le lanceur d’applications : tape « roque » ou « chess ». Pour la retirer : `./install.sh --retirer`.

## Statut Discord

Par défaut, Roque se sert de la fiche « Chess.com » que Discord connaît déjà (celle de l'appli officielle « Chess: Play & Learn ») : il n'y a rien à créer.

- **Discord** (paquet, Flatpak ou Snap) : ça marche tout seul.
- **Vesktop** : activer « Rich Presence (arRPC) » dans ses réglages.

Roque ne lit que ce que la page affiche déjà : le mode (partie, problèmes, leçon…), les pseudos, les classements et la cadence. **Jamais l'échiquier ni les coups.**

## Réglages

Tout est facultatif, dans `~/.config/roque/config.toml` :

```toml
# Statut Discord (true par défaut)
discord = true
# Nom et classement de l'adversaire dans le statut
montrer_adversaire = true
# Bouton « Regarder la partie » sous le statut
bouton_partie = true
# Une autre appli Discord, pour changer le nom affiché
# discord_app_id = "…"
# Barre de titre (cachée par défaut dans les gestionnaires en mosaïque)
# decorations = true
# Première page ouverte
accueil = "https://www.chess.com/home"
# Pubs et traqueurs bloqués (true par défaut) : les pages se chargent plus vite
bloquer_pubs = true
```

On peut aussi ouvrir une page précise : `roque https://www.chess.com/puzzles`.

## Pourquoi pas une interface 100 % native ?

Chess.com n'a pas d'API publique pour jouer : l'API officielle ne sert qu'à lire des profils et des parties terminées. Refaire le jeu en direct voudrait dire copier le protocole privé du site, ce que ses conditions d'utilisation interdisent et qui ferait risquer un bannissement. Roque affiche donc le site officiel dans une fenêtre native, et ajoute autour ce qu'un navigateur ne fait pas.

## Développement

```sh
cargo run -- https://www.chess.com/game/live/190924044110
```

La version de développement s'appelle `io.github.atheon006.Roque.Devel` : elle tourne à côté de l'appli installée. Deux variables aident quand chess.com change sa page :

- `ROQUE_DEBUG=1` affiche ce que le script comprend de chaque page ;
- `ROQUE_CONSOLE=/chemin/vers/un/fifo` (version de développement seulement) exécute dans la page chaque ligne de JavaScript écrite dans le fifo et affiche le résultat.

La lecture de la page est dans [`src/roque.js`](src/roque.js), le statut dans [`src/presence.rs`](src/presence.rs), et le dialogue avec Discord dans [`src/discord.rs`](src/discord.rs).

## Licence

MIT. Roque n'est pas affiliée à Chess.com.
