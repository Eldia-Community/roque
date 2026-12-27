//! Ce que montre la page de chess.com, traduit en statut Discord.
//!
//! Le script de la page (`roque.js`) n'envoie que des métadonnées : le mode (partie, problèmes,
//! leçon…), les joueurs, la cadence. Jamais la position ni les coups.

use crate::{config::Config, langue::t};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

/// Icône de la fiche « Chess.com » de Discord, en grande image du statut.
const ICONE: &str = "https://cdn.discordapp.com/app-icons/1440130993343168602/464b5fde805abead05e75baad3e0c907.png?size=512";

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Joueur {
    pub nom: String,
    pub elo: Option<String>,
    pub avatar: Option<String>,
}

impl Joueur {
    fn affiche(&self) -> String {
        match &self.elo {
            Some(elo) => format!("{} ({elo})", self.nom),
            None => self.nom.clone(),
        }
    }
}

#[derive(Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Page {
    /// live, daily, bot, salon, regarde, problemes, puzzle-rush, puzzle-battle, lecon, analyse,
    /// entrainement, variante, tournoi, lecture, accueil…
    pub mode: String,
    /// Numéro de la partie, s'il y en a une à l'écran.
    pub partie: Option<String>,
    pub adversaire: Option<Joueur>,
    /// Les deux joueurs quand on regarde la partie de quelqu'un d'autre.
    pub blancs: Option<Joueur>,
    pub noirs: Option<Joueur>,
    /// « 3 min », « 3 | 2 », « 1 jour ».
    pub cadence: Option<String>,
    /// bullet, blitz, rapid, daily.
    pub rythme: Option<String>,
    pub finie: bool,
    /// Titre de la leçon, nom de la variante, classement aux problèmes…
    pub detail: Option<String>,
}

pub struct Presence {
    cle: String,
    debut: u64,
    /// Réglables en direct depuis la fenêtre de réglages.
    pub adversaire: bool,
    pub bouton: bool,
}

impl Presence {
    pub fn new(config: &Config) -> Self {
        Self { cle: String::new(), debut: maintenant(), adversaire: config.montrer_adversaire, bouton: config.bouton_partie }
    }

    pub fn activite(&mut self, page: &Page) -> Value {
        // Le chrono repart à chaque nouvelle partie ou activité, pas à chaque page visitée.
        let cle = format!("{}|{}|{}", famille(&page.mode), page.partie.as_deref().unwrap_or(""), page.finie);
        if cle != self.cle {
            self.cle = cle;
            self.debut = maintenant();
        }

        let (details, etat) = self.textes(page);
        let mut activite = json!({
            "details": borne(&details),
            "timestamps": { "start": self.debut },
            "assets": { "large_image": ICONE, "large_text": t("Chess.com sur Linux", "Chess.com on Linux") },
            "instance": false,
        });
        if let Some(etat) = etat {
            activite["state"] = borne(&etat).into();
        }
        if self.adversaire
            && let Some(adversaire) = &page.adversaire
            && let Some(avatar) = &adversaire.avatar
            && avatar.starts_with("https://")
        {
            activite["assets"]["small_image"] = avatar.as_str().into();
            activite["assets"]["small_text"] = borne(&adversaire.affiche()).into();
        }
        if self.bouton
            && let Some(lien) = lien_partie(page)
        {
            let titre = if page.finie { t("Revoir la partie", "Review the game") } else { t("Regarder la partie", "Watch the game") };
            activite["buttons"] = json!([{ "label": titre, "url": lien }]);
        }
        activite
    }

