import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/app-actions.ts isRecord / clipBytes / limited / keepResult / KEY_FIELD /
// keyFields, assembled and sha256-checked by run.py) and prints, per case, the harness wire line and the answer,
// separated by a tab. The host side lives here: JSON.stringify(value) is the text the port reads, and the `extra`
// object of limited goes over as its members text.
// Known difference (KD-3): the port reads the text with pkgs/json, which stops at 128 levels of nesting, so a value
// nested deeper has no key fields. The spec run is the same lines with keyFields(result, ...) answering undefined for
// such a value; a case with `kd: true` is answered by the spec, every other case must get the same answer from both
// (an unexplained difference stops the run). `--count` reports the kd cases where JS and the spec differ.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
let swaps = 0;
const specJavascript = javascript.split('\n').map(line => {
  if (!line.includes('keyFields(result, keyBytes)')) return line;
  swaps++;
  return line.replace('keyFields(result, keyBytes)', '(globalThis.TOO_DEEP ? undefined : keyFields(result, keyBytes))');
}).join('\n');
if (swaps !== 2) throw new Error(`KD swaps matched ${swaps} lines, expected 2`);
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const nesting = value => value !== null && typeof value === 'object'
  ? 1 + Math.max(0, ...Object.values(value).map(nesting)) : 0;

function answer(c, a, spec) {
  globalThis.TOO_DEEP = spec && c.value !== undefined && nesting(c.value) > 128;
  if (c.op === 'C') return [`C ${hex(c.text)} ${c.bytes}`, hex(a.clipBytes(c.text, c.bytes))];
  const text = JSON.stringify(c.value);
  if (c.op === 'L') {
    const members = JSON.stringify(c.extra).slice(1, -1);
    return [`L ${hex(text)} ${c.bytes} ${hex(members)}`, hex(a.limited(c.value, c.bytes, c.extra))];
  }
  if (c.op === 'F') {
    const keys = globalThis.TOO_DEEP ? undefined : a.keyFields(c.value, c.bytes);
    return [`F ${hex(text)} ${c.bytes}`, keys === undefined ? '~' : hex(JSON.stringify(keys))];
  }
  if (c.op === 'K') {
    const kept = a.keepResult(c.value, c.bytes, c.keyBytes);
    const out = kept === undefined ? '~' : kept === c.value ? '=' : `${c.bytes <= 0 ? 'K' : 'T'} ${hex(JSON.stringify(kept))}`;
    return [`K ${hex(text)} ${c.bytes} ${c.keyBytes}`, out];
  }
  throw new Error('op ' + c.op);
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const [i, c] of cases.entries()) {
  const [wire, js] = answer(c, api, false);
  const [, spec] = answer(c, specApi, true);
  if (js !== spec) {
    if (c.kd !== true) throw new Error(`case ${i}: JS and the KD spec differ on a case not marked kd`);
    differ += 1;
  }
  lines.push(`${wire}\t${c.kd === true ? spec : js}`);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
