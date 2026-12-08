// LMAP-UT output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<expected>\t<case line>` per case on stdout.
// The copy's sync.ts is built by run.py (assemble.py) from the exact lines of src/backend/sync-engine.ts at the pinned commit
// (LMAP-O form). The cases are abstract values; this judge runs the real Lair lines on them and writes the case line the
// harness reads. A text is `x<hex of UTF-8>`, an absent option `-`; a version vector is `dev=n,dev=n` (`_` empty).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const S = await import(pathToFileURL(join(lair, 'sync.ts')).href);

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const ox = s => (typeof s === 'string' ? hx(s) : '-');
const vvo = v => { const e = Object.entries(v); return e.length ? e.map(([k, n]) => `${k}=${n}`).join(',') : '_'; };
const obj = pairs => { const o = {}; for (const [k, n] of pairs) o[k] = n; return o; };
const pairsText = pairs => (pairs.length ? pairs.map(([k, n]) => `${k}=${n}`).join(',') : '_');
const csv = a => (a.length ? a.join(',') : '-');
const b = v => (v ? 1 : 0);

const STEP = { ignore: 'I', skipped: 'S', deferred: 'D', apply: 'A', join: 'J', remote: 'R', local: 'L' };

async function consider(c) {
  const eng = new S.Eng();
  const calls = [];
  const stats = { pulled: 0, conflicts: 0, deferred: 0, skipped: 0 };
  let hashReads = 0;
  const item = { kind: c.sess ? 'session' : 'folder', id: 'i1', updatedAt: c.rupd,
    body: c.rdel ? undefined : { session: {}, turns: [{ id: 't1', prompt: 'q', reply: 'r' }] }, tombstone: c.rdel ? { turnIds: [], deletedAt: 'd' } : undefined };
  Object.defineProperty(item, 'hash', { get() { hashReads++; return c.ihash; } });
  const local = { exists: c.lpresent, deleted: c.ldel, hash: c.lhash ?? undefined, updatedAt: c.lupd ?? undefined,
    body: c.ldel ? undefined : { session: {}, turns: [{ id: 't1', prompt: 'p', reply: 'r' }] }, turnIds: [], deletedAt: 'd' };
  eng.store = { syncItem: () => (c.row === null ? undefined : { vv: obj(c.l), hash: c.row }), syncSetItem: (k, i, vv, hash) => calls.push(['set', vv, hash]) };
  eng.host = { isBusy: () => c.busy };
  eng.remoteItem = () => (c.ok ? item : null);
  eng.local = () => local;
  eng.markStale = () => {};
  eng.applyRemote = async (keys, config, folder, kind, id, it, vv) => { calls.push(['apply', vv, hashReads]); };
  eng.makeCopy = async (keys, config, folder, id, loserBody, loserHash, loserVv, reason) => { calls.push(['copy', loserVv, reason]); };
  eng.publish = () => {};
  eng.liveSession = () => undefined;
  eng.pushBlobs = async () => {};
  const candidate = { entry: { vv: obj(c.r) } };
  await eng.consider({}, { deviceId: c.me, items: { attachments: false } }, {}, item.kind, 'i1', candidate, stats);
  let step = 'I', vv = '_', loser = '_';
  if (stats.skipped) step = 'S';
  else if (stats.deferred) step = 'D';
  for (const call of calls) {
    if (call[0] === 'apply') { step = call[2] > 0 ? 'R' : 'A'; vv = vvo(call[1]); }
    else if (call[0] === 'set') { step = call[2] === c.ihash ? 'J' : 'L'; vv = vvo(call[1]); }
    else if (call[0] === 'copy') loser = vvo(call[1]);
  }
  return [`${step}:${vv}:${loser}`,
    `C ${pairsText(c.l)} ${pairsText(c.r)} ${ox(c.row)} ${b(c.sess)} ${b(c.ok)} ${b(c.busy)} ${b(c.lpresent)} ${b(c.ldel)} ${ox(c.lhash)} ${ox(c.lupd)} ${c.me} ${b(c.rdel)} ${hx(c.rupd)} ${hx(c.ihash)}`];
}

const turns = list => list.map(t => ({ id: t.id, prompt: t.prompt ?? undefined, reply: t.reply ?? undefined }));
const turnsText = list => (list.length ? list.map(t => `${hx(t.id)},${ox(t.prompt)},${ox(t.reply)}`).join('|') : '-');

