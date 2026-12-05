// LMAP-FJ output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy `lair.ts` holds a stub (not Lair lines: the imported types, WireError / wire, copiedTurn /
// threadSlot / sameSendCancelTarget as in src/logic, a sendCancelTarget that answers `G.__now`, planWithdraw /
// mergeIntoDraft answering by `G.__ok`, no usage row, RUNNING, message, logLine, wireReason), then the exact Lair lines
// src/backend/send-cancel.ts l14-436 (asserted against d4ba65e3), then an export line for the internal fns (not Lair
// lines). Node strips the types and runs the lines as written. Texts are hex of their UTF-8 bytes (`-` ''); ids are
// plain ASCII tokens, `U` undefined, `~` ''. Engines: c codex, l claude, g grok. Capability codes 0 none, 1 'message',
// 2 'turn'. Times are one digit d -> `2026-12-05T10:0d:00.000Z`.
// `W live closing sf interrupted sent last pending n state* ok saved att cleared host temp` -> withdrawStopped ops
// `R temp seng n (eng acct copied sent end)* idx teng tacct tsent tturn tend bind rew last ctx others cut cmsg cap` ->
//     planEngineRewind: `same` or `fresh|engineEndId|slots`
// `M msg exec cap count:hexchar`        -> markSteerCut: `none` or `<K kept / X>:<messageId>`
// `X n (id delivery status cancelled)* id` -> markSteerCancelled: `<bool>:<cancelled flags>`
// `Y sid n (id delivery status cutkind)* q (id delivery)* cap tend` -> sendCancelWay
// `T hex`                               -> titleOf, hex (spec: a final lone high surrogate dropped, KD-1)
// `Q nq (id k id*)* nd id* nc id*`       -> pruneDeliveryQueue + markDeliveryCanceled: `queue|marks`
// `S nowp nowturn nowsteer lastn id* q (id delivery)* turn steer` -> stillTarget 0 / 1
// `C ...`                               -> cancelSent: `throw:<key>` or `ret:<0/1>` and the ops (see run.py gen_cases)
// `P ...`                               -> planSentCancel on a steer way: a summary, or `gone` / `too-long` / `turn`
// `A found closing`                     -> afterSendCancel ops
// `K livebits nextbits`                 -> adoptCancel: the 8 fields after
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const G = globalThis;

const text = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const tok = t => (t === 'U' ? undefined : t === '~' ? '' : t);
const ENG = { c: 'codex', l: 'claude', g: 'grok' };
const CAPS = [undefined, 'message', 'turn'];
const time = d => `2026-12-05T10:0${d}:00.000Z`;
const STATES = ['queued', 'dispatching', 'running', 'completed', undefined, 'discarded'];
const STATUS = ['completed', 'unknown', 'running', 'waiting-approval', 'stopping', 'interrupted'];

function reader(w) {
  let i = 1;
  const r = () => w[i++];
  r.n = () => Number(w[i++]);
  r.b = () => w[i++] === '1';
  r.end = () => { if (i !== w.length) throw new Error('bad case ' + w.join(' ')); };
  return r;
}

function slots(threads) {
  if (threads === undefined) return 'U';
  return Object.keys(threads).sort().map(k => {
    const e = threads[k];
    const rw = e.rewind === undefined ? '-' : e.rewind.messageId !== undefined ? `m:${e.rewind.messageId}` : `b:${e.rewind.beforeTurnId}`;
    return `${k}=${e.threadId}/${e.lastTurnId ?? '-'}/${rw}/${'sentContext' in e ? 1 : 0}`;
  }).join(',');
}

function queueText(q) {
  if (q === undefined) return 'U';
  return q.map(item => (item.delivery ? `${item.id}(${item.delivery.join(',')})` : item.id)).join(',') || '-';
}

