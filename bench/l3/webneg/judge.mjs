import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const file = 'src/remote/web-static.ts';
const commit = '8bd72631';
// Non-ASCII upstream comments are escaped to keep this file ASCII.
const pieces = [
  [76, [
    "function cacheControl(relKey: string, entry?: WebStaticManifestEntry): string {",
    "  if (/\\.(html?)$/i.test(relKey)) return 'no-store';",
    "  // hash \uac00 \uc788\ub294 \ud30c\uc77c\ub9cc \ub2e4\uc2dc \ud655\uc778(ETag) \ub300\uc0c1\uc774\ub2e4. \uc5c6\uc73c\uba74 \uc9c0\uae08\ucc98\ub7fc \uc800\uc7a5\ud558\uc9c0 \uc54a\ub294\ub2e4.",
    "  return entry?.hash ? 'private, no-cache' : 'no-store';",
    "}"
  ]],
  [82, [
    "/** \uc774\ubbf8 \uc555\ucd95\ub41c \ud615\uc2dd(png\u00b7woff2\u00b7ico \ub4f1)\uc740 \ub123\uc9c0 \uc54a\ub294\ub2e4. */",
    "const COMPRESSIBLE_EXTS = new Set(['.js', '.css', '.html', '.svg', '.json', '.ttf', '.txt']);"
  ]],
  [85, [
    "type WebEncoding = 'br' | 'gzip';"
  ]],
  [87, [
    "/** Accept-Encoding \uc744 q \uac12\u00b7'*'\u00b7\ub300\uc18c\ubb38\uc790\uae4c\uc9c0 \ub530\uc838 \uace0\ub978\ub2e4. \ub458 \ub2e4 \uc548 \ub418\uba74 null(\uc6d0\ubcf8). */",
    "function pickEncoding(header: string | string[] | undefined): WebEncoding | null {",
    "  const raw = Array.isArray(header) ? header.join(',') : header;",
    "  if (!raw) return null;",
    "  const q = new Map<string, number>();",
    "  for (const part of raw.split(',')) {",
    "    const [name, ...params] = part.trim().toLowerCase().split(';');",
    "    if (!name) continue;",
    "    let value = 1;",
    "    for (const param of params) {",
    "      const m = /^\\s*q\\s*=\\s*([0-9.]+)\\s*$/.exec(param);",
    "      if (m) { const parsed = Number(m[1]); value = Number.isFinite(parsed) ? parsed : 0; }",
    "    }",
    "    q.set(name.trim(), value);",
    "  }",
    "  const star = q.get('*') ?? 0;",
    "  const weight = (coding: string): number => q.get(coding) ?? star;",
    "  const br = weight('br');",
    "  const gzipWeight = weight('gzip');",
    "  if (br <= 0 && gzipWeight <= 0) return null;",
    "  // q \uac00 \ub192\uc740 \ucabd\uc744 \uace0\ub974\uace0, \uac19\uc73c\uba74 \ub354 \uc791\uc740 br \uc744 \uace0\ub978\ub2e4(\uac10\uc0ac 9a0a4e00 \ud544\uc218 4).",
    "  return br >= gzipWeight ? 'br' : 'gzip';",
    "}"
  ]],
  [111, [
    "/** If-None-Match \ub97c \uc57d\ud55c \ube44\uad50\ub85c \ubcf8\ub2e4(\ubaa9\ub85d\u00b7W/ \uc811\ub450\u00b7'*'). */",
    "function etagMatches(header: string | string[] | undefined, hash: string): boolean {",
    "  const raw = Array.isArray(header) ? header.join(',') : header;",
    "  if (!raw) return false;",
    "  const tag = `\"${hash}\"`;",
    "  for (const part of raw.split(',')) {",
    "    const item = part.trim();",
    "    if (item === '*') return true;",
    "    if ((item.startsWith('W/') ? item.slice(2) : item) === tag) return true;",
    "  }",
    "  return false;",
    "}"
  ]]
];

const args = process.argv.slice(2);
const options = {};
for (let i = 0; i < args.length; i += 2) {
  assert.ok(['--lair-copy', '--seed', '--random'].includes(args[i]) && args[i + 1] !== undefined);
  options[args[i]] = args[i + 1];
}
const source = options['--lair-copy']
  ? readFileSync(join(options['--lair-copy'], file), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'),
      'show', commit + ':' + file], { encoding: 'utf8' });
