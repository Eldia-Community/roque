//! Roque : chess.com dans une fenêtre native, avec le moteur WebKit du système (pas de Chromium)
//! et la partie en cours dans le statut Discord.

mod bloqueur;
mod config;
mod discord;
mod journal;
mod langue;
mod presence;
mod reglages;

use discord::Etat;
use gtk::prelude::*;
use journal::journal;
use reglages::{Reglage, Reglages};
use std::{
    env,
    process::{Command, Stdio},
    thread,
};
use tao::{
    dpi::LogicalSize,
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::unix::{EventLoopBuilderExtUnix, EventLoopWindowTargetExtUnix, WindowExtUnix},
    window::{Fullscreen, WindowBuilder},
};
use webkit2gtk::{ContextMenuExt, SettingsExt, WebContextExt, WebViewExt};
use wry::{NewWindowResponse, PermissionKind, PermissionResponse, WebContext, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

/// Aussi la classe de la fenêtre pour Hyprland et le nom du fichier .desktop.
#[cfg(not(debug_assertions))]
const APP_ID: &str = "io.github.atheon006.Roque";
/// La version de développement tourne à côté de l'appli installée.
#[cfg(debug_assertions)]
const APP_ID: &str = "io.github.atheon006.Roque.Devel";
const SCRIPT: &str = include_str!("roque.js");
/// Le fond de chess.com : pas d'éclair blanc à l'ouverture.
const FOND: (u8, u8, u8, u8) = (0x30, 0x2e, 0x2b, 0xff);

enum Evenement {
    Page(presence::Page),
    Aller(String),
    Zoom(f64),
    PleinEcran,
    Titre(String),
    /// Ouvrir la fenêtre de réglages (Ctrl+, ou clic droit).
    Reglages,
    Changer(Reglage),
    /// Ce que Discord a répondu ; le numéro écarte les messages d'un ancien fil.
    EtatDiscord(u32, Etat),
    #[cfg(debug_assertions)]
    Script(String),
}

fn main() -> wry::Result<()> {
    let mut config = config::charger();
    let depart = env::args().nth(1).filter(|url| interne(url)).unwrap_or_else(|| config.accueil.clone());
    let debogage = env::var_os("ROQUE_DEBUG").is_some();
    // GTK ouvre la fenêtre avant de la rattacher à l'application : c'est ce nom que voit Wayland.
    gtk::glib::set_prgname(Some(APP_ID));

    let mut boucle = EventLoopBuilder::<Evenement>::with_user_event();
    // Relancer l'appli ramène simplement la fenêtre ouverte devant (instance unique).
    boucle.with_app_id(APP_ID);
    let boucle = boucle.build();
    // Roque est déjà ouverte : elle ramène sa fenêtre devant. Rien d'autre à faire ici,
    // ni page à charger ni journal à toucher.
    let application = boucle.gtk_app();
    if application.is_remote() {
        application.activate();
        if let Some(bus) = application.dbus_connection() {
            let _ = bus.flush_sync(None::<&gtk::gio::Cancellable>);
        }
        return Ok(());
    }
    journal::ouvrir();
    journal!("Roque {} · statut Discord {}", env!("CARGO_PKG_VERSION"), if config.discord { "activé" } else { "désactivé" });

    let fenetre = WindowBuilder::new()
        .with_title("Chess.com")
        .with_inner_size(LogicalSize::new(1280.0, 860.0))
        .with_min_inner_size(LogicalSize::new(420.0, 420.0))
        .with_decorations(config.decorations.unwrap_or_else(|| !en_mosaique()))
        .build(&boucle)
        .expect("impossible d'ouvrir la fenêtre");

    let ipc = boucle.create_proxy();
    let fenetres = boucle.create_proxy();
    let titres = boucle.create_proxy();
    let mut contexte = WebContext::new(Some(config::donnees()));
    let mut constructeur = WebViewBuilder::new_with_web_context(&mut contexte);
    if !config.bloquer_pubs {
        constructeur = constructeur.with_url(&depart);
    }
    let vue = constructeur
        .with_background_color(FOND)
        .with_initialization_script(SCRIPT)
        .with_autoplay(true)
        .with_clipboard(true)
        .with_back_forward_navigation_gestures(true)
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |requete| {
            if let Some(evenement) = message(requete.body()) {
                let _ = ipc.send_event(evenement);
            }
        })
        .with_new_window_req_handler(move |url, demande| {
            if interne(&url) {
                // Un lien chess.com « dans un nouvel onglet » s'ouvre ici même.
                let _ = fenetres.send_event(Evenement::Aller(url));
                NewWindowResponse::Deny
            } else if connexion(&url) {
                popup(&demande.opener.webview)
            } else {
                navigateur(&url);
                NewWindowResponse::Deny
            }
        })
        .with_document_title_changed_handler(move |titre| {
            let _ = titres.send_event(Evenement::Titre(titre));
        })
        // Les notifications de chess.com (défi reçu, à vous de jouer…) deviennent des bulles du bureau.
        .with_permission_handler(|permission| match permission {
            PermissionKind::Notifications => PermissionResponse::Allow,
            _ => PermissionResponse::Default,
        })
        .build_gtk(fenetre.default_vbox().expect("boîte GTK de la fenêtre"))?;

    let mut zoom = config::zoom();
    vue.zoom(zoom)?;

    let moteur = vue.webview();
    if let Some(contexte_web) = moteur.context() {
        // Les adresses de chess.com sont résolues pendant que la fenêtre s'ouvre.
        for hote in ["www.chess.com", "images.chesscomfiles.com"] {
            contexte_web.prefetch_dns(hote);
        }
    }
    if debogage && let Some(reglages) = WebViewExt::settings(&moteur) {
        eprintln!("roque : accélération matérielle {:?}", reglages.hardware_acceleration_policy());
    }
    if config.bloquer_pubs {
        // La page part dès que WebKit a ses règles : quelques millisecondes.
        let charger = boucle.create_proxy();
        let depart = depart.clone();
        bloqueur::installer(&moteur, &config::cache(), move || {
            let _ = charger.send_event(Evenement::Aller(depart));
        });
    }

    // Clic droit : les réglages, à côté de ce que WebKit propose déjà.
    let menu = boucle.create_proxy();
    moteur.connect_context_menu(move |_, contextuel, _, _| {
        let action = gtk::gio::SimpleAction::new("roque-reglages", None);
        let proxy = menu.clone();
        action.connect_activate(move |_, _| {
            let _ = proxy.send_event(Evenement::Reglages);
        });
        contextuel.append(&webkit2gtk::ContextMenuItem::new_separator());
        contextuel.append(&webkit2gtk::ContextMenuItem::from_gaction(&action, langue::t("Réglages de Roque…", "Roque settings…"), None));
        false
    });

    #[cfg(debug_assertions)]
    console(boucle.create_proxy());

    let etats = boucle.create_proxy();
    let lancer_discord = move |numero: u32, app_id: String| {
        let proxy = etats.clone();
        discord::Discord::lancer(app_id, move |etat| {
            let _ = proxy.send_event(Evenement::EtatDiscord(numero, etat));
        })
    };
    let mut numero = 0;
    let mut discord = config.discord.then(|| lancer_discord(numero, config.discord_app_id.clone()));
    let mut etat_discord = if config.discord { Etat::Recherche } else { Etat::Desactive };
    let mut presence = presence::Presence::new(&config);
    let mut derniere_page: Option<presence::Page> = None;
    let mut fenetre_reglages: Option<Reglages> = None;
    let changements = boucle.create_proxy();

    boucle.run(move |evenement, _, flux| {
        *flux = ControlFlow::Wait;
        let _garde = &contexte;
        match evenement {
            // Aussi quand on relance l'appli déjà ouverte.
            Event::NewEvents(StartCause::Init) => fenetre.set_focus(),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if let Some(discord) = discord.take() {
                    discord.arreter();
                }
                *flux = ControlFlow::Exit;
            }
            Event::UserEvent(Evenement::Page(page)) => {
                if debogage {
                    eprintln!("roque : {page:?}");
                }
                if let Some(discord) = &discord {
                    discord.montrer(Some(presence.activite(&page)));
                }
                derniere_page = Some(page);
            }
            Event::UserEvent(Evenement::Reglages) => {
                let reglages = fenetre_reglages.get_or_insert_with(|| {
                    let proxy = changements.clone();
                    Reglages::new(fenetre.gtk_window(), &config, &config::journal(), move |reglage| {
                        let _ = proxy.send_event(Evenement::Changer(reglage));
                    })
                });
                reglages.afficher_etat(&etat_discord);
                reglages.montrer();
            }
            Event::UserEvent(Evenement::Changer(reglage)) => {
                match reglage {
                    Reglage::Discord(actif) => {
                        config.discord = actif;
                        if actif && discord.is_none() {
                            numero += 1;
                            let nouveau = lancer_discord(numero, config.discord_app_id.clone());
                            if let Some(page) = &derniere_page {
                                nouveau.montrer(Some(presence.activite(page)));
                            }
                            discord = Some(nouveau);
                            etat_discord = Etat::Recherche;
                        } else if !actif && let Some(ancien) = discord.take() {
                            ancien.lacher();
                            etat_discord = Etat::Desactive;
                        }
                        journal!("statut Discord {} dans les réglages", if actif { "activé" } else { "désactivé" });
                    }
                    Reglage::Adversaire(oui) => {
                        config.montrer_adversaire = oui;
                        presence.adversaire = oui;
                    }
                    Reglage::Bouton(oui) => {
                        config.bouton_partie = oui;
                        presence.bouton = oui;
                    }
                    Reglage::Pubs(oui) => config.bloquer_pubs = oui,
                }
                // Le statut change tout de suite, sans attendre la page suivante.
                if matches!(reglage, Reglage::Adversaire(_) | Reglage::Bouton(_))
                    && let (Some(discord), Some(page)) = (&discord, &derniere_page)
                {
                    discord.montrer(Some(presence.activite(page)));
                }
                config::enregistrer(&config);
                if let Some(reglages) = &fenetre_reglages {
                    reglages.afficher_etat(&etat_discord);
                }
            }
            Event::UserEvent(Evenement::EtatDiscord(de, etat)) => {
                if de == numero && discord.is_some() {
                    etat_discord = etat;
                    if let Some(reglages) = &fenetre_reglages {
                        reglages.afficher_etat(&etat_discord);
                    }
                }
            }
            Event::UserEvent(Evenement::Aller(url)) => {
                let _ = vue.load_url(&url);
            }
            Event::UserEvent(Evenement::Zoom(pas)) => {
                zoom = if pas == 0.0 { 1.0 } else { ((zoom + pas) * 10.0).round() / 10.0 };
                zoom = zoom.clamp(0.5, 2.0);
                let _ = vue.zoom(zoom);
                config::garder_zoom(zoom);
            }
            Event::UserEvent(Evenement::PleinEcran) => {
                let plein = fenetre.fullscreen().is_some();
                fenetre.set_fullscreen((!plein).then_some(Fullscreen::Borderless(None)));
            }
            Event::UserEvent(Evenement::Titre(titre)) => {
                fenetre.set_title(if titre.trim().is_empty() { "Chess.com" } else { &titre });
            }
            #[cfg(debug_assertions)]
            Event::UserEvent(Evenement::Script(code)) => {
                let _ = vue.evaluate_script_with_callback(&code, |resultat| println!("{resultat}"));
            }
            _ => {}
        }
    })
}

