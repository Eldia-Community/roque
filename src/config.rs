//! Réglages : `~/.config/roque/config.toml`, aussi modifiables dans l'appli (Ctrl+,).

use serde::{Deserialize, Serialize};
use std::{env, fs, path::PathBuf};

/// La fiche « Chess.com » que Discord connaît déjà (appli officielle « Chess: Play & Learn »).
const APP_DISCORD: &str = "1440130993343168602";

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    /// Montrer la partie en cours dans le statut Discord.
    pub discord: bool,
    /// Une autre appli Discord, pour changer le nom affiché.
    pub discord_app_id: String,
    /// Nom et classement de l'adversaire dans le statut.
    pub montrer_adversaire: bool,
    /// Bouton « Regarder la partie » sous le statut.
    pub bouton_partie: bool,
    /// Barre de titre ; par défaut, cachée sous Hyprland, Sway, niri et i3.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decorations: Option<bool>,
    /// Première page ouverte.
    pub accueil: String,
    /// Bloquer les pubs et les traqueurs : les pages se chargent plus vite.
    pub bloquer_pubs: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            discord: true,
            discord_app_id: APP_DISCORD.to_owned(),
            montrer_adversaire: true,
            bouton_partie: true,
            decorations: None,
            accueil: "https://www.chess.com/home".to_owned(),
            bloquer_pubs: true,
        }
    }
}

pub fn charger() -> Config {
    let chemin = fichier_config();
    let Ok(texte) = fs::read_to_string(&chemin) else { return Config::default() };
    toml::from_str(&texte).unwrap_or_else(|e| {
        eprintln!("roque : {} ignoré : {e}", chemin.display());
        Config::default()
    })
}

/// Après un changement dans la fenêtre de réglages.
pub fn enregistrer(config: &Config) {
    let chemin = fichier_config();
    let Ok(texte) = toml::to_string(config) else { return };
    if let Some(parent) = chemin.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(chemin, format!("# Réglages de Roque, aussi dans l'appli : Ctrl+, ou clic droit\n{texte}"));
}

fn fichier_config() -> PathBuf {
    dossier("XDG_CONFIG_HOME", ".config").join("config.toml")
}

/// Le journal de la dernière session (voir `journal.rs`).
pub fn journal() -> PathBuf {
    dossier("XDG_STATE_HOME", ".local/state").join("roque.log")
}

/// Cookies, cache et stockage de chess.com : la connexion reste ouverte d'une fois sur l'autre.
pub fn donnees() -> PathBuf {
    dossier("XDG_DATA_HOME", ".local/share")
}

/// Règles compilées du bloqueur de pubs.
pub fn cache() -> PathBuf {
    dossier("XDG_CACHE_HOME", ".cache")
}

pub fn zoom() -> f64 {
    fs::read_to_string(fichier_zoom())
        .ok()
        .and_then(|z| z.trim().parse().ok())
        .filter(|z: &f64| (0.5..=2.0).contains(z))
        .unwrap_or(1.0)
}

pub fn garder_zoom(zoom: f64) {
    let chemin = fichier_zoom();
    if let Some(parent) = chemin.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(chemin, format!("{zoom:.2}\n"));
}

fn fichier_zoom() -> PathBuf {
    dossier("XDG_STATE_HOME", ".local/state").join("zoom")
}

fn dossier(variable: &str, defaut: &str) -> PathBuf {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(defaut))
        .join("roque")
}
