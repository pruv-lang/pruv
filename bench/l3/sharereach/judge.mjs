import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [seedArg, randomArg, source] = process.argv.slice(2);
function load(file) {
  return readFileSync(resolve(source, 'src', file), 'utf8').split('\n');
}
function pinned(lines, start, end, fingerprint) {
  const hashes = fingerprint.split(' ');
  assert.equal(hashes.length, end - start + 1);
  return hashes.map((expected, index) => {
    const line = lines[start + index - 1];
    assert.equal(createHash('sha256').update(line).digest('hex').slice(0, 16), expected,
      'Pinned Lair source changed at line ' + (start + index));
    return line;
  }).join('\n');
}

const ui = load('renderer/share-ui.ts');
const format = load('shared/share-format.ts');
const moduleText = [
  "let facts, location, window, rawHost;",
  "const isWebClient = () => facts[1];",
  "const inputOpen = () => facts[2];",
  "const GUEST_FEATURE_HOST_ADMIN = 'host-admin';",
  "const hostSupports = () => facts[4];",
  "const t = (key, args) => args?.n === undefined ? key.split('.').pop() : key.split('.').pop() + ':' + args.n;",
  "const Date = { parse: Number, now: () => 0 };",
  "const URL = function (address) { return rawHost ? {protocol: '', hostname: address} : new globalThis.URL(address); };",
  pinned(ui, 24, 29, 'ff326e7210b4ef24 80dd293e297f159b 5eeb2a2be9dd9b65 37598f358d1ab8d4 '
    + '283b5ef509263eda d10b36aa74a59bcf'),
  pinned(ui, 36, 40, 'f5b3f03620913098 e3b0c44298fc1c14 90b89a7649a8099c 167ed60011942720 '
    + 'd10b36aa74a59bcf'),
  pinned(ui, 43, 51, '4b9b328a0cd99f08 bd025de7721f7f44 cab6529ea0708610 deb25aa5ef2dc44d '
    + '7ef2b59452f3fefb f28f1a29669559d1 737db166c79ae98e edc4c7c1e8b987f7 '
    + 'd10b36aa74a59bcf'),
  pinned(ui, 54, 61, '4d76179f1bbadec4 ab9cb0ec3e679772 8669b7b99dd2e418 57f4f836d0120156 '
    + '395cdf4c643754b4 d816135214d9186d 171f7ebe3b071c25 737db166c79ae98e'),
  "}",
  pinned(format, 32, 34, 'ed9c875598cd81d5 ad89868d93d82ddd df3982fd61017359'),
  pinned(ui, 82, 103, '9ad749c4c4273a73 c38cf26cb44aa9b9 99c44ad8c7df2a8d 20b1689f7b14afe2 '
    + '5d08d9a293fb7ec5 e214134c71337a12 3311a4b93e4edba6 10d5f3531ab23038 '
    + 'd10b36aa74a59bcf b8758cc77b64ccf6 5783010640921771 f5fab092d892ac2a '
    + 'd10b36aa74a59bcf 1a4adef59d45434a bc29ef5d361e4ba3 a3530f4ac0d862c3 '
    + 'de47e014c3056167 ce6ba4b764427f6c 35dc78d07a4ab964 7b0ecdd43b150ea4 '
    + '88144d5e3255224c d10b36aa74a59bcf'),
  "export { BINARY, privateHost, remaining, firstLine, extOf, fileRefusal };",
  "export function allowed(flags) { facts = flags; window = { lair: { remote: { mode: flags[3] ? 'remote' : 'local' } } }; return shareAllowed({ temporary: flags[0] }); }",
  "export function host(raw) { rawHost = true; try { return hostOf(raw).host; } finally { rawHost = false; } }",
  "export function reach(origin) { facts = [false, true]; location = { origin }; return shareReach(); }",
].join('\n');
const js = stripTypeScriptTypes(moduleText);
const oracle = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));

const hex = s => Buffer.from(s).toString('hex');
const asciiLower = s => s.replace(/[A-Z]/g, c => c.toLowerCase());
const trimAscii = s => s.replace(/^[\t-\r ]+|[\t-\r ]+$/g, '');
let state = Number(seedArg) >>> 0;
const random = size => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * size);
};
const pick = list => list[random(list.length)];
function row(label, fields, ts, spec) {
  const expected = String(spec ?? ts);
  if (spec !== undefined) assert.notEqual(expected, String(ts), label);
  console.log(JSON.stringify({label, input: fields.join('\t'), expected, ts: String(ts), kd: spec !== undefined}));
}
function privateCase(host, kd = false) {
  const expected = oracle.privateHost(host);
  // Canonical URL hosts contain decimal octets. Direct nondecimal probes
  // check the port's decimal-only rule independently of Number coercion.
  const decimal = host.split('.');
  const valid = decimal.length === 4 && decimal.every(p => /^\d+$/.test(p) && Number(p) <= 255);
  row(kd ? 'KD-DECIMAL:' + host : 'private', ['private', hex(host)], expected, kd ? valid : undefined);
}
function hostCase(raw, kd = false) {
  const ts = oracle.host(raw);
  row(kd ? 'KD-FOLD-HOST' : 'host', ['host', hex(raw)], hex(ts),
    kd ? hex(asciiLower(raw.replace(/^\[|\]$/g, ''))) : undefined);
}
async function reachCase(origin) {
  const verdict = await oracle.reach(origin);
  let url;
  try { url = new URL(origin); } catch { /* closed */ }
  const host = url ? oracle.host(url.hostname) : '';
  row('reach', ['reach', Number(!!url), Number(url?.protocol === 'https:'), hex(host)],
    verdict.warn ? 'private' : verdict.kind);
}
function leftCase(ms) {
  const ts = oracle.remaining(String(ms)).replace('Left', '');
  row('remaining', ['left', ms], ts);
}
function lineCase(text, max, kd) {
  const line = text.split('\n').find(part => part.trim())?.trim() ?? '';
  const ts = oracle.firstLine(text, max);
  // Preserve unpaired UTF-16 surrogates in the TS diagnostic.
  const tsResult = !line ? 'empty' : line.length > max
    ? 'clipped:' + (/[\uD800-\uDBFF]…$/.test(ts) ? 'utf16:' + Buffer.from(ts, 'utf16le').toString('hex') : hex(ts))
    : 'whole:' + hex(ts);
  let spec;
  if (kd) {
    const selected = text.split('\n').map(trimAscii).find(Boolean) ?? '';
    let units = 0;
    let kept = '';
    for (const c of selected) {
      if (units + c.length > max) break;
      units += c.length;
      kept += c;
    }
    spec = !selected ? 'empty' : kept === selected ? 'whole:' + hex(kept) : 'clipped:' + hex(kept + '…');
  }
  row(kd ?? 'first line', ['line', max, hex(text)], tsResult, spec);
}
function fileCase(path, kd = false) {
  const ts = oracle.extOf(path);
  const ext = path.split('/').pop();
  const dot = ext.lastIndexOf('.');
  row(kd ? 'KD-FOLD-EXT' : 'extension', ['ext', hex(path)], hex(ts),
    kd ? hex(asciiLower(dot > 0 ? ext.slice(dot + 1) : '')) : undefined);
  row('refusal:' + path, ['refused', hex(path)], Boolean(oracle.fileRefusal(path)));
}

