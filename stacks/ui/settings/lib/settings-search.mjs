// The Settings search's matcher and ranking (docs/settings-search.md), over
// the entries of settings-index.mjs. Fuzzy as macOS and Spotlight are: each
// typed word must start a word, sit inside one, or spell a word's letters in
// order (an abbreviation such as "sr" for Sharp rim); a word of four letters
// or more that matches nothing anywhere may also be one typo off (an edit,
// a swap or a missing letter), and ranks below every clean match.

// Lower case, accents dropped, punctuation as spaces, and British spellings
// as the labels spell them.
export function normalize(text) {
  return String(text || '')
    .normalize('NFKD').replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/&/g, ' and ')
    .replace(/[^a-z0-9]+/g, ' ')
    .replace(/\bcolour/g, 'color')
    .replace(/\bgrey/g, 'gray')
    .trim();
}

export function queryWords(query) {
  const text = normalize(query);
  return text ? text.split(' ') : [];
}

// A normalized text and its words, split once per field (QML's JS engine is
// several times slower than node's, and every keystroke scores every entry).
function prepareText(text) {
  return { text, words: text ? text.split(' ') : [] };
}

// Tiers, best first. A word's score is its tier plus a small bonus for how
// tight or early the match is, always less than the gap to the next tier.
export const TIER = { exact: 100, prefix: 90, inside: 60, initials: 50, spelled: 35, typo: 20 };

// q spelled by runs of letters that each start a word, in order ("sr" for
// Sharp rim): the fewest runs it takes, or -1. Each word gives a prefix or
// nothing; longer prefixes are tried first.
function initialRuns(q, words, qi, wi) {
  if (qi === q.length) return 0;
  for (let k = wi; k < words.length; k++) {
    const w = words[k];
    let n = 0;
    while (n < w.length && qi + n < q.length && w[n] === q[qi + n]) n++;
    for (let take = n; take >= 1; take--) {
      const rest = initialRuns(q, words, qi + take, k + 1);
      if (rest >= 0) return rest + 1;
    }
  }
  return -1;
}

// q's letters in order inside w: how tightly (q's length over the span it
// covers, 0 .. 1), or -1.
function spelledIn(q, w) {
  let at = -1, first = -1;
  for (let i = 0; i < q.length; i++) {
    at = w.indexOf(q[i], at + 1);
    if (at < 0) return -1;
    if (i === 0) first = at;
  }
  return q.length / (at - first + 1);
}

// Within one edit, swap of neighbours, missing or extra letter.
function oneEditApart(a, b) {
  if (a === b) return true;
  const la = a.length, lb = b.length;
  if (Math.abs(la - lb) > 1) return false;
  let i = 0;
  while (i < la && i < lb && a[i] === b[i]) i++;
  if (la === lb) {
    if (a.slice(i + 1) === b.slice(i + 1)) return true;
    return i + 1 < la && a[i] === b[i + 1] && a[i + 1] === b[i] && a.slice(i + 2) === b.slice(i + 2);
  }
  return la > lb ? a.slice(i + 1) === b.slice(i) : a.slice(i) === b.slice(i + 1);
}

// A word one typo off q, or off q's length in its start (a word being
// typed): TIER.typo, else 0.
function typoScore(q, words) {
  for (const word of words) {
    for (let length = q.length - 1; length <= q.length + 1; length++) {
      if (length < 3 || length > word.length) continue;
      if (oneEditApart(q, word.slice(0, length))) return TIER.typo;
    }
  }
  return 0;
}

