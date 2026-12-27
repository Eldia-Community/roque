<p align="center">
  <img src="assets/roque.svg" width="96" alt="Roque icon">
</p>

<h1 align="center">Roque</h1>

<p align="center">
  <b>A native, lightweight Chess.com client for Linux</b><br>
  Rust + your system's WebKitGTK. No Electron, no bundled Chromium.<br>
  Discord Rich Presence built in.
</p>

<p align="center">
  <a href="https://github.com/atheon006/roque/actions/workflows/compilation.yml"><img src="https://github.com/atheon006/roque/actions/workflows/compilation.yml/badge.svg" alt="Build"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/roque.webp" alt="Roque showing Chess.com's Play Bots page" width="900">
</p>

## Why Roque?

- **The real Chess.com in its own window.** Live and daily games, puzzles, lessons, analysis, bots. It's the official site, so nothing is missing.
- **Light.** A 1.4 MB binary that uses the WebKitGTK already on your system, instead of the ~150 MB browser an Electron app ships with.
- **Fast.** Ads and trackers are blocked inside WebKit before the request is even made. On the news page, loading drops from 11.6 s to 7 s with two thirds fewer third-party requests. With a warm cache, the first paint takes 0.4 s.
- **Discord Rich Presence that says what you're doing.** For example, `Blitz · 3 min — vs Hikaru (3427)`, with the game timer and a *Watch the game* button for your friends. See [below](#discord-rich-presence).
- **Feels like an app:**
  - you stay logged in between launches;
  - Chess.com notifications (challenge received, your turn…) show up as desktop notifications;
  - a single instance: launching Roque again just brings the window back;
  - real keyboard shortcuts;
  - links to other sites open in your usual browser.
- **Made for tiling WMs too.** No title bar under Hyprland, Sway, niri or i3. The window class is `io.github.atheon006.Roque`.

## Discord Rich Presence

Roque talks to Discord's local RPC socket directly. There's no extra daemon and nothing to set up. It uses the **Chess.com application that Discord already knows**, so your profile shows **Playing Chess.com** with the official icon. Discord treats it like any other game, including your recent activity.

What your friends see:

| On Chess.com | Your Discord status |
|---|---|
| Live game | **Blitz · 3 min**<br>vs Hikaru (3427), the opponent's avatar, a *Watch the game* button |
| Game over | **Rapid · 10 min**<br>Game over vs Hikaru (3427), a *Review the game* button |
| Daily game | **Daily game**<br>vs your opponent |
| Bots | **Playing a bot**<br>Grook (300) |
| Puzzles | **Solving puzzles**<br>Rating 1800 |
| Puzzle Rush, Puzzle Battle | **Puzzle Rush**, **Puzzle Battle** |
| Lessons, drills, variants | **Taking a lesson**, **Training**, **Playing a variant**, with the page title |
| Watching someone else's game | **Watching a game**<br>White (rating) – Black (rating) |
| Analysis, tournaments, news | **Analyzing a game**, **In a tournament**, **Reading chess news** |

The timer starts again with each new game or activity, not with every page you visit. The status follows your session language (English, or French when `LANG` is French).

**Works with:**
- **Discord**: deb, rpm, tarball, Flatpak or Snap;
- **Vesktop**: regular or Flatpak. Keep its *Rich Presence* option on.

The Flatpak build of Roque already has access to all of these sockets.

**Privacy.** The page script only reads what the page already shows: the mode (game, puzzles, lesson…), usernames, ratings and the time control. **It never reads the board or your moves.** The status only goes to your local Discord app, never anywhere else. You can turn off the opponent's name and the game button, or the whole status.

### Settings window

Press <kbd>Ctrl</kbd>+<kbd>,</kbd> or right-click → **Roque settings…**. Every switch applies at once, and the window shows **what Discord actually answered**.

<p align="center">
  <img src="docs/settings.webp" alt="Roque settings window: Discord status, opponent, Watch game button, ad blocker" width="420">
</p>

**Nothing shows up on your profile?**
1. Look at the status line in the settings window. Roque tells you whether Discord isn't running, whether it's connected, or whether Discord refused the status, and why.
2. In Discord, open *Settings → Activity Privacy* and turn on *Share my activity*.
3. Every reply from Discord is written to `~/.local/state/roque/roque.log`, or `~/.var/app/io.github.atheon006.Roque/.local/state/roque/roque.log` with the Flatpak. Attach that file when you open an issue.

