// LMAP-CA output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds reach.mts: a `wire` stub, then the exact source lines of src/remote/reach-probe.ts at 653ace14
// (17, 20-28, 31-49, asserted by number, first line and hash) and one export line; reach.spec.mts adds the port's rule
// (README KD-1). Node strips the types and runs the lines as written. Case lines and output forms: harness.rs `case`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('reach.mts');
const spec = await load('reach.spec.mts');

const REASON = {
  'wireDoor.reach.nameNotFound': 0, 'wireDoor.reach.refused': 1, 'wireDoor.reach.dropped': 2,
  'wireDoor.reach.unreachable': 3, 'wireDoor.reach.certFailed': 4,
};
const VERDICT = {
  'wireDoor.reach.lairAnswered': [0, 'lair'], 'wireDoor.reach.guarded': [1, 'guarded'],
  'wireDoor.reach.lairOtherReason': [2, 'other'], 'wireDoor.reach.redirected': [3, 'other'],
  'wireDoor.reach.notLair': [4, 'other'],
};
const unhex = h => Buffer.from(h, 'hex').toString('utf8');
// runs `<hex>*<count>` joined by `+`, `-` for empty (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split('+').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig). A lone surrogate encodes as EF BF BD.
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
// body kinds (harness.rs: lair only for 0)
const body = (k, code) => [
  JSON.stringify({ error: { code, message: 'm' } }), '', 'not json', '{"error":{"code":"no-key"}}', '[{"error":1}]',
  '{"error":{"code":5,"message":"m"}}', 'null', '{"error":{"code":"no-key","message":null}}',
][k];

function one(m, w) {
  const t = i => textOf(w[i]);
  switch (w[0]) {
    case 'RD': {
      const code = t(1), error = new Error(t(2));
      if (code !== '') error.code = code;
      const r = m.reasonItem(error);
      if (m.reason(error) !== r.detail) throw new Error('reason != reasonItem.detail');
      const kind = r.detailI18n === undefined ? 5 : REASON[r.detailI18n.k];
      if (kind === undefined) throw new Error('unmapped ' + r.detailI18n.k);
      if (kind === 4 && r.detailI18n.a.code !== code) throw new Error('cert key arg');
      return `${kind}|${dig(r.detail)}`;
    }
    case 'CV': {
      const status = Number(w[1]), headers = {};
      if (w[4] === '1') headers['cf-ray'] = '8a1b2c3d4e5f-ICN';
      if (w[5] !== '-') headers.server = t(5);
      if (w[7] !== '~') headers.location = t(7);
      const r = m.classify(t(6), status, headers, body(Number(w[2]), t(3)));
      const v = VERDICT[r.detailI18n?.k];
      if (!v || v[1] !== r.result || r.address !== t(6)) throw new Error('unmapped ' + JSON.stringify(r));
      return `${v[0]}|${dig(r.detail)}`;
    }
    default: throw new Error('bad case ' + w[0]);
  }
}

const out = [];
for (const line of readFileSync(casesPath, 'utf8').split('\n')) {
  if (!line) continue;
  const w = line.split(' ');
  out.push(`${one(ts, w)}\t${one(spec, w)}\n`);
}
process.stdout.write(out.join(''));