for (let mask = 0; mask < 32; mask++) {
  const flags = Array.from({ length: 5 }, (_, i) => Boolean(mask & (1 << i)));
  row('allow flags', ['allowed', ...flags.map(Number)], oracle.allowed(flags));
}
for (const host of ['', 'localhost', 'x.localhost', '::1', 'x.local', 'local', 'LOCALHOST',
  '127.0.0.1', '10.0.0.0', '172.15.0.1', '172.16.0.1', '172.31.0.1', '172.32.0.1',
  '192.168.1.2', '192.169.1.2', '169.254.0.0', '169.253.0.0', '8.8.8.8', '10.0.255.1',
  '10.0.256.1', '10.0.NaN.1', '10.1.2', '10.1.2.3.4', '010.001.002.003']) privateCase(host);
for (const host of ['10..0.1', '10. 1.0.1', '10.0x10.0.1', '10.1e2.0.1',
  '10.0b1.0.1', '10.+1.0.1', '10.-0.0.1', '10.0o2.0.1']) privateCase(host, true);
for (const raw of ['', 'A', 'EXAMPLE.com', '[::A]', 'X]', '[X', '[', ']', '[]']) hostCase(raw);
hostCase('[Ä.COM]', true);
for (const origin of ['invalid', 'https://node.ts.net', 'http://node.ts.net',
  'https://example.com', 'https://localhost', 'http://example.com', 'https://[::1]',
  'https://10.0.0.1', 'file:///tmp/a', 'https://']) await reachCase(origin);
for (const threshold of [0, 60000, 3600000, 172800000, 259200000, 604800000]) {
  for (const delta of [-1, 0, 1]) leftCase(threshold + delta);
}
leftCase(-8640000000000000);
leftCase(8640000000000000);
for (const [text, max] of [['', 60], [' \t\r\n ', 60], ['\r\n \tHello \r\nLater', 5],
  ['hello', 0], ['hello', 4], ['hello', 5], ['é界', 1], ['😀x', 2], ['😀x', 3],
  [' '.repeat(65535) + 'x', 1], ['x'.repeat(65536), 65536]]) lineCase(text, max);
lineCase('\u00a0\nnext', 60, 'KD-TRIM');
lineCase('\ufeffstart ', 60, 'KD-TRIM');
lineCase('a😀b', 2, 'KD-SURROGATE');
lineCase('😀', 1, 'KD-SURROGATE');
for (const ext of [...oracle.BINARY, ...Object.keys(oracle.SHARE_IMAGE_TYPES)]) fileCase('dir/file.' + ext.toUpperCase());
for (const path of ['', 'dir/', '.zip', 'dir/.zip', '.a.zip', 'file.', 'x.zip/file',
  'a.tar.gz', 'a.txt', 'a.__proto__', 'a.constructor', 'x\\a.ZIP']) fileCase(path);
fileCase('file.Ä', true);
for (let i = 0; i < Number(randomArg); i++) {
  switch (i % 6) {
    case 0: privateCase([pick([8, 10, 127, 169, 172, 192]), pick([0, 16, 31, 168, 254, 255]),
      random(260), random(260)].join('.')); break;
    case 1: hostCase(pick(['[', '']) + 'NODE' + random(10000) + pick([']', '.com', ''])); break;
    case 2: await reachCase(pick(['http', 'https']) + '://' +
      pick(['localhost', '127.0.1.2', 'example.org', 'node.ts.net', 'host.local'])); break;
    case 3: leftCase(random(800000000) - 20000000); break;
    case 4: lineCase(' \r\n'.repeat(random(12)) + 'abcé한'.repeat(random(20)) + '\t\nlater', random(100)); break;
    case 5: fileCase('dir.' + random(100) + '/' + pick(['.file', 'file', 'a.b']) + '.' +
      pick(['ZIP', 'pnG', 'PDF', 'svg', 'txt', 'zipx', ''])); break;
  }
}
