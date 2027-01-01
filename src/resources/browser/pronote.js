// Captures the initial Pronote protocol responses and session endpoint before
// the page code consumes them. Only JSON responses from /appelfonction/.
(() => {
  const store = window.__studentMcpPronote = window.__studentMcpPronote || {responses: {}, endpoint: ''};
  const isApi = url => /(?:^|\/)(?:appelfonction|appelpolling)\//.test(String(url));
  const endpoint = url => {
    try {
      const parsed = new URL(String(url), location.href);
      const match = parsed.pathname.match(/^(.*?)\/(?:appelfonction|appelpolling)\//);
      if (match) store.endpoint = parsed.origin + match[1];
    } catch {}
  };
  const record = (url, text) => {
    endpoint(url);
    try {
      const parsed = JSON.parse(text);
      const id = parsed && (parsed.id || parsed.nom);
      if (id === 'FonctionParametres' || id === 'ParametresUtilisateur' || id === 'Authentification') {
        store.responses[id] = parsed;
      }
    } catch {}
  };
  const open = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function(method, url) {
    try { this.__studentMcpUrl = String(url); } catch {}
    return open.apply(this, arguments);
  };
  const send = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function(body) {
    try {
      this.addEventListener('load', () => {
        try {
          const url = String(this.__studentMcpUrl || '');
          if (isApi(url) && (this.responseType === '' || this.responseType === 'text')) {
            record(url, this.responseText);
          }
        } catch {}
      });
    } catch {}
    return send.apply(this, arguments);
  };
  const originalFetch = window.fetch;
  if (typeof originalFetch === 'function') {
    window.fetch = async function(input, init) {
      const response = await originalFetch.apply(this, arguments);
      try {
        const url = String((input && input.url) || input || '');
        if (isApi(url)) {
          response.clone().text().then(text => record(url, text)).catch(() => {});
        }
      } catch {}
      return response;
    };
  }
})();
