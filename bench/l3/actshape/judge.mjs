import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/app-actions.ts PARAM_* constants 240-242, tx 282, clip 298, isRecord 299,
// withoutDocRefs 493-495, shapeParam 498-516, APP_FILLED 519, compactParams 692-704, outcomeDetail with its parts 957-971,
// RESULT_NOTES and drawResultNotes 974-990, with src/shared/i18n/wire.ts isWireText 39-46), sha256-checked and assembled
// by run.py, and prints, per case, the harness wire line and the answer, separated by a tab. Host stubs: the translation
// table `APP_ACTION_ARGS_ENGLISH` and the create-session members `createSessionParams(language)` are the case's own, and
// `wireLocal(i18n, given, language)` returns the text the case put in the wire text's args.d, or the empty text (the port
// gets that text as `Drawn`). Answers (hex, `s` prefix):
//   P: JSON.stringify(compactParams(entry, language, depth, variants));
//   D: `~` or outcomeDetail(result, language);
//   N: JSON.stringify(drawResultNotes(result, language)).
// Domain checks (README KDs): the host passes JSON.stringify(value) text, so every number / key order / escape is
// canonical by construction (KD-1); no `__proto__` key and no lone surrogate in any input (KD-2); a case whose answer
// would hold a lone surrogate (a clip splitting a pair) is dropped and counted (KD-3); the create-session members are
// not integer-like keys (KD-4); `params.properties` is an object and `required` / `variants` are arrays or absent (KD-5).
const [source, data] = process.argv.slice(2);
const hexOf = text => 's' + Buffer.from(text, 'utf8').toString('hex');

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const lone = text => /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/.test(text);

function strings(value, out = []) {
  if (typeof value === 'string') out.push(value);
  else if (value !== null && typeof value === 'object') for (const [k, v] of Object.entries(value)) { out.push(k); strings(v, out); }
  return out;
}

function protoKey(value) {
  if (value === null || typeof value !== 'object') return false;
  return Object.entries(value).some(([k, v]) => k === '__proto__' || protoKey(v));
}

const integerKey = key => /^(0|[1-9][0-9]*)$/.test(key) && Number(key) < 2 ** 32 - 1;

function domain(i, ...values) {
  for (const value of values) {
    if (strings(value).some(lone)) throw new Error(`case ${i}: lone surrogate (KD-2)`);
    if (protoKey(value)) throw new Error(`case ${i}: __proto__ key (KD-2)`);
  }
}

let dropped = 0;
const language = c => (c.lang === 'K' ? 'ko' : 'en');

function answer(i, c) {
  if (c.op === 'P') {
    domain(i, c.params, c.english, c.create);
    const props = c.params.properties;
    if (props === null || typeof props !== 'object' || Array.isArray(props)) throw new Error(`case ${i}: properties (KD-5)`);
    for (const key of ['required', 'variants']) {
      if (key in c.params && !Array.isArray(c.params[key])) throw new Error(`case ${i}: ${key} is not an array (KD-5)`);
    }
    if (c.create !== null && Object.keys(c.create).some(integerKey)) throw new Error(`case ${i}: integer-like create key (KD-4)`);
    const create = c.name === 'request.create-session' ? (c.create ?? {}) : {};
    api.host(c.english, create);
    const params = JSON.stringify(c.params);
    const out = api.compactParams({ name: c.name, params: JSON.parse(params) }, language(c), c.depth, c.variants);
    const text = JSON.stringify(out);
    if (strings(out).some(lone)) { dropped += 1; return null; }
    const english = Object.entries(c.english).map(([k, v]) => `${hexOf(k)} ${hexOf(v)}`).join(' ');
    const wireCreate = c.name === 'request.create-session' && c.create !== null ? hexOf(JSON.stringify(c.create)) : '~';
    return `P ${hexOf(c.name)} ${hexOf(params)} ${Object.keys(c.english).length}${english ? ' ' + english : ''} ${c.lang} ${c.depth} ${c.variants ? 1 : 0} ${wireCreate}\t${hexOf(text)}`;
  }
  if (c.op === 'D') {
    domain(i, c.result);
    const text = JSON.stringify(c.result);
    const out = api.outcomeDetail(JSON.parse(text), language(c));
    if (out !== undefined && lone(out)) { dropped += 1; return null; }
    return `D ${hexOf(text)} ${c.lang}\t${out === undefined ? '~' : hexOf(out)}`;
  }
  if (c.op === 'N') {
    domain(i, c.result);
    const text = JSON.stringify(c.result);
    const value = JSON.parse(text);
    const drawn = [];
    for (const key of ['noteI18n', 'noticeI18n']) {
      const member = value !== null && typeof value === 'object' && !Array.isArray(value) ? value[key] : undefined;
      if (api.isWireText(member)) {
        drawn.push(typeof member.args?.d === 'string' ? member.args.d : '');
      } else drawn.push(null);
    }
    const drawnValue = api.drawResultNotes(value, 'ko');
    if (strings(drawnValue).some(lone)) { dropped += 1; return null; }
    const out = JSON.stringify(drawnValue);
    const word = d => (d === null ? '~' : hexOf(d));
    return `N ${hexOf(text)} ${word(drawn[0])} ${word(drawn[1])}\t${hexOf(out)}`;
  }
  throw new Error('op ' + c.op);
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const rows = [];
for (let i = 0; i < cases.length; i++) rows.push(answer(i, cases[i]) ?? '-');
console.log(rows.join('\n'));
console.error(`dropped ${dropped}`);
