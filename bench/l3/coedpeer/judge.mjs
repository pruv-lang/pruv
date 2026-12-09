import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/coedit.ts, assembled into `class Coedit { .. }` and sha256-checked by run.py)
// with host stubs and prints the cases as JSON [{label, input, expected}]. Stubs: createHash (real node:crypto), wire,
// WireError, COEDIT_COLORS (8, shared/comments-types.ts:19), Date.now (a per-case clock), deps.scope /
// deps.projectRegistered (per-case scripts). No known differences: every name and key is compared as JS strings and
// carried as UTF-8 hex; versions, anchors and clock values are integers below 2^53.
const [source, seedText, randomText] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

class WireError extends Error {
  constructor(text) { super(text.key); this.wire = text; }
}
const wire = (key, params) => (params && Object.keys(params).length ? { key, args: { ...params } } : { key });
let clock = [0];
const FakeDate = { now: () => (clock.length > 1 ? clock.shift() : clock[0]) };
const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const Coedit = new Function('createHash', 'COEDIT_COLORS', 'WireError', 'wire', 'MIXED_REASON', 'Date',
  javascript + '\nreturn Coedit;')(createHash, 8, WireError, wire, '줄바꿈이 섞인 파일은 공동 편집할 수 없습니다.', FakeDate);

const REFUSE = {
  'wireDoor.coedit.sharedProjectOnly': 'shared-only', 'wireDoor.coedit.viewOnlyDevice': 'view-only',
  'wireDoor.coedit.noEditPermission': 'no-edit', 'wireDoor.coedit.mixedLineEndings': 'mixed',
  'wireDoor.coedit.disconnected': 'disconnected',
};
const refusal = error => {
  if (!(error instanceof WireError) || !(error.wire.key in REFUSE)) throw error;
  return REFUSE[error.wire.key];
};
const wireOut = text => {
  if (text === undefined) return '~';
  if (text.key === 'wireDoor.coedit.owner' && !text.args) return 'owner';
  if (text.key === 'wireDoor.coedit.ownerWindow' && !text.args) return 'window';
  if (text.key === 'wireDoor.coedit.ownerAt' && Object.keys(text.args).join() === 'place') return 'at:' + hex(text.args.place);
  throw new Error('unexpected wire ' + JSON.stringify(text));
};
const num = value => (value === undefined ? '~' : String(value));

// Actor token: O,key,place,readOnly | P,key,personId,name (texts hex). The harness gets sha256(personId)[0] next to it.
const actorToken = a => (a.kind === 'owner'
  ? ['O', hex(a.key), hex(a.place), a.readOnly ? 1 : 0].join(',')
  : ['P', hex(a.key), hex(a.personId), hex(a.name), createHash('sha256').update(a.personId).digest()[0]].join(','));
const roleToken = scope => (scope.owner ? 'owner' : (scope.roles.get('p1') ?? '~'));
const coedit = deps => new Coedit({ projectRegistered: () => true, scope: async () => ({ owner: false, roles: new Map() }), ...deps });

const cases = [];
const later = [];
const add = (label, fields, expected) => cases.push({ label, input: fields.join('\t'), expected: String(expected) });

