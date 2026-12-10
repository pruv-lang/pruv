import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { posix } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// The real src/desktop/browser/network-records.ts (125 lines), agent-type.ts `editCandidate` (lines 74-83) and
// net-redact.ts lines 8-20 at dc75b4738 run here with fake host pieces (secret redactor, redactText, redactNetUrl,
// Date.now). The pins keep the judge on exactly that text.
const NET_SHA = 'e0763d446fec30c1f02cd6520223f66ed630a00f164cbe53ffb7283b6196149d';
const EDIT_SHA = 'd22f705d17b34e10a6bacc9b81cda48526d2c2620f3ae99f588cf3dfaea3f321';
const REDACT_SHA = '5b9e1f3f707d7a52222dc19aa0f8fc1641c88bb5ef354d9299177225e531ed3b';
const sha = text => createHash('sha256').update(text).digest('hex');
const read = path => readFileSync(posix.join(lair, path), 'utf8');
const netText = read('src/desktop/browser/network-records.ts');
assert.equal(sha(netText), NET_SHA, 'network-records.ts changed');
const editText = read('src/desktop/browser/agent-type.ts').split('\n').slice(73, 83).join('\n') + '\n';
assert.equal(sha(editText), EDIT_SHA, 'agent-type.ts 74-83 changed');
const redactLines = read('src/desktop/browser/net-redact.ts').split('\n').slice(7, 20).join('\n');
assert.equal(sha(redactLines), REDACT_SHA, 'net-redact.ts 8-20 changed');
assert.ok(netText.includes('const NET_RING = 200;') && netText.includes('const NET_RING_BYTES = 1024 * 1024;')
  && netText.includes('NET_URL_LIMIT = 2048') && netText.includes('NET_POST_LIMIT = 2048'));
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });
const R = new Function(strip(redactLines.replace(/^export /gm, ''))
  + '\nreturn { overNetLimit, addressHeaderName, secretHeaderName, SECRET_NAME, SECRET_HEADERS };')();
// the port tests SECRET_NAME only: every SECRET_HEADERS member has to match it.
for (const name of R.SECRET_HEADERS) assert.ok(R.SECRET_NAME.test(name), name);

let clock = 1000;
const calls = { redact: 0, again: 0, url: 0 };
const mask = text => text.replace(/secret/g, '[redacted]');
const maskAgain = text => text.replace(/key/g, 'K').replace(/pin/g, '<pin-hidden>');
const maskUrl = text => text.replace(/pw=[^&]*/g, 'pw=***');
const redact = text => { calls.redact++; return mask(text); };
const fakes = {
  networkSecretRedactor: () => redact,
  redactText: text => { calls.again++; return maskAgain(text); },
  redactNetUrl: text => { calls.url++; return maskUrl(text); },
  overNetLimit: R.overNetLimit, addressHeaderName: R.addressHeaderName, secretHeaderName: R.secretHeaderName,
  Date: { now: () => clock++ },
};
const names = Object.keys(fakes);
const code = netText.replace(/^import .*$/gm, '').replace(/^export /gm, '');
const N = new Function(...names, strip(code) + '\nreturn { recordNet, confirmDocument, clip, trimHeaders };')(...names.map(n => fakes[n]));
const editCandidate = new Function(strip(editText.replace(/^export /, '')) + '\nreturn editCandidate;')();

const cases = [];
function add(label, input, expected) { cases.push({ label, input, expected }); }
const plain = text => Buffer.from(text).toString('hex');
// long texts that repeat one char are sent as `hex*count` parts.
function hex(text) {
  if (text === '') return '-';
  if (text.length <= 20000) return plain(text);
  const unit = String.fromCodePoint(text.codePointAt(0));
  let n = 0;
  while (text.startsWith(unit, n * unit.length)) n++;
  const rest = text.slice(n * unit.length);
  return `${plain(unit)}*${n}` + (rest ? '+' + plain(rest) : '');
}
const row = (...values) => values.join('\t');
const flag = x => x ? 1 : 0;
const csv = list => list.length ? list.join(',') : '-';
const bl = text => Buffer.byteLength(text);

let state = Number(seed) >>> 0 || 1;
const next = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state; };
const pick = list => list[next() % list.length];

function mkTab(over = {}) {
  return { net: [], netById: new Map(), netBytes: 0, netSeq: 0, netEpoch: 1, mainFrameId: null, docLoaderId: null, doc: 0, ...over };
}