// One typed word against a normalized text (or one made by prepareText):
// its score, or 0. `loose` texts (labels, synonyms) take abbreviations and
// letters spelled out inside a word; long ones (hints, group and section
// names) only whole, started or inner words. `typos` allows one typo (the
// caller decides when).
export function scoreWord(q, text, { loose = true, typos = false } = {}) {
  const t = typeof text === 'string' ? prepareText(text) : text;
  if (!q || !t.text) return 0;
  const words = t.words;
  let best = 0;
  for (let k = 0; k < words.length; k++) {
    const w = words[k];
    // earlier words rank a little higher
    const early = Math.max(0, 4 - k);
    if (w === q) best = Math.max(best, TIER.exact + early);
    else if (w.startsWith(q)) best = Math.max(best, TIER.prefix + early + Math.min(4, (q.length / w.length) * 4));
    else if (q.length >= 3 && w.includes(q)) best = Math.max(best, TIER.inside + early);
  }
  if (best > 0) return best;
  if (loose && q.length >= 2) {
    const runs = initialRuns(q, words, 0, 0);
    if (runs > 0) return TIER.initials + 9 * (1 - (runs - 1) / q.length);
    if (q.length >= 3) {
      for (const w of words) {
        const tight = spelledIn(q, w);
        if (tight >= 0) best = Math.max(best, TIER.spelled + 9 * tight);
      }
      if (best > 0) return best;
    }
  }
  if (typos && q.length >= 4) return typoScore(q, words);
  return 0;
}

// How much each field counts. A row needs one typed word in its own fields
// (label, synonyms, hint); its group and section names only narrow ("tooltip
// radius" finds the tooltip's Body radius, "tooltip" alone not every tooltip
// row).
const WEIGHT = { label: 1, synonym: 0.95, hint: 0.55, group: 0.5, section: 0.4 };

function prepared(entry) {
  if (!entry._search) {
    entry._search = {
      label: prepareText(normalize(entry.label)),
      synonyms: (entry.synonyms || []).map(synonym => prepareText(normalize(synonym))),
      hint: prepareText(normalize(entry.hint)),
      group: prepareText(entry.kind === 'row' ? normalize(entry.group) : ''),
      section: prepareText(entry.kind === 'section' ? '' : normalize(entry.sectionLabel)),
    };
  }
  return entry._search;
}

// One word's best score in an entry's own fields and in its context.
function wordScore(q, s, typos) {
  let own = scoreWord(q, s.label, { typos }) * WEIGHT.label;
  for (const synonym of s.synonyms) own = Math.max(own, scoreWord(q, synonym, { typos }) * WEIGHT.synonym);
  own = Math.max(own, scoreWord(q, s.hint, { loose: false, typos }) * WEIGHT.hint);
  const context = Math.max(scoreWord(q, s.group, { loose: false, typos }) * WEIGHT.group,
                           scoreWord(q, s.section, { loose: false, typos }) * WEIGHT.section);
  return { own, context };
}

// An entry's total from its words' scores (wordScore each), or 0.
function entryScore(words, s, scores) {
  let total = 0, ownWords = 0;
  for (const { own, context } of scores) {
    if (own <= 0 && context <= 0) return 0;
    if (own > 0) ownWords++;
    total += Math.max(own, context);
  }
  if (ownWords === 0) return 0;
  // the whole query starting the label, or naming it
  const phrase = words.join(' ');
  if (s.label.text === phrase) total += 40;
  else if (s.label.text.startsWith(phrase)) total += 25;
  return total;
}

// The entries matching `query`, best first (page order among equals), at
// most `limit`. Each result is { entry, score }.
export function search(entries, query, limit = 50) {
  const words = queryWords(query);
  if (words.length === 0) return [];
  // Clean scores first; a word that matches nothing cleanly anywhere may
  // then be one typo off, scored again where it had nothing.
  const clean = words.map(() => false);
  const scored = entries.map(entry => {
    const s = prepared(entry);
    const scores = words.map((q, i) => {
      const score = wordScore(q, s, false);
      if (score.own > 0 || score.context > 0) clean[i] = true;
      return score;
    });
    return { entry, s, scores };
  });
  const typos = words.map((q, i) => !clean[i] && q.length >= 4);
  const results = [];
  scored.forEach(({ entry, s, scores }, order) => {
    words.forEach((q, i) => { if (typos[i]) scores[i] = wordScore(q, s, true); });
    const score = entryScore(words, s, scores);
    if (score > 0) results.push({ entry, score, order });
  });
  results.sort((a, b) => b.score - a.score || a.order - b.order);
  return results.slice(0, limit).map(({ entry, score }) => ({ entry, score }));
}
