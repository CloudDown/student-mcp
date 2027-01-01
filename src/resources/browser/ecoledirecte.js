// Runs only on the connected EcoleDirecte page. Uses the site's own stored token;
// never accepts a caller-supplied token or origin.
async function ecoleDirecteRequest(input) {
  if (location.origin !== input.origin) return {error: 'reconnect'};
  let store;
  try {
    store = JSON.parse(localStorage.getItem('credentials') || 'null');
  } catch { return {error: 'reconnect'}; }
  const payload = store && store.payload;
  if (!payload || typeof payload.authToken !== 'string' || payload.authToken.length < 20) {
    return {error: 'reconnect'};
  }
  const headers = {
    Accept: 'application/json',
    'Content-Type': 'application/x-www-form-urlencoded',
    'X-Token': payload.authToken
  };
  if (typeof payload.twoFAToken === 'string' && payload.twoFAToken) {
    headers['2FA-Token'] = payload.twoFAToken;
  }
  let response;
  try {
    response = await fetch('https://api.ecoledirecte.com/v3/' + input.path + '?verbe=get&v=4.104.9', {
      method: 'POST',
      headers,
      credentials: 'include',
      redirect: 'manual',
      body: 'data=' + encodeURIComponent(JSON.stringify(input.body || {})),
      signal: AbortSignal.timeout(25000)
    });
  } catch { return {error: 'transport'}; }
  if (response.type === 'opaqueredirect') return {error: 'reconnect'};
  const token = response.headers.get('X-Token');
  if (token && token !== payload.authToken) {
    payload.authToken = token;
    payload.authTokenDate = Date.now();
    try { localStorage.setItem('credentials', JSON.stringify(store)); } catch {}
  }
  if (!response.ok) return {status: response.status, error: 'http'};
  const reader = response.body && response.body.getReader();
  const chunks = [];
  let size = 0;
  if (reader) {
    for (;;) {
      const {done, value} = await reader.read();
      if (done) break;
      size += value.length;
      if (size > input.limit) { await reader.cancel(); return {error: 'limit'}; }
      chunks.push(value);
    }
  }
  const bytes = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) { bytes.set(chunk, offset); offset += chunk.length; }
  return {status: response.status, text: new TextDecoder().decode(bytes)};
}

function ecoleDirecteIdentity() {
  try {
    const store = JSON.parse(localStorage.getItem('accounts') || 'null');
    const payload = store && store.payload;
    const accounts = Array.isArray(payload && payload.accounts) ? payload.accounts : [];
    const current = accounts.find(item => item.current) || accounts.find(item => item.main) || accounts[0];
    if (!current || !Number.isInteger(Number(current.id))) return '';
    const credentials = JSON.parse(localStorage.getItem('credentials') || 'null');
    const token = credentials && credentials.payload && credentials.payload.authToken;
    if (typeof token !== 'string' || token.length < 20) return '';
    return JSON.stringify({
      id: Number(current.id),
      type: typeof current.typeCompte === 'string' ? current.typeCompte : 'E',
      name: [current.prenom, current.nom].filter(Boolean).join(' ') || current.identifiant || '',
      login: typeof current.identifiant === 'string' ? current.identifiant : '',
      school: typeof current.nomEtablissement === 'string' ? current.nomEtablissement : ''
    });
  } catch { return ''; }
}