// ---- slice caps (S, P, H) ----
// KD-1: TS `slice` can cut between the two units of a surrogate pair and leave a lone surrogate; the UTF-8 spec cuts before
// that char. The expectation is the TS prefix with a trailing lone high surrogate dropped; the judge asserts TS differs.
function sliceSpec(text, observed, label) {
  assert.ok(text.isWellFormed(), label);
  let prefix = observed;
  const last = prefix.charCodeAt(prefix.length - 1);
  if (prefix.length && last >= 0xd800 && last <= 0xdbff) {
    assert.ok(!prefix.isWellFormed());
    prefix = prefix.slice(0, -1);
  }
  assert.ok(prefix.isWellFormed(), label);
  return { bytes: bl(prefix), split: prefix !== observed };
}
const sliceCase = (label, text, max, observed) => {
  const { bytes } = sliceSpec(text, observed, label);
  add(label, row('S', hex(text), max), bytes);
};
const unit = ['a', 'Z', ' ', 'é', '中', '한', '\u{1f600}', '\u{10348}', '/', '%'];
function sample(units) {
  let text = '';
  while (text.length < units) text += pick(unit);
  return text.length > units + 1 ? text.slice(0, units) : text;
}
const mk = units => { let t = sample(units); if (!t.isWellFormed()) t = t.slice(0, -1) + 'x'; return t; };

for (let max = 0; max <= 9; max++) {
  for (const text of ['', 'a', 'abcdef', '\u{1f600}', '\u{1f600}a', 'a\u{1f600}', 'a\u{1f600}b', '中中中', 'é\u{1f600}é\u{1f600}', '\u{10348}\u{10348}\u{10348}\u{10348}', 'xx\u{1f600}\u{1f600}\u{1f600}', '\u00bf', '\u00bfa\u00bf', '\u{1f63f}b', '\u0080\u0080'])
    sliceCase(`slice ${JSON.stringify(text)} ${max}`, text, max, text.slice(0, max));
}

// ---- overNetLimit (O) ----
function overCase(label, text) { add(label, row('O', hex(text)), flag(R.overNetLimit(text))); }
const MIB = 1048576;
for (const [ch, counts] of [['a', [0, 1, 349525, 349526, MIB - 1, MIB, MIB + 1]], ['é', [349526, MIB / 2, MIB / 2 + 1]],
  ['中', [349524, 349525, 349526, 349527]], ['\u{1f600}', [MIB / 4, MIB / 4 + 1]]])
  for (const n of counts) overCase(`over ${ch.codePointAt(0)} x${n}`, ch.repeat(n));
overCase('over 中 plus a', '中'.repeat(349525) + 'a');
overCase('over 中 plus two', '中'.repeat(349525) + 'ab');

// ---- header names (N, A) ----
// KD-3: toLowerCase() folds non-ASCII letters (U+212A KELVIN SIGN -> k); the port folds ASCII only.
const asciiLower = text => text.replace(/[A-Z]/g, c => c.toLowerCase());
const secretSpec = name => R.SECRET_NAME.test(asciiLower(name));
let kd3 = 0;
function nameCase(label, name) {
  const ts = R.secretHeaderName(name), spec = secretSpec(name);
  if (ts !== spec) { assert.ok(/[^\x00-\x7f]/.test(name) && ts && !spec, label); kd3++; }
  add(label + ' secret', row('N', hex(name)), flag(spec));
  add(label + ' address', row('A', hex(name)), flag(R.addressHeaderName(name)));
}
const WORDS = ['token', 'secret', 'key', 'session', 'auth', 'password', 'passwd', 'pwd', 'credential', 'cookie', 'code', 'sig', 'otp', 'jwt', 'bearer'];
const HEADER_NAMES = ['cookie', 'Cookie', 'Set-Cookie', 'authorization', 'Proxy-Authorization', 'X-Api-Key', 'Location', 'location', 'LOCATION', 'Referer', 'REFERER', 'referrer', 'ReFeRrEr', 'referrer2', 'referer ', ' location', 'locatio', 'locations', 'refere', 'content-type', 'accept', 'x', '', 'user-agent', 'etag', 'ke', 'toke', 'xbeare'];
for (const name of HEADER_NAMES) nameCase('name ' + name, name);
for (const word of WORDS) for (const name of [word, word.toUpperCase(), 'x-' + word, word + '-id', 'ab' + word + 'cd', word.slice(0, -1), word.slice(1), word.slice(0, -1) + 'é'])
  nameCase('word ' + name, name);