function color(label, actor) {
  add(label, ['C', actorToken(actor)], new Coedit({}).colorOf(actor));
}
function names(label, actor, forParticipants) {
  const c = new Coedit({});
  add(label, ['N', actorToken(actor), forParticipants ? 1 : 0],
    hex(c.nameOf(actor, forParticipants)) + '|' + wireOut(c.nameWire(actor, forParticipants)));
}
function peers(label, list, forParticipants) {
  const c = new Coedit({});
  const buf = { peers: new Map(list.map(p => [p.clientId, p])) };
  const out = c.peersOf(buf, forParticipants).map(p => [hex(p.clientId), hex(p.name),
    p.actor === undefined ? wireOut(p.nameI18n) : 'bad', p.role, p.color, num(p.anchor), num(p.head), num(p.version)].join(','));
  add(label, ['L', forParticipants ? 1 : 0, list.length, ...list.map(p => [hex(p.clientId), actorToken(p.actor), p.role,
    num(p.anchor), num(p.head), num(p.version)].join(','))], out.join(';') || '-');
}
function same(label, peerActor, actor) {
  const c = new Coedit({});
  const buf = { peers: new Map(peerActor ? [['c1', { clientId: 'c1', actor: peerActor, role: 'viewer', audience: 'window', lastSeen: 0 }]] : []) };
  let expected;
  try { expected = c.peerOf(buf, actor, 'c1') === buf.peers.get('c1') ? 'ok' : 'bad'; } catch (error) { expected = refusal(error); }
  add(label, ['S', peerActor ? actorToken(peerActor) : '~', actorToken(actor)], expected);
}
async function edit(label, registered, scope, actor, mixed) {
  let calls = 0;
  const c = coedit({ projectRegistered: () => registered, scope: async () => { calls++; return scope; } });
  let role;
  try { const got = await c.roleOf(actor, 'p1'); role = got.role + ',' + (got.canEdit ? 1 : 0); } catch (error) { role = refusal(error); }
  let need;
  try { need = await c.needEdit(actor, { projectId: 'p1', mixed }); } catch (error) { need = refusal(error); }
  if (!registered && calls) throw new Error('scope asked for an unregistered project');
  add(label, ['E', registered ? 1 : 0, roleToken(scope), mixed ? 1 : 0, actorToken(actor)], role + '|' + need);
}
function behind(label, version, bufVersion, historyBase) {
  // history[i] stands for update historyBase + i; only slice() is read, so a lazy view keeps 1e9-long histories cheap.
  const size = Math.max(0, bufVersion - historyBase);
  const history = { slice: from => (from >= size ? [] : { length: size - from, 0: historyBase + from }) };
  const buf = { version: bufVersion, historyBase, history, doc: { toString: () => 'text' }, savedVersion: 's', savedAt: 0 };
  const c = new Coedit({});
  c.saved = () => ({});
  let out = [];
  for (const pull of [true, false]) {
    const r = c.behind(buf, version, pull);
    if (r.version !== bufVersion || (version !== bufVersion && ('accepted' in r) === pull)) throw new Error('behind head');
    if (r.reset) out.push('R');
    else if (r.updates.length === 0) out.push(version === bufVersion ? 'S' : 'U:' + (version - historyBase) + ':0');
    else out.push('U:' + (r.updates[0] - historyBase) + ':' + r.updates.length);
  }
  if (out[0] !== out[1]) throw new Error('pull changed the choice');
  add(label, ['B', version, bufVersion, historyBase], out[0]);
}

// Scope role script: registered answers (in call order), clock reads, fetch outcomes (T throw | R roles | B bump the
// generation then roles), the starting cache [key, at, roles]. Output: role / stale / ~, then the cache after.
async function scopeRole(label, script) {
  const regs = [...script.registered];
  const fetches = [...script.fetches];
  clock = [...script.clock];
  const actor = { kind: 'participant', key: script.key, personId: script.person, name: 'n', access: [] };
  const c = coedit({
    projectRegistered: () => (regs.length ? regs.shift() : true),
    scope: async () => {
      const f = fetches.length ? fetches.shift() : { kind: 'R', roles: [] };
      if (f.kind === 'T') throw new Error('scope failed');
      if (f.kind === 'B') c.scopeGen++;
      return { owner: false, roles: new Map(f.roles) };
    },
  });
  for (const [key, at, roles] of script.cache) c.scopeCache.set(key, { at, roles: new Map(roles) });
  const result = await c.scopeRole(actor, script.project);
  const cache = [...c.scopeCache].map(([key, entry]) => hex(key) + '@' + entry.at + '=' + [...entry.roles].map(([p, r]) => p + ':' + r[0]).join('+'));
  const rolesToken = roles => roles.map(([p, r]) => p + ':' + r[0]).join('+') || '-';
  add(label, ['Q', script.project, hex(script.key), hex(script.person), script.registered.map(Number).join('') || '-',
    script.clock.join(','), script.fetches.map(f => f.kind + (f.kind === 'T' ? '' : rolesToken(f.roles))).join(',') || '-',
    script.cache.length, ...script.cache.map(([key, at, roles]) => hex(key) + '@' + at + '=' + rolesToken(roles))],
  (result ?? '~') + '|' + cache.join(';'));
}

