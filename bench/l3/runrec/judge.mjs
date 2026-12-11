// LMAP-UM output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/backend/run-record.ts at fc7754176 (run.py checks that every cut is a run of lines of the
// copy) with the types stripped, plus the real withinPath / insideKey of src/backend/path-compare.ts. Per case it prints
// `<answer>\t<harness line>`; the ports must equal the answer, there is no known difference column.
// Cut pieces: holdAbove, DELIVERY_ATTEMPTS_KEPT, recordDeliveryAttempt, attemptExtra, markDelivered, markChildDelivered,
// storedReceiptMatchesSend, the `ids` filter of it, receivedRequest, judgeSendBeforeRun, DELIVERED_KEPT, pruneChildResults,
// mergeCrossEdits, noteCrossEdits, mentionedFiles; and the parts of mentionedFiles the ports take apart: the link regex
// (`paths`), pathShaped, hasExtension, the network test, the plain regex (`plain`), the candidates line, the keep test
// and the decoded-path verdict block. Each part is wrapped in a small function with the same local names.
// Host work is stubbed: statSync / percentDecodedPath are tables the case (a hash of the path) fills and the harness line
// carries, isAbsolute is node's posix or win32, samePath is `===`, JSON.parse and the store callbacks are the scenario.
import { readFileSync } from 'node:fs';
import { join, posix, win32 } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lairDir, casesPath] = process.argv.slice(2);
const runRecord = 'src/backend/run-record.ts';
const read = name => readFileSync(join(lairDir, name), 'utf8');
const src = read(runRecord);
const pcSrc = read('src/backend/path-compare.ts');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(src, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (start, what) => cut(src, new RegExp(`^${start}.*$`, 'm'), what);

const parts = {
  holdAbove: line('export function holdAbove\\(', 'holdAbove'),
  attemptsKept: line('const DELIVERY_ATTEMPTS_KEPT = ', 'DELIVERY_ATTEMPTS_KEPT'),
  recordAttempt: block('export function recordDeliveryAttempt\\(', 'recordDeliveryAttempt'),
  attemptExtra: block('export function attemptExtra\\(', 'attemptExtra'),
  markDelivered: block('export function markDelivered\\(', 'markDelivered'),
  markChild: block('export function markChildDelivered\\(', 'markChildDelivered'),
  receipt: block('export function storedReceiptMatchesSend\\(', 'storedReceiptMatchesSend'),
  idsFilter: cut(src, /^ {4}const ids = Array\.isArray\(payload\.attachmentIds\)\n[^\n]*$/m, 'ids filter'),
  received: block('export function receivedRequest\\(', 'receivedRequest'),
  judge: block('export function judgeSendBeforeRun\\(', 'judgeSendBeforeRun'),
  keptResults: line('const DELIVERED_KEPT = ', 'DELIVERED_KEPT'),
  prune: block('export function pruneChildResults\\(', 'pruneChildResults'),
  merge: block('export function mergeCrossEdits\\(', 'mergeCrossEdits'),
  note: block('export function noteCrossEdits\\(', 'noteCrossEdits'),
  viewable: line('const viewableResult = ', 'viewableResult'),
  mention: block('export function mentionedFiles\\(', 'mentionedFiles'),
  linkRe: cut(src, /^ {2}const paths = \[\.\.\.reply\.matchAll\([^\n]*\n[^\n]*$/m, 'link paths'),
  shaped: cut(src, /^ {2}const pathShaped = [^\n]*\n[^\n]*$/m, 'pathShaped'),
  ext: cut(src, /^ {2}const hasExtension = [^\n]*$/m, 'hasExtension'),
  net: cut(src, /^ {4}if \(found === 'missing' && !\/\^[^\n]*$/m, 'network test'),
  plainRe: cut(src, /^ {2}const plain = [^\n]*\n[^\n]*$/m, 'plain paths'),
  cands: cut(src, /^ {4}const candidates = [^\n]*$/m, 'candidates'),
  keep: cut(src, /^ {4}if \(found === 'folder' \|\| [^\n]*$/m, 'keep test'),
  decoded: cut(src, /^ {8}if \(decodedFound === 'folder'\) continue;\n[^]*?^ {8}\}$/m, 'decoded verdict'),
};
const dependencies = [
  ['src/backend/files.ts', /^export function percentDecodedPath\([^]*?^\}$/m],
  ['src/backend/requests/common.ts', /^export const identifier = .*$/m],
  ['src/backend/workspace.ts', /^export function within\([^]*?^\}$/m],
  ['src/shared/file-types.ts', /^const KIND_BY_EXT: [^]*?^\};$/m],
  ['src/shared/file-types.ts', /^export function fileExt\([^]*?^\}$/m],
  ['src/shared/file-types.ts', /^export function fileKind\([^]*?^\}$/m],
  ['src/shared/session-run.ts', /^export const RESULT_PRIORITY_KINDS: .*$/m],
].map(([name, re]) => [name, cut(read(name), re, re.source)]);
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify([...Object.values(parts).map(piece => [runRecord, piece]), ...dependencies]));
  process.exit(0);
}

const dependencyBody = dependencies.map(([, piece]) => piece).join('\n');
// ---- stubs and the real path-compare
const pc = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(pcSrc)));
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const x = s => 'x' + hex(s);
const cur = { plat: 'linux', win: false, salt: 0, mix: [4, 4, 1, 1], stat: new Map(), dec: new Map(), probes: [], defaultMtime: 0 };
const nodePlat = code => (code === 0 ? 'win32' : code === 1 ? 'darwin' : 'linux');
class WireError extends Error { constructor(text, message) { super(message); this.text = text; } }
const wire = key => ({ key });
const hashOf = s => { let h = 2166136261 ^ cur.salt; for (const ch of s) { h = Math.imul(h ^ ch.codePointAt(0), 16777619) >>> 0; } return h; };
function kindOf(path) {
  if (cur.stat.has(path)) return cur.stat.get(path);
  const total = cur.mix.reduce((a, b) => a + b, 0);
  let r = hashOf(path) % total;
  const kinds = ['F', 'M', 'D', 'U'];
  let k = 0;
  while (r >= cur.mix[k]) { r -= cur.mix[k]; k++; }
  cur.stat.set(path, kinds[k]);
  return kinds[k];
}
const statSync = path => {
  cur.probes.push(path);
  const obs = kindOf(path);
  const [k, mtimeMs] = Array.isArray(obs) ? obs : [obs, cur.defaultMtime];
  if (k === 'D') return { isDirectory: () => true, isFile: () => false };
  if (k === 'F' || k === 'O') return { isDirectory: () => false, isFile: () => k === 'F', mtimeMs };
  const error = new Error('stat'); error.code = k === 'M' ? 'ENOENT' : k === 'N' ? 'ENOTDIR' : 'EACCES'; throw error;
};
const scriptedDecode = (path, decode) => cur.dec.has(path) ? cur.dec.get(path) ?? undefined : decode(path);
const isAbsolute = path => (cur.win ? win32.isAbsolute(path) : posix.isAbsolute(path));
globalThis.__rr = {
  statSync, isAbsolute, wire, WireError, scriptedDecode, samePath: (a, b) => pc.samePath(a, b, cur.plat),
  withinPath: (r, p, same = true) => pc.withinPath(r, p, same, cur.plat),
};

