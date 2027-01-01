// Sans script, les quatre liens restent directement accessibles.
const nav = document.querySelector('.nav');
const toggle = nav.querySelector('.nav-toggle');
toggle.hidden = false;
toggle.addEventListener('click', () => {
  toggle.setAttribute('aria-expanded', toggle.getAttribute('aria-expanded') !== 'true');
});
function closeNavigation() {
  toggle.setAttribute('aria-expanded', 'false');
}
nav.addEventListener('keydown', event => {
  if (event.key === 'Escape' && toggle.getAttribute('aria-expanded') === 'true') {
    closeNavigation();
    toggle.focus();
  }
});
nav.addEventListener('focusout', event => {
  if (event.relatedTarget && !nav.contains(event.relatedTarget)) closeNavigation();
});
document.addEventListener('click', event => {
  if (!toggle.contains(event.target) && toggle.getAttribute('aria-expanded') === 'true') closeNavigation();
});

// Le choix reste modifiable, même si le navigateur reconnaît le système.
const ua = navigator.userAgent;
const action = document.getElementById('hero-action');
if (/Android|iPhone|iPad|Mobile/i.test(ua) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)) {
  action.firstElementChild.textContent = 'Installer sur mon ordi';
  action.querySelector('svg').remove();
  const mobileHint = document.querySelector('.install-heading .lead');
  mobileHint.textContent = 'Ouvre cette page sur ton ordinateur.';
  mobileHint.hidden = false;
  document.querySelector('.phone-url').hidden = false;
  for (const panel of document.querySelectorAll('.choices > .os-picker, .choices > .package')) panel.hidden = true;
} else {
  const id = /Windows NT/i.test(ua) ? 'windows' : /Macintosh/i.test(ua) ? 'macos' : /Linux/i.test(ua) && !/CrOS/i.test(ua) ? 'linux' : null;
  if (id) {
    const panel = document.getElementById(id);
    const preferred = document.querySelector(`.os-picker input[value="${id}"]`);
    preferred.checked = true;
    const download = panel.querySelector('a.primary');
    if (download) {
      action.href = download.href;
      action.firstElementChild.textContent = download.textContent;
    } else {
      action.firstElementChild.textContent = 'Installer sous Linux';
      action.addEventListener('click', () => { preferred.checked = true; });
    }
  }
}

