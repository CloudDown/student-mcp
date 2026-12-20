// Le choix reste modifiable, même si le navigateur reconnaît le système.
const ua = navigator.userAgent;
const action = document.getElementById('hero-action');
if (/Android|iPhone|iPad|Mobile/i.test(ua) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)) {
  action.firstElementChild.textContent = 'Installer sur mon ordi';
  action.querySelector('svg').remove();
  document.querySelector('.install-heading .lead').textContent = 'Ouvre cette page sur ton ordinateur pour installer l’app.';
  if (location.protocol === 'https:' && navigator.share) {
    const share = document.getElementById('share-install');
    const status = document.getElementById('share-status');
    const url = new URL(location.href);
    url.search = '';
    url.hash = 'installer';
    share.hidden = false;
    share.addEventListener('click', async () => {
      status.textContent = '';
      try {
        await navigator.share({ title: 'Installer student-mcp', url: url.href });
      } catch (error) {
        if (error.name !== 'AbortError') status.textContent = 'Copie l’adresse de cette page depuis ton navigateur.';
      }
    });
  }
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

const topics = document.querySelector('.topics');
const question = document.querySelector('.question');
const answer = document.getElementById('example-answer');
const result = answer.querySelector('strong');
const detail = answer.querySelector('span');
const excerpt = document.getElementById('excerpt');
const file = document.querySelector('.example-file');
const prop = document.querySelector('.graduate .prop');
const examples = {
  remise: [question.textContent, result.textContent, detail.textContent, prop.src],
  consigne: ['Que mettre dans mon rapport\u00a0?', 'Un tableau et un paragraphe.', 'Présente tes résultats et explique les écarts observés.', 'assets/crayon.webp'],
  document: ['Que faut-il mesurer au labo\u00a0?', 'La masse des échantillons.', 'Compare les valeurs avant et après immersion.', 'assets/fiole.webp'],
};
function showExample() {
  const topic = topics.querySelector(':checked').value;
  [question.textContent, result.textContent, detail.textContent, prop.src] = examples[topic];
  for (const passage of excerpt.querySelectorAll('mark')) {
    passage.classList.toggle('highlight', passage.dataset.topic === topic);
  }
}
const motion = matchMedia('(prefers-reduced-motion: no-preference)');
topics.addEventListener('change', () => {
  showExample();
  if (!motion.matches || !question.animate) return;
  question.animate([{ opacity: .3, transform: 'translateX(8px)' }, {}], { duration: 220, easing: 'ease-out' });
  answer.animate([{ opacity: .2, transform: 'translateY(10px)' }, {}], { duration: 300, delay: 80, fill: 'backwards', easing: 'ease-out' });
  document.querySelector('.graduate').animate([{}, { transform: 'rotate(-8deg) translateY(-6px)' }, {}], { duration: 470, easing: 'ease-in-out' });
  prop.animate([{ opacity: 0, transform: 'translateY(12px) rotate(-20deg) scale(.7)' }, {}], { duration: 340, easing: 'ease-out' });
});
showExample();
topics.hidden = false;
if (excerpt.showModal) {
  file.querySelector('small').textContent = 'Voir l’extrait du PDF';
  file.setAttribute('aria-haspopup', 'dialog');
  file.addEventListener('click', event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    excerpt.showModal();
  });
}

// Le raccourci, l’annuaire et les boutons radio mènent au même exemple.
const portalChoices = document.querySelector('.portals');
function selectPortal(hash, focus = false) {
  if (!hash.startsWith('#portal-')) return;
  const choice = document.getElementById(hash.slice(1))?.querySelector('input[name="portal"]');
  if (!choice) return;
  choice.checked = true;
  if (focus) {
    choice.focus({ preventScroll: true });
    portalChoices.scrollIntoView({ block: 'nearest' });
  }
}
for (const link of document.querySelectorAll('.bridge a[href^="#portal-"]')) {
  link.addEventListener('click', () => selectPortal(link.hash));
}
selectPortal(location.hash);
window.addEventListener('hashchange', () => selectPortal(location.hash));