const body = `const { statSync, isAbsolute, wire, WireError, scriptedDecode, samePath, withinPath } = globalThis.__rr;
${dependencyBody.replace('export function percentDecodedPath', 'export function pinnedDecode')}
const percentDecodedPath = (path: string) => scriptedDecode(path, pinnedDecode);
${parts.holdAbove}
${parts.attemptsKept}
${parts.recordAttempt}
${parts.attemptExtra}
${parts.markDelivered}
${parts.markChild}
${parts.receipt}
${parts.received}
${parts.judge}
${parts.keptResults}
${parts.prune}
${parts.merge}
${parts.note}
${parts.viewable}
${parts.mention}
export const idsOf = payload => { ${parts.idsFilter} return ids; };
export const linkPaths = reply => { ${parts.linkRe} return [...new Set(paths)]; };
export const shaped = path => { ${parts.shaped} return pathShaped(path); };
export const hasExt = path => { ${parts.ext} return hasExtension(path); };
export const isNet = path => ${parts.net.match(/!(\/.+\/)\.test\(path\)/)[1]}.test(path);
export const plainPaths = reply => { ${parts.plainRe} return [...new Set(plain)]; };
export const candidatesOf = raw => { ${parts.cands} return candidates; };
export const keepFound = (found, path, ext) => { const hasExtension = () => ext; for (const turn of [0]) { ${parts.keep} return true; } return false; };
export const decodedVerdict = decodedFound => { const files = []; const decoded = 'd'; for (const turn of [0]) {
${parts.decoded}
  return 'F'; } return files.length ? 'U' : 'S'; };
`;
const M = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(body.replace(/^export function /gm, 'function ') + '\nexport { holdAbove, recordDeliveryAttempt, attemptExtra, markDelivered, markChildDelivered, storedReceiptMatchesSend, receivedRequest, judgeSendBeforeRun, pruneChildResults, mergeCrossEdits, noteCrossEdits, mentionedFiles, pinnedDecode };\n')));