// La coche indique qu'un portail est renseigné dans l'annuaire de l'app.
if (typeof schoolDirectory !== 'undefined') {
  const section = document.getElementById('ecoles');
  const finder = document.getElementById('finder');
  const input = document.getElementById('school-search');
  const results = document.getElementById('school-results');
  const status = document.getElementById('search-status');
  const schoolName = document.createElement('strong');
  const bridge = document.querySelector('.bridge');
  const portals = [...bridge.querySelectorAll('[data-portal]')];
  const logos = new Map(portals.map(item => [item.dataset.portal, item.querySelector('img')]));
  const allPlatforms = bridge.getAttribute('aria-label');
  let selectedSchool;

  const normalize = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '')
    .toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
  const schools = schoolDirectory.map(([name, portal, aliases]) => ({
    name, portal, key: normalize(name), words: normalize(`${name} ${aliases}`).split(' ')
  }));
  const institutions = typeof InstitutionSearch === 'function'
    ? new InstitutionSearch(schools.map(school => school.name)) : null;

  function portalIcon(portal) {
    const icon = logos.get(portal).cloneNode();
    icon.alt = '';
    return icon;
  }

  function showSchool(school) {
    selectedSchool = school;
    const portal = school?.portal;
    section.classList.toggle('is-verified', Boolean(portal));
    bridge.classList.toggle('paired', Boolean(portal));
    for (const item of portals) item.hidden = Boolean(portal) && item.dataset.portal !== portal;
    bridge.setAttribute('aria-label', portal ? `${logos.get(portal).alt} relié à ChatGPT, Claude, Gemini et Grok par student-mcp` : allPlatforms);
  }

  // Garder le nom complet visible pour un sigle ou quand le champ devient trop étroit.
  function updateSchoolName() {
    if (!selectedSchool) return;
    const fits = input.value === selectedSchool.name && input.scrollWidth <= input.clientWidth;
    schoolName.classList.toggle('sr-only', fits);
  }

  function confirmSchool(school) {
    results.replaceChildren();
    showSchool(school);
    status.classList.remove('sr-only');
    schoolName.textContent = school.name;
    updateSchoolName();
    if (school.portal) {
      status.replaceChildren(portalIcon(school.portal), schoolName, ` École intégrée · ${logos.get(school.portal).alt}`);
    } else {
      status.replaceChildren(schoolName, ` ${school.place} · Portail à configurer dans l’application.`);
    }
  }

  function selectSchool(school) {
    input.value = school.name;
    confirmSchool(school);
    if (matchMedia('(pointer: coarse)').matches) input.blur();
    else input.focus({ preventScroll: true });
  }

  function addResult(school) {
    const { name, portal } = school;
    const item = document.createElement('li');
    const button = document.createElement('button');
    const caption = document.createElement('span');
    caption.textContent = portal ? logos.get(portal).alt : `${school.place} · Portail à configurer`;
    button.type = 'button';
    button.setAttribute('aria-label', `${name}, ${caption.textContent}`);
    if (portal) button.append(portalIcon(portal));
    else button.className = 'school-without-portal';
    button.append(name, caption);
    button.addEventListener('click', () => selectSchool(school));
    item.append(button);
    results.append(item);
  }

  function searchSchools() {
    const query = normalize(input.value);
    const terms = query.split(' ');
    const matches = query.length < 2 ? [] : schools.filter(school =>
      terms.every(term => school.words.some(word => word.startsWith(term))));
    const exact = matches.find(school => school.key === query);
    // Un sigle ou un nom usuel unique peut être confirmé dès la saisie.
    // Un simple préfixe reste une suggestion, même avec un seul résultat.
    const unique = matches.length === 1 && matches[0].words.includes(query);
    if (exact || unique) {
      confirmSchool(exact || matches[0]);
      return;
    }
    showSchool(null);
    results.replaceChildren();
    if (query.length < 2) {
      status.classList.remove('sr-only');
      status.textContent = query ? 'Deux caractères minimum.' : '';
      return;
    }
    if (institutions && !institutions.request) {
      institutions.load().then(() => { if (!selectedSchool) searchSchools(); });
    }
    const rank = school => school.key.startsWith(query) ? 0 : school.words.includes(query) ? 1 : 2;
    matches.sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name, 'fr'));
    const displayed = matches.slice(0, 5);
    const imported = institutions?.find(query, 5 - displayed.length) || [];
    displayed.push(...imported.map(({n, place}) => ({name: n, place})));
    status.classList.toggle('sr-only', displayed.length > 0);
    status.textContent = displayed.length
      ? `${displayed.length} suggestion${displayed.length > 1 ? 's' : ''}`
      : 'Aucun établissement trouvé sous ce nom.';
    displayed.forEach(addResult);
  }

  if ('ResizeObserver' in window) new ResizeObserver(updateSchoolName).observe(input);
  input.addEventListener('input', searchSchools);
  finder.addEventListener('keydown', event => {
    if (event.isComposing) return;
    const buttons = [...results.querySelectorAll('button')];
    const index = buttons.indexOf(event.target);
    if (event.key === 'Escape') {
      event.preventDefault();
      input.value = '';
      searchSchools();
      input.focus();
    } else if (event.key === 'Enter' && event.target === input && selectedSchool) {
      event.preventDefault();
      selectSchool(selectedSchool);
    } else if (event.key === 'Enter' && event.target === input && buttons.length) {
      event.preventDefault();
      buttons[0].click();
    } else if (buttons.length && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
      event.preventDefault();
      const next = event.key === 'ArrowDown' ? index + 1 : index < 0 ? buttons.length - 1 : index - 1;
      (buttons[next] || input).focus();
    }
  });
  finder.hidden = false;
  searchSchools();
}

if (navigator.clipboard?.writeText) {
  const copy = document.getElementById('copy');
  const status = document.getElementById('copy-status');
  copy.hidden = false;
  copy.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(document.getElementById('command').textContent);
      status.textContent = 'Commande copiée.';
    } catch {
      status.textContent = 'Sélectionne la commande ci-dessus pour la copier.';
    }
  });
}

// Une entrée par élément, sans masquer le contenu en attendant le script.
if (matchMedia('(prefers-reduced-motion: no-preference)').matches && 'IntersectionObserver' in window) {
  const entrances = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add('arrive');
      entrances.unobserve(entry.target);
    }
  });
  const parts = '.step-copy, .campus-art, .bridge, .mcp-link, .scenarios, .faq-art, .answers, .install-heading img, .choices';
  for (const part of document.querySelectorAll(parts)) entrances.observe(part);
}