// La vitrine cherche dans un instantané public. Aucune requête au portail.
if (typeof schoolDirectory !== 'undefined') {
  const finder = document.getElementById('finder');
  const input = document.getElementById('school-search');
  const results = document.getElementById('school-results');
  const status = document.getElementById('search-status');
  const hint = status.textContent;
  const platformName = { moodle: 'Moodle', omnivox: 'Omnivox', brightspace: 'Brightspace', canvas: 'Canvas' };
  const normalize = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[’‘]/g, "'").toLowerCase().trim();
  const schools = schoolDirectory.map(([name, portal, aliases]) => ({
    name, portal, key: normalize(name), words: normalize(`${name} ${aliases}`).split(/[\s-]+/)
  }));
  function searchSchools() {
    results.replaceChildren();
    const query = normalize(input.value);
    if (query.length < 2) {
      status.textContent = query ? 'Tape au moins deux caractères.' : hint;
      return;
    }
    const terms = query.split(/[\s-]+/).filter(Boolean);
    const matches = schools.filter(s => terms.length && terms.every(term => s.words.some(word => word.startsWith(term))));
    const rank = school => school.key === query ? 0 : school.key.startsWith(query) ? 1 : school.words.includes(query) ? 2 : 3;
    matches.sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name, 'fr'));
    status.textContent = !matches.length ? 'Aucun résultat. Si ton portail utilise une des quatre plateformes, tu peux saisir son adresse dans l’app.' :
      matches.length > 5 ? `5 résultats sur ${matches.length}. Précise ta recherche pour en voir moins.` :
      `${matches.length} établissement${matches.length > 1 ? 's' : ''} dans l’annuaire.`;
    for (const {name, portal} of matches.slice(0, 5)) {
      const item = document.createElement('li');
      const button = document.createElement('button');
      const caption = document.createElement('span');
      button.type = 'button';
      button.setAttribute('aria-label', `${name}, ${platformName[portal]}`);
      button.append(name, caption);
      caption.textContent = platformName[portal];
      button.addEventListener('click', () => {
        input.value = name;
        results.replaceChildren();
        status.textContent = `${name} utilise ${platformName[portal]} selon l’annuaire.`;
        selectPortal(`#portal-${portal}`, true);
      });
      item.append(button);
      results.append(item);
    }
  }
  input.addEventListener('input', searchSchools);
  finder.addEventListener('keydown', event => {
    const buttons = [...results.querySelectorAll('button')];
    if (!buttons.length || event.isComposing) return;
    const index = buttons.indexOf(event.target);
    if (event.key === 'Escape') {
      event.preventDefault();
      input.value = '';
      searchSchools();
      input.focus();
    } else if (event.key === 'Enter' && event.target === input) {
      event.preventDefault();
      buttons[0].click();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const next = event.key === 'ArrowDown' ? index + 1 : index < 0 ? buttons.length - 1 : index - 1;
      (buttons[next] || input).focus();
    }
  });
  finder.hidden = false;
}

// Cas fictif : 47 points déjà acquis, 40 encore en jeu. Aucune note personnelle.
const target = document.getElementById('target');
const gradeAnswer = document.getElementById('grade-answer');
function showGrade() {
  const goal = target.valueAsNumber;
  const label = `${goal}\u00a0%`;
  target.setAttribute('aria-valuetext', label);
  document.getElementById('target-mark').textContent = label;
  document.querySelector('.target span').textContent = label;
  const needed = (goal - 47) * 100 / 40;
  const score = gradeAnswer.querySelector('strong');
  score.textContent = needed > 100 ? '87\u00a0%' : `${needed.toLocaleString('fr-CA')}\u00a0%`;
  gradeAnswer.replaceChildren(score, needed > 100 ? ' au maximum.' : ' à l’examen final.');
}
target.addEventListener('input', showGrade);
showGrade();
target.closest('label').hidden = false;

