//! Journal de Roque : `~/.local/state/roque/roque.log`, refait à chaque lancement.
//!
//! Lancée depuis le menu des applis, Roque n'a pas de terminal : ce fichier garde ce que
//! Discord a répondu (connexion, statut accepté ou refusé, et pourquoi).

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    sync::{Mutex, OnceLock},
    time::Instant,
};

static FICHIER: OnceLock<Option<Mutex<File>>> = OnceLock::new();
static DEPART: OnceLock<Instant> = OnceLock::new();

pub fn ouvrir() {
    DEPART.get_or_init(Instant::now);
    FICHIER.get_or_init(|| {
        let chemin = crate::config::journal();
        if let Some(parent) = chemin.parent() {
            let _ = fs::create_dir_all(parent);
        }
        // En ajout : si la session précédente finit de se fermer, ses dernières lignes
        // arrivent à la fin du fichier au lieu d'y laisser un trou.
        let fichier = OpenOptions::new().create(true).append(true).open(chemin).ok()?;
        let _ = fichier.set_len(0);
        Some(Mutex::new(fichier))
    });
}

pub fn ecrire(ligne: &str) {
    let secondes = DEPART.get().map_or(0.0, |d| d.elapsed().as_secs_f32());
    let ligne = format!("[{secondes:7.1} s] {ligne}");
    eprintln!("roque {ligne}");
    if let Some(Some(fichier)) = FICHIER.get()
        && let Ok(mut fichier) = fichier.lock()
    {
        let _ = writeln!(fichier, "{ligne}");
    }
}

/// `journal!("connecté à {chemin}")` : une ligne datée dans le journal (et sur stderr).
macro_rules! journal {
    ($($arg:tt)*) => {
        $crate::journal::ecrire(&format!($($arg)*))
    };
}
pub(crate) use journal;