    fn textes(&self, page: &Page) -> (String, Option<String>) {
        let adversaire = page.adversaire.as_ref().filter(|_| self.adversaire);
        match page.mode.as_str() {
            "live" | "daily" => {
                let rythme = page.rythme.as_deref().and_then(rythme);
                let journee = t("Partie à la journée", "Daily game");
                let details = match (rythme, &page.cadence) {
                    (Some(r), _) if r == journee => journee.to_owned(),
                    (Some(r), Some(c)) => format!("{r} · {c}"),
                    (Some(r), None) => r.to_owned(),
                    (None, Some(c)) => format!("{} · {c}", t("Partie", "Game")),
                    (None, None) if page.mode == "daily" => journee.to_owned(),
                    (None, None) => t("Partie en direct", "Live game").to_owned(),
                };
                let etat = match (adversaire, page.finie) {
                    (Some(j), false) => format!("{} {}", t("contre", "vs"), j.affiche()),
                    (Some(j), true) => format!("{} {}", t("Partie finie contre", "Game over vs"), j.affiche()),
                    (None, false) => t("En pleine partie", "In a game").to_owned(),
                    (None, true) => t("Partie finie", "Game over").to_owned(),
                };
                (details, Some(etat))
            }
            // Un bot n'est pas une personne : son nom s'affiche toujours.
            "bot" => (t("Contre un bot", "Playing a bot").to_owned(), page.adversaire.as_ref().map(Joueur::affiche)),
            "regarde" => {
                let etat = match (&page.blancs, &page.noirs) {
                    (Some(b), Some(n)) => Some(format!("{} – {}", b.affiche(), n.affiche())),
                    _ => None,
                };
                (t("Regarde une partie", "Watching a game").to_owned(), etat)
            }
            "salon" => (t("Cherche une partie", "Looking for a game").to_owned(), page.cadence.clone()),
            // Le script envoie le classement seul : le mot suit la langue.
            "problemes" => (
                t("Résout des problèmes", "Solving puzzles").to_owned(),
                page.detail.as_ref().map(|c| format!("{} {c}", t("Classement", "Rating"))),
            ),
            "puzzle-rush" => ("Puzzle Rush".to_owned(), page.detail.clone()),
            "puzzle-battle" => ("Puzzle Battle".to_owned(), page.detail.clone()),
            "lecon" => (t("Prend une leçon", "Taking a lesson").to_owned(), page.detail.clone()),
            "analyse" => (t("Analyse une partie", "Analyzing a game").to_owned(), None),
            "entrainement" => (t("S’entraîne", "Training").to_owned(), page.detail.clone()),
            "variante" => (t("Joue une variante", "Playing a variant").to_owned(), page.detail.clone()),
            "tournoi" => (t("En tournoi", "In a tournament").to_owned(), None),
            "lecture" => (t("Lit les actus des échecs", "Reading chess news").to_owned(), None),
            _ => (t("Sur Chess.com", "On Chess.com").to_owned(), None),
        }
    }
}

fn rythme(r: &str) -> Option<&'static str> {
    match r {
        "bullet" => Some("Bullet"),
        "blitz" => Some("Blitz"),
        "rapid" => Some(t("Rapide", "Rapid")),
        "classical" => Some(t("Classique", "Classical")),
        "daily" => Some(t("Partie à la journée", "Daily game")),
        _ => None,
    }
}

/// Les pages de simple navigation gardent le même chrono.
fn famille(mode: &str) -> &str {
    match mode {
        "accueil" | "lecture" | "profil" | "autre" | "connexion" | "" => "navigation",
        autre => autre,
    }
}

fn lien_partie(page: &Page) -> Option<String> {
    let partie = page.partie.as_deref()?;
    if !partie.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    match page.mode.as_str() {
        "live" | "regarde" => Some(format!("https://www.chess.com/game/live/{partie}")),
        "daily" => Some(format!("https://www.chess.com/game/daily/{partie}")),
        _ => None,
    }
}

/// Discord veut entre 2 et 128 caractères.
fn borne(texte: &str) -> String {
    let mut texte: String = texte.chars().take(128).collect();
    while texte.chars().count() < 2 {
        texte.push(' ');
    }
    texte
}

/// En secondes, comme le veut le RPC de Discord (le client les convertit lui-même).
fn maintenant() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