const KD3_NAMES = ['to\u212Aen', '\u212Aey', 'x-\u212Aey', 's\u0130g', 'sess\u0130on', 'cook\u0130e'];
for (const name of KD3_NAMES) nameCase('kd3 ' + name, name);
assert.ok(kd3 >= 3, 'no KD-3 fixture');
const nameParts = [...WORDS, 'Loc', 'ation', 'Refer', 'er', 'rer', '-', 'X', 'a', 'é', '中', 'KEY', 'Auth', '_', '2'];
const randomName = () => Array.from({ length: next() % 4 }, () => pick(nameParts)).join('');
for (let i = 0; i < Number(count); i++) nameCase('name random ' + i, randomName());

// ---- clip (K, and S on the text that gets cut) ----
let splits = 0, recuts = 0, shrunk = 0, grown = 0;
// observed from the real clip: no redact call = Empty, a redactText call = Recut, else Keep.
function clipCase(label, text, limit) {
  calls.redact = 0; calls.again = 0;
  const stored = N.clip(redact, text, limit);
  const step = calls.redact === 0 ? 0 : calls.again ? 2 : 1;
  const masked = step === 0 ? '' : mask(text);
  add(label + ' step', row('K', hex(text), hex(masked), limit), step);
  if (step === 0) assert.equal(stored, '');
  if (step === 1) assert.equal(stored, masked);
  if (step === 2) {
    const again = maskAgain(masked);
    recuts++; shrunk += again.length < masked.length; grown += again.length > masked.length;
    const spec = sliceSpec(again, stored, label);
    splits += spec.split;
    add(label + ' cut', row('S', hex(again), limit), spec.bytes);
  }
}
const CAPS = { url: 2048, post: 2048, method: 16, mime: 100, error: 200, name: 100, value: 1000 };
// the same through recordNet: what is stored for each field.
function observedCase(kind, text, observe) {
  const tab = mkTab();
  const seen = observe(tab, text);
  const cap = CAPS[kind];
  const masked = mask(text);
  const cut = masked.length > cap ? maskAgain(masked) : masked;
  const spec = sliceSpec(cut, seen, kind);
  splits += spec.split;
  add(`${kind} ${text.length}u`, row('S', hex(cut), cap), spec.bytes);
  if (kind === 'post') add(`postcut ${text.length}u`, row('P', hex(text)), flag(tab.net[0].postCut === true));
}
function sendUrl(tab, url, extra = {}) {
  N.recordNet(tab, 'Network.requestWillBeSent', { requestId: 'a', frameId: 'F', request: { url, method: 'GET', ...extra.request }, ...extra.params });
  return tab.net[0];
}
const lengthsFor = cap => [0, 1, cap - 3, cap - 2, cap - 1, cap, cap + 1, cap + 2, cap + 3, cap * 2];
for (const cap of [2048, 16, 100, 200, 1000]) {
  for (const units of lengthsFor(cap)) {
    if (units < 0) continue;
    for (let rep = 0; rep < 4; rep++) {
      const base = mk(units);
      const text = rep === 2 ? base + 'secret' : rep === 3 ? ('pinpin' + base) : rep === 1 ? ('keykey' + base).slice(0, Math.max(units, 0)) : base;
      if (!text.isWellFormed()) continue;
      clipCase(`clip ${cap} ${units} ${rep}`, text, cap);
      if (cap === 2048) {
        observedCase('url', text, (tab, t) => sendUrl(tab, t).url);
        observedCase('post', text, (tab, t) => { sendUrl(tab, 'http://x/', { request: { postData: t } }); return tab.net[0].post; });
      } else if (cap === 16) observedCase('method', text, (tab, t) => { sendUrl(tab, 'http://x/', { request: { method: t } }); return tab.net[0].method; });
      else if (cap === 100) {
        observedCase('mime', text, (tab, t) => { sendUrl(tab, 'http://x/'); N.recordNet(tab, 'Network.responseReceived', { requestId: 'a', response: { status: 200, mimeType: t } }); return tab.net[0].mime; });
        observedCase('name', text, (tab, t) => { sendUrl(tab, 'http://x/', { request: { headers: { [t]: 'v' } } }); return Object.keys(tab.net[0].reqHeaders)[0] ?? ''; });
      } else if (cap === 200) { if (text) observedCase('error', text, (tab, t) => { sendUrl(tab, 'http://x/'); N.recordNet(tab, 'Network.loadingFailed', { requestId: 'a', errorText: t }); return tab.net[0].failure; }); }
      else observedCase('value', text, (tab, t) => { sendUrl(tab, 'http://x/', { request: { headers: { h: t } } }); return Object.values(tab.net[0].reqHeaders)[0] ?? ''; });
    }
  }
}
// over the input limit by units, by bytes only, and just under it.
for (const [label, text] of [['units', 'a'.repeat(MIB + 1)], ['bytes', '中'.repeat(349526)], ['under', '中'.repeat(349525)], ['at', 'a'.repeat(MIB)]])
  clipCase('clip big ' + label, text, 2048);