/// Ce que le script de la page envoie (voir `roque.js`).
fn message(corps: &str) -> Option<Evenement> {
    let valeur: serde_json::Value = serde_json::from_str(corps).ok()?;
    match valeur["t"].as_str()? {
        "page" => serde_json::from_value(valeur).ok().map(Evenement::Page),
        "zoom" => valeur["pas"].as_f64().map(Evenement::Zoom),
        "plein-ecran" => Some(Evenement::PleinEcran),
        "reglages" => Some(Evenement::Reglages),
        _ => None,
    }
}

/// La fenêtre de connexion Google, Apple ou Facebook : elle garde le lien avec chess.com
/// et se ferme d'elle-même une fois la connexion faite.
fn popup(parent: &webkit2gtk::WebView) -> NewWindowResponse {
    let vue = webkit2gtk::WebView::builder().related_view(parent).build();
    let fenetre = gtk::Window::new(gtk::WindowType::Toplevel);
    fenetre.set_title("Connexion à Chess.com");
    fenetre.set_default_size(520, 700);
    fenetre.add(&vue);
    let a_fermer = fenetre.clone();
    vue.connect_close(move |_| a_fermer.close());
    fenetre.show_all();
    NewWindowResponse::Create { webview: vue }
}

/// Les autres sites s'ouvrent dans le navigateur habituel.
fn navigateur(url: &str) {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return;
    }
    if let Ok(mut enfant) = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        thread::spawn(move || enfant.wait());
    }
}

