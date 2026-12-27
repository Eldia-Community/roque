//! Statut Discord (Rich Presence) par le socket local de Discord, sans bibliothèque.
//!
//! Discord, Vesktop et leurs versions Flatpak ou Snap ouvrent un socket `discord-ipc-N`.
//! Chaque trame : code (u32), longueur (u32), puis du JSON. Chaque réponse de Discord
//! (accepté, refusé et pourquoi) part dans le journal et dans la fenêtre de réglages.

use crate::journal::journal;
use serde_json::{Value, json};
use std::{
    env,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

/// Discord accepte 5 mises à jour du statut toutes les 20 secondes.
const ECART: Duration = Duration::from_secs(4);
/// Discord fermé : on retente de temps en temps, sans insister.
const REESSAI: Duration = Duration::from_secs(15);

/// Où en est le statut, tel que Discord l'a dit.
#[derive(Clone, Debug, PartialEq)]
pub enum Etat {
    /// Statut Discord coupé dans les réglages.
    Desactive,
    /// En attente de la première page, ou de Discord.
    Recherche,
    /// Ni Discord ni Vesktop n'est ouvert sur ce PC.
    Absent,
    /// Connecté, sans statut affiché.
    Connecte,
    /// Discord a accepté le statut.
    Affiche,
    /// Discord a refusé le statut complet, puis accepté le même sans images ni bouton.
    Simplifie(String),
    /// Discord refuse le statut, même simplifié : son message.
    Refuse(String),
}

enum Ordre {
    Activite(Option<Value>),
    Quitter,
}

/// Le fil qui parle à Discord. Les ordres arrivent par un canal : la fenêtre ne bloque jamais.
pub struct Discord {
    tx: mpsc::Sender<Ordre>,
    fil: Option<thread::JoinHandle<()>>,
}

impl Discord {
    /// `rapport` reçoit chaque changement d'état, depuis le fil de Discord.
    pub fn lancer(app_id: String, rapport: impl Fn(Etat) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let fil = thread::Builder::new()
            .name("discord".into())
            .spawn(move || boucle(&app_id, rx, Rapport { dernier: None, envoyer: Box::new(rapport) }))
            .ok();
        Self { tx, fil }
    }

    /// L'activité à montrer ; `None` efface le statut.
    pub fn montrer(&self, activite: Option<Value>) {
        let _ = self.tx.send(Ordre::Activite(activite));
    }

    /// Efface le statut, puis ferme la connexion ; attend la fin (à la fermeture de l'appli).
    pub fn arreter(mut self) {
        let _ = self.tx.send(Ordre::Quitter);
        if let Some(fil) = self.fil.take() {
            let _ = fil.join();
        }
    }

    /// Pareil, sans attendre : la fenêtre reste fluide quand on coupe le statut.
    pub fn lacher(self) {
        let _ = self.tx.send(Ordre::Quitter);
    }
}

/// Ne prévient que des changements : Discord fermé, on ne répète pas la même chose toutes les 15 s.
struct Rapport {
    dernier: Option<Etat>,
    envoyer: Box<dyn Fn(Etat) + Send>,
}

impl Rapport {
    fn signaler(&mut self, etat: Etat) {
        if self.dernier.as_ref() != Some(&etat) {
            (self.envoyer)(etat.clone());
            self.dernier = Some(etat);
        }
    }
}

fn boucle(app_id: &str, rx: mpsc::Receiver<Ordre>, mut rapport: Rapport) {
    let mut voulue: Option<Value> = None;
    // Ce que Discord affiche d'après nous ; `None` tant qu'on ne lui a rien envoyé.
    let mut montree: Option<Option<Value>> = None;
    let mut lien: Option<Lien> = None;
    let mut essai = Instant::now();
    let mut envoi = Instant::now() - ECART;

    loop {
        let en_retard = lien.is_some() && montree.as_ref() != Some(&voulue);
        let attente = if en_retard {
            ECART.saturating_sub(envoi.elapsed()).max(Duration::from_millis(50))
        } else {
            Duration::from_secs(1)
        };

        let mut quitter = false;
        let mut ordres = Vec::new();
        match rx.recv_timeout(attente) {
            Ok(ordre) => ordres.push(ordre),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => quitter = true,
        }
        // Plusieurs pages d'affilée : seule la dernière compte.
        ordres.extend(rx.try_iter());
        for ordre in ordres {
            match ordre {
                Ordre::Activite(activite) => voulue = activite,
                Ordre::Quitter => quitter = true,
            }
        }

        if quitter {
            if let Some(lien) = lien.as_mut()
                && matches!(montree, Some(Some(_)))
            {
                let _ = lien.activite(None);
                journal!("statut Discord effacé");
            }
            return;
        }

        if lien.is_none() {
            if voulue.is_none() || Instant::now() < essai {
                continue;
            }
            match Lien::ouvrir(app_id) {
                Ok(nouveau) => {
                    journal!("connecté à Discord par {}", nouveau.chemin.display());
                    rapport.signaler(Etat::Connecte);
                    lien = Some(nouveau);
                    montree = None;
                }
                Err(e) => {
                    if rapport.dernier != Some(Etat::Absent) {
                        journal!("Discord introuvable : {e}");
                    }
                    rapport.signaler(Etat::Absent);
                    essai = Instant::now() + REESSAI;
                    continue;
                }
            }
        }

        if montree.as_ref() == Some(&voulue) || envoi.elapsed() < ECART {
            continue;
        }
        let Some(ouvert) = lien.as_mut() else { continue };
        match envoyer(ouvert, voulue.as_ref()) {
            Ok((etat, messages)) => {
                montree = Some(voulue.clone());
                // Un statut refusé puis renvoyé simplifié compte double pour Discord.
                envoi = Instant::now() + ECART * (messages - 1);
                rapport.signaler(etat);
            }
            // Discord vient de se fermer ou de redémarrer : on se reconnecte un peu plus tard.
            Err(e) => {
                journal!("connexion à Discord perdue : {e}");
                rapport.signaler(Etat::Absent);
                lien = None;
                montree = None;
                essai = Instant::now() + Duration::from_secs(2);
            }
        }
    }
}

/// Envoie le statut ; s'il est refusé, réessaie sans les images ni le bouton.
/// Rend l'état obtenu et le nombre de messages envoyés.
fn envoyer(lien: &mut Lien, activite: Option<&Value>) -> io::Result<(Etat, u32)> {
    let Some(activite) = activite else {
        let _ = lien.activite(None)?;
        return Ok((Etat::Connecte, 1));
    };
    let refus = match lien.activite(Some(activite))? {
        Ok(()) => {
            journal!("statut accepté par Discord : {}", resume(activite));
            return Ok((Etat::Affiche, 1));
        }
        Err(refus) => refus,
    };
    journal!("Discord refuse le statut « {} » : {refus}", resume(activite));
    let simple = simplifiee(activite);
    if simple == *activite {
        return Ok((Etat::Refuse(refus), 1));
    }
    match lien.activite(Some(&simple))? {
        Ok(()) => {
            journal!("accepté sans images ni bouton");
            Ok((Etat::Simplifie(refus), 2))
        }
        Err(encore) => {
            journal!("refusé même sans images ni bouton : {encore}");
            Ok((Etat::Refuse(refus), 2))
        }
    }
}

/// Le même statut sans ce qui dépend d'adresses externes : images et bouton.
fn simplifiee(activite: &Value) -> Value {
    let mut simple = activite.clone();
    if let Some(objet) = simple.as_object_mut() {
        objet.remove("assets");
        objet.remove("buttons");
    }
    simple
}

fn resume(activite: &Value) -> String {
    let texte = |cle: &str| activite[cle].as_str().unwrap_or("").trim().to_owned();
    match (texte("details"), texte("state")) {
        (d, e) if e.is_empty() => d,
        (d, e) => format!("{d} · {e}"),
    }
}

struct Lien {
    flux: UnixStream,
    chemin: PathBuf,
    nonce: u64,
}

impl Lien {
    fn ouvrir(app_id: &str) -> io::Result<Self> {
        let mut erreur = io::Error::new(io::ErrorKind::NotFound, "ni Discord ni Vesktop n'est ouvert (aucun socket discord-ipc)");
        for chemin in sockets() {
            let flux = match UnixStream::connect(&chemin) {
                Ok(flux) => flux,
                // Un socket resté là après un plantage de Discord : on passe au suivant.
                Err(e) if chemin.exists() => {
                    erreur = io::Error::new(e.kind(), format!("{} : {e}", chemin.display()));
                    continue;
                }
                Err(_) => continue,
            };
            flux.set_read_timeout(Some(Duration::from_secs(3)))?;
            flux.set_write_timeout(Some(Duration::from_secs(3)))?;
            let mut lien = Lien { flux, chemin, nonce: 0 };
            match lien.saluer(app_id) {
                Ok(()) => return Ok(lien),
                Err(e) => erreur = io::Error::new(e.kind(), format!("{} : {e}", lien.chemin.display())),
            }
        }
        Err(erreur)
    }

    fn saluer(&mut self, app_id: &str) -> io::Result<()> {
        self.ecrire(0, &json!({ "v": 1, "client_id": app_id }))?;
        let (code, reponse) = self.lire()?;
        if code == 1 && reponse["evt"] == "READY" {
            Ok(())
        } else {
            // Jamais tout le message : READY contient le compte Discord.
            Err(io::Error::other(format!("Discord refuse la connexion : {}", message(&reponse))))
        }
    }

    /// `Ok(Err(message))` : Discord a lu la demande et la refuse.
    fn activite(&mut self, activite: Option<&Value>) -> io::Result<Result<(), String>> {
        self.nonce += 1;
        let nonce = format!("roque-{}", self.nonce);
        self.ecrire(
            1,
            &json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": std::process::id(), "activity": activite },
                "nonce": nonce,
            }),
        )?;
        // La réponse porte le même nonce ; Discord peut glisser un ping avant.
        loop {
            let (code, reponse) = self.lire()?;
            match code {
                1 if reponse["nonce"] == nonce.as_str() => {
                    return Ok(if reponse["evt"] == "ERROR" { Err(message(&reponse)) } else { Ok(()) });
                }
                2 => {
                    let raison = format!("Discord a fermé la connexion : {}", message(&reponse));
                    return Err(io::Error::new(io::ErrorKind::ConnectionAborted, raison));
                }
                3 => self.ecrire(4, &reponse)?,
                _ => {}
            }
        }
    }

    fn ecrire(&mut self, code: u32, corps: &Value) -> io::Result<()> {
        let corps = corps.to_string();
        let mut trame = Vec::with_capacity(8 + corps.len());
        trame.extend_from_slice(&code.to_le_bytes());
        trame.extend_from_slice(&(corps.len() as u32).to_le_bytes());
        trame.extend_from_slice(corps.as_bytes());
        self.flux.write_all(&trame)
    }

    fn lire(&mut self) -> io::Result<(u32, Value)> {
        let mut tete = [0u8; 8];
        self.flux.read_exact(&mut tete)?;
        let code = u32::from_le_bytes([tete[0], tete[1], tete[2], tete[3]]);
        let taille = u32::from_le_bytes([tete[4], tete[5], tete[6], tete[7]]) as usize;
        if taille > 1 << 20 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "trame Discord trop grande"));
        }
        let mut corps = vec![0; taille];
        self.flux.read_exact(&mut corps)?;
        Ok((code, serde_json::from_slice(&corps).unwrap_or(Value::Null)))
    }
}

/// Le message d'erreur de Discord et son code, où qu'il les range.
fn message(reponse: &Value) -> String {
    let donnees = if reponse["data"].is_object() { &reponse["data"] } else { reponse };
    let texte = donnees["message"].as_str().unwrap_or("sans message");
    match &donnees["code"] {
        Value::Null => texte.to_owned(),
        code => format!("{texte} (code {code})"),
    }
}

/// Où Discord peut ouvrir son socket : version normale, Flatpak, Snap, Vesktop.
fn sockets() -> Vec<PathBuf> {
    let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(env::var_os)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let dossiers = [
        base.clone(),
        base.join("app/com.discordapp.Discord"),
        base.join("app/com.discordapp.DiscordCanary"),
        base.join("app/dev.vencord.Vesktop"),
        base.join(".flatpak/dev.vencord.Vesktop/xdg-run"),
        base.join("snap.discord"),
        base.join("snap.discord-canary"),
    ];
    dossiers
        .iter()
        .flat_map(|dossier| (0..10).map(move |i| dossier.join(format!("discord-ipc-{i}"))))
        .collect()
}