// masked longer than the limit while the text itself is not.
for (const limit of [16, 100, 200]) clipCase(`clip masked longer ${limit}`, 'secret' + 'a'.repeat(limit - 7), limit);
assert.ok(splits > 0, 'no surrogate split fixture');
assert.ok(recuts > 0 && shrunk > 0 && grown > 0, 'recut fixtures');

// ---- headers (D, T): the step is read from what the real trimHeaders did with one pair ----
function headerCase(label, name, value) {
  calls.redact = 0; calls.url = 0;
  const out = N.trimHeaders(redact, { [name]: value });
  const stored = Object.values(out)[0];
  let step;
  if (calls.redact === 0 && calls.url === 0 && stored === '' && Object.keys(out)[0] === '') step = 0;
  else if (calls.url) step = 2;
  else if (stored === '***' && calls.redact === 1) step = 1;
  else step = 3;
  if (R.secretHeaderName(name) !== secretSpec(name)) {
    assert.equal(step, 1, label); // KD-3: TS hides the value, the port does not
    step = R.addressHeaderName(name) ? 2 : 3;
  }
  add(label, row('D', hex(name), hex(value)), step);
}
const VALUES = ['', 'v', 'http://u/?pw=1&a=2', 'secret key', '***'];
for (const name of [...HEADER_NAMES, ...KD3_NAMES]) for (const value of VALUES) headerCase(`header ${name} ${value}`, name, value);
const bigName = 'a'.repeat(MIB + 1);
headerCase('header over name', bigName, 'v');
headerCase('header over secret name', 'cookie' + 'a'.repeat(MIB), 'v');
headerCase('header over name at', 'a'.repeat(MIB), 'v');
for (const name of ['location', 'referer', 'x']) for (const value of ['a'.repeat(MIB), 'a'.repeat(MIB + 1), '中'.repeat(349526)])
  headerCase(`header ${name} big value ${value.length}`, name, value);
for (let i = 0; i < Number(count); i++) headerCase('header random ' + i, randomName() || 'n', pick(VALUES) + mk(next() % 40));
const pairs = list => list.length ? list.map(([k, v]) => `${hex(k)}:${hex(v)}`).join(';') : '-';
const bytesOf = list => list.reduce((s, [k, v]) => s + bl(k) + bl(v), 0);
function headersCase(label, headers) {
  const list = Object.entries(N.trimHeaders(redact, headers));
  add(label, row('T', pairs(list)), bytesOf(list));
}
headersCase('headers none', {});
for (let i = 0; i < Number(count); i++) {
  const headers = {};
  for (let k = next() % 8; k > 0; k--) headers[(next() % 3 ? randomName() : mk(next() % 140)) || 'n' + k] = mk(next() % (next() % 5 ? 60 : 1300));
  headersCase('headers random ' + i, headers);
}
headersCase('headers sixty', Object.fromEntries(Array.from({ length: 70 }, (_, k) => ['h' + k, 'v'.repeat(k)])));
// spec-only: a side over 1 MiB cannot come out of clip, the port skips such a pair.
add('headers spec big name', row('T', pairs([[bigName, 'b'], ['ab', 'c']])), 3);
add('headers spec big value', row('T', pairs([['b', bigName], ['ab', 'c']])), 3);
for (const t of ['', 'a'.repeat(2048), 'a'.repeat(2049), '\u{1f600}'.repeat(1024), '\u{1f600}'.repeat(1025), 'a'.repeat(2047) + '\u{1f600}', 'secret'.repeat(400)]) {
  const tab = mkTab();
  sendUrl(tab, 'http://x/', { request: { postData: t } });
  add('postcut ' + t.length, row('P', hex(t)), flag(tab.net[0].postCut === true));
}

