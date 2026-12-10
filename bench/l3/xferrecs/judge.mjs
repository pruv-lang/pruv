// LMAP-XV output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one canonical output line per case.
// run.py's lair copy holds records.ts: line ranges of Lair dc75b4738 src/backend/transfer/records.ts (7-36, 38-58,
// 60-66, 67-115, 117-203; the file digest and each first line are checked) after the ENGINE_IDS line of
// src/shared/contracts.ts:466 and a no-op normalizeTurnMemoryFields (the host's, not ported); the imports are not
// copied. Node strips the types and runs the lines as written.
//
//   case { p: 'T', v }: transferTurn(v)       case { p: 'D', v }: transferDelegation(v)
// JSON cannot hold undefined / NaN / Infinity / -0, so the cases carry the strings @@undef, @@nan, @@inf, @@-inf, @@-0
// and the output writes them back the same way. Output: canonical JSON (keys sorted), or ERR when the call throws.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'records.ts')).href);

const SENT = { '@@undef': undefined, '@@nan': NaN, '@@inf': Infinity, '@@-inf': -Infinity, '@@-0': -0 };
function dec(v) {
  if (typeof v === 'string' && Object.hasOwn(SENT, v)) return SENT[v];
  if (Array.isArray(v)) return v.map(dec);
  if (v !== null && typeof v === 'object') {
    const o = {};
    for (const [k, x] of Object.entries(v)) o[k] = dec(x);
    return o;
  }
  return v;
}
function enc(v) {
  if (v === undefined) return '"@@undef"';
  if (typeof v === 'number') {
    if (Number.isNaN(v)) return '"@@nan"';
    if (v === Infinity) return '"@@inf"';
    if (v === -Infinity) return '"@@-inf"';
    if (Object.is(v, -0)) return '"@@-0"';
    return JSON.stringify(v);
  }
  if (v === null || typeof v !== 'object') return JSON.stringify(v);
  if (Array.isArray(v)) return '[' + v.map(enc).join(',') + ']';
  return '{' + Object.keys(v).sort().map(k => JSON.stringify(k) + ':' + enc(v[k])).join(',') + '}';
}

function run(c) {
  try {
    return enc(c.p === 'T' ? m.transferTurn(dec(c.v)) : m.transferDelegation(dec(c.v)));
  } catch (e) {
    if (e.message !== 'transfer-invalid-record') throw e;
    return 'ERR';
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(run).join('\n') + '\n');
