//! Pubs et traqueurs bloqués par WebKit lui-même, avant même la requête : les pages de chess.com
//! se chargent plus vite et consomment moins. Les règles sont compilées par WebKit (format des
//! bloqueurs de contenu de Safari) et gardées dans le cache.

use gtk::{
    gio,
    glib::{self, translate::ToGlibPtr},
};
use serde_json::{Value, json};
use std::{
    ffi::CString,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    ptr,
};
use webkit2gtk::WebViewExt;
use webkit2gtk_sys as wk;

/// Régies publicitaires et traqueurs chargés par chess.com, en tiers. Ni la connexion
/// (Google, Apple, Facebook), ni Cloudflare, ni les paiements ne sont touchés.
const DOMAINES: &[&str] = &[
    // Publicité
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "googletagservices.com",
    "adservice.google.com",
    "imasdk.googleapis.com",
    "amazon-adsystem.com",
    "adnxs.com",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "indexww.com",
    "adsrvr.org",
    "smartadserver.com",
    "33across.com",
    "sharethrough.com",
    "triplelift.com",
    "3lift.com",
    "yieldmo.com",
    "gumgum.com",
    "media.net",
    "teads.tv",
    "adform.net",
    "bidswitch.net",
    "lijit.com",
    "sovrn.com",
    "contextweb.com",
    "moatads.com",
    "adsafeprotected.com",
    "doubleverify.com",
    "id5-sync.com",
    "crwdcntrl.net",
    "rlcdn.com",
    "liadm.com",
    // Mesure d'audience et traçage
    "google-analytics.com",
    "googletagmanager.com",
    "scorecardresearch.com",
    "quantserve.com",
    "quantcount.com",
    "hotjar.com",
    "clarity.ms",
    "bat.bing.com",
    "analytics.tiktok.com",
    "segment.io",
    "mixpanel.com",
    "amplitude.com",
];

/// Emplacements de pub vidés sur chess.com, pour que la page se resserre.
const EMPLACEMENTS: &str = "iframe[id^=\"google_ads_iframe\"], div[id^=\"google_ads_iframe\"], #board-layout-ad";

fn regles() -> String {
    let mut regles: Vec<Value> = DOMAINES
        .iter()
        .map(|domaine| {
            json!({
                "trigger": {
                    "url-filter": format!("^https?://([^/]*\\.)?{}[/:]", domaine.replace('.', "\\.")),
                    "load-type": ["third-party"],
                },
                "action": { "type": "block" },
            })
        })
        .collect();
    regles.push(json!({
        "trigger": { "url-filter": ".*", "if-domain": ["*chess.com"] },
        "action": { "type": "css-display-none", "selector": EMPLACEMENTS },
    }));
    Value::Array(regles).to_string()
}

struct Attente {
    gestionnaire: webkit2gtk::UserContentManager,
    pret: Box<dyn FnOnce()>,
}

/// Installe le bloqueur sur la vue, puis appelle `pret` (même en cas d'échec : la page doit
/// s'ouvrir dans tous les cas).
pub fn installer(vue: &webkit2gtk::WebView, cache: &Path, pret: impl FnOnce() + 'static) {
    let Some(gestionnaire) = vue.user_content_manager() else { return pret() };
    let source = regles();
    // Le nom change avec les règles : une nouvelle liste est recompilée, l'ancienne jamais réutilisée.
    let mut empreinte = DefaultHasher::new();
    source.hash(&mut empreinte);
    let (Ok(chemin), Ok(nom)) = (
        CString::new(cache.join("filtres").to_string_lossy().as_bytes()),
        CString::new(format!("pubs-{:016x}", empreinte.finish())),
    ) else {
        return pret();
    };
    let octets = glib::Bytes::from_owned(source.into_bytes());
    let attente = Box::into_raw(Box::new(Attente { gestionnaire, pret: Box::new(pret) }));
    // SAFETY : la boutique vit jusqu'au rappel (on garde sa référence), les chaînes et les
    // octets sont copiés par WebKit pendant l'appel, et `attente` est repris une seule fois.
    unsafe {
        let boutique = wk::webkit_user_content_filter_store_new(chemin.as_ptr());
        wk::webkit_user_content_filter_store_save(
            boutique,
            nom.as_ptr(),
            octets.to_glib_none().0,
            ptr::null_mut(),
            Some(compile),
            attente.cast(),
        );
    }
}

unsafe extern "C" fn compile(source: *mut glib::gobject_ffi::GObject, resultat: *mut gio::ffi::GAsyncResult, donnees: glib::ffi::gpointer) {
    // SAFETY : `donnees` vient de `Box::into_raw` dans `installer`, et ce rappel n'a lieu qu'une fois.
    let attente = unsafe { Box::from_raw(donnees.cast::<Attente>()) };
    let boutique = source.cast::<wk::WebKitUserContentFilterStore>();
    let mut erreur: *mut glib::ffi::GError = ptr::null_mut();
    unsafe {
        let filtre = wk::webkit_user_content_filter_store_save_finish(boutique, resultat, &mut erreur);
        if filtre.is_null() {
            if !erreur.is_null() {
                let message = std::ffi::CStr::from_ptr((*erreur).message).to_string_lossy();
                eprintln!("roque : bloqueur de pubs indisponible : {message}");
                glib::ffi::g_error_free(erreur);
            }
        } else {
            let gestionnaire: *mut wk::WebKitUserContentManager = attente.gestionnaire.to_glib_none().0;
            wk::webkit_user_content_manager_add_filter(gestionnaire, filtre);
            wk::webkit_user_content_filter_unref(filtre);
        }
        glib::gobject_ffi::g_object_unref(source);
    }
    (attente.pret)();
}
