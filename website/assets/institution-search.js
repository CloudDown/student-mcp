(() => {
  const dataUrl = new URL('institutions.js', document.currentScript.src);
  const normalize = value => value.normalize('NFKD').replace(/\p{M}/gu, '')
    .toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
  let loading;

  function loadData() {
    loading ??= new Promise(resolve => {
      const script = document.createElement('script');
      script.src = dataUrl.href;
      script.onload = () => resolve(globalThis.institutionDirectoryData || {});
      script.onerror = () => resolve({});
      document.head.append(script);
    });
    return loading;
  }

  globalThis.InstitutionSearch = class {
    constructor(knownNames) {
      this.knownNames = new Set(knownNames.map(normalize));
      this.entries = [];
      this.request = null;
      this.query = '';
      this.matches = [];
    }

    load() {
      this.request ??= loadData().then(directory => {
        for (const [code, country] of Object.entries(directory)) {
          const countryWords = `${code} ${country.name} ${country.aliases}`;
          const seen = new Set();
          for (const [n, city, region, aliases = ''] of [...country.secondary, ...country.higher]) {
            const name = normalize(n);
            const place = [city, region, code].filter(Boolean).join(', ');
            const identity = `${name}|${normalize(place)}`;
            if (this.knownNames.has(name) || seen.has(identity)) continue;
            seen.add(identity);
            const words = normalize(`${name} ${aliases} ${place} ${country.regions[region] || ''} ${countryWords}`).split(' ');
            this.entries.push({n, place, name, words});
          }
        }
        this.query = '';
      });
      return this.request;
    }

    find(value, limit = 6) {
      const query = normalize(value);
      if (query.length < 2 || limit <= 0) return [];
      if (query !== this.query) {
        const terms = query.split(' ');
        const buckets = [[], [], [], []];
        for (const entry of this.entries) {
          if (buckets.every(bucket => bucket.length >= 6)) break;
          if (!terms.every(term => entry.words.some(word => word.startsWith(term)))) continue;
          const rank = entry.name === query ? 0 : entry.name.startsWith(query) ? 1 :
            entry.words[0] === terms[0] ? 2 : 3;
          if (buckets[rank].length < 6) buckets[rank].push(entry);
        }
        this.query = query;
        this.matches = buckets.flat().slice(0, 6);
      }
      return this.matches.slice(0, limit);
    }
  };
})();
