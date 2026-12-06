import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

// Judge for bench/l3/riskgate. The oracle is the real src/desktop/browser/risk-gate.ts of Lair 54e1878a (whole-file SHA-256
// asserted, imports l1-9 replaced by fakes): createRiskGate runs against fake deps and a fake tab. riskGate / gateUpload /
// buttonClickRisks are driven as the host would drive the Pruv entries; the signature, token-frame and copies texts are read
// from the record the real code hands to riskTokens.issue.
const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const f = 'src/desktop/browser/risk-gate.ts';
const text = readFileSync(join(source, f), 'utf8');
assert.equal(createHash('sha256').update(text).digest('hex'), '5b70e440283034a4f5cccf1fe5deb481ea86b68f60386993d017ddc0d385c76f', f);
const lines = text.split('\n');
assert.ok(lines.slice(0, 9).every(l => l.startsWith('import ') || l.startsWith("import type ")), 'imports l1-9');
assert.match(lines[137], /async function riskGate\(/);
assert.match(lines[207], /async function gateUpload\(/);
assert.match(lines[250], /async function buttonClickRisks\(/);
let body = stripTypeScriptTypes(lines.slice(9).join('\n'));
body = body.replace('export function createRiskGate', 'function createRiskGate');
const names = ['basename', 'engineText', 'RT', 'buildRisk', 'dialogSignature', 'grantsCover', 'judgeDialog', 'judgeFacts', 'judgePress',
  'judgeUpload', 'normalizeAction', 'pressKind', 'readFacts', 'riskFocusExpression', 'riskPointExpression', 'riskSelectorExpression',
  'RISK_INSPECT_FUNCTION', 'summarizeText', 'targetSignature', 'frameKey'];
const make = new Function(...names, body + '\nreturn createRiskGate;');

const ctl = {};
const risksOf = n => Array.from({length: n}, (_, i) => 'r' + i);
const fakes = {
  basename: p => p, engineText: x => x, RT: {riskStale: 'stale', riskNeedsApproval: () => 'ask'},
  buildRisk: ({risks}) => ({risks, target: {role: 'r', name: 'n'}}), dialogSignature: () => 'dsig',
  grantsCover: () => ctl.covered, judgeDialog: () => risksOf(ctl.risksN), judgeFacts: () => risksOf(ctl.risksN),
  judgePress: () => risksOf(ctl.risksN), judgeUpload: () => risksOf(1), normalizeAction: () => 'act',
  pressKind: () => (ctl.pressGated ? 'enter' : null), readFacts: v => v, riskFocusExpression: () => '', riskPointExpression: () => '',
  riskSelectorExpression: () => '', RISK_INSPECT_FUNCTION: '', summarizeText: () => 't', targetSignature: facts => facts.sig,
  frameKey: frame => frame.key,
};
const deps = {
  riskTokens: {take: (g, exp) => { ctl.taken = exp; return ctl.matched; }, drop: () => { ctl.dropped = true; }, issue: exp => { ctl.issued = exp; return 'tok'; }},
  isWebUrl: u => u.startsWith('http'), isLocalUrl: u => u.startsWith('http://localhost'), redactUrl: u => u, originOf: u => 'o:' + u,
  attemptKeyOf: () => 'a', fitImage: i => i, stepImageSide: 1, stepImageBytes: 1, stepImageMs: 1,
  evalIso: async () => ctl.read, callOnRef: async () => ctl.read, refEntry: () => ctl.entry, frameWhere: async () => ctl.frameAt,
  shotPoint: async () => ({x: 1, y: 2}), rethrowAbort: () => {}, grab: async () => { throw new Error('grab'); }, requestSuspend: () => {},
  within: async () => null, pageResult: (c, t, x, outcome) => ({outcome}), pageOf: () => ({}), result: (c, outcome) => ({outcome}),
};
const gate = make(...names.map(n => fakes[n]))(deps);

const origins = {null: null, local: 'http://localhost:3000', remote: 'https://o.test'};
function setup(o) {
  Object.assign(ctl, {covered: !!o.covered, risksN: o.risksN ?? 1, pressGated: !!o.press, matched: !!o.matched, taken: undefined,
    issued: undefined, dropped: false, read: o.readNone ? {state: 'none'} : (o.noFacts ? {state: 'fail'} : {state: 'ok', facts: {sig: o.sig ?? 's'}}),
    entry: o.entry, frameAt: o.frameAt});
  const tab = {closed: true, suspended: false, capturing: 0, doc: 1, shareGen: 1, humanGen: 1, userTurn: !!o.userTurn,
    human: o.human ? {} : null, mainFrameId: o.main ?? null, view: {webContents: {getURL: () => o.topUrl ?? ''}},
    info: {id: 'tab', dialog: o.dialog ? {type: 'alert', message: 'm'} : undefined, takeover: o.takeover ? {} : undefined}};
  return {tab, ctx: {language: 'en', controller: {signal: {aborted: false}}}};
}
const outcomeCode = r => (r === null ? 0 : r.outcome === 'stale' ? 1 : (assert.equal(r.outcome, 'needs-approval'), 2));
const rows = [];
const counts = {G: 0, U: 0, B: 0, S: 0, F: 0, C: 0};
const b = v => +!!v;
const hex = s => 'x' + Buffer.from(s).toString('hex');
const pending = [];
function topFor(set, gated) { return !set ? '' : gated ? 'https://top.test/' : 'http://localhost:1/'; }
function frameAtFor(known, kind, urlSet) { return known ? {origin: origins[kind], url: urlSet ? 'https://f.test/' : ''} : undefined; }

// G: one riskGate run.
function gCase(c) {
  c = {...c, topGated: !!(c.topUrl && c.topGated)};
  pending.push(async () => {
  const hasRef = c.op === 3 || (c.op === 1 && !c.xy);
  const action = [{op: 'scroll'}, {op: 'click', ...(c.xy ? {x: 1, y: 2} : {ref: 'r1'})}, {op: 'press', key: 'Enter'},
    {op: 'type', ref: 'r1', text: 'abc', submit: c.submit ? true : undefined}, {op: 'dialog', accept: !!c.accept}][c.op];
  if (c.grant) action.grant = 'g1';
  const entry = {backendNodeId: 5, ...(c.refFrame ? {frame: {frameId: 'f1', key: 'k'}} : {})};
  const known = hasRef && c.refFrame;
  const o = setup({...c, entry, frameAt: frameAtFor(known, c.originKind, c.frameUrl), topUrl: topFor(c.topUrl, c.topGated)});
  { const r = await gate.riskGate({action, actionGrants: [], language: 'en'}, o.tab, o.ctx);
    counts.G++;
    rows.push(['G', c.op, b(c.grant), b(c.submit), b(c.accept), b(c.dialog), b(c.press), b(c.refFrame), b(c.originKind === 'null'),
      b(c.originKind === 'local'), b(c.frameUrl), b(c.topUrl), b(c.topGated), b(c.xy), b(c.readNone), c.risksN, b(c.covered), b(c.matched),
      b(c.takeover), b(c.userTurn), b(c.human), outcomeCode(r)].join(' '));
  }
  });
}
function uCase(c) {
  c = {...c, topGated: !!(c.topUrl && c.topGated)};
  pending.push(async () => {
  const entry = {backendNodeId: 5, ...(c.known ? {frame: {frameId: 'f1', key: 'k'}} : {})};
  const o = setup({...c, entry, frameAt: frameAtFor(c.known, c.originKind, c.frameUrl), topUrl: topFor(c.topUrl, c.topGated)});
  const action = {op: 'upload', ...(c.grant ? {grant: 'g1'} : {})};
  { const r = await gate.gateUpload({action, actionGrants: [], language: 'en'}, o.tab, o.ctx, entry, ['/a'], undefined, false);
    counts.U++;
    rows.push(['U', b(c.grant), b(c.known), b(c.originKind === 'null'), b(c.originKind === 'local'), b(c.frameUrl), b(c.topUrl), b(c.topGated),
      b(c.covered), b(c.matched), b(c.takeover), b(c.userTurn), b(c.human), outcomeCode(r)].join(' '));
  }
  });
}
function bCase(c) {
  c = {...c, topGated: !!(c.topUrl && c.topGated)};
  pending.push(async () => {
  const entry = {backendNodeId: 5, ...(c.known ? {frame: {frameId: 'f1', key: 'k'}} : {})};
  const o = setup({...c, entry, frameAt: frameAtFor(c.known, c.originKind, c.frameUrl), topUrl: topFor(c.topUrl, c.topGated)});
  { const r = await gate.buttonClickRisks(o.tab, o.ctx, entry);
    counts.B++;
    rows.push(['B', b(c.known), b(c.originKind === 'null'), b(c.originKind === 'local'), b(c.frameUrl), b(c.topUrl), b(c.topGated), r === null ? 0 : 1].join(' '));
  }
  });
}
// S: the signature text of an ask-path click.
function sCase(sig, hasFacts, nodeId) {
  pending.push(async () => {
  const hasNode = nodeId !== null;
  const action = {op: 'click', ...(hasNode ? {ref: 'r1'} : {x: 1, y: 2})};
  const o = setup({sig, noFacts: !hasFacts, entry: hasNode ? {backendNodeId: nodeId} : undefined, topUrl: 'https://top.test/'});
  { const r = await gate.riskGate({action, actionGrants: [], language: 'en'}, o.tab, o.ctx);
    assert.equal(outcomeCode(r), 2);
    counts.S++;
    rows.push(['S', b(hasFacts), hex(sig), b(hasNode), hasNode ? nodeId : 0, hex(ctl.issued.target)].join(' '));
  }
  });
}
// F: the token frame text of an ask-path click.
function fCase(hasFrame, frameId, origin, key, main) {
  pending.push(async () => {
  const action = {op: 'click', ref: 'r1'};
  const entry = {backendNodeId: 1, ...(hasFrame ? {frame: {frameId, key}} : {})};
  const o = setup({entry, frameAt: hasFrame ? {origin, url: 'https://f.test/'} : undefined, topUrl: 'https://top.test/', main: main === '' ? null : main});
  { const r = await gate.riskGate({action, actionGrants: [], language: 'en'}, o.tab, o.ctx);
    assert.equal(outcomeCode(r), 2);
    counts.F++;
    rows.push(['F', b(hasFrame), hex(frameId), b(origin !== null), hex(origin ?? ''), hex(key), hex(main), hex(ctl.issued.frame)].join(' '));
  }
  });
}
// C: the copies text of an ask-path gateUpload.
function cCase(files, meta) {
  pending.push(async () => {
  const entry = {backendNodeId: 7};
  const o = setup({sig: 'S', entry, topUrl: 'https://top.test/'});
  { const r = await gate.gateUpload({action: {op: 'upload'}, actionGrants: [], language: 'en'}, o.tab, o.ctx, entry, files, meta, false);
    assert.equal(outcomeCode(r), 2);
    const prefix = 'S|#7|';
    assert.ok(ctl.issued.target.startsWith(prefix));
    const copies = ctl.issued.target.slice(prefix.length);
    counts.C++;
    const joined = (items) => { let s = ''; const ends = []; for (const it of items) { s += it; ends.push(Buffer.byteLength(s)); } return [s, ends.length ? ends.join(',') : '-']; };
    const [fj, fe] = joined(files);
    const shas = files.map((_, i) => meta?.[i]?.sha256 ?? '');
    const [sj, se] = joined(shas);
    const sizes = files.map((_, i) => meta?.[i]?.size ?? 0);
    rows.push(['C', hex(fj), fe, sizes.length ? sizes.join(',') : '-', hex(sj), se, hex(copies)].join(' '));
  }
  });
}

// ---- cases
let state = (Number(seed) >>> 0) || 1;
const rnd = n => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state % n; };
const pick = a => a[rnd(a.length)];
const flip = () => rnd(2) === 1;
const kinds = ['null', 'local', 'remote'];
// exhaustive small ladders: every op with every bool of the early ladder, one fixed tail
for (let op = 0; op <= 4; op++) for (let m = 0; m < 32; m++) {
  gCase({op, grant: m & 1, submit: m & 2, accept: m & 4, dialog: m & 8, press: m & 16, refFrame: false, originKind: 'remote', frameUrl: true,
    topUrl: true, topGated: true, xy: false, readNone: false, risksN: 1, covered: false, matched: true});
}
// exhaustive frame / url ladder for a gated click with a ref and for gateUpload / buttonClickRisks
for (let m = 0; m < 256; m++) {
  const c = {grant: m & 1, known: m & 2, originKind: kinds[(m >> 2) & 3], frameUrl: m & 16, topUrl: m & 32, topGated: (m & 32) && (m & 64),
    covered: m & 128, matched: true};
  if ((m >> 2 & 3) === 3) continue;
  gCase({op: 1, ...c, refFrame: c.known, submit: false, accept: false, dialog: false, press: false, xy: false, readNone: false, risksN: 1});
  uCase(c); bCase(c);
}
// the final ladder, every combination, for riskGate and gateUpload
for (let m = 0; m < 128; m++) for (const risksN of [0, 1, 3]) {
  const c = {grant: m & 1, matched: m & 2, takeover: m & 4, userTurn: m & 8, human: m & 16, covered: m & 32, readNone: m & 64};
  gCase({op: pick([1, 3, 2, 4]), ...c, submit: true, accept: true, dialog: true, press: true, refFrame: flip(), originKind: pick(kinds), frameUrl: true,
    topUrl: true, topGated: true, xy: false, risksN});
  if (risksN === 1) uCase({...c, known: false, originKind: 'remote', frameUrl: true, topUrl: true, topGated: true});
}
// random across everything
for (let i = 0; i < Number(randomCount); i++) {
  gCase({op: rnd(5), grant: flip(), submit: flip(), accept: flip(), dialog: flip(), press: flip(), refFrame: flip(), originKind: pick(kinds),
    frameUrl: flip(), topUrl: flip(), topGated: flip(), xy: flip(), readNone: rnd(4) === 0, risksN: rnd(3), covered: flip(), matched: flip(),
    takeover: rnd(4) === 0, userTurn: rnd(4) === 0, human: rnd(4) === 0});
}
const texts = ['', 'button|Send|submit', 'a|b|#c', 'é漢😀', 'x'.repeat(300), '"q"', '\\', 'tab\there', ' |\u007f'];
for (const sig of texts) for (const hasFacts of [true, false]) for (const id of [null, 0, 1, 48213, 2147483647, 9007199254740991]) sCase(sig, hasFacts, id);
for (let i = 0; i < Number(randomCount) / 4; i++) sCase(pick(texts) + String.fromCharCode(33 + rnd(90)) + pick(texts), flip(), flip() ? null : rnd(1e9));
const fids = ['', 'f1', 'FRAME-7', '漢字', '|'];
for (const hasFrame of [true, false]) for (const fid of fids) for (const origin of [null, '', 'https://o.test', 'null', 'é']) for (const key of ['', 'k', 'a|b']) for (const main of ['', 'main-1', '漢']) fCase(hasFrame, fid, origin, key, main);
const pool = ['a', 'é', '漢', '😀', '"', '\\', '/', '\n', '\r', '\t', '\b', '\f', '\u0001', '\u001f', '\u007f', ' ', ' ', '</', "'", '\u0000'];
const word = () => { let s = ''; for (let n = rnd(6); n > 0; n--) s += pick(pool); return s; };
const hexs = () => Array.from({length: rnd(3) === 0 ? 0 : 64}, () => '0123456789abcdef'[rnd(16)]).join('');
cCase([], undefined);
cCase([], []);
cCase(['/a'], undefined);
cCase(['/a', '/b'], [{size: 5, sha256: 'ab'}]);
cCase(['', ''], [{size: 0, sha256: ''}, {size: 9007199254740991, sha256: ''}]);
cCase(['"', '\\', '\n', '\u0001\u001f'], [{size: 1, sha256: '"'}, {size: 2, sha256: '\\'}, {size: 3, sha256: '\u0002'}, {size: 4, sha256: '😀'}]);
for (let i = 0; i < Number(randomCount) / 4; i++) {
  const n = rnd(7);
  const files = Array.from({length: n}, word);
  const meta = rnd(5) === 0 ? undefined : Array.from({length: rnd(n + 2)}, () => ({size: rnd(3) === 0 ? 0 : rnd(1e9) * rnd(1000), sha256: hexs()}));
  cCase(files, meta);
}
for (const run of pending) await run();
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log('oracle cases ' + rows.length + ': ' + Object.entries(counts).map(([k, v]) => k + ' ' + v).join(', '));
