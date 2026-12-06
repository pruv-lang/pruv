import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { posix } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// The real src/desktop/browser/network-records.ts (111 lines) and agent-type.ts `editCandidate` (lines 71-80) at 33d3e35c
// run here with fake host pieces (secret redactor, Date.now). The pins keep the judge on exactly that text.
const NET_SHA = '63d85501a480069f209dace85c83d68841953a96935557932cc23b532284bd41';
const EDIT_SHA = 'acd2e752711a449060d91f6c975e23e22c43ddf064b83fe2f94389cd9bf861a8';
const sha = text => createHash('sha256').update(text).digest('hex');
const netText = readFileSync(posix.join(lair, 'src/desktop/browser/network-records.ts'), 'utf8');
assert.equal(sha(netText), NET_SHA, 'network-records.ts changed');
const typeLines = readFileSync(posix.join(lair, 'src/desktop/browser/agent-type.ts'), 'utf8').split('\n');
const editStart = typeLines.findIndex(line => line.startsWith('export function editCandidate'));
assert.ok(editStart >= 0);
let editEnd = editStart;
while (typeLines[editEnd] !== '}') editEnd++;
const editText = typeLines.slice(editStart, editEnd + 1).join('\n') + '\n';
assert.equal(sha(editText), EDIT_SHA, 'editCandidate changed');
assert.ok(netText.includes('const NET_RING = 200;') && netText.includes('const NET_RING_BYTES = 1024 * 1024;')
  && netText.includes('NET_URL_LIMIT = 2048') && netText.includes('NET_POST_LIMIT = 2048'));
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });

let clock = 1000;
const redact = text => text.replace(/secret/g, '[redacted]');
const fakes = { networkSecretRedactor: () => redact, Date: { now: () => clock++ } };
const names = Object.keys(fakes);
const code = netText.replace(/^import .*$/gm, '').replace(/^export /gm, '');
const N = new Function(...names, strip(code) + '\nreturn { recordNet, confirmDocument };')(...names.map(n => fakes[n]));
const editCandidate = new Function(strip(editText.replace(/^export /, '')) + '\nreturn editCandidate;')();