## Install

Roque needs **WebKitGTK 4.1**, which every major distro ships, and **GStreamer** plugins for Chess.com's sounds. The packages below pull them in.

| Distro | How |
|---|---|
| Debian 12+, Ubuntu 22.04+, Mint, Pop!_OS | Download the `.deb` from [Releases](https://github.com/atheon006/roque/releases), then:<br>`sudo apt install ./roque_*_amd64.deb` |
| Fedora, openSUSE | Download the `.rpm` from [Releases](https://github.com/atheon006/roque/releases), then:<br>`sudo dnf install ./roque-*.x86_64.rpm`<br>or `sudo zypper install ./roque-*.x86_64.rpm` |
| Arch, CachyOS, Manjaro | `cd packaging/aur && makepkg -si` (an AUR package is coming) |
| Any distro (Flatpak) | Download the `.flatpak` from [Releases](https://github.com/atheon006/roque/releases), then:<br>`flatpak install --user roque-*-x86_64.flatpak` |
| Any distro (no root) | Extract the `roque-*-x86_64-linux.tar.gz` archive, then run `./install.sh`. It installs to `~/.local` |

Then search for **roque** or **chess** in your app launcher. Run `./install.sh --uninstall` to remove a `~/.local` install.

### Build from source

```sh
# Arch, CachyOS, Manjaro
sudo pacman -S --needed rust webkit2gtk-4.1 gst-plugins-good gst-plugins-bad gst-libav
# Debian, Ubuntu
sudo apt install cargo libwebkit2gtk-4.1-dev libgtk-3-dev gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
# Fedora
sudo dnf install cargo webkit2gtk4.1-devel gtk3-devel gstreamer1-plugins-good gstreamer1-plugins-bad-free

git clone https://github.com/atheon006/roque && cd roque
./install.sh   # builds in release mode, then installs to ~/.local
```

## Keyboard shortcuts

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Settings |
| <kbd>F11</kbd> | Fullscreen |
| <kbd>Ctrl</kbd>+<kbd>+</kbd> / <kbd>Ctrl</kbd>+<kbd>−</kbd> / <kbd>Ctrl</kbd>+<kbd>0</kbd> | Zoom in / out / reset (remembered) |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd>, mouse side buttons, touchpad swipe | Back / forward |
| <kbd>F5</kbd> / <kbd>Ctrl</kbd>+<kbd>R</kbd> | Reload |

You can also open a specific page: `roque https://www.chess.com/puzzles`.

## Configuration

The settings window writes `~/.config/roque/config.toml`. You can also edit the file by hand:

```toml
discord = true              # Discord status
montrer_adversaire = true   # opponent's name, rating and avatar in the status
bouton_partie = true        # "Watch the game" button under the status
bloquer_pubs = true         # block ads and trackers (faster pages)
accueil = "https://www.chess.com/home"   # first page
# decorations = true        # force the title bar (hidden by default on tiling WMs)
# discord_app_id = "…"      # use your own Discord application (changes the "Playing …" name)
```

## Why not a 100% native UI?

Chess.com has no public API for playing. The official API only reads profiles and finished games. Re-implementing live play would mean copying the site's private protocol, which its terms of service forbid and which could get your account banned.

So Roque shows the official site in a native window, and adds what a browser tab can't: the Discord status, desktop integration, the ad blocker and the shortcuts.

## Development

```sh
cargo run -- https://www.chess.com/game/live/190924044110
```

The development build is called `io.github.atheon006.Roque.Devel`, so it runs next to the installed app. Two variables help when Chess.com changes its pages:
- `ROQUE_DEBUG=1` prints what the script understands of each page;
- `ROQUE_CONSOLE=/path/to/fifo` (development build only) runs each line of JavaScript written to the fifo inside the page and prints the result.

Where things live:
- page reading: [`src/roque.js`](src/roque.js);
- status text: [`src/presence.rs`](src/presence.rs);
- Discord IPC: [`src/discord.rs`](src/discord.rs);
- settings window: [`src/reglages.rs`](src/reglages.rs).

The code and its comments are in French. Issues and pull requests are welcome in English or French.

## License

[MIT](LICENSE).

Roque is an independent project, not affiliated with or endorsed by Chess.com. Chess.com is a trademark of Chess.com, LLC.
