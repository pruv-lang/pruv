import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/provider-accounts.ts REDACTED / everKeys / everKeysEscaped / redactProviderKeys
// .. failureTable, src/backend/requests/ai-result.ts AI_RESULT_BYTES / bytesOf / largestFit / isHighSurrogate /
// isLowSurrogate / alignOffset / fitSlice and src/backend/app-actions.ts RESULT_BYTES / isRecord / redactValue /
// shrinkPage / longValueText, assembled and sha256-checked by run.py, plus a glue tail) and prints, per case, the harness
// wire line and the answer, separated by a tab. The host side lives here: JSON.stringify of the live values is the text
// the port reads (an absent value is undefined and travels as the empty text), args.offset / offset travel only when they
// are safe integers (the port's Option<i64>), the module sets everKeys / everKeysEscaped are filled from the case's keys
// (the escaped forms the way addRedacted makes them), and `redact` is redactProviderKeys on both channels (README KD-2).
// Answers are JSON.stringify(shrinkPage(..)) and longValueText(..), `~` for undefined.
// Domain checks (README): no key of a redacted value holds a registered key or escaped form (jsonredact KD-1 stays out),
// values nest at most 100 deep (pkgs/json limit, jsonredact KD-3), no string holds a lone surrogate (jsonredact KD-4).
const [source, data] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const list = items => items.length ? items.map(k => 'k' + Buffer.from(k, 'utf8').toString('hex')).join(',') : '-';
const offsetWire = value => (Number.isSafeInteger(value) ? String(value) : 'n');

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const nesting = value => value !== null && typeof value === 'object'
  ? 1 + Math.max(0, ...Object.values(value).map(nesting)) : 0;
const strings = (value, out = []) => {
  if (typeof value === 'string') out.push(value);
  else if (value !== null && typeof value === 'object') {
    for (const [k, v] of Object.entries(value)) { if (!Array.isArray(value)) out.push(k); strings(v, out); }
  }
  return out;
};
const keysOf = (value, out = []) => {
  if (value !== null && typeof value === 'object') {
    for (const [k, v] of Object.entries(value)) { if (!Array.isArray(value)) out.push(k); keysOf(v, out); }
  }
  return out;
};
const lone = text => /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/.test(text);

function domain(i, values, forms) {
  for (const value of values) {
    if (value === undefined) continue;
    if (nesting(value) > 100) throw new Error(`case ${i}: nesting past the domain`);
    if (strings(value).some(lone)) throw new Error(`case ${i}: lone surrogate`);
    if (keysOf(value).some(key => forms.some(form => form && key.includes(form)))) throw new Error(`case ${i}: key holds a registered key`);
  }
}

function answer(i, c) {
  if (c.op === 'S') {
    const escaped = c.keys.map(k => JSON.stringify(k).slice(1, -1)).filter((e, n) => e !== c.keys[n]);
    domain(i, [c.reply, c.outcome], [...c.keys, ...escaped]);
    api.setKeys(c.keys, escaped);
    const args = 'argsOffset' in c ? { offset: c.argsOffset } : {};
    const outcome = 'outcome' in c ? JSON.stringify(c.outcome) : '';
    const reply = 'reply' in c ? JSON.stringify(c.reply) : '';
    const wire = `S ${c.screen ? 1 : 0} ${offsetWire(args.offset)} ${list(c.keys)} ${list(escaped)} ${hex(outcome)} ${hex(reply)}`;
    const shown = api.shrinkPage(c.reply, c.screen, args, c.outcome, api.redactProviderKeys);
    return `${wire}\t${shown === undefined ? '~' : hex(JSON.stringify(shown))}`;
  }
  if (c.op === 'L') {
    domain(i, [c.shown], []);
    const wire = `L ${offsetWire(c.offset)} ${hex(c.key)} ${hex(JSON.stringify(c.shown))}`;
    const text = api.longValueText(c.shown, c.offset, c.key);
    return `${wire}\t${text === undefined ? '~' : hex(text)}`;
  }
  throw new Error('op ' + c.op);
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
console.log(cases.map((c, i) => answer(i, c)).join('\n'));
