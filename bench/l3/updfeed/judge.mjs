// LMAP-EH output judge. Usage: node judge.mjs <lair copy dir> <in.json> [--print-cuts | --spec | --sign | --host].
// The judge runs the exact source lines cut out of the 654d6c67 copies of src/desktop/update/feed.ts, asset-keys.ts,
// keys.ts, types.ts and src/shared/release-notes.ts (LMAP-O form: run.py checks every cut line against the copies line
// by line), with the types stripped (node:module stripTypeScriptTypes), so the files' imports are not loaded. The glue
// lines are not Lair code: `t` gives the message key's last part (and `:name` for an asset), `createPublicKey` /
// `verify` are node:crypto, and the private pieces are exported.
// Cases: {p: 'U', v} allowedUrl, {p: 'A', v} checkAsset (`ok` / the error), {p: 'F', v} parseSignedFeed with the test
// key as `preview-1` (`ok:changes` / `ok:nochanges` / the error), {p: 'C', v, ver} checkChanges (`ok` / `undef`),
// {p: 'I', v} the UPDATE_PUBLIC_KEYS own-key test, {p: 'K', plat, arch} platformKey / linkKey / serverAssetKey
// (`a,b,c`, `null` for null), {p: 'P', srv, info, key, cur} pickUpdate / pickServerUpdate (`asset` / `null`; `cur` is
// JSON text or `nan` / `inf` / `-inf`). `v` / `info` are JSON text.
// --spec is the spec judge (README KD-1): a lone surrogate in a text is read as U+FFFD (the host's UTF-8 `str`).
// --sign: in = list of payload texts, out = {pub, sigs} signed with the fixed test seed (host test tool, not Lair code).
// --host: in = {urls, verify: [[payload, signature]]}, out = {urls: [[protocol code, user, pass, hostname]], good}: the
// host's URL parse (`new URL`) and signature check (node:crypto with the test key), not Lair code.
import { readFileSync, writeSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';

const [lair, inPath, flag] = process.argv.slice(2);
const SEED = Buffer.from('302e020100300506032b657004220420' + '4c4d41502d45482074657374207365656420666f7220746865206a756467652e', 'hex');
const priv = createPrivateKey({ key: SEED, format: 'der', type: 'pkcs8' });
const pub = createPublicKey(priv).export({ format: 'der', type: 'spki' }).toString('base64');

if (flag === '--sign') {
  const payloads = JSON.parse(readFileSync(inPath, 'utf8'));
  const sigs = payloads.map(p => sign(null, Buffer.from(p, 'utf8'), priv).toString('base64'));
  writeSync(1, JSON.stringify({ pub, sigs }));
  process.exit(0);
}
if (flag === '--host') {
  const input = JSON.parse(readFileSync(inPath, 'utf8'));
  const key = createPublicKey({ key: Buffer.from(pub, 'base64'), format: 'der', type: 'spki' });
  const urls = input.urls.map(text => {
    let u;
    try { u = new URL(text); } catch { return [0, false, false, '']; }
    return [u.protocol === 'https:' ? 1 : u.protocol === 'http:' ? 2 : 0, !!u.username, !!u.password, u.hostname];
  });
  const good = input.verify.map(([payload, signature]) => {
    try { return verify(null, Buffer.from(payload, 'utf8'), key, Buffer.from(signature, 'base64')); } catch { return false; }
  });
  writeSync(1, JSON.stringify({ urls, good }));
  process.exit(0);
}

const read = f => readFileSync(join(lair, f), 'utf8');
const feed = read('src/desktop/update/feed.ts');
const assetKeys = read('src/desktop/update/asset-keys.ts');
const keysTs = read('src/desktop/update/keys.ts');
const types = read('src/desktop/update/types.ts');
const notes = read('src/shared/release-notes.ts');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (src, start, what) => cut(src, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const blockSemi = (src, start, what) => cut(src, new RegExp(`^${start}[^]*?^\\};$`, 'm'), what);
const line = (src, start, what) => cut(src, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line(assetKeys, 'export const DESKTOP_ASSET_KEYS = ', 'DESKTOP_ASSET_KEYS'),
  line(assetKeys, 'export const LINK_ASSET_KEYS = ', 'LINK_ASSET_KEYS'),
  blockSemi(keysTs, 'export const UPDATE_PUBLIC_KEYS', 'UPDATE_PUBLIC_KEYS'),
  line(types, 'export const UPDATE_CHANNEL = ', 'UPDATE_CHANNEL'),
  line(types, 'export const SERVER_ASSET_KEYS', 'SERVER_ASSET_KEYS'),
  line(notes, 'export const RELEASE_NOTE_KIND_ORDER', 'RELEASE_NOTE_KIND_ORDER'),
  block(feed, 'export function allowedUrl\\(', 'allowedUrl'),
  block(feed, 'function isObject\\(', 'isObject'),
  block(feed, 'function checkAsset\\(', 'checkAsset'),
  block(feed, 'function checkInfo\\(', 'checkInfo'),
  line(feed, 'const CHANGES_MAX_ITEMS = ', 'CHANGES_MAX_ITEMS'),
  line(feed, 'const CHANGES_MAX_TEXT = ', 'CHANGES_MAX_TEXT'),
  block(feed, 'function changeText\\(', 'changeText'),
  block(feed, 'function checkChanges\\(', 'checkChanges'),
  block(feed, 'export function parseSignedFeed\\(', 'parseSignedFeed'),
  block(feed, 'export function platformKey\\(', 'platformKey'),
  block(feed, 'export function linkKey\\(', 'linkKey'),
  block(feed, 'export function pickUpdate\\(', 'pickUpdate'),
  block(feed, 'export function serverAssetKey\\(', 'serverAssetKey'),
  block(feed, 'export function pickServerUpdate\\(', 'pickServerUpdate'),
];
if (flag === '--print-cuts') {
  writeSync(1, JSON.stringify(pieces));
  process.exit(0);
}
const spec = flag === '--spec';
globalThis.__judge = {
  createPublicKey, verify,
  t: (key, vars) => key.split('.').pop() + (vars && vars.name !== undefined ? ':' + vars.name : ''),
};
const glue = [
  'const { createPublicKey, verify, t } = globalThis.__judge;',
  'export { checkAsset, checkChanges };',
];
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(glue[0] + '\n' + pieces.join('\n') + '\n' + glue[1])));

