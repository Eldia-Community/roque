//! Fenêtre de réglages native (GTK) : Ctrl+, ou clic droit → « Réglages de Roque ».
//! Chaque interrupteur s'applique tout de suite et s'enregistre dans `config.toml`.

use crate::{config::Config, discord::Etat};
use gtk::{gdk, glib, prelude::*};
use std::{env, path::Path, sync::OnceLock};

#[derive(Clone, Copy, Debug)]
pub enum Reglage {
    Discord(bool),
    Adversaire(bool),
    Bouton(bool),
    Pubs(bool),
}

/// Français si la session est en français, anglais sinon.
pub fn t(fr: &'static str, en: &'static str) -> &'static str {
    static FRANCAIS: OnceLock<bool> = OnceLock::new();
    let francais = *FRANCAIS.get_or_init(|| {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|v| env::var(v).ok())
            .find(|v| !v.is_empty())
            .is_some_and(|v| v.starts_with("fr"))
    });
    if francais { fr } else { en }
}

pub struct Reglages {
    fenetre: gtk::Window,
    etat: gtk::Label,
}

impl Reglages {
    pub fn new(parent: &impl IsA<gtk::Window>, config: &Config, journal: &Path, changer: impl Fn(Reglage) + Clone + 'static) -> Self {
        let fenetre = gtk::Window::new(gtk::WindowType::Toplevel);
        fenetre.set_transient_for(Some(parent));
        fenetre.set_type_hint(gdk::WindowTypeHint::Dialog);
        fenetre.set_position(gtk::WindowPosition::CenterOnParent);
        fenetre.set_default_size(460, -1);
        fenetre.set_resizable(false);
        let barre = gtk::HeaderBar::new();
        barre.set_title(Some(t("Réglages de Roque", "Roque settings")));
        barre.set_show_close_button(true);
        fenetre.set_titlebar(Some(&barre));
        // Fermer la cache seulement : elle se rouvre telle quelle, avec l'état à jour.
        fenetre.connect_delete_event(|f, _| {
            f.hide();
            glib::Propagation::Stop
        });
        fenetre.connect_key_press_event(|f, touche| {
            if touche.keyval() == gdk::keys::constants::Escape {
                f.hide();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });

        let boite = gtk::Box::new(gtk::Orientation::Vertical, 10);
        boite.set_border_width(20);

        boite.add(&titre("Discord"));
        let (ligne_discord, discord) = ligne(
            t("Statut Discord", "Discord status"),
            t("Montre ce que tu fais sur Chess.com dans ton profil", "Shows what you're doing on Chess.com on your profile"),
            config.discord,
        );
        boite.add(&ligne_discord);
        let etat = gtk::Label::new(None);
        etat.set_xalign(0.0);
        etat.set_line_wrap(true);
        etat.set_max_width_chars(52);
        etat.set_selectable(true);
        boite.add(&etat);
        let (ligne_adversaire, adversaire) = ligne(
            t("Montrer l'adversaire", "Show your opponent"),
            t("Son pseudo, son classement et son avatar", "Their username, rating and avatar"),
            config.montrer_adversaire,
        );
        boite.add(&ligne_adversaire);
        let (ligne_bouton, bouton) = ligne(
            t("Bouton « Regarder la partie »", "“Watch game” button"),
            t("Tes amis ouvrent la partie d'un clic", "Friends open the game in one click"),
            config.bouton_partie,
        );
        boite.add(&ligne_bouton);
        let aide = gtk::Label::new(Some(t(
            "Discord ou Vesktop doit être ouvert sur ce PC. Rien ne s'affiche ? Dans Discord : Paramètres → Confidentialité des activités → « Partager mon activité ».",
            "Discord or Vesktop must be running on this PC. Nothing shows up? In Discord: Settings → Activity Privacy → “Share my activity”.",
        )));
        aide.set_xalign(0.0);
        aide.set_line_wrap(true);
        aide.set_max_width_chars(52);
        aide.style_context().add_class("dim-label");
        boite.add(&aide);

        boite.add(&titre(t("Navigation", "Browsing")));
        let (ligne_pubs, pubs) = ligne(
            t("Bloquer les pubs et les traqueurs", "Block ads and trackers"),
            t("Pages plus rapides · au prochain lancement", "Faster pages · applies on next launch"),
            config.bloquer_pubs,
        );
        boite.add(&ligne_pubs);

        if let Ok(uri) = glib::filename_to_uri(journal, None) {
            let lien = gtk::LinkButton::with_label(&uri, t("Ouvrir le journal (réponses de Discord)", "Open the log (Discord's replies)"));
            lien.set_halign(gtk::Align::Start);
            boite.add(&lien);
        }

        // Sans statut, l'adversaire et le bouton ne servent à rien : grisés.
        let actifs = [ligne_adversaire.clone(), ligne_bouton.clone()];
        for l in &actifs {
            l.set_sensitive(config.discord);
        }
        let c = changer.clone();
        discord.connect_active_notify(move |s| {
            for l in &actifs {
                l.set_sensitive(s.is_active());
            }
            c(Reglage::Discord(s.is_active()));
        });
        let c = changer.clone();
        adversaire.connect_active_notify(move |s| c(Reglage::Adversaire(s.is_active())));
        let c = changer.clone();
        bouton.connect_active_notify(move |s| c(Reglage::Bouton(s.is_active())));
        pubs.connect_active_notify(move |s| changer(Reglage::Pubs(s.is_active())));

        fenetre.add(&boite);
        boite.show_all();
        Self { fenetre, etat }
    }

    pub fn montrer(&self) {
        self.fenetre.present();
    }

    pub fn afficher_etat(&self, etat: &Etat) {
        let (couleur, texte) = match etat {
            Etat::Desactive => ("#80848e", t("Désactivé", "Off").to_owned()),
            Etat::Recherche => ("#80848e", t("En attente de Discord…", "Waiting for Discord…").to_owned()),
            Etat::Absent => ("#f0b232", t("Ni Discord ni Vesktop n'est ouvert sur ce PC", "Neither Discord nor Vesktop is running on this PC").to_owned()),
            Etat::Connecte => ("#f0b232", t("Connecté à Discord, rien à montrer pour l'instant", "Connected to Discord, nothing to show yet").to_owned()),
            Etat::Affiche => ("#23a55a", t("Affiché sur ton profil Discord", "Showing on your Discord profile").to_owned()),
            Etat::Simplifie(refus) => ("#f0b232", format!("{} {refus}", t("Affiché sans images ni bouton. Discord a refusé le statut complet :", "Showing without images or button. Discord refused the full status:"))),
            Etat::Refuse(refus) => ("#f23f43", format!("{} {refus}", t("Discord refuse le statut :", "Discord refused the status:"))),
        };
        self.etat.set_markup(&format!("<span foreground=\"{couleur}\">●</span>  {}", glib::markup_escape_text(&texte)));
    }
}

fn titre(texte: &str) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_markup(&format!("<b>{}</b>", glib::markup_escape_text(texte)));
    label.set_xalign(0.0);
    label.set_margin_top(6);
    label
}

/// Un titre, une explication en gris, et l'interrupteur à droite.
fn ligne(nom: &str, detail: &str, actif: bool) -> (gtk::Box, gtk::Switch) {
    let ligne = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let textes = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let titre = gtk::Label::new(Some(nom));
    titre.set_xalign(0.0);
    let explication = gtk::Label::new(Some(detail));
    explication.set_xalign(0.0);
    explication.set_line_wrap(true);
    explication.set_max_width_chars(40);
    explication.style_context().add_class("dim-label");
    textes.add(&titre);
    textes.add(&explication);
    let interrupteur = gtk::Switch::new();
    interrupteur.set_active(actif);
    interrupteur.set_valign(gtk::Align::Center);
    ligne.pack_start(&textes, true, true, 0);
    ligne.pack_end(&interrupteur, false, false, 0);
    (ligne, interrupteur)
}
