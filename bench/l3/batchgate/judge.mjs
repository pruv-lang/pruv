// LMAP-NW output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<result>` line per case.
// run.py's lair copy holds lair.ts: a stub header for what the port does not take, then the exact source lines of
// src/backend/delegation/delivery-batch.ts at ec8f9b03 (hash-asserted piece by piece). Node strips the types and runs the lines.
// Cases:
//   S -> one DeliveryBatches call (settle / runEnded / expire) on a session: `calls|queue|waits|timers`
//   Q -> steerDeliveries l66-72 queue rewrite; R -> acceptSteeredDelivery l126-132; H -> holdUnconfirmedSteers (whole function)
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const list = (v, sep = ',') => v.length ? v.join(sep) : '_';
const STATUS = ['running', 'completed', 'failed', 'timeout', 'stopped'];
const TURN = ['running', 'completed', 'failed', 'interrupted', 'unknown'];
const iso = ms => new Date(ms).toISOString();

function scenario(c0) {
  const c = structuredClone(c0);
  const calls = [], micro = [], timerCalls = [];
  const session = {
    id: 's',
    turns: c.turns.map(t => ({ id: t.id, status: TURN[t.status], ...(t.completedAt === 'x' ? { completedAt: 'x' } : t.completedAt === null ? {} : { completedAt: iso(t.completedAt) }),
      ...(t.recoveryOrigin ? { recovery: { origin: t.recoveryOrigin } } : {}) })),
    delegations: c.delegations.map(d => ({ id: d.id, turnId: d.turnId, status: STATUS[d.status], ...(d.wait ? { deliveryWait: true } : {}),
      ...(d.canceled ? { deliveryCanceled: true } : {}), ...(d.completedAt === 'x' ? { completedAt: 'x' } : d.completedAt === null ? {} : { completedAt: iso(d.completedAt) }) })),
    queue: c.queue.map(q => ({ id: q.id, state: q.state, delivery: q.delivery, ...(q.reason ? { heldReason: q.reason } : {}) })),
    ...(c.recoveryTurn ? { recovery: { turnId: c.recoveryTurn } } : {}),
  };
  globalThis.__world = { session, calls, micro, budget: new Set(c.budget), seq: 0 };
  const realNow = Date.now;
  Date.now = () => c.now;
  const realTimeout = globalThis.setTimeout, realClear = globalThis.clearTimeout, realMicro = globalThis.queueMicrotask;
  globalThis.setTimeout = (fn, delay) => ({ delay });
  globalThis.clearTimeout = () => {};
  globalThis.queueMicrotask = fn => micro.push(fn);
  let b;
  try {
    b = new m.DeliveryBatches({
      session: () => c.gone ? undefined : session,
      closing: () => c.closing,
      save: () => calls.push('S'), changed: () => calls.push('C'),
      steer: () => calls.push('T'), drain: () => calls.push('D'),
      budgetHold: (_s, item) => globalThis.__world.budget.has(item.id) ? { text: 'B', i18n: { key: 'b' } } : undefined,
      held: (_s, id, reason) => calls.push(`H:${id}:${reason}`),
    });
    const release = b.release.bind(b);
    b.release = key => { calls.push(`R:${key}`); release(key); };
    if (c.preTimer) b.timers.set(`s:${c.preTimer}`, 'pre');
    const op = c.op;
    if (op.k === 'settle') b.settle(session, op.id);
    else if (op.k === 'ended') b.runEnded(session, session.turns[op.turn]);
    else b.expire('s', op.turnId, `s:${op.turnId}`);
    for (const fn of micro.splice(0)) fn();
  } finally {
    Date.now = realNow; globalThis.setTimeout = realTimeout; globalThis.clearTimeout = realClear; globalThis.queueMicrotask = realMicro;
  }
  const timers = [...b.timers.entries()].filter(([, v]) => typeof v === 'object').map(([k, v]) => `${k}=${v.delay}`).sort();
  return [list(calls, ' '), list((session.queue ?? []).map(q => `${q.id}:${q.state}:${list(q.delivery ?? [])}:${q.heldReason ?? '-'}:${q.origin ?? '-'}`), ' '),
    list(session.delegations.map(d => d.deliveryWait ? 1 : 0), ''), list(timers, ' ')].join('|');
}

const shape = (orig, queue) => orig.map(q => {
  const found = (queue ?? []).find(x => x.id === q.id);
  return !found ? '2' : found.delivery === undefined ? '0' : `1:${list(found.delivery)}`;
}).join(' ');

function one(c0) {
  const c = structuredClone(c0);
  switch (c.p) {
    case 'S': return scenario(c);
    case 'Q': {
      globalThis.__undelivered = new Set(c.undelivered);
      const session = { queue: c.queue.map(q => ({ id: q.id, ...(q.delivery ? { delivery: q.delivery } : {}) })) };
      const items = session.queue.filter((_, i) => c.queue[i].selected);
      return shape(c.queue, m.steerQueue(session, items, new Set(c.included)));
    }
    case 'R': {
      const session = { queue: c.queue.map(q => ({ id: q.id, ...(q.delivery ? { delivery: q.delivery } : {}) })) };
      m.acceptQueue(session, { delivery: c.steer });
      return shape(c.queue, session.queue);
    }
    case 'H': {
      const events = [];
      globalThis.__events = events;
      const session = { delegations: [] };
      const turn = { id: 't', steers: c.steers.map(s => ({ id: s.id, status: ['sending', 'accepted', 'delivered', 'unknown'][s.status], createdAt: 'x', ...(s.delivery ? { delivery: [s.id] } : {}) })) };
      m.holdUnconfirmedSteers(session, turn, undefined);
      const out = c.steers.map(s => { const e = events.filter(x => x.s === s.id).map(x => x.k).join(''); return e === '' ? '0' : e === 'RQ' ? '1' : e === 'Q' ? '2' : 'bad' + e; });
      return out.join(' ');
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(c)}\n`);
process.stdout.write(out.join(''));