// Un seul fichier par assistant. La légende suit aussi les sauts dans le lecteur natif.
const video = document.querySelector('.guide video');
const guidePath = document.getElementById('guide-path');
const guideLinks = document.querySelectorAll('.guide-links a');
const defaultPath = guidePath.textContent;
const chapters = document.querySelector('.chapters');
const chapterButtons = [...chapters.querySelectorAll('button')];
let guide = document.querySelector('.guide-links [aria-current]');
function showChapter() {
  const { form, chat, path, setup } = guide.dataset;
  const index = video.currentTime >= Number(chat) ? 2 : video.currentTime >= Number(form) ? 1 : 0;
  const caption = [
    path || defaultPath,
    setup,
    'Dans le chat, demande : « Utilise student-mcp. Qu’est-ce que j’ai à remettre cette semaine ? »'
  ][index];
  if (guidePath.textContent === caption) return;
  guidePath.textContent = caption;
  for (const button of chapterButtons) button.removeAttribute('aria-current');
  chapterButtons[index].setAttribute('aria-current', 'step');
}
let pendingSeek;
function playGuide() {
  video.play().catch(() => { /* Les commandes natives restent disponibles. */ });
}
async function jumpTo(seconds) {
  pendingSeek?.abort();
  // Sur un serveur sans requêtes HTTP Range, le lecteur reçoit le fichier
  // entier mais refuse les sauts. Une URL locale rétablit la navigation.
  if (seconds && video.src.startsWith('http') &&
      (!video.seekable.length || video.seekable.end(0) < seconds)) {
    const request = new AbortController();
    pendingSeek = request;
    chapters.setAttribute('aria-busy', 'true');
    try {
      const response = await fetch(guide.href, { signal: request.signal });
      if (response.ok) {
        const blob = await response.blob();
        if (request.signal.aborted) return;
        video.src = URL.createObjectURL(blob);
      }
    } catch {
      if (request.signal.aborted) return;
      // Le lecteur garde sa source initiale si la copie locale est indisponible.
    } finally {
      if (pendingSeek === request) {
        pendingSeek = null;
        chapters.removeAttribute('aria-busy');
      }
    }
  }
  video.currentTime = seconds;
  showChapter();
  playGuide();
}
for (const [index, button] of chapterButtons.entries()) {
  button.addEventListener('click', () => {
    jumpTo(Number([0, guide.dataset.form, guide.dataset.chat][index]));
  });
}
video.addEventListener('timeupdate', showChapter);
chapters.hidden = false;

function selectGuide(link) {
  pendingSeek?.abort();
  document.querySelector('input[name="mode"][value="web"]').checked = true;
  if (guide !== link) {
    guide.removeAttribute('aria-current');
    guide = link;
    guide.setAttribute('aria-current', 'true');
    video.poster = guide.href.replace(/\.mp4$/, '.webp');
    if (video.src.startsWith('blob:')) URL.revokeObjectURL(video.src);
    video.src = guide.href;
    document.getElementById('guide-name').textContent = `Guide vidéo de ${guide.textContent}`;
    showChapter();
  }
  playGuide();
}
for (const link of document.querySelectorAll('.bridge a[data-guide]')) {
  link.addEventListener('click', event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    selectGuide(document.getElementById(`guide-${link.dataset.guide}`));
  });
}
for (const link of guideLinks) {
  link.addEventListener('click', event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    selectGuide(link);
  });
}
document.querySelector('.mode-picker').addEventListener('change', () => {
  pendingSeek?.abort();
  video.pause();
});
document.querySelector('.mode-copy a[href="#questions"]').addEventListener('click', () => {
  document.querySelector('.answers details').open = true;
});

if (navigator.clipboard?.writeText) {
  for (const button of document.querySelectorAll('.copy-question')) {
    const prompt = button.parentElement.querySelector('.prompt');
    const label = button.textContent;
    let reset;
    button.hidden = false;
    button.setAttribute('aria-live', 'polite');
    button.closest('.scenario').addEventListener('input', () => { button.textContent = label; });
    button.addEventListener('click', async () => {
      clearTimeout(reset);
      try {
        await navigator.clipboard.writeText(prompt.textContent);
        button.textContent = 'Question copiée';
      } catch {
        window.getSelection().selectAllChildren(prompt);
        button.textContent = 'Question sélectionnée';
      }
      reset = setTimeout(() => { button.textContent = label; }, 2200);
    });
  }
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
if (motion.matches && 'IntersectionObserver' in window) {
  const entrances = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add('arrive');
      entrances.unobserve(entry.target);
    }
  });
  const parts = '.bridge nav, .wrap h2, .wrap > .lead, .tour-intro p, .catalog-intro p, .finder, .portals, .steps, .mode-picker, .mode-copy, .answers, .install-heading img, .install-heading p, .choices';
  for (const part of document.querySelectorAll(parts)) entrances.observe(part);
}