let rng = Number(seedText) >>> 0;
const pick = n => { rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0; return Math.floor(rng * n / 2 ** 32); };
const any = list => list[pick(list.length)];
const TEXTS = ['', 'window', 'Window', 'device-1', '서울 집', 'é', '😀', 'a\u0000b', 'x'.repeat(40)];
const PEOPLE = ['', 'p1', 'p2', '사람', '😀', 'person-' + 'z'.repeat(30)];
const owner = () => ({ kind: 'owner', key: any(['window', 'window', 'dev-1', 'Window', '']), place: any(TEXTS), ...(pick(3) === 0 ? { readOnly: true } : {}) });
const participant = () => ({ kind: 'participant', key: any(['dev-1', 'dev-2', 'window', '']), personId: any(PEOPLE), name: any(TEXTS), access: [] });
const actor = () => (pick(2) ? owner() : participant());
const opt = () => (pick(3) === 0 ? undefined : any([0, 1, 7, 1e9, 123456]));
const peer = (i, a = actor()) => ({ clientId: 'c' + i + any(['', '-x', '😀']), actor: a, role: any(['owner', 'editor', 'viewer']), audience: 'window',
  lastSeen: 0, anchor: opt(), head: opt(), version: opt() });
const SCOPES = [{ owner: true, roles: new Map() }, { owner: false, roles: new Map([['p1', 'editor']]) },
  { owner: false, roles: new Map([['p1', 'viewer']]) }, { owner: false, roles: new Map([['p2', 'editor']]) },
  { owner: false, roles: new Map() }];

// Fixed grids.
const fixedActors = [
  { kind: 'owner', key: 'window', place: '이 컴퓨터' }, { kind: 'owner', key: 'window', place: '', readOnly: true },
  { kind: 'owner', key: 'dev-1', place: '휴대폰' }, { kind: 'owner', key: 'Window', place: 'p' }, { kind: 'owner', key: '', place: '' },
  { kind: 'participant', key: 'dev-1', personId: 'p1', name: '친구', access: [] },
  { kind: 'participant', key: 'window', personId: '', name: '', access: [] },
];
for (let b = 0; b < 300; b++) {
  const person = 'person-' + b;
  color(`color-${b}`, { kind: 'participant', key: 'k', personId: person, name: 'n', access: [] });
}
fixedActors.forEach((a, i) => {
  color(`color-fixed-${i}`, a);
  for (const fp of [true, false]) names(`names-${i}-${fp}`, a, fp);
  for (const [j, b] of fixedActors.entries()) same(`same-${i}-${j}`, a, b);
  same(`same-missing-${i}`, undefined, a);
  for (const [s, scope] of SCOPES.entries()) for (const registered of [true, false]) for (const mixed of [true, false]) {
    later.push(() => edit(`edit-${i}-${s}-${registered}-${mixed}`, registered, scope, a, mixed));
  }
});
same('same-other-person', { kind: 'participant', key: 'd', personId: 'p1', name: 'a', access: [] }, { kind: 'participant', key: 'd', personId: 'p2', name: 'a', access: [] });
same('same-other-key', { kind: 'participant', key: 'd1', personId: 'p1', name: 'a', access: [] }, { kind: 'participant', key: 'd2', personId: 'p1', name: 'b', access: [] });
same('same-name-change', { kind: 'participant', key: 'd', personId: 'p1', name: 'a', access: [] }, { kind: 'participant', key: 'd', personId: 'p1', name: 'b', access: [] });
same('same-owner-place-change', { kind: 'owner', key: 'd', place: 'a' }, { kind: 'owner', key: 'd', place: 'b', readOnly: true });
peers('peers-empty', [], true);
peers('peers-fixed', fixedActors.map((a, i) => peer(i, a)), false);
peers('peers-fixed-p', fixedActors.map((a, i) => peer(i, a)), true);
for (const [v, bv, hb] of [[0, 0, 0], [0, 1, 0], [1, 1, 0], [2, 1, 0], [0, 5, 2], [1, 5, 2], [2, 5, 2], [4, 5, 2], [5, 5, 2],
  [6, 5, 2], [5, 5, 5], [4, 5, 5], [3, 3, 3], [1e9, 1e9, 0], [0, 1e9, 0], [1e9 - 1, 1e9, 1e9 - 200], [1e9 - 201, 1e9, 1e9 - 200]]) {
  behind(`behind-${v}-${bv}-${hb}`, v, bv, hb);
}
const R = (...pairs) => pairs;
const fixedScopes = [
  { registered: [false], clock: [1000], fetches: [], cache: [] },
  { registered: [true, true], clock: [1000], fetches: [{ kind: 'R', roles: R(['p1', 'editor']) }], cache: [] },
  { registered: [true, false], clock: [1000], fetches: [{ kind: 'R', roles: R(['p1', 'editor']) }], cache: [] },
  { registered: [true], clock: [1000], fetches: [{ kind: 'T' }], cache: [] },
  { registered: [true, true], clock: [1000, 1001], fetches: [{ kind: 'B', roles: R(['p1', 'viewer']) }, { kind: 'R', roles: R(['p1', 'editor']) }], cache: [] },
  { registered: [true], clock: [1000, 1001], fetches: [{ kind: 'B', roles: R() }, { kind: 'B', roles: R(['p1', 'editor']) }], cache: [] },
  { registered: [true], clock: [4000], fetches: [], cache: [['k\0p', 1000, R(['p1', 'viewer'])]] },
  { registered: [true, true], clock: [4001], fetches: [{ kind: 'R', roles: R(['p2', 'editor']) }], cache: [['k\0p', 1000, R(['p1', 'viewer'])]] },
  { registered: [true], clock: [500], fetches: [], cache: [['k\0p', 1000, R(['p1', 'viewer'])]] },
  { registered: [true, true], clock: [1000, 2000], fetches: [{ kind: 'B', roles: R() }], cache: [] },
];
for (const [i, s] of fixedScopes.entries()) later.push(() => scopeRole(`scope-${i}`, { project: 'p1', key: 'k', person: 'p', ...s }));
for (const n of [499, 500, 501, 502, 600]) {
  for (const now of [10_000, 13_000, 13_001]) {
    const cache = Array.from({ length: n }, (_, i) => ['k' + i + '\0x', 10_000 - (i % 7) * 1000, R(['p1', i % 2 ? 'editor' : 'viewer'])]);
    later.push(() => scopeRole(`scope-prune-${n}-${now}`, { project: 'p1', key: 'k', person: 'p', registered: [true, true], clock: [now],
      fetches: [{ kind: 'R', roles: R(['p1', 'editor']) }], cache }));
    later.push(() => scopeRole(`scope-prune-own-${n}-${now}`, { project: 'p1', key: 'k5', person: 'x', registered: [true, true], clock: [now],
      fetches: [{ kind: 'R', roles: R(['p1', 'editor']) }], cache }));
  }
}

