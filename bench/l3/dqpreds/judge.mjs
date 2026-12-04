// LMAP-CY output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout.
// run.py's lair copy holds lair.ts: the exact source lines at a5814a70 (src/shared/contracts.ts 472-473,
// src/logic/engines.ts 7-9, src/backend/run-record.ts 38-42, src/backend/delivery-queue.ts appActionToolsOn ..
// clearsOnSteer, childResultOf, undelivered .. inFlightDelivery), asserted line by line, so no Electron / node import of
// those files is loaded. Node strips the types and runs the lines as written. The only lines that are not Lair's are
// run.py's STUBS head: the not-ported host callees codexReadOnly / codexAppToolsReach of canReadMoreOn, which answer the
// case's `reach` (the port takes that answer as `codex_reach`). No spec.ts: the port has no known difference (README).
// Encodings (harness.rs prints the same):
//   C -> the ACP_ENGINE_IDS engine codes `,`-joined
//   A -> <appActionToolsOn><canReadMoreOn><isAcpEngine (0 for undefined)>, each 0|1
//   P -> <deliveryPending><delegationUndelivered><steerLive>
//   W -> <quietStart><childQuiet><fromParent><clearsOnSteer>|<undelivered per id>|<inFlightDelivery per id>
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const b = x => x ? '1' : '0';
// a raw value the case names: {k: 'u'} undefined, {k: 's', v: hex} a string, {k: 'j', v} a JSON value
const raw = x => x.k === 'u' ? undefined : x.k === 's' ? unhex(x.v) : x.v;
// optional fields: set only when the case has them (absent stays absent, so `in` / `?.` see what Lair sees)
const put = (o, key, x) => { if (x.k !== 'u') o[key] = raw(x); return o; };
const fromOf = f => f === null ? undefined : f.via === 'ai'
  ? { via: 'ai', sessionId: unhex(f.session), chainId: unhex(f.chain), turnId: 'turn-x' } : { via: f.via };

function session(w) {
  const s = {
    id: 'sess', turns: w.turns.map(t => {
      const turn = { id: unhex(t.id), status: t.status };
      if (t.noParent) turn.noParentReport = true;
      if (t.from !== null) turn.sentFrom = fromOf(t.from);
      if (t.steers !== null) turn.steers = t.steers.map(st => ({ id: 'st', text: '', status: st.status, ...(st.delivery === null ? {} : { delivery: st.delivery.map(unhex) }) }));
      return turn;
    }),
  };
  if (w.parent !== null) s.parent = { sessionId: unhex(w.parent) };
  if (w.dels !== null) s.delegations = w.dels.map(d => {
    const item = { id: unhex(d.id), turnId: unhex(d.turn), status: d.status };
    put(item, 'deliveredTurnId', d.delivered); put(item, 'correctedAt', d.corrected);
    put(item, 'correctionDeliveredTurnId', d.correctionDelivered);
    if (d.restartNotice) item.restartNotice = true;
    if (d.canceled) item.deliveryCanceled = true;
    return item;
  });
  if (w.children !== null) s.childResults = w.children.map(c => put(put({ id: unhex(c.id) }, 'deliveredTurnId', c.delivered), 'droppedAt', c.dropped));
  return s;
}

function specOf(w) {
  const spec = {};
  if (w.spec.noParent) spec.noParentReport = true;
  if (w.spec.parentReport) spec.parentReport = true;
  put(spec, 'recovery', w.spec.recovery); put(spec, 'autoContinue', w.spec.autoContinue);
  if (w.queue !== null) spec.fromQueue = w.queue.map(q => {
    const item = { id: 'q', text: '', createdAt: '', state: 'pending' };
    if (q.noParent) item.noParentReport = true;
    put(item, 'continuation', q.continuation);
    if (q.delivery !== null) item.delivery = q.delivery.map(unhex);
    return item;
  });
  return spec;
}

function one(c) {
  switch (c.p) {
    case 'C': return m.ACP_ENGINE_IDS.map(id => m.ENGINE_IDS.indexOf(id)).join(',');
    case 'A': {
      m.setReach(c.reach);
      const sess = {};
      put(sess, 'temporary', c.temporary); put(sess, 'settingsAssistant', c.settingsAssistant); put(sess, 'runAs', c.runAs);
      const engine = raw(c.engine);
      const run = { mode: 'auto', threadId: undefined };
      return b(m.appActionToolsOn(c.on, sess, engine)) + b(m.canReadMoreOn(c.on, sess, engine, run))
        + b(engine !== undefined && m.isAcpEngine(engine));
    }
    case 'P': {
      const item = { id: 'd', turnId: 't', status: c.status };
      put(item, 'deliveredTurnId', c.delivered); put(item, 'correctedAt', c.corrected);
      put(item, 'correctionDeliveredTurnId', c.correctionDelivered);
      if (c.restartNotice) item.restartNotice = true;
      if (c.canceled) item.deliveryCanceled = true;
      return b(m.deliveryPending(item)) + b(m.delegationUndelivered(item, c.inFlight)) + b(m.steerLive({ id: 't', status: c.turnStatus }));
    }
    case 'W': {
      const s = session(c);
      const spec = specOf(c);
      const from = fromOf(c.from);
      const ids = c.ids.map(unhex);
      return b(m.quietStart(s, spec)) + b(m.childQuiet(s, spec, from)) + b(m.fromParent(s, from)) + b(m.clearsOnSteer(s, from))
        + '|' + ids.map(id => b(m.undelivered(s, id))).join('') + '|' + ids.map(id => b(m.inFlightDelivery(s, id))).join('');
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);
