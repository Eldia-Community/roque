//! Statut Discord (Rich Presence) par le socket local de Discord, sans bibliothèque.
//!
//! Discord, Vesktop (avec arRPC) et leurs versions Flatpak ou Snap ouvrent un socket
//! `discord-ipc-N`. Chaque trame : code (u32), longueur (u32), puis du JSON.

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
    pub fn lancer(app_id: String) -> Self {
        let (tx, rx) = mpsc::channel();
        let fil = thread::Builder::new()
            .name("discord".into())
            .spawn(move || boucle(&app_id, rx))
            .ok();
        Self { tx, fil }
    }

    /// L'activité à montrer ; `None` efface le statut.
    pub fn montrer(&self, activite: Option<Value>) {
        let _ = self.tx.send(Ordre::Activite(activite));
    }

    /// Efface le statut, puis ferme la connexion.
    pub fn arreter(mut self) {
        let _ = self.tx.send(Ordre::Quitter);
        if let Some(fil) = self.fil.take() {
            let _ = fil.join();
        }
    }
}

fn boucle(app_id: &str, rx: mpsc::Receiver<Ordre>) {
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
            }
            return;
        }

        if lien.is_none() {
            if voulue.is_none() || Instant::now() < essai {
                continue;
            }
            match Lien::ouvrir(app_id) {
                Ok(nouveau) => {
                    lien = Some(nouveau);
                    montree = None;
                }
                Err(_) => {
                    essai = Instant::now() + REESSAI;
                    continue;
                }
            }
        }

        if montree.as_ref() == Some(&voulue) || envoi.elapsed() < ECART {
            continue;
        }
        let Some(ouvert) = lien.as_mut() else { continue };
        match ouvert.activite(voulue.as_ref()) {
            Ok(()) => {
                montree = Some(voulue.clone());
                envoi = Instant::now();
            }
            // Discord vient de se fermer ou de redémarrer : on se reconnecte un peu plus tard.
            Err(_) => {
                lien = None;
                montree = None;
                essai = Instant::now() + Duration::from_secs(2);
            }
        }
    }
}

struct Lien {
    flux: UnixStream,
    nonce: u64,
}

impl Lien {
    fn ouvrir(app_id: &str) -> io::Result<Self> {
        let mut erreur = io::Error::new(io::ErrorKind::NotFound, "Discord n'est pas ouvert");
        for chemin in sockets() {
            let Ok(flux) = UnixStream::connect(&chemin) else { continue };
            flux.set_read_timeout(Some(Duration::from_secs(3)))?;
            flux.set_write_timeout(Some(Duration::from_secs(3)))?;
            let mut lien = Lien { flux, nonce: 0 };
            match lien.saluer(app_id) {
                Ok(()) => return Ok(lien),
                Err(e) => erreur = e,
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
            Err(io::Error::other(format!("Discord refuse la connexion : {reponse}")))
        }
    }

    fn activite(&mut self, activite: Option<&Value>) -> io::Result<()> {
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
                    if reponse["evt"] == "ERROR" {
                        eprintln!("roque : Discord refuse le statut : {}", reponse["data"]["message"]);
                    }
                    return Ok(());
                }
                2 => return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "Discord a fermé la connexion")),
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