const cases = [];
function add(label, input, expected) { cases.push({ label, input, expected }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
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
let splits = 0;
const CAPS = { url: 2048, post: 2048, method: 16, mime: 100, error: 200, name: 100, value: 1000 };
function observedCase(kind, text, observe) {
  const tab = mkTab();
  const seen = observe(tab, text);
  const cap = CAPS[kind];
  const spec = sliceSpec(redact(text), seen, kind);
  splits += spec.split;
  add(`${kind} ${text.length}u`, row('S', hex(redact(text)), cap), spec.bytes);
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
    for (let rep = 0; rep < 3; rep++) {
      const text = mk(units) + (rep === 2 ? 'secret' : '');
      if (cap === 2048) {
        observedCase('url', text, (tab, t) => sendUrl(tab, t).url);
        observedCase('post', text, (tab, t) => { sendUrl(tab, 'http://x/', { request: { postData: t } }); return tab.net[0].post; });
      } else if (cap === 16) observedCase('method', text, (tab, t) => { sendUrl(tab, 'http://x/', { request: { method: t } }); return tab.net[0].method; });
      else if (cap === 100) {
        observedCase('mime', text, (tab, t) => { sendUrl(tab, 'http://x/'); N.recordNet(tab, 'Network.responseReceived', { requestId: 'a', response: { status: 200, mimeType: t } }); return tab.net[0].mime; });
        observedCase('name', text, (tab, t) => { sendUrl(tab, 'http://x/', { request: { headers: { [t]: 'v' } } }); return Object.keys(tab.net[0].reqHeaders)[0] ?? ''; });
      } else if (cap === 200) { if (text) observedCase('error', text, (tab, t) => { sendUrl(tab, 'http://x/'); N.recordNet(tab, 'Network.loadingFailed', { requestId: 'a', errorText: t || 'x' }); return tab.net[0].failure; }); }
      else observedCase('value', text, (tab, t) => { sendUrl(tab, 'http://x/', { request: { headers: { k: t } } }); return Object.values(tab.net[0].reqHeaders)[0] ?? ''; });
    }
  }
}
assert.ok(splits > 0, 'no surrogate split fixture');
// an empty errorText becomes "failed" in TS (the observed text above uses 'x'); an empty header value stays empty.
// header_cost: one capped pair, observed through trimHeaders on a request.
for (let i = 0; i < Number(count); i++) {
  const name = mk(next() % 140) || 'n';
  const value = mk(next() % 1300);
  const tab = mkTab();
  sendUrl(tab, 'http://x/', { request: { headers: { [name]: value } } });
  const [[k, v]] = Object.entries(tab.net[0].reqHeaders);
  const a = sliceSpec(redact(name), k, 'hn'), b = sliceSpec(redact(value), v, 'hv');
  add('header_cost ' + i, row('H', hex(redact(name)), hex(redact(value))), a.bytes + b.bytes);
}
for (const t of ['', 'a'.repeat(2048), 'a'.repeat(2049), '\u{1f600}'.repeat(1024), '\u{1f600}'.repeat(1025), 'a'.repeat(2047) + '\u{1f600}', 'secret'.repeat(400)]) {
  const tab = mkTab();
  sendUrl(tab, 'http://x/', { request: { postData: t } });
  add('postcut ' + t.length, row('P', hex(t)), flag(tab.net[0].postCut === true));
}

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
  const base = next() % 3000000;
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
// Spec-only guard (not reachable from TS: weights are at least 200 and far below 2^40): a weight outside the range ends the walk at -1.
add('ring bad weight', row('R', '-5,300,300', 2000000), -1);
add('ring huge weight', row('R', '2199023255552,300', 2000000), -1);
add('ring in-range weight', row('R', '300,300', 2000000), 1);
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
  const flags = tab.net.map(r => flag(r.doc === 7));
  add(label, row('C', flag(set), csv(tab.net.map(r => flag(r.main))), csv(tab.net.map(r => flag(r.type === 'Document'))), csv(tab.net.map(r => flag(r.loaderId === tab.docLoaderId)))),
    `${flags.reduce((a, b) => a + b, 0)};${csv(flags)}`);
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
const editResult = list => { const r = editCandidate(list); return r.editor ? (r.richtext ? 2 : 1) : 0; };
for (const editable of ['richtext', 'plaintext', 'none', 'RICHTEXT', '', undefined, null, true, 1, 'plaintext-only', 'richtext ']) for (const focusable of [true, false, 'true', 1, undefined, null]) {
  const list = [{ name: 'editable', value: { value: editable } }, { name: 'focusable', value: { value: focusable } }];
  add(`edit ${String(editable)} ${String(focusable)}`, row('E', editCode(editable), flag(focusable === true)), editResult(list));
}
const propNames = ['editable', 'focusable', 'role', 'name', 'focused', 7, undefined];
const propValues = ['richtext', 'plaintext', 'x', true, false, 1, undefined, null];
function scanCase(label, list) {
  const kinds = list.map(p => p.name === 'editable' ? 1 : p.name === 'focusable' ? 2 : 0);
  const values = list.map(p => p.name === 'editable' ? editCode(p.value?.value) : p.name === 'focusable' ? flag(p.value?.value === true) : 0);
  add(label, row('X', csv(kinds), csv(values)), editResult(list));
}
scanCase('scan empty', []);
assert.equal(editCandidate(undefined).editor, false);
scanCase('scan one editable', [{ name: 'editable', value: { value: 'richtext' } }]);
scanCase('scan richtext focus', [{ name: 'editable', value: { value: 'richtext' } }, { name: 'focusable', value: { value: true } }]);
scanCase('scan last wins focus', [{ name: 'focusable', value: { value: true } }, { name: 'focusable', value: { value: false } }, { name: 'editable', value: { value: 'plaintext' } }]);
scanCase('scan last wins edit', [{ name: 'editable', value: { value: 'plaintext' } }, { name: 'focusable', value: { value: true } }, { name: 'editable', value: { value: 'x' } }]);
scanCase('scan no value', [{ name: 'editable' }, { name: 'focusable' }]);
for (let i = 0; i < Number(count) * 3; i++) {
  const list = Array.from({ length: next() % 7 }, () => { const name = pick(propNames); return next() % 9 === 0 ? { name } : { name, value: { value: pick(propValues) } }; });
  scanCase('scan random ' + i, list);
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair source');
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
