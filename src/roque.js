// Roque : script ajouté à chaque page de chess.com (cadre principal seulement).
// Il lit ce que la page affiche déjà (mode, joueurs, cadence) pour le statut Discord et ajoute
// les raccourcis d'une appli. Il ne lit jamais l'échiquier ni les coups.
(() => {
  if (window.top !== window || window.__roque) return;
  window.__roque = true;

  const envoyer = (message) => {
    try {
      window.ipc.postMessage(JSON.stringify(message));
    } catch (_) {
      /* hors de l'appli */
    }
  };

  // ---------- Liens vers d'autres sites : dans le navigateur habituel ----------

  const chessCom = (hote) => hote === 'chess.com' || hote.endsWith('.chess.com');
  document.addEventListener(
    'click',
    (e) => {
      if (e.button !== 0) return;
      const lien = e.target instanceof Element ? e.target.closest('a[href]') : null;
      if (!lien) return;
      let url;
      try {
        url = new URL(lien.href, location.href);
      } catch (_) {
        return;
      }
      if (!/^https?:$/.test(url.protocol) || chessCom(url.hostname)) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      // Une fenêtre demandée pendant le clic : l'appli la confie au navigateur du système.
      window.open(url.href, '_blank');
    },
    true,
  );

  // ---------- Raccourcis d'appli ----------

  document.addEventListener(
    'keydown',
    (e) => {
      const k = e.key;
      const ctrl = e.ctrlKey && !e.altKey && !e.metaKey;
      let fait = true;
      if (ctrl && (k === '+' || k === '=' || e.code === 'NumpadAdd')) envoyer({ t: 'zoom', pas: 0.1 });
      else if (ctrl && (k === '-' || e.code === 'NumpadSubtract')) envoyer({ t: 'zoom', pas: -0.1 });
      else if (ctrl && (k === '0' || e.code === 'Digit0' || e.code === 'Numpad0')) envoyer({ t: 'zoom', pas: 0 });
      else if (k === 'F11') envoyer({ t: 'plein-ecran' });
      else if (ctrl && (k === ',' || e.code === 'Comma')) envoyer({ t: 'reglages' });
      else if (e.altKey && k === 'ArrowLeft') history.back();
      else if (e.altKey && k === 'ArrowRight') history.forward();
      else if (k === 'F5' || (ctrl && !e.shiftKey && k.toLowerCase() === 'r')) location.reload();
      else fait = false;
      if (fait) {
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    },
    true,
  );
  // Boutons « précédent » et « suivant » de la souris.
  window.addEventListener('mouseup', (e) => {
    if (e.button === 3) history.back();
    else if (e.button === 4) history.forward();
  });

  // ---------- Ce qui se passe à l'écran, pour le statut Discord ----------

  const texte = (el) => (el ? el.textContent : '').replace(/\s+/g, ' ').trim();
  const premier = (racine, selecteurs) => {
    for (const s of selecteurs) {
      const el = racine.querySelector(s);
      if (el) return el;
    }
    return null;
  };
  const IMAGES = /^https:\/\/([a-z0-9-]+\.)*(chesscomfiles\.com|chess\.com)\//;
  const PLACEHOLDERS = new Set(['opponent', 'adversaire', 'oponente', 'gegner', 'avversario']);

  const zone = (cote) =>
    premier(document, [`#board-layout-player-${cote}`, `.player-component.player-${cote}`, `.board-player-${cote}`]);

  const joueurDans = (bloc) => {
    if (!bloc) return null;
    const nom = texte(
      premier(bloc, [
        '[data-test-element="user-tagline-username"]',
        '.user-tagline-username',
        '.cc-user-username-component',
        '.user-username-component',
        'a[href*="/member/"]',
      ]),
    );
    if (!nom || nom.length > 40) return null;
    const classement = texte(premier(bloc, ['[data-cy="user-tagline-rating"]', '.user-tagline-rating', '.cc-user-rating-white']));
    const elo = (classement.match(/\d{3,4}/) || [])[0] || null;
    // Joueur de remplissage, le temps que la partie se charge.
    if (!elo && PLACEHOLDERS.has(nom.toLowerCase())) return null;
    const image = premier(bloc, ['img.cc-avatar-img', '.player-avatar img', 'img[src*="avatar"]']);
    // Les avatars par défaut (pion blanc ou noir) n'apportent rien au statut.
    const avatar = image && IMAGES.test(image.src) && !image.src.includes('/bundles/') ? image.src : null;
    return { nom, elo, avatar };
  };

  // Le pseudo de la personne connectée : distingue sa partie de celle qu'on regarde.
  const moi = () => {
    try {
      const nom = window.context && window.context.user && window.context.user.username;
      if (nom) return String(nom);
    } catch (_) {
      /* rien */
    }
    const lien = premier(document, ['a.home-username-link', '#sb a.sidebar-link[href*="/member/"]']);
    const nom = lien ? (lien.getAttribute('href').match(/\/member\/([^/?#]+)/) || [])[1] : null;
    return nom || null;
  };

  const horlogeEnMarche = () =>
    !!premier(document, ['.clock-player-turn', '.clock-component.clock-running', '[data-cy="clock-running"]']);
  const finAffichee = () =>
    !!premier(document, ['.game-over-modal-content', '.game-over-modal-container', '[data-cy="game-over-modal"]', '.game-over-header-component']);

  // Les infos de la partie que la page de chess.com charge elle-même : une seule fois par partie.
  const parties = new Map();
  const infosPartie = (type, id) => {
    const cle = `${type}/${id}`;
    if (!parties.has(cle)) {
      parties.set(cle, null);
      fetch(`/callback/${type}/game/${id}`, { credentials: 'include' })
        .then((r) => (r.ok ? r.json() : null))
        .then((infos) => {
          if (infos) {
            parties.set(cle, infos);
            lire();
          }
        })
        .catch(() => {});
    }
    return parties.get(cle);
  };

  // « 180 » → 3 min, « 180+2 » → 3 | 2, « 1/86400 » → 1 jour.
  const cadence = (tc) => {
    if (!tc) return {};
    const jours = /^1\/(\d+)$/.exec(tc);
    if (jours) {
      const j = Math.max(1, Math.round(Number(jours[1]) / 86400));
      return { cadence: j > 1 ? `${j} jours` : '1 jour', rythme: 'daily' };
    }
    const m = /^(\d+)(?:\+(\d+))?$/.exec(tc);
    if (!m) return {};
    const base = Number(m[1]);
    const inc = Number(m[2] || 0);
    const minutes = base >= 60 ? `${+(base / 60).toFixed(2)}` : null;
    const texteCadence = inc ? `${minutes ?? `${base} s`} | ${inc}` : minutes ? `${minutes} min` : `${base} s`;
    const total = base + 40 * inc;
    return { cadence: texteCadence, rythme: total < 180 ? 'bullet' : total < 600 ? 'blitz' : 'rapid' };
  };

  const titreCourt = () => document.title.split(/ [-|–] /)[0].trim() || null;

  const finies = new Set();
  let dernier = '';

  const lire = () => {
    const chemin = location.pathname;
    const page = { t: 'page', mode: 'autre', partie: null, adversaire: null, blancs: null, noirs: null, cadence: null, rythme: null, finie: false, detail: null };
    const partie = /^\/game\/(live|daily)\/(\d+)/.exec(chemin) || /^\/(live|daily)\/game\/(\d+)/.exec(chemin);
    if (partie) {
      page.mode = partie[1];
      page.partie = partie[2];
    } else if (/^\/(play|game)\/computer/.test(chemin)) page.mode = 'bot';
    else if (/^\/play(\/online)?(\/|$)/.test(chemin)) page.mode = 'salon';
    else if (/^\/puzzles\/rush/.test(chemin)) page.mode = 'puzzle-rush';
    else if (/^\/puzzles\/battle/.test(chemin)) page.mode = 'puzzle-battle';
    else if (/^\/(puzzles|daily-chess-puzzle|solo-chess)/.test(chemin)) page.mode = 'problemes';
    else if (/^\/(lessons?|learn|courses?)(\/|$)/.test(chemin)) page.mode = 'lecon';
    else if (/^\/(analysis|game\/review)/.test(chemin)) page.mode = 'analyse';
    else if (/^\/(drills|practice|openings|explorer|endgames|vision)/.test(chemin)) page.mode = 'entrainement';
    else if (/^\/variants/.test(chemin)) page.mode = 'variante';
    else if (/^\/(tournaments?|arena)(\/|$)/.test(chemin)) page.mode = 'tournoi';
    else if (/^\/(tv|events|watch|streamers)(\/|$)/.test(chemin)) page.mode = 'regarde';
    else if (/^\/(news|articles?|blog)(\/|$)/.test(chemin)) page.mode = 'lecture';
    else if (/^\/(home\/?)?$/.test(chemin)) page.mode = 'accueil';
    else if (/^\/member\//.test(chemin)) page.mode = 'profil';
    else if (/^\/(login|register|signup)/.test(chemin)) page.mode = 'connexion';

    const haut = joueurDans(zone('top'));
    const bas = joueurDans(zone('bottom'));
    // Partie lancée depuis le salon : l'adresse ne change pas toujours tout de suite.
    if (page.mode === 'salon' && haut && bas && horlogeEnMarche()) page.mode = 'live';

    if (page.mode === 'live' || page.mode === 'daily') {
      const infos = page.partie ? infosPartie(page.mode, page.partie) : null;
      const entetes = (infos && infos.game && infos.game.pgnHeaders) || {};
      Object.assign(page, cadence(entetes.TimeControl));
      if (page.mode === 'daily') page.rythme = 'daily';

      if (page.partie && (finAffichee() || (infos && infos.game && infos.game.isFinished))) finies.add(page.partie);
      page.finie = page.partie ? finies.has(page.partie) : finAffichee();

      const nous = moi();
      const cest = (j) => !!j && !!nous && j.nom.toLowerCase() === nous.toLowerCase();
      if (nous && haut && bas && !cest(haut) && !cest(bas)) {
        // La partie de quelqu'un d'autre.
        page.mode = 'regarde';
        page.blancs = entetes.White ? { nom: entetes.White, elo: entetes.WhiteElo ? String(entetes.WhiteElo) : null } : bas;
        page.noirs = entetes.Black ? { nom: entetes.Black, elo: entetes.BlackElo ? String(entetes.BlackElo) : null } : haut;
      } else {
        page.adversaire = cest(haut) ? bas : haut;
      }
    } else if (page.mode === 'bot') {
      page.adversaire = haut;
    } else if (page.mode === 'salon') {
      const choix = texte(premier(document, ['[data-cy="new-game-index-time-selector"]', '.time-selector-button-button', '.selector-button-button']));
      const c = /\d+\s*(?:\|\s*\d+|min|jours?|days?)/i.exec(choix);
      if (c) page.cadence = c[0];
    } else if (page.mode === 'problemes') {
      const score = texte(premier(document, ['.rating-score-component', '[data-cy="puzzle-rating"]', '.puzzle-rating-component']));
      const n = /\d{3,4}/.exec(score);
      if (n) page.detail = `Classement ${n[0]}`;
    } else if (page.mode === 'lecon' || page.mode === 'variante' || page.mode === 'entrainement') {
      page.detail = titreCourt();
    }

    const json = JSON.stringify(page);
    if (json !== dernier) {
      dernier = json;
      envoyer(page);
    }
  };

  setInterval(lire, 2000);
  setTimeout(lire, 500);
  for (const evenement of ['popstate', 'load']) window.addEventListener(evenement, () => setTimeout(lire, 300));
  // Navigation interne sans rechargement.
  for (const nom of ['pushState', 'replaceState']) {
    const original = history[nom];
    history[nom] = function (...args) {
      const resultat = original.apply(this, args);
      setTimeout(lire, 300);
      return resultat;
    };
  }
})();