// ---- fixed cases (LMAPWXWY-T1): every text input with control characters and the other rare ones ----
const fixedStart = cases.length;
const RARE = [...Array.from({ length: 32 }, (_, k) => String.fromCharCode(k)), '"', '\\', '\u2028', '\u2029', '\ufeff', ''];
for (const c of RARE) {
  const tag = 'fixed ' + (c ? c.charCodeAt(0) : 'empty');
  for (const max of [0, 1, 2]) sliceCase(`${tag} slice ${max}`, `a${c}b`, max, `a${c}b`.slice(0, max));
  overCase(tag + ' over', c);
  const tab = mkTab();
  sendUrl(tab, 'http://x/', { request: { postData: c } });
  add(tag + ' postcut', row('P', hex(c)), flag(tab.net[0].postCut === true));
  clipCase(tag + ' clip', c, 16);
  clipCase(tag + ' clip long', c.repeat(20), 16);
  for (const base of ['cookie', 'location', 'referer', 'key']) for (const name of [c + base, base + c, base.slice(0, 2) + c + base.slice(2)]) {
    nameCase(tag + ' ' + base, name);
    headerCase(tag + ' header ' + base, name, c);
  }
  nameCase(tag + ' bare', c);
  headerCase(tag + ' bare', c, c);
  headersCase(tag + ' headers', { [c || 'e']: c });
}
const fixedCount = () => cases.filter(x => x.label.startsWith('fixed ') || x.label.startsWith('headers none')).length;

// ---- weight (W) and bytes_after (B), read from real touchNet runs ----
function entriesBytes(headers) { return Object.entries(headers ?? {}).reduce((s, [k, v]) => s + bl(k) + bl(v), 0); }
const randomHeaders = () => { const h = {}; for (let k = next() % 5; k > 0; k--) h[mk(next() % 30) + 'k' + k] = mk(next() % 60); return h; };
for (let i = 0; i < Number(count) * 2; i++) {
  const tab = mkTab();
  const request = { url: mk(next() % 3000) + 'http://', method: 'POST', headers: randomHeaders() };
  if (next() % 2) request.postData = mk(next() % 3000);
  N.recordNet(tab, 'Network.requestWillBeSent', { requestId: 'a', frameId: 'F', request });
  if (next() % 2) N.recordNet(tab, 'Network.responseReceived', { requestId: 'a', response: { status: 200, mimeType: mk(next() % 150), headers: randomHeaders() } });
  if (next() % 2) N.recordNet(tab, 'Network.loadingFailed', { requestId: 'a', errorText: mk(next() % 250) || 'e' });
  const r = tab.net[0];
  const inputs = [bl(r.url), bl(r.post ?? ''), bl(r.failure ?? ''), bl(r.mime ?? ''), entriesBytes(r.reqHeaders), entriesBytes(r.resHeaders)];
  assert.equal(tab.netBytes, r.weight);
  add('weight ' + i, row('W', ...inputs), r.weight);
}
for (let i = 0; i < Number(count); i++) {
  const tab = mkTab();
  const old = 200 + next() % 5000;
  const base = old + next() % 3000000;
  const record = { n: 1, id: 'a', doc: 0, main: true, method: 'GET', url: 'u'.repeat(old - 200), t0: 0, redirects: 0, reqHeaders: {}, weight: old, received: 0, epoch: 1 };
  tab.net.push(record); tab.netById.set('a', record); tab.netBytes = base;
  record.url = 'v'.repeat(next() % 6000);
  N.recordNet(tab, 'Network.loadingFinished', { requestId: 'a', encodedDataLength: 1 });
  add('bytes_after ' + i, row('B', base, record.weight, old), tab.netBytes);
}

