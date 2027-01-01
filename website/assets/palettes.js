// Les mêmes nuanciers servent au menu de la vitrine et au comparateur.
const paletteRoot = new URL('../', document.currentScript.src);
const palettes = [
  [1, 'Originale', '#ffda43', '#40dfcd'],
  [2, 'Vanille', '#fff0bc', '#b9dfff'],
  [3, 'Ciel', '#d7ecff', '#ffcca5'],
  [4, 'Pêche', '#ffe3d4', '#0066cc'],
  [5, 'Vanille', '#fff0bc', '#b9dfff'],
  [6, 'Miel', '#ffe394', '#aed9ff'],
  [7, 'Riviera', '#a4eadf', '#ffcd93'],
  [8, 'Sorbet', '#ffbda6', '#bceee1'],
  [9, 'Lavande', '#dcd3ff', '#ffd698'],
  [10, 'Soleil', '#ffce55', '#94e4e0'],
  [11, 'Lagon', '#96d7ff', '#ffe499'],
  [12, 'Pistache', '#d6ee9e', '#adcfff'],
  [13, 'Framboise', '#ffbfd6', '#b6dcff'],
  [14, 'Papier', '#fff6e6', '#c8d9f9'],
  [15, 'Crépuscule', '#ffcf93', '#c8baff'],
].map(([number, name, banner, demo, layout = 'commun']) => ({
  number, name, banner, demo, layout,
  url: new URL(`version-${number}/index.html`, paletteRoot),
  title: `V${number} ${name}`
}));

function paletteLink(palette) {
  const link = document.createElement('a');
  link.href = palette.url;
  link.title = palette.title;
  link.setAttribute('aria-label', palette.title);
  link.dataset.layout = palette.layout;
  link.textContent = 'V' + palette.number;
  link.style.setProperty('--banner', palette.banner);
  link.style.setProperty('--demo', palette.demo);
  return link;
}

// Conserver les couleurs actuelles pendant le chargement, même si on
// parcourt plusieurs palettes avant la fin de la première requête.
function switchPaletteStyles(sheet, url) {
  const href = new URL('palette.css', url).href;
  const pending = sheet.ownerDocument.getElementById('next-palette');
  if (pending?.href === href) return;
  pending?.remove();
  if (sheet.href === href) return;

  const next = sheet.cloneNode();
  next.id = 'next-palette';
  next.href = href;
  next.addEventListener('load', () => {
    if (!next.isConnected) return;
    sheet.remove();
    next.id = 'palette';
  }, { once: true });
  next.onerror = () => next.remove();
  sheet.after(next);
}