const randomCount = Number(randomText);
for (let i = 0; i < randomCount; i++) {
  const a = actor();
  color(`random-${i}`, a);
  names(`random-${i}`, a, pick(2) === 0);
  same(`random-${i}`, pick(5) ? actor() : undefined, pick(3) ? a : actor());
  later.push(() => edit(`random-${i}`, pick(5) !== 0, any(SCOPES), a, pick(4) === 0));
  if (i % 4 === 0) peers(`random-${i}`, Array.from({ length: pick(9) }, (_, j) => peer(j)), pick(2) === 0);
  const hb = pick(20), bv = hb + pick(10);
  behind(`random-${i}`, any([pick(40), hb, bv, bv - 1, hb - 1, bv + 1].filter(v => v >= 0)), bv, hb);
  if (i % 2 === 0) {
    const base = 1_700_000_000_000 + pick(10_000);
    const keys = ['k\0p', 'k\0q', 'j\0p', 'k2\0p'];
    const cache = Array.from({ length: pick(5) }, () => [any(keys), base - pick(8000), R(...(pick(2) ? [['p1', any(['editor', 'viewer'])]] : []), ['p2', 'viewer'])]);
    const fetch = () => (pick(5) === 0 ? { kind: 'T' } : { kind: any(['R', 'R', 'B']), roles: R(...(pick(3) ? [['p1', any(['editor', 'viewer'])]] : [])) });
    later.push(() => scopeRole(`random-${i}`, { project: any(['p1', 'p2']), key: any(['k', 'j', 'k2']), person: any(['p', 'q']),
      registered: Array.from({ length: 1 + pick(4) }, () => pick(6) !== 0), clock: Array.from({ length: 1 + pick(3) }, () => base + pick(6000) - 1000),
      fetches: Array.from({ length: pick(3) }, fetch), cache }));
  }
}
// edit / scopeRole cases are async: run them one at a time after the sync ones (no shared clock interleaving).
for (const job of later) await job();
process.stdout.write(JSON.stringify(cases));
