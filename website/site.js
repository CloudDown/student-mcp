// Le choix reste modifiable, même si le navigateur reconnaît le système.
const ua = navigator.userAgent;
const action = document.getElementById('hero-action');
if (/Android|iPhone|iPad|Mobile/i.test(ua) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)) {
  action.firstElementChild.textContent = 'Installer sur mon ordi';
  action.querySelector('svg').remove();
  const mobileHint = document.querySelector('.install-heading .lead');
  mobileHint.textContent = 'Ouvre cette page sur ton ordinateur.';
  mobileHint.hidden = false;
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

// L’annuaire est celui de l’app. Une coche confirme une entrée, sans tester de compte.
if (typeof schoolDirectory !== 'undefined') {
  const section = document.getElementById('ecoles');
  const finder = document.getElementById('finder');
  const input = document.getElementById('school-search');
  const results = document.getElementById('school-results');
  const status = document.getElementById('search-status');
  const schoolName = document.getElementById('school-instruction');
  const defaultName = schoolName.textContent;
  const logos = [...document.querySelectorAll('#card-portals img')];
  const platformName = Object.fromEntries(logos.map(img => [img.dataset.portal, img.alt]));
  const platform = document.querySelector('#card-portals span');
  const bridge = document.querySelector('.bridge');
  const portals = bridge.querySelectorAll('[data-portal]');
  const allPlatforms = bridge.getAttribute('aria-label');
  let selectedSchool;

  const normalize = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '')
    .toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
  const schools = schoolDirectory.map(([name, portal, aliases]) => ({
    name, portal, key: normalize(name), words: normalize(`${name} ${aliases}`).split(' ')
  }));

  function showSchool(school) {
    selectedSchool = school;
    const portal = school?.portal;
    const label = platformName[portal] || '';
    section.classList.toggle('is-verified', Boolean(school));
    schoolName.textContent = school?.name || defaultName;
    schoolName.classList.toggle('long-name', schoolName.textContent.length > 32);
    platform.textContent = label;
    for (const logo of logos) {
      logo.hidden = Boolean(school) && logo.dataset.portal !== portal;
      logo.alt = school ? '' : platformName[logo.dataset.portal];
    }
    bridge.classList.toggle('paired', Boolean(school));
    for (const item of portals) item.hidden = Boolean(school) && item.dataset.portal !== portal;
    bridge.setAttribute('aria-label', school ? `${label} relié à ChatGPT, Claude, Gemini et Grok par student-mcp` : allPlatforms);
  }

  function confirmSchool(school) {
    results.replaceChildren();
    showSchool(school);
    status.classList.remove('sr-only');
    status.textContent = `École intégrée · ${platformName[school.portal]}`;
  }

  function addResult(school) {
    const { name, portal } = school;
    const item = document.createElement('li');
    const button = document.createElement('button');
    const caption = document.createElement('span');
    const logo = logos.find(img => img.dataset.portal === portal).cloneNode();
    logo.alt = '';
    logo.hidden = false;
    caption.textContent = platformName[portal];
    button.type = 'button';
    button.setAttribute('aria-label', `${name}, ${caption.textContent}`);
    button.append(logo, name, caption);
    button.addEventListener('click', () => {
      input.value = name;
      confirmSchool(school);
      if (matchMedia('(pointer: coarse)').matches) input.blur();
      else input.focus({ preventScroll: true });
    });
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
    status.classList.toggle('sr-only', matches.length > 0);
    if (query.length < 2) {
      status.textContent = query ? 'Deux caractères minimum.' : '';
      return;
    }
    if (!matches.length) {
      status.textContent = 'Aucun établissement trouvé sous ce nom.';
      return;
    }
    const rank = school => school.key.startsWith(query) ? 0 : school.words.includes(query) ? 1 : 2;
    matches.sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name, 'fr'));
    status.textContent = matches.length > 5 ? `5 résultats sur ${matches.length}` :
      `${matches.length} résultat${matches.length > 1 ? 's' : ''}`;
    matches.slice(0, 5).forEach(addResult);
  }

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
      input.value = selectedSchool.name;
      if (matchMedia('(pointer: coarse)').matches) input.blur();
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

// Le scénario de biologie part de 47 points sur 60 et d’un examen sur 40.
const target = document.getElementById('target');
function showGrade() {
  const goal = target.valueAsNumber;
  const label = `${goal}\u00a0%`;
  target.setAttribute('aria-valuetext', label);
  document.getElementById('target-mark').textContent = label;
  document.getElementById('target-value').textContent = label;
  const answer = document.getElementById('grade-answer');
  const detail = document.getElementById('grade-detail');
  const remaining = goal - 47;
  const score = answer.querySelector('strong');
  if (remaining > 40) {
    score.textContent = '87\u00a0%';
    answer.replaceChildren('La meilleure note finale possible est ', score, '.');
    detail.textContent = 'Tu as 47 points sur 60. Même avec 40 sur 40 à l’examen, tu arriverais à 87 points sur 100.';
  } else {
    score.textContent = `${(remaining * 100 / 40).toLocaleString('fr-CA')}\u00a0% à l’examen final`;
    answer.replaceChildren('Il te faut ', score, '.');
    detail.textContent = `Tu as déjà 47 points sur 60. Il te manque ${remaining} points sur les 40 que vaut l’examen.`;
  }
}
target.addEventListener('input', showGrade);
showGrade();
target.closest('label').hidden = false;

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