// ---- ring eviction (R): real touchNet through loadingFinished on one record of a built ring ----
function ringCase(label, weights, initialBytes, target, grow) {
  const tab = mkTab();
  const records = weights.map((w, k) => ({ n: k + 1, id: 'r' + k, doc: 0, main: true, method: 'GET', url: 'x'.repeat(w - 200), t0: 0, redirects: 0, reqHeaders: {}, weight: w, received: 0, epoch: 1 }));
  for (const r of records) { tab.net.push(r); tab.netById.set(r.id, r); }
  tab.netBytes = initialBytes;
  const oldWeight = records[target].weight;
  const grown = records[target];
  grown.url = grown.url + 'y'.repeat(grow ?? (next() % 4 === 0 ? 0 : next() % 5000));
  N.recordNet(tab, 'Network.loadingFinished', { requestId: grown.id, encodedDataLength: 1 });
  const pre = initialBytes + grown.weight - oldWeight;
  const dropped = records.length - tab.net.length;
  for (let k = 0; k < dropped; k++) assert.equal(tab.net[0] === records[dropped], true);
  add(label, row('R', csv(records.map(r => r.weight)), pre), dropped);
}
for (const k of [1, 2, 3, 5, 50, 199, 200, 201, 202, 230]) {
  for (let rep = 0; rep < 8; rep++) {
    const per = Math.floor(1048576 / k);
    const weights = Array.from({ length: k }, () => Math.max(200, per + (next() % 41) - 20 - (rep % 3 === 0 ? 0 : (next() % 300))));
    const sum = weights.reduce((a, b) => a + b, 0);
    ringCase(`ring k=${k} rep=${rep}`, weights, sum + (rep % 4 === 3 ? (next() % 2000) : 0), next() % k);
  }
}
for (let i = 0; i < Number(count); i++) {
  const k = 1 + next() % 230;
  const weights = Array.from({ length: k }, () => 200 + next() % (next() % 2 ? 9000 : 1500000));
  ringCase('ring random ' + i, weights, weights.reduce((a, b) => a + b, 0) + (next() % 3 === 0 ? next() % 30000 : 0), next() % k);
}
// Spec-only guard (not reachable from TS: the byte total is the sum of the weights): a weight over the total is None.
add('ring huge weight', row('R', '2199023255552,300', 2000000), 'none');
add('ring weight over total', row('R', '3000000,300', 2000000), 'none');
add('ring in-range weight', row('R', '300,300', 2000000), 1);
add('ring empty', row('R', '-', 0), 0);
add('ring empty over bytes', row('R', '-', 2000000), 0);
// exact 1 MiB boundary: the byte test is `>`, so a ring of exactly 1048576 keeps everything, one byte more drops the oldest.
for (const total of [1048574, 1048575, 1048576, 1048577, 1048578]) for (const k of [2, 3, 7]) {
  const weights = Array.from({ length: k }, () => Math.floor(total / k));
  weights[k - 1] += total - weights.reduce((a, b) => a + b, 0);
  ringCase(`ring exact ${total} k=${k}`, weights, total, 0, 0);
}
for (const k of [199, 200, 201, 202]) ringCase(`ring exact count ${k}`, Array.from({ length: k }, () => 250), 250 * k, k - 1, 0);

// ---- confirmDocument (C) ----
function confirmCase(label, n, docLoaderId, density) {
  const tab = mkTab({ docLoaderId, doc: 7 });
  const loaders = ['L1', 'L2', undefined, '', 'L1'];
  for (let k = 0; k < n; k++) {
    const rec = { n: k + 1, id: 'q' + k, doc: 0, main: next() % density !== 0, type: pick(['Document', 'XHR', 'Document', undefined, 'document']), loaderId: pick(loaders), weight: 200 };
    tab.net.push(rec);
  }
  N.confirmDocument(tab);
  const set = Boolean(tab.docLoaderId);
  const lifted = tab.net.flatMap((r, k) => r.doc === 7 ? [k] : []);
  add(label, row('C', flag(set), csv(tab.net.map(r => `${flag(r.main)}${flag(r.type === 'Document')}${flag(r.loaderId === tab.docLoaderId)}`))), csv(lifted));
}
for (const n of [0, 1, 2, 5, 17, 200, 201]) for (const loader of [null, '', 'L1', 'L2', 'zz']) for (const density of [1, 2, 4]) confirmCase(`confirm n=${n} ${loader} ${density}`, n, loader, density);
for (let i = 0; i < Number(count); i++) confirmCase('confirm random ' + i, next() % 40, pick([null, '', 'L1', 'L2']), 1 + next() % 5);

