//! Français si la session est en français, anglais sinon : la fenêtre de réglages et le statut
//! Discord, que voient aussi les amis.

use std::{env, sync::OnceLock};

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