fn hote(url: &str) -> Option<String> {
    let reste = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let autorite = reste.split(['/', '?', '#']).next()?;
    let hote = autorite.rsplit('@').next()?.split(':').next()?;
    Some(hote.to_ascii_lowercase())
}

fn sur(url: &str, domaines: &[&str]) -> bool {
    hote(url).is_some_and(|h| domaines.iter().any(|d| h == *d || h.ends_with(&format!(".{d}"))))
}

fn interne(url: &str) -> bool {
    sur(url, &["chess.com"])
}

fn connexion(url: &str) -> bool {
    sur(url, &["accounts.google.com", "appleid.apple.com", "facebook.com"])
}

/// Hyprland, Sway, niri ou i3 : les fenêtres sont en mosaïque, la barre de titre ne sert à rien.
fn en_mosaique() -> bool {
    ["HYPRLAND_INSTANCE_SIGNATURE", "SWAYSOCK", "NIRI_SOCKET", "I3SOCK"].iter().any(|v| env::var_os(v).is_some())
}

/// Développement seulement : `ROQUE_CONSOLE=/chemin/fifo` exécute dans la page chaque ligne
/// de JavaScript écrite dans le fifo, et affiche le résultat. Utile quand chess.com change.
#[cfg(debug_assertions)]
fn console(proxy: tao::event_loop::EventLoopProxy<Evenement>) {
    use std::io::BufRead;
    let Some(chemin) = env::var_os("ROQUE_CONSOLE") else { return };
    thread::spawn(move || {
        loop {
            let Ok(fifo) = std::fs::File::open(&chemin) else { return };
            for ligne in std::io::BufReader::new(fifo).lines().map_while(Result::ok) {
                if proxy.send_event(Evenement::Script(ligne)).is_err() {
                    return;
                }
            }
        }
    });
}
