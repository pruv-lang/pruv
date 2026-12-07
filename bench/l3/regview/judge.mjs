// Lair 6abd85a4d src/remote/registry.ts (+ shared.ts constants). Evaluate consecutive source cuts without loading the service.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '6abd85a4d';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 400);
const pins = {
  'src/remote/registry.ts': '5b2f67e68e944b3e4e0a3b46c03943bbb21ec327b70a1b16faadb89c3904b4e9',
  'src/remote/shared.ts': 'c7b8993bfa4769745378895a34c4633f36421e469a97aa65edad4eac6c714485',
};
const load = file => {
  const source = copy
    ? readFileSync(posix.join(copy, file), 'utf8')
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${file}`], { encoding: 'utf8', maxBuffer: 1 << 26 });
  if (createHash('sha256').update(source).digest('hex') !== pins[file]) throw Error(`Expected ${file} at ${commit}`);
  return source.split('\n');
};
const registryLines = load('src/remote/registry.ts');
const sharedLines = load('src/remote/shared.ts');
const cutFrom = lines => (first, last, starts) => {
  const block = lines.slice(first - 1, last).join('\n');
  if (!block.trimStart().startsWith(starts)) throw Error(`Lair ${commit} cut changed at ${first}`);
  return block;
};
const cut = cutFrom(registryLines);
const cutShared = cutFrom(sharedLines);
const strip = text => text.replace(/^export /, '');

const sharedConsts = [
  cutShared(308, 308, 'export const INVITE_KEEP_MS'),
  cutShared(352, 352, 'export const AUDIT_RETENTION_DAYS'),
  cutShared(1106, 1106, 'export const CODE_ALPHABET'),
].map(strip).join('\n');
const parts = [
  cut(108, 108, 'export const SPENT_MS'), cut(109, 109, 'const SPENT_MAX'), cut(112, 112, 'const AUDIT_OUTBOX_LIMIT'),
  cut(115, 122, 'export function addAudit'), cut(125, 127, 'export function deviceActor'),
  cut(145, 153, 'export function randomCode'), cut(177, 179, 'export function hasFourFields'),
  cut(185, 192, 'export function serializeRegistry'), cut(194, 198, 'export function inviteState'),
  cut(205, 212, 'export function personView'), cut(215, 227, 'export function pruneInvites'),
  cut(233, 240, 'export function deviceView'), cut(246, 246, 'const UUID'), cut(249, 250, 'class Invalid'),
  cut(465, 474, 'function migrateV1'),
].map(strip).join('\n');
const lair = new Function('randomBytes', 'wire', 'WireError', 'makeAuditEvent', 'devicesOf', 'spentList',
  stripTypeScriptTypes(`${sharedConsts}\n${parts}\n`) +
    '\nreturn { SPENT_MS, addAudit, deviceActor, randomCode, serializeRegistry, inviteState, personView, pruneInvites, deviceView, migrateV1, INVITE_KEEP_MS, AUDIT_RETENTION_DAYS };');
class FullError extends Error {}
let bytesNow = [];
const api = lair(() => Uint8Array.from(bytesNow), x => x, FullError, () => ({}), x => x, x => x);

const opt = v => v == null ? '-' : 'x' + Buffer.from(v).toString('hex');
const pack = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
const cases = [];
function emit(name, fields, answer, kd = '') {
  cases.push({ name, packet: [name, ...fields].join(' '), answer, kd });
}
const DAY = 86400000;
const NOW = Date.parse('2026-12-08T00:00:00.000Z');
const iso = ms => new Date(ms).toISOString();
const csv = xs => xs.join(',');

function outboxCase(n) {
  let full = false;
  try { api.addAudit({ auditOutbox: new Array(n).fill(0) }, {}); } catch (err) { if (err instanceof FullError) full = true; else throw err; }
  emit('outbox_full', [n], full ? '1' : '0');
}
function actorCase(personId) {
  emit('device_actor', [opt(personId)], api.deviceActor({ id: 'd', personId }).kind === 'participant' ? 'Participant' : 'OwnerDevice');
}
function codeCase(length, bytes) {
  bytesNow = bytes;
  emit('code', [length, ...pack(bytes, b => [b])], opt(api.randomCode(length)));
}
function versionCase(version, policy, people, invites, identity, signIn) {
  const registry = { version, policyActive: policy, devices: signIn ? [{ signIn: true }] : [],
    people: Array.from({ length: people }, (_, i) => (identity && i === 0 ? { identity: {} } : {})),
    invites: Array.from({ length: invites }, () => ({})) };
  const out = JSON.parse(api.serializeRegistry(registry)).version;
  emit('disk_version', [version, Number(policy), people, invites, Number(identity), Number(signIn)], `V${out}`);
}
const inviteFields = i => [opt(i.usedAt), opt(i.revokedAt), opt(i.expiresAt)];
const stateName = s => ({ used: 'Used', revoked: 'Revoked', expired: 'Expired', open: 'Open' })[s];
function inviteCase(invite, now) {
  emit('invite_state', [now, ...inviteFields(invite)], stateName(api.inviteState(invite, now)));
}
function statesCase(invites, now) {
  emit('invite_states', [now, ...pack(invites, inviteFields)], csv(invites.map(i => stateName(api.inviteState(i, now)))));
}
function pruneCase(devices, invites, people, now) {
  const registry = { version: 3, devices, invites, people };
  const out = api.pruneInvites(registry, now);
  const at = (rows, kept) => csv(kept.map(r => rows.indexOf(r)));
  emit('prune', [now, ...pack(devices, d => [opt(d.revokedAt)]), ...pack(invites, inviteFields), ...pack(people, p => [opt(p.removedAt)])],
    [Number(out !== registry), at(devices, out.devices), at(invites, out.invites), at(people, out.people)].join(';'));
}
function viewCase(person, devices) {
  const out = api.personView(person, devices.map(d => ({ record: d.record, lastSeenAt: d.lastSeenAt })));
  const mine = devices.filter(d => d.record.personId === person.id && !d.record.revokedAt);
  const lastIndex = out.lastSeenAt === null ? '-' : String(devices.indexOf(mine.find(d => d.lastSeenAt === out.lastSeenAt)));
  const tail = out.identity ? out.identity.subjectTail : null;
  emit('person_view', [opt(person.id), Number(!!person.identity), opt(person.identity?.subject ?? person.subjectText ?? ''),
    ...pack(person.access, a => [Number(a.role === 'viewer'), Number(!!a.run)]),
    ...pack(devices, d => [opt(d.record.personId), Number(!!d.record.revokedAt), opt(d.lastSeenAt)])],
    [csv(out.deviceIds.map(id => devices.findIndex(d => d.record.id === id))), lastIndex,
      out.access.map(a => (a.run ? '1' : '0')).join(''), tail === null ? '-' : opt(tail)].join(';'),
    tail !== null && !tail.isWellFormed() ? 'KD-TP1' : '');
}
function viewDevice(id, personId, revokedAt, lastSeenAt) { return { record: { id, personId, revokedAt }, lastSeenAt }; }
function pickCase(d, seen) {
  const out = api.deviceView({ id: 'd', ...d }, seen);
  const t = x => x === undefined || x === null ? '-' : x === 'tailscale' ? 0 : 1;
  emit('device_pick', [Number(!!d.admission), Number(!!d.webCredential), opt(d.webOrigin), d.webOriginId == null ? '-' : d.webOriginId,
    opt(d.personId), Number(!!d.signIn), t(seen?.lastTunnel), t(d.tunnel)],
    ['admission', 'webCredential', 'webOrigin', 'webOriginId', 'personId', 'signIn'].map(k => (k in out ? 1 : 0)).join('') + ';' +
      (out.lastTunnel === undefined || out.lastTunnel === null ? '-' : out.lastTunnel === 'tailscale' ? 'T' : 'C'));
}
function spentCase(kept, reissue, now) {
  const items = kept.map(([requestId, until]) => ({ requestId, until }));
  const out = api.migrateV1({ version: 1, devices: [], spent: items, reissue: reissue.map(requestId => ({ requestId })) }, now).spent;
  const keptAt = out.map(r => items.indexOf(r)).filter(i => i >= 0);
  const valid = reissue.map((id, i) => [id, i]).filter(([id]) => /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(id)).map(([, i]) => i);
  const movedAt = out.length - keptAt.length === 0 ? [] : valid.slice(valid.length - (out.length - keptAt.length));
  emit('v1_spent', [now, ...pack(items, i => [opt(i.requestId), opt(i.until)]), ...pack(reissue, opt)],
    [csv(keptAt), csv(movedAt), opt(iso(now + api.SPENT_MS))].join(';'));
}

let state = seed >>> 0;
const pick = max => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return (state >>> 8) % max; };
const many = (f, max = 12) => Array.from({ length: pick(max) }, f);
const uuid = (i, upper = false) => {
  const hex = (i * 2654435761 >>> 0).toString(16).padStart(8, '0') + '-1234-5678-9abc-' + (i * 40503 >>> 0).toString(16).padStart(12, '0');
  return upper ? hex.toUpperCase() : hex;
};
// timestamps: full ISO, `.d` / `.dd` forms, seconds only, date only, and unparsable texts
const stamp = ms => {
  const t = iso(ms);
  switch (pick(8)) {
    case 0: return t.slice(0, 19) + 'Z';
    case 1: return t.slice(0, 21) + 'Z';
    case 2: return t.slice(0, 22) + 'Z';
    default: return t;
  }
};
const junk = ['', 'abc', '2026-13-01T00:00:00Z', '2026-12-08', '2026-12-08T25:00:00Z', '2026-02-31T00:00:00.000Z', '2026-12-08T24:00:00.000Z'];
const anyTime = () => (pick(6) === 0 ? junk[pick(junk.length)] : stamp(NOW + (pick(61) - 30) * DAY + pick(5) * 1000 - 2000));
const maybe = f => [null, f(), f()][pick(3)];

if (mode === 'perf') {
  outboxCase(1999);
  actorCase('p');
  codeCase(1000, Array.from({ length: 2000 }, (_, i) => (i * 7 + 3) & 255));
  versionCase(3, false, 2, 0, false, true);
  const invites = Array.from({ length: 2000 }, (_, i) => ({ usedAt: i % 5 === 0 ? iso(NOW - i * 1000) : null, revokedAt: i % 7 === 0 ? iso(NOW - 40 * DAY) : null, expiresAt: iso(NOW + (i % 90 - 45) * DAY) }));
  statesCase(invites, NOW);
  pruneCase(Array.from({ length: 1000 }, (_, i) => ({ revokedAt: i % 3 === 0 ? iso(NOW - (300 + i % 120) * DAY) : null })), invites,
    Array.from({ length: 1000 }, (_, i) => ({ removedAt: i % 4 === 0 ? iso(NOW - (20 + i % 40) * DAY) : null })), NOW);
  viewCase({ id: 'p1', identity: { subject: 'sub-' + 'é😀'.repeat(8), email: '' }, access: Array.from({ length: 200 }, (_, i) => ({ role: i % 3 ? 'editor' : 'viewer', run: i % 2 === 0 })) },
    Array.from({ length: 1000 }, (_, i) => viewDevice('d' + i, i % 2 ? 'p1' : 'p2', i % 9 === 0 ? 'x' : null, iso(NOW - i * 60000))));
  pickCase({ admission: {}, webCredential: {}, webOrigin: 'https://a.example', webOriginId: 3, personId: 'p', signIn: true, tunnel: 'tailscale' }, { lastTunnel: 'cloudflare' });
  spentCase(Array.from({ length: 1200 }, (_, i) => [uuid(i), iso(NOW + (i % 3 ? 1 : -1) * DAY)]), Array.from({ length: 600 }, (_, i) => uuid(i * 2 + 1)), NOW);
} else {
  for (const n of [0, 1, 1999, 2000, 2001, 100000]) outboxCase(n);
  for (const id of [null, undefined, '', 'p', '0', '가', ' ']) actorCase(id);
  const alpha = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  codeCase(0, []); codeCase(0, [1, 2]); codeCase(4, []); codeCase(4, [0, 31, 32, 255]);
  codeCase(32, Array.from({ length: 64 }, (_, i) => i * 4)); codeCase(8, Array.from({ length: 16 }, (_, i) => 255 - i));
  codeCase(5, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]); codeCase(10, [1, 2, 3]);
  for (let mask = 0; mask < 128; mask++) {
    const b = i => !!(mask & (1 << i));
    for (const v of [2, 3, 4, 1, 5]) versionCase(v, b(0), b(1) ? 1 : 0, b(2) ? 2 : 0, b(3) && b(1), b(4));
  }
  const times = [NOW - 1, NOW, NOW + 1];
  for (const t of times) for (const used of [null, '', 'u']) for (const revoked of [null, '', 'r']) {
    inviteCase({ usedAt: used, revokedAt: revoked, expiresAt: iso(t) }, NOW);
  }
  for (const text of [...junk, '2026-12-08T00:00:00Z', '2026-12-08T00:00:00.0Z', '2026-12-08T00:00:00.00Z', '2026-12-08T00:00:00.000Z',
    '2026-12-07T23:59:59.999Z', '2026-12-08T00:00:00.001Z', '2026-12-08T00:00:00.1Z', '2026-12-07T23:59:59.9Z', '2026-12-08T00:00:00.5Z', '2026-12-08T00:00:00.50Z']) {
    inviteCase({ usedAt: null, revokedAt: null, expiresAt: text }, NOW);
  }
  inviteCase({ usedAt: null, revokedAt: null, expiresAt: '2026-12-08T00:00:00.000Z' }, 8640000000000000);
  inviteCase({ usedAt: null, revokedAt: null, expiresAt: '2026-12-08T00:00:00.000Z' }, -8640000000000000);
  statesCase([], NOW);
  const keep = api.INVITE_KEEP_MS, devKeep = Math.max(...api.AUDIT_RETENTION_DAYS) * DAY;
  const edge = (keepMs, d) => iso(NOW - keepMs + d);
  for (const d of [-1, 0, 1, 1000, -1000]) {
    pruneCase([{ revokedAt: edge(devKeep, d) }, { revokedAt: null }, { revokedAt: '' }], [], [], NOW);
    pruneCase([], [], [{ removedAt: edge(keep, d) }, { removedAt: null }, { removedAt: '' }], NOW);
    for (const k of ['usedAt', 'revokedAt']) {
      pruneCase([], [{ usedAt: null, revokedAt: null, expiresAt: iso(NOW + DAY), [k]: edge(keep, d) }], [], NOW);
    }
    pruneCase([], [{ usedAt: null, revokedAt: null, expiresAt: edge(keep, d) }], [], NOW);
    pruneCase([], [{ usedAt: '', revokedAt: edge(keep, d), expiresAt: iso(NOW - 99 * DAY) },
      { usedAt: edge(keep, d), revokedAt: iso(NOW - 99 * DAY), expiresAt: iso(NOW - 99 * DAY) },
      { usedAt: null, revokedAt: '', expiresAt: iso(NOW - 99 * DAY) }, { usedAt: null, revokedAt: null, expiresAt: 'junk' }], [], NOW);
  }
  pruneCase([], [], [], NOW);
  pruneCase([{ revokedAt: 'junk' }, { revokedAt: '2026-12-08' }], [{ usedAt: 'junk', revokedAt: null, expiresAt: '' }], [{ removedAt: 'junk' }], NOW);
  const ids = ['p1', 'p2', ''];
  const subjects = ['', 'abc', 'abcdefgh', 'abcdefghi', 'subject-12345678', 'ê😀abcdefg', 'abcdefg😀', 'abcdefgh😀', '😀😀😀😀', '😀😀😀😀😀', '가나다라마바사아자', 'abcdefghijk😀x'];
  for (const subject of subjects) {
    viewCase({ id: 'p1', identity: { subject, email: '' }, access: [] }, []);
    viewCase({ id: 'p1', identity: undefined, subjectText: subject, access: [{ role: 'editor', run: true }] }, []);
  }
  for (const access of [[], [{ role: 'editor', run: true }], [{ role: 'viewer', run: true }, { role: 'editor', run: false }, { role: 'editor' }]]) {
    viewCase({ id: 'p1', access }, [viewDevice('a', 'p1', null, '2026-12-07T00:00:00.000Z')]);
  }
  const seenTimes = [null, undefined, '', '2026-12-07T00:00:00.000Z', '2026-12-08T00:00:00.000Z', '2026-12-08T00:00:00Z', '2026-12-08T00:00:00.5Z'];
  for (let i = 0; i < 200; i++) {
    const devs = many((_, k) => viewDevice('d' + k, [null, 'p1', 'p1', 'p2', ''][pick(5)], [null, '', 'x'][pick(3)], seenTimes[pick(seenTimes.length)]), 8)
      .map((d, k) => viewDevice('d' + k, d.record.personId, d.record.revokedAt, d.lastSeenAt));
    viewCase({ id: 'p1', access: many(() => ({ role: ['editor', 'viewer'][pick(2)], run: pick(2) === 0 }), 5) }, devs);
  }
  viewCase({ id: 'p1', access: [] }, [viewDevice('a', 'p1', null, '2026-12-08T00:00:00.000Z'), viewDevice('b', 'p1', null, '2026-12-08T00:00:00.000Z')]);
  viewCase({ id: '', access: [] }, [viewDevice('a', '', null, 'z'), viewDevice('b', null, null, 'z')]);
  for (let mask = 0; mask < 32; mask++) {
    const b = i => !!(mask & (1 << i));
    for (const tunnel of [undefined, 'tailscale', 'cloudflare']) for (const lastTunnel of [undefined, 'tailscale', 'cloudflare']) {
      pickCase({ admission: b(0) ? {} : undefined, webCredential: b(1) ? {} : undefined, webOrigin: b(2) ? 'o' : (mask % 2 ? '' : undefined),
        webOriginId: b(3) ? 7 : (mask % 3 ? 0 : undefined), personId: b(4) ? 'p' : (mask % 2 ? '' : undefined), signIn: mask % 5 === 0, tunnel },
      lastTunnel === undefined && mask % 2 ? undefined : { lastTunnel });
    }
  }
  pickCase({ webOriginId: -1 }, undefined); pickCase({ webOriginId: null, tunnel: null }, { lastTunnel: null });
  const keptRows = [[uuid(1), iso(NOW + 1)], [uuid(2), iso(NOW)], [uuid(3), iso(NOW - 1)], [uuid(4), iso(NOW + DAY)], ['not-a-uuid', iso(NOW + DAY)], [uuid(5), 'junk']];
  spentCase([], [], NOW); spentCase(keptRows, [], NOW); spentCase([], [uuid(1), 'bad', uuid(2, true), uuid(1)], NOW);
  spentCase(keptRows, [uuid(1), uuid(4), 'x', uuid(9)], NOW);
  spentCase(keptRows, [uuid(1, true)], NOW);
  spentCase(Array.from({ length: 1000 }, (_, i) => [uuid(i), iso(NOW + DAY)]), [uuid(2000)], NOW);
  spentCase(Array.from({ length: 1001 }, (_, i) => [uuid(i), iso(NOW + DAY)]), [], NOW);
  spentCase(Array.from({ length: 999 }, (_, i) => [uuid(i), iso(NOW + DAY)]), [uuid(3000), uuid(3001), uuid(3002)], NOW);
  spentCase(Array.from({ length: 5 }, (_, i) => [uuid(i), iso(NOW + DAY)]), Array.from({ length: 1005 }, (_, i) => uuid(i + 10)), NOW);
  spentCase(Array.from({ length: 5 }, (_, i) => [uuid(i), iso(NOW + DAY)]), Array.from({ length: 1000 }, (_, i) => uuid(i + 10)), NOW);
  spentCase(keptRows, [uuid(1)], 0); spentCase(keptRows, [uuid(1)], Date.parse('9999-12-30T00:00:00.000Z'));
  const maxNow = Date.parse('9999-12-31T23:59:59.999Z') - DAY;
  spentCase([[uuid(1), iso(maxNow + 1)]], [uuid(2)], maxNow);
  for (let i = 0; i < count; i++) {
    const key = () => ['a', 'b', 'c', '가', '😀', ''][pick(6)];
    const when = () => NOW + (pick(800) - 400) * DAY + (pick(3) - 1) * pick(2) * 1000;
    outboxCase(pick(2) ? pick(2100) : [1999, 2000, 2001][pick(3)]);
    actorCase([null, '', 'p', key()][pick(4)]);
    const length = pick(20), bytes = many(() => pick(256), 40);
    codeCase(length, bytes);
    { const people = pick(3); versionCase(2 + pick(3), pick(2) === 0, people, pick(3), people > 0 && pick(2) === 0, pick(2) === 0); }
    const invite = () => ({ usedAt: maybe(() => anyTime()), revokedAt: maybe(() => anyTime()), expiresAt: anyTime() });
    const invs = many(invite, 6);
    const now = NOW + (pick(120) - 60) * DAY + (pick(3) - 1);
    inviteCase(invite(), now);
    statesCase(invs, now);
    pruneCase(many(() => ({ revokedAt: maybe(() => anyTime() && stamp(NOW - pick(900) * DAY + (pick(3) - 1))) }), 6), many(invite, 6),
      many(() => ({ removedAt: maybe(anyTime) }), 6), now);
    const owner = () => [null, 'p1', 'p1', 'p2', ''][pick(5)];
    const seen = () => [null, '', stamp(NOW + pick(5) * 1000), stamp(NOW + pick(5) * 1000)][pick(4)];
    viewCase({ id: ['p1', ''][pick(5) === 0 ? 1 : 0], identity: pick(2) ? { subject: many(() => ['a', 'é', '😀', '가', '9'][pick(5)], 14).join(''), email: '' } : undefined,
      subjectText: 'zz', access: many(() => ({ role: ['editor', 'viewer'][pick(2)], run: pick(2) === 0 }), 5) },
    many((_, k) => viewDevice('d' + k, owner(), [null, '', 'x'][pick(3)], seen()), 8).map((d, k) => viewDevice('d' + k, d.record.personId, d.record.revokedAt, d.lastSeenAt)));
    pickCase({ admission: pick(2) ? {} : undefined, webCredential: pick(2) ? {} : undefined, webOrigin: [undefined, '', 'o'][pick(3)],
      webOriginId: [undefined, 0, 5][pick(3)], personId: [undefined, '', 'p'][pick(3)], signIn: pick(2) === 0, tunnel: [undefined, 'tailscale', 'cloudflare'][pick(3)] },
    pick(3) ? { lastTunnel: [undefined, 'tailscale', 'cloudflare'][pick(3)] } : undefined);
    const n = pick(1100);
    spentCase(Array.from({ length: pick(2) ? pick(8) : n }, (_, k) => [pick(5) ? uuid(k) : key(), pick(7) === 0 ? 'junk' : iso(when())]),
      Array.from({ length: pick(2) ? pick(8) : pick(1100) }, (_, k) => (pick(6) ? uuid(pick(2) ? k : pick(30)) : key())), NOW + (pick(30) - 15) * DAY);
  }
}
process.stdout.write(JSON.stringify(cases));
