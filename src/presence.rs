//! Ce que montre la page de chess.com, traduit en statut Discord.
//!
//! Le script de la page (`roque.js`) n'envoie que des métadonnées : le mode (partie, problèmes,
//! leçon…), les joueurs, la cadence. Jamais la position ni les coups.

use crate::config::Config;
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
            "assets": { "large_image": ICONE, "large_text": "Chess.com sur Linux" },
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
            let titre = if page.finie { "Revoir la partie" } else { "Regarder la partie" };
            activite["buttons"] = json!([{ "label": titre, "url": lien }]);
        }
        activite
    }

    fn textes(&self, page: &Page) -> (String, Option<String>) {
        let adversaire = page.adversaire.as_ref().filter(|_| self.adversaire);
        match page.mode.as_str() {
            "live" | "daily" => {
                let rythme = page.rythme.as_deref().and_then(rythme);
                let details = match (rythme, &page.cadence) {
                    (Some("Partie à la journée"), _) => "Partie à la journée".to_owned(),
                    (Some(r), Some(c)) => format!("{r} · {c}"),
                    (Some(r), None) => r.to_owned(),
                    (None, Some(c)) => format!("Partie · {c}"),
                    (None, None) if page.mode == "daily" => "Partie à la journée".to_owned(),
                    (None, None) => "Partie en direct".to_owned(),
                };
                let etat = match (adversaire, page.finie) {
                    (Some(j), false) => format!("contre {}", j.affiche()),
                    (Some(j), true) => format!("Partie finie contre {}", j.affiche()),
                    (None, false) => "En pleine partie".to_owned(),
                    (None, true) => "Partie finie".to_owned(),
                };
                (details, Some(etat))
            }
            // Un bot n'est pas une personne : son nom s'affiche toujours.
            "bot" => ("Contre un bot".to_owned(), page.adversaire.as_ref().map(Joueur::affiche)),
            "regarde" => {
                let etat = match (&page.blancs, &page.noirs) {
                    (Some(b), Some(n)) => Some(format!("{} – {}", b.affiche(), n.affiche())),
                    _ => None,
                };
                ("Regarde une partie".to_owned(), etat)
            }
            "salon" => ("Cherche une partie".to_owned(), page.cadence.clone()),
            "problemes" => ("Résout des problèmes".to_owned(), page.detail.clone()),
            "puzzle-rush" => ("Puzzle Rush".to_owned(), page.detail.clone()),
            "puzzle-battle" => ("Puzzle Battle".to_owned(), page.detail.clone()),
            "lecon" => ("Prend une leçon".to_owned(), page.detail.clone()),
            "analyse" => ("Analyse une partie".to_owned(), None),
            "entrainement" => ("S’entraîne".to_owned(), page.detail.clone()),
            "variante" => ("Joue une variante".to_owned(), page.detail.clone()),
            "tournoi" => ("En tournoi".to_owned(), None),
            "lecture" => ("Lit les actus des échecs".to_owned(), None),
            _ => ("Sur Chess.com".to_owned(), None),
        }
    }
}

fn rythme(r: &str) -> Option<&'static str> {
    match r {
        "bullet" => Some("Bullet"),
        "blitz" => Some("Blitz"),
        "rapid" => Some("Rapide"),
        "classical" => Some("Classique"),
        "daily" => Some("Partie à la journée"),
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