// ---- main flag (M): a new record's `main` ----
for (const known of [null, '', 'F1']) for (const frame of ['F1', 'F2', undefined, '', 7]) {
  const tab = mkTab({ mainFrameId: known });
  N.recordNet(tab, 'Network.requestWillBeSent', { requestId: 'm', frameId: frame, request: { url: 'http://x/' } });
  add(`main ${known} ${frame}`, row('M', flag(Boolean(known)), flag(frame === known)), flag(tab.net[0].main));
}

// ---- event ladder (V): the verdict is read from what the real recordNet changed ----
const KINDS = ['Page.frameNavigated', 'Network.requestWillBeSent', 'Network.responseReceived', 'Network.dataReceived', 'Network.loadingFinished', 'Network.loadingFailed', 'Network.other', 'Page.loadEventFired'];
function verdictCase(label, kindIndex, p) {
  const tab = mkTab({ mainFrameId: 'MF0', docLoaderId: 'DL0', doc: 3 });
  const rec = { n: 1, id: 'r1', doc: 1, main: true, method: 'GET', url: 'http://old/', t0: 0, redirects: 0, reqHeaders: {}, weight: 0, received: 0, epoch: 1, type: 'Document', loaderId: 'DL0' };
  tab.net.push(rec); tab.netById.set('r1', rec); tab.netSeq = 1;
  const params = { requestId: p.id, frameId: 'F', frame: p.frame, request: { url: p.url, method: 'GET' }, redirectResponse: p.redirect, dataLength: p.data, canceled: p.canceled, errorText: p.error, response: { status: 200 } };
  const existed = typeof p.id === 'string' && tab.netById.has(p.id);
  N.recordNet(tab, KINDS[kindIndex], params);
  let observed = 0;
  const kind = kindIndex > 5 ? 6 : kindIndex;
  if (kind === 0) observed = tab.mainFrameId !== 'MF0' ? (tab.docLoaderId !== 'DL0' ? 2 : 1) : 0;
  else if (kind === 1) observed = tab.net.length > 1 ? 4 : rec.redirects === 1 ? 3 : 0;
  else if (kind === 2) observed = rec.resHeaders !== undefined ? 5 : 0;
  else if (kind === 3) observed = rec.received > 0 ? 6 : 0;
  else if (kind === 4) observed = rec.ms !== undefined ? 7 : 0;
  else if (kind === 5) observed = rec.failureCode === 'canceled' ? 8 : rec.failureCode === 'failed' ? 10 : rec.failure !== undefined ? 9 : 0;
  const frame = p.frame ?? {};
  const frameMain = !frame.parentId && typeof frame.id === 'string';
  add(label, row('V', kind, flag(typeof p.id === 'string'), flag(existed), flag(Boolean(p.redirect)),
    flag(typeof p.url === 'string'), flag(frameMain), flag(typeof frame.loaderId === 'string'), flag(typeof p.data === 'number' && p.data > 0), flag(p.canceled === true), flag(typeof p.error === 'string' && p.error !== '')), observed);
}
const ids = ['r1', 'r2', 5, undefined];
const frames = [undefined, { id: 'MF1', loaderId: 'DL1' }, { id: 'MF1', loaderId: '' }, { id: 'MF1' }, { id: 'MF1', loaderId: 9 }, { id: 'MF1', parentId: 'P', loaderId: 'DL1' }, { id: 5, loaderId: 'DL1' }, { id: '', loaderId: 'DL1' }, { loaderId: 'DL1' }, { id: 'MF1', parentId: '', loaderId: 'DL1' }];
for (const id of ids) for (const redirect of [undefined, {}, null, 0]) for (const url of ['http://n/', undefined, 5, '']) for (const frame of frames) {
  verdictCase(`frame ${String(id)} ${JSON.stringify(frame)}`, 0, { id, frame, url: 'http://n/', redirect, data: 1, canceled: false, error: 'e' });
  verdictCase(`request ${String(id)} ${JSON.stringify(redirect)} ${String(url)}`, 1, { id, frame: undefined, url, redirect, data: 1, canceled: false, error: 'e' });
}
for (const id of ids) for (const k of [2, 4, 6, 7]) verdictCase(`simple ${String(id)} ${k}`, k, { id, frame: undefined, url: 'http://n/', redirect: undefined, data: 1, canceled: false, error: 'e' });
for (const id of ids) for (const data of [5, 1, 0, -1, NaN, '5', undefined, Infinity]) verdictCase(`data ${String(id)} ${String(data)}`, 3, { id, url: 'u', data, canceled: false, error: '' });
for (const id of ids) for (const canceled of [true, false, 'true', 1, undefined, null]) for (const error of ['', 'net::ERR_X', undefined, 5, null]) verdictCase(`failed ${String(id)} ${String(canceled)} ${String(error)}`, 5, { id, url: 'u', data: 1, canceled, error });
for (let i = 0; i < Number(count) * 2; i++) {
  verdictCase('verdict random ' + i, next() % 8, {
    id: pick(ids), frame: pick(frames), url: pick(['http://n/', undefined, 5, '']), redirect: pick([undefined, {}, null, 0, { status: 302 }]),
    data: pick([5, 0, -1, NaN, '5', undefined]), canceled: pick([true, false, 'true', undefined]), error: pick(['', 'net::ERR', undefined, 5]),
  });
}

