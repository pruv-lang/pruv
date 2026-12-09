import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/provider-accounts.ts REDACTED / everKeys / everKeysEscaped / redactProviderKeys
// .. failureTable and src/backend/app-actions.ts SECRET_KEY / isRecord / redactValue / maskSecrets, assembled and
// sha256-checked by run.py, plus a glue tail) and prints, per case, the harness wire line and the answer, separated by
// a tab. The host side lives here: JSON.stringify(value) is the text the port reads, the module sets everKeys /
// everKeysEscaped are filled from the case's keys (the escaped forms the way addRedacted makes them), and the answer is
// JSON.stringify of the result.
// Known differences: KD-1 the port writes the redacted members in input order with every key (Object.fromEntries keeps
// the first place of a repeated key with the last value and moves integer-like keys first). The spec run is the same
// lines with the fromEntries of redactValue swapped for an order-keeping pair list; every case is answered by the spec,
// and a case where JS and the spec differ must be explained by KD-1 (JSON.parse of the spec text, which applies the
// same first-place / last-value / integer-first rules, gives the JS text), else the run stops. KD-3: a value nested
// deeper than 128 is past pkgs/json, the port answers None (`~`). `--count` reports both counts.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const list = items => items.length ? items.map(k => 'k' + Buffer.from(k, 'utf8').toString('hex')).join(',') : '-';

class Pairs { constructor(entries) { this.entries = entries; } }
globalThis.PAIRS = entries => new Pairs(entries);
const write = value => value instanceof Pairs
  ? '{' + value.entries.map(([k, v]) => JSON.stringify(k) + ':' + write(v)).join(',') + '}'
  : Array.isArray(value) ? '[' + value.map(write).join(',') + ']' : JSON.stringify(value);

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
let swaps = 0;
const specJavascript = javascript.split('\n').map(line => {
  if (!line.includes('return Object.fromEntries(Object.entries(value).map(([key, item]) => {')) return line;
  swaps++;
  return line.replace('Object.fromEntries(', 'globalThis.PAIRS(');
}).join('\n');
if (swaps !== 1) throw new Error(`KD-1 swaps matched ${swaps} lines, expected 1`);
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const nesting = value => value !== null && typeof value === 'object'
  ? 1 + Math.max(0, ...Object.values(value).map(nesting)) : 0;

function answer(c, a, spec) {
  const text = JSON.stringify(c.value);
  const deep = nesting(c.value) > 128;
  if (c.op === 'R') {
    const escaped = c.keys.map(k => JSON.stringify(k).slice(1, -1)).filter((e, i) => e !== c.keys[i]);
    a.setKeys(c.keys, escaped);
    const wire = `R ${c.redactKeys ? 1 : 0} ${list(c.keys)} ${list(escaped)} ${hex(text)}`;
    if (spec && deep) return [wire, '~'];
    const out = a.redactValue(c.value, a.redactProviderKeys, 0, c.redactKeys);
    return [wire, hex(spec ? write(out) : JSON.stringify(out))];
  }
  if (c.op === 'M') {
    if (spec && deep) return [`M ${hex(text)}`, '~'];
    return [`M ${hex(text)}`, hex(JSON.stringify(a.maskSecrets(c.value)))];
  }
  throw new Error('op ' + c.op);
}

const unhex = h => (h === '-' || h === '~' ? h : Buffer.from(h, 'hex').toString('utf8'));
const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let kd1 = 0;
let kd3 = 0;
for (const [i, c] of cases.entries()) {
  const [wire, js] = answer(c, api, false);
  const [, spec] = answer(c, specApi, true);
  if (spec === '~') kd3 += 1;
  else if (js !== spec) {
    if (JSON.stringify(JSON.parse(unhex(spec))) !== unhex(js)) throw new Error(`case ${i}: JS and the spec differ beyond KD-1`);
    kd1 += 1;
  }
  lines.push(`${wire}\t${spec}`);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd1-differ ${kd1}, kd3 ${kd3}`);
