(({route, selector, fullPage}) => {
  const visible = element => {
    if (!element) return false;
    const {width, height} = element.getBoundingClientRect();
    const {visibility} = getComputedStyle(element);
    return width > 0 && height > 0 && visibility !== 'hidden' && visibility !== 'collapse';
  };
  const mainContent = () => {
    const routeId = location.hash.startsWith('#!')
      ? location.hash.slice(2).split(/[?&]/, 1)[0].replaceAll('.', '')
      : '';
    const routeElement = routeId && document.getElementById(routeId);
    if (visible(routeElement)) return routeElement;
    const selectors = [
      '#region-main', 'main', '[role="main"]', '#content', '#main', '.d2l-page-main',
      '#viewSlider', '#NotesFinalesDefault', '#LeaDocumentsListe', '#MioDefault',
      '#DocMessageCollegeDefault', '#CollegeDefault',
    ];
    for (const candidate of selectors) {
      const element = document.querySelector(candidate);
      if (!visible(element)) continue;
      const {width, height} = element.getBoundingClientRect();
      if (width >= 320 && height >= 160) return element;
    }
    return document.body;
  };

  if (route) {
    const worker = window.Skytech?.Commun?.Controller?.ControllerWorker;
    if (typeof worker?.NaviguerPage !== 'function') return false;
    if (location.hash === `#!${route}`) {
      delete window.__studentScreenshotBefore;
      return true;
    }
    const current = mainContent();
    const before = {current, contents: current?.innerHTML, hash: location.hash};
    try {
      worker.NaviguerPage(route);
      window.__studentScreenshotBefore = before;
      return true;
    } catch {
      return false;
    }
  }

  const href = location.href;
  if (document.readyState !== 'complete' || !document.body) return {href};
  const status = performance.getEntriesByType('navigation')[0]?.responseStatus;
  if (status >= 400) return {href, error: 'http'};
  // Omnivox renders a visible loading overlay while an SPA view fetches data.
  // Do not freeze that intermediate spinner (for example Notes finales).
  const loading = [...document.querySelectorAll('.ovx-loader-overlay,.ovx-loader-box')].some(visible);
  if (loading) return {href, loading: true};
  const main = mainContent();
  const before = window.__studentScreenshotBefore;
  // Omnivox can change the hash before the new view is inserted.
  if (before && before.hash !== location.hash && before.current === main &&
      before.contents === main.innerHTML) return {href};

  if (fullPage) {
    const root = document.documentElement;
    return {href, rect: {x: 0, y: 0, width: root.scrollWidth, height: root.scrollHeight}};
  }
  let element = main;
  if (selector) {
    try { element = document.querySelector(selector); }
    catch { return {href, error: 'selector'}; }
  }
  if (!visible(element)) return {href, missingCrop: true};
  if (selector) element.scrollIntoView({block: 'nearest', inline: 'nearest', behavior: 'instant'});
  const rect = element.getBoundingClientRect();
  return {href, rect: {
    x: Math.max(0, Math.floor(rect.left + window.scrollX)),
    y: Math.max(0, Math.floor(rect.top + window.scrollY)),
    width: Math.ceil(rect.width),
    height: Math.ceil(rect.height),
  }};
})(__STUDENT_SCREENSHOT_INPUT__)