// KD-1 spec: the host's `str` holds U+FFFD for a lone surrogate.
const wellFormed = v => {
  if (typeof v === 'string') return v.toWellFormed();
  if (Array.isArray(v)) return v.map(wellFormed);
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wellFormed(x)]));
  return v;
};
const parse = text => (spec ? wellFormed(JSON.parse(text)) : JSON.parse(text));
const err = f => { try { return f(); } catch (e) { return e.message; } };
const name = k => (k === null ? 'null' : k);
const special = { nan: NaN, inf: Infinity, '-inf': -Infinity };

const out = [];
for (const c of JSON.parse(readFileSync(inPath, 'utf8'))) {
  switch (c.p) {
    case 'U': out.push(String(m.allowedUrl(c.v))); break;
    case 'A': out.push(err(() => (m.checkAsset(parse(c.v), 'k'), 'ok'))); break;
    case 'F': {
      // The spec judge reads the payload as the host does (KD-1), the signature over the original text.
      out.push(err(() => 'ok:' + (m.parseSignedFeed(c.v, { 'preview-1': pub }).changes ? 'changes' : 'nochanges')));
      if (spec && out[out.length - 1].startsWith('ok:')) {
        const outer = JSON.parse(c.v);
        const info = wellFormed(JSON.parse(outer.payload));
        const changes = m.checkChanges(info.changes, info.version);
        out[out.length - 1] = 'ok:' + (changes ? 'changes' : 'nochanges');
      }
      break;
    }
    case 'C': out.push(m.checkChanges(parse(c.v), spec ? c.ver.toWellFormed() : c.ver) === undefined ? 'undef' : 'ok'); break;
    case 'I': out.push(String(Object.prototype.hasOwnProperty.call(m.UPDATE_PUBLIC_KEYS, c.v))); break;
    case 'K': out.push([m.platformKey(c.plat, c.arch), m.linkKey(c.plat, c.arch), m.serverAssetKey(c.plat, c.arch)].map(name).join(',')); break;
    case 'P': {
      const info = JSON.parse(c.info);
      const current = c.cur === undefined ? {} : { release: c.cur in special ? special[c.cur] : JSON.parse(c.cur) };
      const r = c.srv ? m.pickServerUpdate(info, c.key, current) : m.pickUpdate(info, c.key, current);
      out.push(r ? 'asset' : 'null');
      break;
    }
    default: throw new Error(`bad case ${c.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');