// ---- text helpers shared with the harness line
const o = v => (v === null || v === undefined ? '-' : x(v));
const f = b => (b ? 1 : 0);
const texts = a => `${a.length}${a.map(s => ' ' + x(s)).join('')}`;
const KIND = { both: 0, unsure: 1, command: 2, terminal: 3, temporary: 4 };
const crossTok = l => `${x(l.sessionId)},${l.turnId === undefined ? '-' : x(l.turnId)},${KIND[l.kind]},${x(l.title)},${l.more === undefined ? '-' : l.more},${l.temporary ? 1 : 0},${l.paths && l.paths.length ? l.paths.map(x).join(';') : '-'}`;
const crossList = a => (a ?? []).map(crossTok).join('|');
const crosses = a => `${a.length}${a.map(l => ' ' + crossTok(l)).join('')}`;
const listAnswer = a => `${a.length}:${a.map(hex).join(',')}`;
const keyOf = (path, plat) => pc.insideKey(path, plat) ?? '';

// ---- the receipt / send scenarios
function receiptCase(c) {
  const receipt = { canonicalPayload: c.payload };
  let ok = 1, hasText = 0, text = '', ids = [];
  try {
    const payload = JSON.parse(c.payload);
    if (payload === null) throw new Error('null');
    ids = M.idsOf(payload);
    if (typeof payload.text === 'string') { hasText = 1; text = payload.text; }
  } catch { ok = 0; }
  return { answer: M.storedReceiptMatchesSend(receipt, c.text, c.ids) ? 'T' : 'F', line: `R ${ok} ${hasText} ${x(text)} ${texts(ok ? ids : [])} ${x(c.text)} ${texts(c.ids)}` };
}
function sendCase(c) {
  // the nine facts are realized by a scenario; unreachable combinations ignore the unreachable bits
  const [stored_live, stored_same, state_live, prepared_given, prepared_same, prior_found, prior_same, queued_found, queued_same] = c.f.map(Boolean);
  const text = 't', ids = ['11111111-2222-3333-4444-555555555555', 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee'];
  const session = { id: 's', turns: [], queue: [] };
  const request = { kind: 'send', requestId: 'r', text, attachmentIds: ids };
  if (prepared_given) request.preparedRequestId = 'p';
  const stored = !stored_live ? [null, undefined, { sessionId: 'other', state: 'ready', canonicalPayload: '{}' }, { sessionId: 's', state: 'prepared', canonicalPayload: '{}' }][c.v % 4]
    : { sessionId: 's', state: 'ready', canonicalPayload: JSON.stringify({ text: stored_same ? text : 'zz', attachmentIds: ids }) };
  const sendIds = request.attachmentIds;
  const same = ok => (ok ? { text, ids: [...sendIds] } : { text: c.v % 2 ? 'other' : text, ids: c.v % 2 ? [...sendIds] : [...sendIds, 'extra'] });
  if (prior_found) {
    const s = same(prior_same);
    session.turns.push({ id: 'r', prompt: s.text, attachments: s.ids.map(id => ({ id })) });
  }
  if (queued_found) {
    const s = same(queued_same);
    const item = { id: 'r', text: s.text, attachments: s.ids.map(id => ({ id })) };
    if (c.v % 3 === 0) session.turns.push({ id: 'q', steers: [item] }); else session.queue.push(item);
  }
  const deps = {
    refuseDiscarded() {},
    storedReceipt: () => stored,
    receiptState: () => (state_live ? 'running' : ['absent', 'content-mismatch', 'prepared'][c.v % 3]),
    preparedContent: () => { const s = same(prepared_same); return { text: s.text, attachmentIds: s.ids }; },
  };
  let answer;
  try { answer = M.judgeSendBeforeRun(session, request, deps) ? 'S' : 'R'; }
  catch (e) { answer = e.text.key === 'wireRequests.receipt.preparedMismatch' ? 'P' : 'O'; }
  // the facts the Lair lines derive, read back from the scenario with the same expressions
  const sameIds = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  let facts;
  {
    const storedLive = !!(stored && stored.sessionId === session.id && stored.state !== 'prepared');
    const storedSame = storedLive && M.storedReceiptMatchesSend(stored, request.text, sendIds);
    const stateLive = storedLive && !['absent', 'content-mismatch', 'prepared'].includes(deps.receiptState());
    const prepGiven = !!request.preparedRequestId;
    const prep = prepGiven ? deps.preparedContent() : null;
    const prepSame = prepGiven && request.text === prep.text && sameIds(sendIds, prep.attachmentIds);
    const prior = M.receivedRequest(session, 'r');
    const priorSame = !!prior && prior.text === request.text && sameIds(prior.attachmentIds, sendIds);
    const queued = session.queue.find(item => item.id === 'r');
    const steered = session.turns.flatMap(turn => turn.steers ?? []).find(steer => steer.id === 'r');
    const q = queued ?? steered;
    const queuedSame = !!q && q.text === request.text && sameIds(q.attachments.map(file => file.id), sendIds);
    facts = [storedLive, storedSame, stateLive, prepGiven, prepSame, !!prior, priorSame, !!q, queuedSame];
  }
  return { answer, line: `J ${facts.map(f).join(' ')}` };
}

// ---- noteCrossEdits scenario
function crossFlow(c) {
  const plat = c.plat;
  cur.plat = nodePlat(plat);
  const clone = v => structuredClone(v);
  const peers = new Map(Object.entries(clone(c.peers)));
  const pending = new Set(c.pending), failing = new Set(c.failing);
  const session = { id: c.session.id, title: c.session.title, temporary: c.session.temporary || undefined };
  const turn = { id: c.turnId, changes: c.mine.map(path => ({ path })), checkpoint: { key: c.slotKey, concurrent: clone(c.items), files: c.files.map(file => ({ ...file })) } };
  if (c.changedNo) turn.checkpoint.changed = 'no';
  if (c.initial) turn.checkpoint.crossEdits = clone(c.initial);
  const saves = [];
  const deps = {
    session: id => peers.get(id),
    pendingResult: key => pending.has(key),
    save: next => { saves.push(next); if ([...failing].some(key => key === `${next.id}`)) throw new Error('save'); },
    saveFailed() {}, changed() {},
  };
  // a peer fails to save when its id is listed in `failing`
  const titleOf = id => { const peer = peers.get(id); return peer ? (peer.title.trim().slice(0, 40) || '제목 없는 대화') : '지운 대화'; };
  const items = turn.checkpoint.concurrent;
  const before = items.map(item => {
    const peer = peers.get(item.sessionId);
    const peerTurn = peer?.turns.find(entry => entry.id === item.holdId);
    const ok = !!(peer && peerTurn && peerTurn.status !== 'running' && peerTurn.checkpoint);
    return { peerTurn, ok, theirs: ok ? (peerTurn.changes ?? []).map(entry => entry.path) : [], init: ok ? clone(peerTurn.checkpoint.crossEdits ?? []) : [] };
  });
  M.noteCrossEdits(deps, session, turn);
  let answer = crossList(turn.checkpoint.crossEdits);
  const seen = new Set();
  const lineItems = [];
  items.forEach((item, i) => {
    const id = `${item.sessionId}:${item.holdId}`;
    const peer = peers.get(item.sessionId);
    const b = before[i];
    const apply = pending.has(id) || !failing.has(item.sessionId);
    lineItems.push({ item, peer, b, apply });
    if (!seen.has(id)) {
      seen.add(id);
      if (b.ok) answer += '#' + crossList(b.peerTurn.checkpoint.crossEdits);
    }
  });
  const line = [
    'X', x(keyOf(c.slotKey, cur.plat)), plat, f(c.changedNo), f(!c.files.length), f(c.files.some(file => file.uncertain)),
    x(session.id), x(session.title.trim().slice(0, 40) || '제목 없는 대화'), f(session.temporary), x(turn.id), texts(c.mine), crosses(c.initial ?? []),
    lineItems.length,
    ...lineItems.map(({ item, peer, b, apply }) => [
      x(item.sessionId), x(item.holdId), item.kind === 'request' ? 0 : item.kind === 'command' ? 1 : 2, x(keyOf(item.key, cur.plat)),
      f(item.temporary), f(peer?.temporary), x(titleOf(item.sessionId)), f(b.ok), f(apply), texts(b.theirs), crosses(b.init),
    ].join(' ')),
  ].join(' ');
  return { answer, line };
}

// ---- Discovery: make a host world before the oracle executes. Its answers carry
// the observed probes, while runner input carries all potential host observations.
function mentionCase(c) {
  cur.win = !!c.win;
  cur.plat = c.win ? 'win32' : nodePlat(c.plat ?? 2);
  cur.salt = c.salt;
  cur.mix = c.mix;
  cur.stat = new Map(Object.entries(c.stat ?? {}));
  cur.dec = new Map(Object.entries(c.decode ?? {}));
  cur.defaultMtime = c.mtime ?? 0;
  const start = Number(c.start ?? 'NaN');
  const paths = new Set(M.linkPaths(c.reply));
  for (const raw of M.plainPaths(c.reply)) for (const path of M.candidatesOf(raw)) paths.add(path);
  const decoded = new Map();
  for (const path of [...paths]) {
    const alias = scriptedDecode(path, M.pinnedDecode);
    if (alias !== undefined) { decoded.set(path, alias); paths.add(alias); }
  }
  const world = [...paths].map(path => {
    const obs = kindOf(path);
    const [kind, mtime] = Array.isArray(obs) ? obs : [obs, cur.defaultMtime];
    const same = c.work && pc.samePath(c.work, path, cur.plat);
    const inside = c.work && pc.withinPath(c.work, path, true, cur.plat);
    return `${x(path)} ${kind} ${mtime} ${f(same)} ${f(inside)} ${o(decoded.get(path))}`;
  });
  cur.probes = [];
  const files = M.mentionedFiles(c.reply, c.work || undefined, start, c.noFolder);
  const answer = `${files.map(({ path, source }) => `${hex(path)}:${source}`).join(',')}#${cur.probes.map(hex).join(',')}`;
  return { answer, line: `W ${f(c.win)} ${x(c.work)} ${x(c.reply)} ${start} ${f(c.noFolder)} ${world.length} ${world.join(' ')}` };
}

const FOUND = ['folder', 'file', 'missing', 'unknown'];
function answer(c) {
  switch (c.k) {
    case 'H': {
      cur.plat = nodePlat(c.plat);
      return { answer: M.holdAbove(c.a, c.b) ? 'T' : 'F', line: `H ${c.plat} ${x(keyOf(c.a, cur.plat))} ${x(keyOf(c.b, cur.plat))}` };
    }
    case 'M': {
      const item = { id: 'i', ...(c.d ? { deliveredTurnId: 'd' } : {}), ...(c.c ? { correctedAt: 1 } : {}), ...(c.cs ? { correctionDeliveredTurnId: 'k' } : {}) };
      const r = M.markDelivered(item, 'T');
      return { answer: r ? 'C' : item.deliveredTurnId === 'T' ? 'F' : 'N', line: `M ${f(c.d)} ${f(c.c)} ${f(c.cs)}` };
    }
    case 'K': {
      const r = { ...(c.d ? { deliveredTurnId: 'd' } : {}) };
      return { answer: M.markChildDelivered(r, 'T', 'A') ? 'T' : 'F', line: `K ${f(c.d)}` };
    }
    case 'A': {
      const item = { id: 'i', ...(c.d ? { deliveredTurnId: 'd' } : {}), ...(c.c ? { correctedAt: 1 } : {}), ...(c.cs ? { correctionDeliveredTurnId: 'k' } : {}) };
      const r = M.attemptExtra(item, c.ao ? new Set(['i']) : new Set(['other']));
      return { answer: r === 'correction' ? 'C' : r === 'apply' ? 'A' : 'N', line: `A ${f(c.d)} ${f(c.c)} ${f(c.cs)} ${f(c.ao)}` };
    }
    case 'T': {
      const item = { id: 'i', delivery: { attempts: Array.from({ length: c.kept }, (_, i) => ({ turnId: String(i) })) } };
      M.recordDeliveryAttempt(item, { turnId: 'new' });
      return { answer: String(c.kept + 1 - item.delivery.attempts.length), line: `T ${c.kept}` };
    }
    case 'Z': {
      const session = { id: 's', turns: [], queue: [] };
      const request = { kind: 'send', requestId: 'r', text: 't', attachmentIds: c.a, preparedRequestId: 'p' };
      let r;
      try { r = M.judgeSendBeforeRun(session, request, { refuseDiscarded() {}, storedReceipt: () => undefined, receiptState: () => 'absent', preparedContent: () => ({ text: 't', attachmentIds: c.b }) }); }
      catch { r = null; }
      return { answer: r === false ? 'T' : 'F', line: `Z ${texts(c.a)} ${texts(c.b)}` };
    }
    case 'R': return receiptCase(c);
    case 'I': return { answer: M.identifier.test(c.s) ? 'T' : 'F', line: `I ${x(c.s)}` };
    case 'Q': {
      let flat = 0;
      const turns = c.turns.map((t, i) => {
        if (!t.merged) return { id: t.id, prompt: 't' + i };
        return { id: t.id, merged: t.merged.map(id => ({ id, text: 'p' + flat++ })) };
      });
      const r = M.receivedRequest({ turns }, c.id);
      const answer = r === undefined ? 'M' : r.text[0] === 'p' ? 'P' + r.text.slice(1) : 'T' + r.text.slice(1);
      const lens = c.turns.map(t => (t.merged ? t.merged.length : 0));
      const line = `Q ${x(c.id)} ${c.turns.length}${c.turns.map((t, i) => ` ${x(t.id)} ${f(!!t.merged)} ${lens[i]}`).join('')} ${texts(c.turns.flatMap(t => t.merged ?? []))}`;
      return { answer, line };
    }
    case 'J': return sendCase(c);
    case 'U': {
      const results = c.items.map(it => ({ id: it.id, ...(it.delivered ? { deliveredTurnId: it.delivered } : {}), ...(it.dropped ? { droppedAt: 'at' } : {}) }));
      const out = M.pruneChildResults(results, c.keep === '' ? undefined : c.keep);
      const answer = out === results ? 'S' : 'K' + out.map(r => results.indexOf(r)).join(',');
      return { answer, line: `U ${x(c.keep)} ${c.items.length}${c.items.map(it => ` ${x(it.id)} ${x(it.delivered)} ${f(it.dropped)}`).join('')}` };
    }
    case 'C': {
      const turn = { checkpoint: { crossEdits: structuredClone(c.merged) } };
      M.mergeCrossEdits(turn, structuredClone(c.lines));
      return { answer: crossList(turn.checkpoint.crossEdits), line: `C ${crosses(c.merged)} ${crosses(c.lines)}` };
    }
    case 'X': return crossFlow(c);
    case 'N': {
      cur.win = !!c.win;
      return { answer: [M.shaped(c.p), M.hasExt(c.p), M.isNet(c.p)].map(b => (b ? 'T' : 'F')).join(''), line: `N ${f(c.win)} ${x(c.p)}` };
    }
    case 'P': return { answer: listAnswer(M.linkPaths(c.s)), line: `P ${x(c.s)}` };
    case 'Y': return { answer: listAnswer(M.plainPaths(c.s)), line: `Y ${x(c.s)}` };
    case 'G': {
      const cands = M.candidatesOf(c.s);
      return { answer: cands.length > 1 ? 'S' + hex(cands[1]) : 'N', line: `G ${x(c.s)}` };
    }
    case 'W': return mentionCase(c);
    case 'V': return { answer: M.keepFound(c.found, c.p, c.ext) ? 'T' : 'F', line: `V ${FOUND.indexOf(c.found)} ${f(c.ext)}` };
    case 'E': return { answer: M.decodedVerdict(c.found), line: `E ${FOUND.indexOf(c.found)}` };
    default: throw new Error('judge: case kind ' + c.k);
  }
}

function clean(v) {
  if (typeof v === 'string') { if (v !== Buffer.from(v, 'utf8').toString('utf8')) throw new Error('judge: text is not UTF-8 clean'); }
  else if (Array.isArray(v)) v.forEach(clean);
  else if (v && typeof v === 'object') Object.values(v).forEach(clean);
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  clean(c);
  const r = answer(c);
  out.push(`${r.answer}\t${r.line ?? ''}`);
}
process.stdout.write(out.join('\n') + '\n');