function one(line) {
  const w = line.split(' ');
  const r = reader(w);
  const kind = w[0];
  if (kind === 'W') {
    const [live, closing, sf, interrupted, sent, last, pending] = [r.b(), r.b(), r.b(), r.b(), r.b(), r.b(), r.b()];
    const n = r.n();
    const states = Array.from({ length: n }, () => STATES[r.n()]);
    const [ok, saved, att, cleared, host, temp] = [r.b(), r.b(), r.n(), r.n(), r.b(), r.b()];
    r.end();
    const ops = [];
    const turn = { id: 't', status: interrupted ? 'interrupted' : 'completed', dispatch: sent ? 'sent' : 'queued',
      attachments: att === 2 ? undefined : att ? [{}] : [] };
    const s = { id: 's', temporary: temp, turns: last ? [turn] : [turn, { id: 'w' }], pendingAttachments: 'old', relocations: 'old' };
    G.__ok = ok;
    G.__cleared = cleared;
    const withdrawn = new Map();
    const deps = {
      session: () => (live ? s : undefined), closing: () => closing, storageFailed: () => sf, hasPendingResult: () => pending,
      receiptRefs: () => states.map((_, k) => ({ hostId: 'h', requestId: String(k) })),
      receiptState: (_h, id) => states[Number(id)], readDraft: () => ({ text: 'd', revision: 1 }),
      withdrawTurn: (_n, _t, _x, _r, _refs, discarded) => { ops.push(`W:${discarded ? 1 : 0}`); return saved; },
      trustedHost: () => (host ? { hostId: 'h' } : null), withdrawnRequests: withdrawn,
      dropCheckpoint: () => { ops.push('D'); return Promise.resolve(); }, changed: () => ops.push('C'),
      reportError: (_t, i18n) => ops.push(`E:${i18n.key}`),
    };
    const turns0 = s.turns;
    m.withdrawStopped(deps, s, turn);
    if (withdrawn.get('s')?.has('t')) ops.push('G');
    if (s.turns !== turns0) ops.push(`T${s.turns.length}`);
    if (s.pendingAttachments === 'N') ops.push('P');
    if (s.relocations === 'N') ops.push('R');
    return ops.join(',') || '-';
  }
  if (kind === 'R') {
    const temp = r.b();
    const seng = ENG[r()];
    const n = r.n();
    const turns = [];
    for (let k = 0; k < n; k++) {
      const [eng, acct, copied, sent, end] = [r(), r(), r.n(), r.b(), r.b()];
      const t = { id: `t${k}`, dispatch: sent ? 'sent' : 'queued' };
      if (eng !== 'U') t.execution = { engine: ENG[eng], ...(acct !== 'U' ? { account: { id: tok(acct) } } : {}) };
      if (copied === 1) t.copiedFrom = 'x';
      if (copied === 2) t.imported = true;
      if (end) t.engineEndId = `e${k}`;
      turns.push(t);
    }
    const idx = r.n();
    const [teng, tacct, tsent, tturn, tend] = [r(), r(), r.b(), r.b(), r.b()];
    const turn = { id: idx >= 0 ? `t${idx}` : 'zz', dispatch: tsent ? 'sent' : 'queued' };
    if (teng !== 'U') turn.execution = { engine: ENG[teng], ...(tacct !== 'U' ? { account: { id: tok(tacct) } } : {}) };
    if (tturn) turn.engineTurnId = 'g';
    if (tend) turn.engineEndId = 'te';
    if (idx >= 0) turns[idx] = turn;
    const [bind, rew, last, ctx, others] = [r.n(), r.b(), r.b(), r.b(), r.n()];
    const cut = r();
    const cmsg = r();
    const cap = r.n();
    r.end();
    const engine = turn.execution?.engine ?? seng ?? 'codex';
    const acct = turn.execution?.account?.id;
    const slot = acct ? `${engine}:${acct}` : engine;
    let threads;
    if (bind || others) {
      threads = {};
      for (let k = 0; k < others; k++) threads[`zz${k}`] = { threadId: 'o' };
      if (bind) {
        threads[slot] = { threadId: bind === 1 ? '' : 'th', ...(rew ? { rewind: { messageId: 'old' } } : {}),
          ...(last ? { lastTurnId: 'old' } : {}), ...(ctx ? { sentContext: 'c' } : {}) };
      }
    }
    const session = { id: 's', temporary: temp, turns, ...(seng ? { engine: seng } : {}), ...(threads ? { engineThreads: threads } : {}) };
    const c = cut === 'U' ? undefined : cut === 'N' ? 'unconfirmed' : { at: time(1), reply: 'r', ...(cmsg !== 'U' ? { messageId: tok(cmsg) } : {}) };
    const p = m.planEngineRewind(session, turn, c, () => CAPS[cap]);
    if (p.threads === session.engineThreads && !p.freshThread && p.engineEndId === undefined) return 'same';
    return `${p.freshThread ? 1 : 0}|${p.engineEndId ?? '-'}|${slots(p.threads)}`;
  }
  if (kind === 'M') {
    const msg = r(), exec = r.b(), cap = r.n();
    const [count, ch] = r().split(':');
    r.end();
    const reply = text(ch).repeat(Number(count));
    const steer = {};
    m.markSteerCut(steer, { reply, ...(exec ? { execution: {} } : {}) }, tok(msg), CAPS[cap]);
    if (!steer.cut) return 'none';
    return `${'reply' in steer.cut ? (steer.cut.reply === reply ? 'K' : '?') : 'X'}:${steer.cut.messageId ?? '-'}`;
  }
  if (kind === 'X') {
    const n = r.n();
    const steers = n < 0 ? undefined : Array.from({ length: n }, () => {
      const [id, del, status, cancelled] = [r(), r.b(), r.n(), r.b()];
      return { id, ...(del ? { delivery: ['d'] } : {}), status: ['sending', 'delivered', undefined][status], ...(cancelled ? { cancelled: true } : {}) };
    });
    const id = r();
    r.end();
    const turn = { ...(steers ? { steers } : {}) };
    const res = m.markSteerCancelled(turn, id);
    return `${res ? 1 : 0}:${(steers ?? []).map(s => (s.cancelled ? 1 : 0)).join('')}`;
  }
  if (kind === 'Y') {
    const sid = r();
    const n = r.n();
    const steers = n < 0 ? undefined : Array.from({ length: n }, (_, k) => {
      const [id, del, status, ck] = [r(), r.b(), r.n(), r.n()];
      return { id, text: `s${k}`, ...(del ? { delivery: ['d'] } : {}), status: ['queued', 'sending', 'delivered'][status],
        ...(ck ? { cut: { at: time(1), ...(ck === 2 ? { reply: '' } : ck === 3 ? { reply: 'r' } : {}) } } : {}) };
    });
    const q = r.n();
    const queue = q < 0 ? undefined : Array.from({ length: q }, (_, k) => {
      const [id, del] = [r(), r.b()];
      return { id, text: `q${k}`, ...(del ? { delivery: ['d'] } : {}) };
    });
    const cap = r.n(), tend = r.b();
    r.end();
    const turn = { id: 't', ...(steers ? { steers } : {}), ...(tend ? { engineEndId: 'e' } : {}) };
    const way = m.sendCancelWay({ id: 's', ...(queue ? { queue } : {}) }, turn, tok(sid), () => CAPS[cap]);
    if (!way) return 'U';
    if (way.way === 'queued') return `queued:${way.fromTurn ? 1 : 0}:${way.text}`;
    if (way.way === 'turn') return 'turn';
    return `${way.way}:${way.steer.id}`;
  }
  if (kind === 'T') {
    const t = m.titleOf(text(r()));
    r.end();
    const last = t.charCodeAt(t.length - 1);
    const spec = last >= 0xd800 && last <= 0xdbff ? t.slice(0, -1) : t;
    return [hex(t), hex(spec)];
  }
  if (kind === 'Q') {
    const nq = r.n();
    const queue = nq < 0 ? undefined : Array.from({ length: nq }, () => {
      const id = r(), k = r.n();
      return { id, ...(k >= 0 ? { delivery: Array.from({ length: k }, () => r()) } : {}) };
    });
    const nd = r.n();
    const dels = nd < 0 ? undefined : Array.from({ length: nd }, () => ({ id: r() }));
    const nc = r.n();
    const canceled = Array.from({ length: nc }, () => r());
    r.end();
    const next = { ...(queue ? { queue } : {}), ...(dels ? { delegations: dels } : {}) };
    m.pruneDeliveryQueue(next, canceled);
    m.markDeliveryCanceled(next, canceled);
    return `${queueText(next.queue)}|${(next.delegations ?? []).map(d => (d.deliveryCanceled ? 1 : 0)).join('')}`;
  }
  if (kind === 'S') {
    const nowp = r.b(), nowturn = r(), nowsteer = r();
    const ln = r.n();
    const lastSteers = ln < 0 ? undefined : Array.from({ length: ln }, () => ({ id: r() }));
    const q = r.n();
    const queue = q < 0 ? undefined : Array.from({ length: q }, () => {
      const [id, del] = [r(), r.b()];
      return { id, ...(del ? { delivery: ['d'] } : {}) };
    });
    const turn = r(), steer = r();
    r.end();
    G.__now = nowp ? { turnId: nowturn, ...(nowsteer !== 'U' ? { steerId: tok(nowsteer) } : {}) } : undefined;
    const live = { id: 's', turns: [{ id: 'a' }, { id: 'b', ...(lastSteers ? { steers: lastSteers } : {}) }], ...(queue ? { queue } : {}) };
    return m.stillTarget(live, { turnId: turn, ...(steer !== 'U' ? { steerId: tok(steer) } : {}) }) ? '1' : '0';
  }
  if (kind === 'C') {
    const [live, sf, pend, tfound, tlast, still, ok, saved, host, temp] = Array.from({ length: 10 }, () => r.b());
    const active = r.n(), status = r.n(), closing = r.b(), sent = r.b();
    const prev = r();
    const prompt = text(r());
    const ns = r.n();
    const steers = Array.from({ length: ns }, (_, k) => {
      const [del, t] = [r.b(), text(r())];
      return { id: `s${k}`, text: t, ...(del ? { delivery: ['d0'] } : {}) };
    });
    const chk = r.n(), files = r.n(), changes = r.n();
    const np = r.n();
    const proposals = np < 0 ? undefined : Array.from({ length: np }, (_, k) => {
      const [tm, ap] = [r.b(), r.b()];
      return { id: `p${k}`, turnId: tm ? 't' : 'x', items: [{ state: 'open' }, ...(ap ? [{ state: 'applied' }] : [])] };
    });
    const nd = r.n();
    const dels = nd < 0 ? undefined : Array.from({ length: nd }, (_, k) => {
      const [tm, run] = [r.b(), r.b()];
      return { id: `d${k}`, turnId: tm ? 't' : 'x', createdAt: time(k), status: run ? 'running' : 'done' };
    });
    const nq = r.n();
    const queue = nq < 0 ? undefined : Array.from({ length: nq }, (_, k) => {
      const c = r.n();
      return { id: `q${k}`, text: 'q', ...(c >= 0 ? { delivery: Array.from({ length: c }, () => r()) } : {}) };
    });
    const bind = r.n(), earlier = r.b(), cap = r.n();
    r.end();
    const turn = { id: 't', prompt, reply: '', status: STATUS[status], dispatch: sent ? 'sent' : 'queued',
      ...(steers.length ? { steers } : {}), ...(chk ? { checkpoint: { changed: chk === 2 ? 'no' : 'yes', files: Array(files).fill('f') } } : {}),
      ...(changes ? { changes: Array(changes).fill({}) } : {}) };
    const turns = [...(earlier ? [{ id: 'e', dispatch: 'queued' }] : []), turn, ...(tlast ? [] : [{ id: 'w' }])];
    const s = { id: 's', temporary: temp, turns, ...(prev !== 'U' ? { lastCanceled: { id: tok(prev) } } : {}),
      ...(proposals ? { settingsProposals: proposals } : {}), ...(dels ? { delegations: dels } : {}), ...(queue ? { queue } : {}),
      ...(bind ? { engineThreads: { codex: { threadId: 'th' }, ...(bind === 2 ? { zz: { threadId: 'o' } } : {}) } } : {}) };
    const target = { turnId: tfound ? 't' : 'zz' };
    G.__now = still ? target : { turnId: 'other' };
    G.__ok = ok;
    G.__cleared = 0;
    const ops = [];
    const act = active === 0 ? undefined : { turnId: active === 3 ? 'w' : 't', ...(active === 2 ? { compactionId: 'k' } : {}) };
    const deps = {
      session: () => (live ? s : undefined), closing: () => closing, storageFailed: () => sf, hasPendingResult: () => pend,
      readDraft: () => ({ text: 'd', revision: 1 }), trustedHost: () => (host ? { hostId: 'h' } : null), withdrawnRequests: new Map(),
      dropCheckpoint: (_s, id) => { ops.push(`drop:${id}`); return Promise.resolve(); }, changed: () => ops.push('changed'),
      reportError: (_t, i18n) => ops.push(`E:${i18n.key}`),
      active: () => act, stop: () => ops.push('stop'), refsOf: (_s, ids) => { ops.push(`refs:${ids.join(',')}`); return []; },
      fillDetails: () => ops.push('fill'), capabilityOf: () => CAPS[cap],
      cancelSentTurn: (next, removed, _t, _r, _refs, tomb) => {
        const lc = next.lastCanceled;
        ops.push(`save:${removed ?? '-'}:${tomb ? 1 : 0}`);
        ops.push(`lc:${lc.id}:${hex(lc.title)}:${lc.files}:${lc.freshThread ? 1 : 0}:${lc.checkpoint ? 1 : 0}`);
        ops.push(`th:${slots(next.engineThreads)}`);
        ops.push(`sp:${next.settingsProposals === undefined ? 'U' : next.settingsProposals.map(p => p.id).join(',') || '-'}`);
        ops.push(`q:${queueText(next.queue)}`);
        ops.push(`dc:${(next.delegations ?? []).map(d => (d.deliveryCanceled ? 1 : 0)).join('')}`);
        return saved;
      },
      stopDelegation: (_s, id) => ops.push(`stopd:${id}`),
    };
    let res;
    try {
      res = `ret:${m.cancelSent(deps, { id: 's' }, target) ? 1 : 0}`;
    } catch (e) {
      if (!e.key) throw e;
      res = `throw:${e.key}`;
    }
    if (act?.cancelSent) ops.push(`cs:${act.cancelSent.turnId}:${act.cancelSent.steerId ?? '-'}`);
    return [res, ...ops].join(' ');
  }
  if (kind === 'P') {
    const sid = r();
    const ns = r.n();
    const steers = Array.from({ length: ns }, (_, k) => {
      const [id, del, status, ck, cmsg] = [r(), r.b(), r.n(), r.n(), r()];
      return { id, text: `s${k}`, ...(del ? { delivery: ['d'] } : {}), status: ['queued', 'sending', 'delivered'][status],
        ...(ck ? { cut: { at: time(ck), reply: 'cut', ...(cmsg !== 'U' ? { messageId: tok(cmsg) } : {}) } } : {}) };
    });
    const nq = r.n();
    const queue = nq < 0 ? undefined : Array.from({ length: nq }, (_, k) => {
      const id = r(), c = r.n();
      return { id, text: `q${k}`, ...(c >= 0 ? { delivery: Array.from({ length: c }, () => r()) } : {}) };
    });
    const na = r.n();
    const activity = na < 0 ? undefined : Array.from({ length: na }, () => {
      const [f, d] = [r.b(), r.n()];
      return { kind: f ? 'file-change' : 'tool', startedAt: time(d) };
    });
    const nap = r.n();
    const approvals = nap < 0 ? undefined : Array.from({ length: nap }, () => ({ createdAt: time(r.n()) }));
    const nqs = r.n();
    const questions = nqs < 0 ? undefined : Array.from({ length: nqs }, () => ({ at: time(r.n()) }));
    const nd = r.n();
    const dels = nd < 0 ? undefined : Array.from({ length: nd }, (_, k) => {
      const [tm, d] = [r.b(), r.n()];
      return { id: `d${k}`, turnId: tm ? 't' : 'x', createdAt: time(d) };
    });
    const prev = r(), ok = r.b(), cap = r.n(), tend = r.b();
    r.end();
    const turn = { id: 't', prompt: 'p', reply: 'full', report: 'x', ...(steers.length ? { steers } : {}), ...(activity ? { activity } : {}),
      ...(approvals ? { approvals } : {}), ...(questions ? { asyncQuestions: questions } : {}), ...(tend ? { engineEndId: 'e' } : {}) };
    const live = { id: 's', turns: [turn], ...(queue ? { queue } : {}), ...(dels ? { delegations: dels } : {}),
      ...(prev !== 'U' ? { lastCanceled: { id: tok(prev) } } : {}) };
    G.__ok = ok;
    const p = m.planSentCancel(live, turn, { turnId: 't', ...(sid !== 'U' ? { steerId: tok(sid) } : {}) }, 'd', () => CAPS[cap], time(0));
    if (typeof p === 'string') return p;
    if (p.removedTurnId !== undefined) return 'turn';  // the turn way: the C cases cover it
    const c = p.next.turns[0];
    const lc = p.next.lastCanceled;
    return [`st:${c.steers === undefined ? 'U' : c.steers.map(s => s.id).join(',')}`, `rp:${c.reply}`, `rep:${'report' in c ? 1 : 0}`,
      `ac:${c.activity === undefined ? 'U' : c.activity.length}`, `ap:${c.approvals === undefined ? 'U' : c.approvals.length}`,
      `aq:${c.asyncQuestions === undefined ? 'U' : c.asyncQuestions.length}`, `cd:${p.canceledDelegations.join(',') || '-'}`,
      `q:${queueText(p.next.queue)}`, `dc:${(p.next.delegations ?? []).map(d => (d.deliveryCanceled ? 1 : 0)).join('')}`,
      `ri:${p.receiptIds.join(',')}`, `dt:${p.dropTurns.join(',') || '-'}`, `lc:${lc.id}:${hex(lc.title)}:${lc.files}:${lc.steer ? 1 : 0}`,
      `rm:${p.removedTurnId ?? '-'}`].join(' ');
  }
  if (kind === 'A') {
    const found = r.b(), closing = r.b();
    r.end();
    const s = { id: 's', which: 'passed' };
    const ops = [];
    m.afterSendCancel({
      session: () => (found ? { id: 's', which: 'live' } : undefined), closing: () => closing,
      cancelMainApplies: x => ops.push(`cm:${x.which}`), hold: x => ops.push(`hold:${x.which}`),
      report: id => ops.push(`report:${id}`), closeBudget: x => ops.push(`cb:${x.which}`),
    }, s);
    return ops.join(',');
  }
  if (kind === 'K') {
    const lb = r.n(), nb = r.n();
    r.end();
    const KEYS = ['turns', 'pendingAttachments', 'relocations', 'queue', 'engineThreads', 'canceledUsage', 'lastCanceled', 'settingsProposals'];
    const live = { id: 's', delegations: 'L' }, next = { id: 'n', delegations: 'N' };
    KEYS.forEach((k, i) => { if (lb & (1 << i)) live[k] = 'L'; if (nb & (1 << i)) next[k] = 'N'; });
    m.adoptCancel(live, next);
    return [...KEYS, 'id', 'delegations'].map(k => (k in live ? live[k] : '-')).join('');
  }
  throw new Error('bad case ' + line);
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
const out = [];
for (const line of cases) {
  const t = one(line);
  out.push(Array.isArray(t) ? `${t[0]}\t${t[1]}` : `${t}\t${t}`);
}
process.stdout.write(out.join('\n') + '\n');
