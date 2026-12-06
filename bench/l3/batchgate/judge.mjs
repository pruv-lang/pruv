// LMAP-NW output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<result>` line per case.
// run.py's lair copy holds lair.ts: a stub header for what the port does not take, then the exact source lines of
// src/backend/delegation/delivery-batch.ts at ec8f9b03 (hash-asserted piece by piece). Node strips the types and runs the lines.
// Cases:
//   S -> one DeliveryBatches call (settle / runEnded / expire) on a session: `calls|queue|waits|timers`
//   Q -> steerDeliveries l66-72 queue rewrite; R -> acceptSteeredDelivery l126-132; H -> holdUnconfirmedSteers (whole function)
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const source = stripTypeScriptTypes(readFileSync(join(lair, 'lair.ts'), 'utf8'));
const m = await import(`data:text/javascript;base64,${Buffer.from(source).toString('base64')}`);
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

function steerCase(c) {
  const calls = [];
  const mark = (name, value) => { calls.push(name); return value; };
  const [present, closing, blocked, preparing, target, aborted, halted] = c.gates;
  let start = 0;
  const queue = c.queue.map(([held, has, text, attachments], i) => {
    const end = Math.max(start, Math.min(c.flat.length, c.ends[i]));
    const delivery = c.flat.slice(start, end);
    start = end;
    return { id: `q${i}`, state: held ? 'held' : 'pending', ...(has ? { delivery } : {}),
      text: text ? 'text' : '', attachments: attachments ? ['attachment'] : [] };
  });
  const turn = { id: 't', budget: 'same',
    steers: Array.from({ length: c.steers }, (_, i) => ({ id: `s${i}` })) };
  // The shallow save copy also spreads the turn, so keep the gate probe out of the spread.
  Object.defineProperty(turn, 'execution', {
    get: () => mark('engine', c.engine === 0 ? undefined : { engine: ['codex', 'claude', 'other'][c.engine] }),
  });
  const session = { id: 's', queue, turns: [turn],
    delegations: [...new Set(c.flat)].filter(id => !c.missing.includes(id)).map(id => ({ id })) };
  const undelivered = new Set(c.undelivered);
  globalThis.__undelivered = { has: id => mark(`undelivered:${id}`, undelivered.has(id)) };
  globalThis.__script = {
    child: id => mark(`child:${id}`, c.child.includes(id)),
    budget: ({ id }) => mark(`budget:${id}`, c.bad_budget.includes(id) ? 'other' : 'same'),
  };
  const text = 'é'.repeat(Math.floor(c.bytes / 2)) + (c.bytes % 2 ? 'x' : '');
  const active = { canReadMore: Boolean(c.cut), controller: { signal: {
    get aborted() { return mark('aborted', aborted); },
  } } };
  m.steerDeliveries({
    session: () => mark('session', present ? session : undefined),
    closing: () => mark('closing', closing),
    storageError: () => mark('storage', blocked ? 'blocked' : ''),
    preparing: () => mark('preparing', preparing),
    steerTarget: () => mark('target', target ? { active, turn } : undefined),
    budgetHalted: () => mark('halted', halted),
    delivery: (ids, opts) => mark(`compose:${Number(opts.cutLong)}:${list(ids)}`, {
      included: c.included, get steerText() { return mark('text', text); },
    }),
    save: next => {
      const saved = next.turns[0].steers.at(-1);
      calls.push(`save:${saved.id}:${saved.status}:${Number(saved.deliveryCut)}:${list(saved.delivery)}`);
      if (c.save_fail) throw new Error('save');
    },
    reportError: () => calls.push('error'),
    changed: () => calls.push('changed'),
    deliverSteer: (_session, _turn, id, payload, _active, included) => {
      calls.push(`send:${id}:${payload === text ? Buffer.byteLength(payload) : 'bad-text'}:${list(included)}`);
    },
  }, session);
  return `${list(calls, ' ')}|${shape(queue, session.queue)};${turn.steers.length}`;
}

function releaseCase(c) {
  const calls = [];
  const makeSession = steers => ({ id: 's', turns: [{ id: 't', ...(steers.length ? {
    steers: steers.map(([id, status]) => ({ id, status: ['sending', 'accepted', 'delivered', 'unknown', 'stopped'][status], createdAt: id })),
  } : {}) }] });
  const session = makeSession(c.original);
  const separate = c.live !== null;
  const live = separate ? makeSession(c.live) : session;
  const chain = c.steps === null ? undefined : { steps: c.steps.map(id => ({ id })) };
  globalThis.__script = {
    restore: (next, step, at) => {
      calls.push(`restore:${step.id}:${at}`);
      (next.queue ??= []).push(step.id);
    },
    release: step => calls.push(`claim:${step.id}`),
  };
  m.releaseSteers({
    session: () => { calls.push('session'); return separate ? live : undefined; },
    save: () => { calls.push('save'); if (c.save_fail) throw new Error('save'); },
    storageFailed: () => calls.push('storageFailed'),
    reportError: () => calls.push('error'),
  }, session, session.turns[0], chain);
  const kept = s => {
    const steers = s.turns[0].steers;
    return steers ? `${steers.length}:${steers.map(x => x.id).join(',')}` : '_';
  };
  return `${list(calls, ' ')}|${kept(session)};${kept(live)};${list(session.queue ?? [])};${list(live.queue ?? [])};${chain?.steps.length ?? 0}`;
}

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
    case 'P': return steerCase(c);
    case 'X': return releaseCase(c);
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(c)}\n`);
process.stdout.write(out.join(''));