function sessionBody(over = {}) {
  return { session: { id: 's1', title: 't', createdAt: 'c', updatedAt: 'u', projectPath: '/p', sync: { owner: 'me', ownerName: '' }, ...over }, turns: [] };
}
const ctx = { deviceId: 'me', directory: '/dir', folders: new Map([['f1', 1]]) };

async function one(c) {
  switch (c.k) {
    case 'C': return consider(c);
    case 'I': {
      S.setDeviceIdsValid(c.devok);
      S.setHashes(c.shape === 0, c.shape === 4);
      const eng = new S.Eng();
      const item = { kind: c.ikind, id: c.iid, vv: obj(c.ivv), hash: c.ihash === 'H' ? 'H' : c.ihash };
      if (c.shape <= 3) item.tombstone = { turnIds: c.shape === 2 ? 'x' : [], deletedAt: c.shape === 3 ? 5 : 'd' };
      else item.body = c.shape === 6 ? undefined : {};
      const folder = { readItem: () => item };
      const got = eng.remoteItem({}, folder, c.kind, c.id, { deviceId: 'd', entry: { file: 'f', vv: obj(c.evv), hash: c.ehash } });
      S.setDeviceIdsValid(true);
      return [got ? '1' : '0', `I ${hx(c.kind)} ${hx(c.ikind)} ${hx(c.id)} ${hx(c.iid)} ${b(c.devok)} ${pairsText(c.ivv)} ${pairsText(c.evv)} ${hx(c.ihash)} ${hx(c.ehash)} ${c.shape}`];
    }
    case 'N': {
      const loser = { session: {}, turns: turns(c.loser) };
      const winner = c.hasw ? { session: {}, turns: turns(c.winner) } : undefined;
      const r = S.needsCopy(loser, winner, c.hasw ? undefined : c.tomb);
      return [r === 'diverged' ? 'D' : r === 'deleted-elsewhere' ? 'E' : '-', `N ${b(c.hasw)} ${turnsText(c.loser)} ${turnsText(c.winner)} ${c.tomb.length ? c.tomb.map(hx).join(',') : '-'}`];
    }
    case 'Y': {
      const body = { session: { title: c.title } };
      const prior = c.owner === null ? { ownerName: undefined } : { ownerName: c.owner };
      const r = S.copyPicks(body, prior, 'cid');
      return [`${hx(r.title)}:${r.i18n.key.endsWith('Unnamed') ? 'U' : 'N'}`, `Y ${hx(c.title)} ${ox(c.owner)}`];
    }
    case 'M': {
      S.setSettingKeys(c.keys);
      return [b(S.settingOk({ key: c.key }, c.id)), `M ${hx(c.key)} ${hx(c.id)} ${csv(c.keys.map(hx))}`];
    }
    case 'Z': {
      let patched = 0;
      S.reconcile.call({ config: () => ({ reconciling: c.rec }), patchConfig: () => { patched = 1; } }, { skipped: c.skipped, deferred: c.deferred });
      return [String(patched), `Z ${c.skipped} ${c.deferred} ${b(c.rec)}`];
    }
    case 'L': {
      const body = sessionBody(c.lang === null ? {} : { instructionLanguage: c.lang });
      const r = S.hydrateSession(body, undefined, ctx).session;
      return [b(r.instructionLanguage !== undefined), `L ${ox(c.lang)}`];
    }
    case 'K': {
      const item = { id: 'k1' };
      if (c.itemRestart) item.restart = { documents: ['remote'] };
      const existing = { id: 's1', turns: [], compactions: c.own ? [{ id: 'k1', ...(c.acc ? { account: 'A' } : {}), ...(c.thr ? { threadId: 'T' } : {}),
        ...(c.ownRestart ? { restart: { ...(c.docs ? { documents: ['own'] } : {}) } } : {}) }] : [] };
      const body = sessionBody({ compactions: [item] });
      const out = S.hydrateSession(body, existing, ctx).session.compactions[0];
      const docs = out.restart && out.restart.documents && out.restart.documents[0] === 'own';
      return [`${b(out.account !== undefined)},${b(out.threadId !== undefined)},${b(docs)}`, `K ${b(c.own)} ${b(c.acc)} ${b(c.thr)} ${b(c.itemRestart && c.ownRestart)} ${b(c.docs)}`];
    }
    case 'B': {
      const next = { ...(c.nroot === null ? {} : { rootId: c.nroot }), ...(c.nat === null ? {} : { atTurnId: c.nat }) };
      const body = sessionBody({ branch: next });
      const existing = { id: 's1', turns: [], ...(c.own ? { branch: { ...(c.oroot === null ? {} : { rootId: c.oroot }), ...(c.oat === null ? {} : { atTurnId: c.oat }),
        ...(c.so ? { startOp: 'S' } : {}), ...(c.cp ? { compare: 'C' } : {}) } } : {}) };
      const out = S.hydrateSession(body, existing, ctx).session.branch;
      return [`${b(out.startOp !== undefined)},${b(out.compare !== undefined)}`, `B ${b(c.own)} ${ox(c.oroot)} ${ox(c.nroot)} ${ox(c.oat)} ${ox(c.nat)} ${b(c.so)} ${b(c.cp)}`];
    }
    case 'F': {
      const folderId = c.text ? (c.known ? 'f1' : 'f9') : 5;
      const out = S.hydrateSession(sessionBody({ folderId }), undefined, ctx).session;
      return [b(out.folderId !== undefined), `F ${b(c.text)} ${b(c.known)}`];
    }
    case 'E': {
      const sync = { owner: c.me ? 'me' : 'other', ownerName: '', ...(c.origin === null ? {} : { originProjectPath: c.origin }) };
      const body = sessionBody({ projectPath: c.pp, sync });
      body.turns = [{ id: 't1', execution: { engine: 'e', model: 'm' } }];
      let existing;
      if (c.existing) {
        const exec = { ...(c.pk === null ? {} : { projectPath: c.pk }), ...(c.ap === null ? {} : { approvalPolicy: c.ap }), ...(c.sb === null ? {} : { sandbox: c.sb }) };
        existing = { id: 's1', turns: [{ id: 't1', ...(c.prior ? { execution: exec } : {}) }] };
      }
      const out = S.hydrateSession(body, existing, ctx).session;
      const ex = out.turns[0].execution;
      return [`${ox(out.projectPath)}|${hx(ex.projectPath)}|${hx(ex.approvalPolicy)}|${hx(ex.sandbox)}`,
        `E ${b(c.me)} ${ox(c.origin)} ${hx(c.pp)} ${b(c.existing)} ${b(c.prior)} ${ox(c.pk)} ${ox(c.ap)} ${ox(c.sb)}`];
    }
    case 'A': {
      const kept = c.has ? { id: 'a1', name: c.kname, mode: c.kmode, path: '/kept/p', createdAt: 'KEPT', size: 1, ...(c.ksha === null ? {} : { sha256: c.ksha }) } : undefined;
      const ref = { id: 'a1', name: c.sname, kind: c.rkind, size: 2, ...(c.rsha === null ? {} : { sha256: c.rsha }) };
      const body = sessionBody();
      body.turns = [{ id: 't1', createdAt: 'tc', attachments: [ref] }];
      const existing = { id: 's1', turns: [{ id: 't1', attachments: kept ? [kept] : [] }] };
      const out = S.hydrateSession(body, existing, ctx).session.turns[0].attachments[0];
      return [b(out.createdAt === 'KEPT'), `A ${b(c.has)} ${c.kmode} ${c.rkind} ${c.kname} ${c.sname} ${ox(c.rsha)} ${ox(c.ksha)}`];
    }
    case 'S': {
      const sync = { owner: 'me', ownerName: '', ...(c.conflict ? { conflictOf: 'o' } : {}) };
      const body = sessionBody({ updatedAt: c.updated, sync });
      const existing = c.existing ? { id: 's1', turns: [], ...(c.seenText ? { seenAt: 'EXS' } : {}) } : undefined;
      const out = S.hydrateSession(body, existing, ctx).session;
      return [ox(out.seenAt), `S ${b(c.conflict)} ${b(c.existing)} ${b(c.seenText)} ${hx(c.updated)}`];
    }
    default: throw new Error('bad case ' + c.k);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push((await one(c)).join('\t'));
process.stdout.write(out.join('\n') + '\n');