const lines = source.split('\n');
const excerpts = pieces.map(([start, expected]) => {
  expected.forEach((line, i) => assert.equal(lines[start + i - 1], line, file + ':' + (start + i)));
  return expected.join('\n');
});
const js = stripTypeScriptTypes(excerpts.join('\n') +
  '\nexport {cacheControl, COMPRESSIBLE_EXTS, pickEncoding, etagMatches};');
const ts = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));

const trim = s => s.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');
const lower = s => s.replace(/[A-Z]/g, c => c.toLowerCase());
const encoding = v => v === 'br' ? 1 : v === 'gzip' ? 2 : 0;
const header = v => Array.isArray(v) ? v.join(',') : v ?? '';
const wire = v => typeof v === 'string' ? Buffer.from(v).toString('hex') || '-' : Number(v);
const cases = [];

function emit(label, op, inputs, oracle, spec = oracle, kd = null) {
  if (kd) assert.notEqual(spec, oracle, label);
  else assert.equal(spec, oracle, label);
  cases.push({label, input: [op, ...inputs.map(wire)].join(' '),
    oracle: String(Number(oracle)), expected: String(Number(spec)), kd});
}

// The decimal spec uses integer coefficients at a common scale.
function decimal(s) {
  if (!/^(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)$/.test(s)) return [0n, 0];
  const [whole, frac = ''] = s.split('.');
  return [BigInt(whole + frac), frac.length];
}
function pickSpec(raw, exact, ascii) {
  const clean = ascii ? trim : s => s.trim();
  const fold = ascii ? lower : s => s.toLowerCase();
  const param = ascii ? /^[\x09-\x0d ]*q[\x09-\x0d ]*=[\x09-\x0d ]*([0-9.]+)[\x09-\x0d ]*$/ :
    /^\s*q\s*=\s*([0-9.]+)\s*$/;
  const weights = new Map();
  for (const part of raw.split(',')) {
    const [name, ...params] = fold(clean(part)).split(';');
    if (!name) continue;
    let value = exact ? [1n, 0] : 1;
    for (const p of params) {
      const m = param.exec(p);
      if (!m) continue;
      const number = Number(m[1]);
      value = exact ? decimal(m[1]) : Number.isFinite(number) ? number : 0;
    }
    weights.set(clean(name), value);
  }
  const zero = exact ? [0n, 0] : 0;
  const star = weights.get('*') ?? zero;
  let br = weights.get('br') ?? star;
  let gzip = weights.get('gzip') ?? star;
  if (exact) {
    const scale = Math.max(br[1], gzip[1]);
    br = br[0] * 10n ** BigInt(scale - br[1]);
    gzip = gzip[0] * 10n ** BigInt(scale - gzip[1]);
  }
  return br <= 0 && gzip <= 0 ? 0 : br >= gzip ? 1 : 2;
}
function pick(label, input) {
  const raw = header(input);
  const oracle = encoding(ts.pickEncoding(input));
  assert.equal(pickSpec(raw, false, false), oracle, label);
  const asciiDouble = pickSpec(raw, false, true);
  const unicodeExact = pickSpec(raw, true, false);
  const spec = pickSpec(raw, true, true);
  let kd = null;
  if (spec !== oracle) {
    if (asciiDouble === oracle && unicodeExact === spec) kd = 'KD-1';
    if (unicodeExact === oracle && asciiDouble === spec) kd = 'KD-2';
  }
  emit(label, 'P', [raw], oracle, spec, kd);
}
function etag(label, input, hash) {
  const raw = header(input);
  const oracle = ts.etagMatches(input, hash);
  const matches = clean => raw.split(',').some(p => {
    const item = clean(p);
    return item === '*' || item.replace(/^W\//, '') === '"' + hash + '"';
  });
  assert.equal(matches(p => p.trim()), oracle, label);
  const spec = matches(trim);
  emit(label, 'E', [raw, hash], oracle, spec, spec !== oracle ? 'KD-2' : null);
}

for (const key of ['', 'html', '.hTm', '\xe9.HTmL', 'x.html\n', 'x.html\u2028', 'x.html.js', '.htmll', '.js', 'x.HTM ']) {
  for (const hasHash of [false, true]) {
    emit('cache ' + JSON.stringify([key, hasHash]), 'C', [key, hasHash],
      Number(ts.cacheControl(key, hasHash ? {hash: 'x'} : undefined) === 'private, no-cache'));
  }
}
for (const ext of ['.js', '.css', '.html', '.svg', '.json', '.ttf', '.txt', '', '.htm', '.JS', '.png', '.woff2', '.ico', '.txt ', 'js']) {
  emit('extension ' + ext, 'X', [ext], ts.COMPRESSIBLE_EXTS.has(ext));
}
[
  undefined, '', 'br', 'gzip', '*', 'gzip, br', 'gzip, deflate, br, zstd', ['gzip', ' Br '],
  ',,; ;,', ' , ;q=9 , br', 'br ; Q \t= .5; ignored, gzip;q=.7',
  'br;q=1.;q= .4, gzip;q=.6', 'br;q=.5;q=.9junk,gzip;q= .6', 'br;q=0, br;q=.9, gzip;q=.4',
  'br, br;q=0, gzip;q=.2', 'br;q=.., gzip;q=.', 'br;q=0;q=., gzip;q=.1',
  'br;q=1.2.3, gzip;q=.00001', 'br;q=00.5000,gzip;q=.5', 'br;q=01.,gzip',
  'br;q=2,gzip;q=10', 'br;q=9.9,gzip;q=10', 'br;q=2.01,gzip;q=2.01001',
  'br;q=0, *;q=.8', '*;q=0, gzip;q=1', 'br;q=+0, gzip;q=.6', 'br;q=1e-2,gzip;q=.6',
  'br;q=\v.7\f,gzip;q=.6', 'br;q=0,\u00a0gzip', '\ufeffbr', 'gzip;q=\u20281,br;q=.5',
  'br;q=1, gzip;q=1.00000000000000001', 'gzip;q=.' + '0'.repeat(330) + '1',
  'br;q=9007199254740992,gzip;q=9007199254740993', 'gzip;q=' + '9'.repeat(400) + ',br',
  '\u0130BR, GZ\u0130P, \uff22\uff32, br;\uff31=0',
  'GZ\u0130P', 'br;\uff31=0'
].forEach((v, i) => pick('pick boundary ' + i, v));

[
  [undefined, 'a'], ['', ''], ['*', 'x'], [' W/* ', '*'], ['w/"a"', 'a'], ['W/ "a"', 'a'],
  [' "wrong", \tW/"a"\r', 'a'], [['"b"', '"a"'], 'a'], ['""', ''],
  ['"\ud55c\U0001f30d"', '\ud55c\U0001f30d'], ['"a,b"', 'a,b'], ['""""', '""'], ['\u00a0*', 'a'],
  ['\ufeffW/"a"\u2028', 'a'], ['\uff37/"a"', 'a'], ['W/', ''], [', ,', '']
].forEach(([v, hash], i) => etag('etag boundary ' + i, v, hash));

let state = Number(options['--seed'] ?? 1) >>> 0;
const count = Number(options['--random'] ?? 100);
assert.ok(Number.isSafeInteger(count) && count >= 0);
function sample(values) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return values[Math.floor(state / 2 ** 32 * values.length)];
}
const ws = () => sample(['', ' ', '\t', '\r\n', '\u00a0', '\ufeff', '\u2028']);
for (let i = 0; i < count; i++) {
  const parts = Array.from({length: sample([1, 2, 4, 8])}, () => {
    const name = sample(['br', 'BR', 'gzip', 'GzIp', '*', '', '\U0001f30d', '\u0130', 'zstd']);
    const params = Array.from({length: sample([0, 1, 2, 3])}, () =>
      ';' + ws() + sample(['q', 'Q', 'x', '']) + ws() + '=' + ws() +
      sample(['', '0', '1.', '000', '.5', '00.4200', '.1.2', '.', '10', '2', 'x', '+1']) + ws());
    return ws() + name + ws() + params.join('') + ws();
  });
  pick('pick random ' + i, parts);
  const hash = sample(['a', '\xe9', '', '\U0001f30d', '"', 'x,y']);
  const tags = Array.from({length: sample([1, 2, 4, 6])}, () => ws() +
    sample(['*', 'W/*', '', '""', 'W/"wrong"', 'W/"' + hash + '"', '"' + hash + '"', 'w/"' + hash + '"']) + ws());
  etag('etag random ' + i, tags, hash);
}
console.log(JSON.stringify(cases));