// ---- editCandidate (E, X) ----
const editCode = v => { const s = String(v); return s === 'richtext' ? 1 : s === 'plaintext' ? 2 : 0; };
const editResult = list => { const r = editCandidate(list); return `${flag(r.editor)}${flag(r.richtext)}${flag(r.focusable)}`; };
for (const editable of ['richtext', 'plaintext', 'none', 'RICHTEXT', '', undefined, null, true, 1, 'plaintext-only', 'richtext ']) for (const focusable of [true, false, 'true', 1, undefined, null]) {
  const list = [{ name: 'editable', value: { value: editable } }, { name: 'focusable', value: { value: focusable } }];
  add(`edit ${String(editable)} ${String(focusable)}`, row('E', editCode(editable), flag(focusable === true)), editResult(list));
}
const propNames = ['editable', 'focusable', 'role', 'name', 'focused', 7, undefined];
const propValues = ['richtext', 'plaintext', 'x', true, false, 1, undefined, null];
function scanCase(label, list) {
  const props = list.map(p => `${p.name === 'editable' ? 0 : p.name === 'focusable' ? 1 : 2}:${editCode(p.value?.value)}:${flag(p.value?.value === true)}`);
  add(label, row('X', csv(props)), editResult(list));
}
scanCase('scan empty', []);
assert.equal(editCandidate(undefined).editor, false);
scanCase('scan one editable', [{ name: 'editable', value: { value: 'richtext' } }]);
scanCase('scan only focus', [{ name: 'focusable', value: { value: true } }]);
scanCase('scan richtext focus', [{ name: 'editable', value: { value: 'richtext' } }, { name: 'focusable', value: { value: true } }]);
scanCase('scan last wins focus', [{ name: 'focusable', value: { value: true } }, { name: 'focusable', value: { value: false } }, { name: 'editable', value: { value: 'plaintext' } }]);
scanCase('scan last wins edit', [{ name: 'editable', value: { value: 'plaintext' } }, { name: 'focusable', value: { value: true } }, { name: 'editable', value: { value: 'x' } }]);
scanCase('scan no value', [{ name: 'editable' }, { name: 'focusable' }]);
for (let i = 0; i < Number(count) * 3; i++) {
  const list = Array.from({ length: next() % 7 }, () => { const name = pick(propNames); return next() % 9 === 0 ? { name } : { name, value: { value: pick(propValues) } }; });
  scanCase('scan random ' + i, list);
}

if (!runner) {
  console.log(`${cases.length} fixtures generated from pinned Lair source (${fixedCount()} fixed, ${kd3} KD-3)`);
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases'], { input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 512 * 1024 * 1024 });
  if (run.error) throw run.error;
  if (run.status !== 0) throw Error(run.stderr || 'runner failed');
  const out = run.stdout.trimEnd().split('\n');
  assert.equal(out.length, cases.length);
  let differences = 0;
  for (const [i, fixture] of cases.entries()) {
    const fields = out[i].split('|');
    assert.equal(fields.length, 2);
    const got = fields[lane === 'hand' ? 0 : 1];
    if (String(got) !== String(fixture.expected)) {
      if (differences++ < 12) console.error(i, fixture.label, fixture.input.slice(0, 120), 'got', got.slice(0, 80), 'want', String(fixture.expected).slice(0, 80));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
