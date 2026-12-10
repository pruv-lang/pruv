// Runs the judged Lair functions (the ranges run.py cut by number and hash) with injected state, and prints one row
// per call with Lair's answer. No Electron modules are loaded.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [cut, seed = '1', random = '600'] = process.argv.slice(2);
const js = stripTypeScriptTypes(readFileSync(cut, 'utf8').replace(/^export /gm, ''));
const oracle = new Function('window', 'connection', 'snapshotParticipant', 'known', `
  const remoteWindow = () => window.lair.remote.mode === 'remote';
  const attentionText = key => key;
  let asked = false;
  function wire() {}
  function refresh() { asked = true; }
  ${js}
  return { guestMayChange, guestBlockReason, guestConnected, guestLinked, inputOpen,
    inputBlockReason, participantMode, participantRole, projectEditable,
    folderEditable, hostFeaturesKnown, hostSupports, orgSettingsAllowed };
`);
const blocks = ['revoked', 'checking', 'disconnected', 'viewOnly'];
const phases = ['connecting', 'connected', 'reconnecting', 'revoked', 'version-mismatch', 'failed'];
const cases = [];
const text = value => Buffer.from(value).toString('hex') || '-';
function add(op, expected, ...words) {
  const encode = value => typeof value === 'string' ? text(value) : String(+value);
  cases.push({ input: [op, ...words.map(encode)].join(' '), expected: String(+expected) });
}

// The port returns the reason only; which of the two text keys of a reason Lair picks follows `input` (host text).
function reason(key, input) {
  if (key === '') return 0;
  const match = /^attention\.guest\.([A-Za-z]+?)(Action)?$/.exec(key);
  assert(match && Boolean(match[2]) === !input, key);
  const code = blocks.indexOf(match[1]);
  assert(code >= 0, key);
  return code + 1;
}

function check({ remote, has, perm, phase, participant, snapshot, web, known, id, ids, roles,
                 folder, paths, pids, name, blankPermission = false }) {
  const permission = [blankPermission ? '' : null, 'full', 'view-only'][perm];
  const connection = has ? { permission, phase: phases[phase] } : null;
  if (participant) {
    assert(has);
    connection.participant = { access: ids.map((projectId, i) => ({
      projectId, role: roles[i] === 1 ? 'editor' : 'viewer',
    })) };
  } else {
    assert.equal(ids.length, 0);
  }
  const projects = paths.map((path, i) => ({ path, id: pids[i] }));
  const local = !remote;
  const window = { lair: { remote: { mode: local ? 'local' : 'remote' },
    appInfo: { version: web ? 'web' : 'desktop' } } };
  const lair = oracle(window, connection, snapshot, known);
  const state = [has, perm, phase];
  const access = [ids.length, ...ids.flatMap((value, i) => [value, roles[i]])];
  const listed = [paths.length, ...paths.flatMap((value, i) => [value, pids[i]])];
  const features = [known !== null, (known ?? []).length, ...(known ?? [])];
  add('guest_may_change', lair.guestMayChange(connection), ...state);
  add('guest_connected', lair.guestConnected(), remote, ...state);
  add('guest_linked', lair.guestLinked(), remote, ...state);
  add('input_open', lair.inputOpen(), remote, ...state);
  for (const input of [false, true]) {
    add('block_reason', reason(lair.guestBlockReason(connection, input), input), ...state);
    add('input_block_reason', reason(lair.inputBlockReason(input), input), remote, ...state);
  }
  add('participant_mode', lair.participantMode(), participant, snapshot);
  add('participant_role', [null, 'editor', 'viewer'].indexOf(lair.participantRole(id)), id, ...access);
  add('project_editable', lair.projectEditable(id), remote, ...state, participant, snapshot, id, ...access);
  add('folder_editable', lair.folderEditable(folder, projects), remote, ...state, participant, snapshot, folder,
    ...listed, ...access);
  add('host_features_known', lair.hostFeaturesKnown(), local, ...features);
  add('host_supports', lair.hostSupports(name), local, name, ...features);
  add('org_settings_allowed', lair.orgSettingsAllowed(), web, local, participant, snapshot, ...features);
}

const flags = [false, true];
const samples = [
  { id: '', ids: [''], roles: [1], folder: '', paths: [''], pids: [''], name: '', known: [''] },
  { id: '한🚀', ids: ['한🚀', '한🚀'], roles: [2, 1], folder: '/한', paths: ['/한', '/한'],
    pids: ['한🚀', 'different'], name: 'host-admin', known: ['admin', 'host-admin'] },
  { id: 'a', ids: ['a', 'a', 'b'], roles: [1, 2, 2], folder: '/x', paths: ['/x', '/x'],
    pids: ['a', 'b'], name: 'host-admin', known: null },
  { id: 'missing', ids: [''], roles: [1], folder: '/missing', paths: ['/other'], pids: [''],
    name: 'host-admin', known: [] },
  { id: 'b', ids: ['a', 'b'], roles: [1, 2], folder: '/x', paths: ['/x', '/x'], pids: ['b', 'a'],
    name: 'Host-admin', known: ['host-admin'] },
];
for (const remote of flags) for (const has of flags) for (const perm of [0, 1, 2])
for (const phase of phases.keys()) for (const participant of has ? flags : [false])
for (const snapshot of flags) for (const web of flags) for (const sample of samples) {
  check({ ...sample, remote, has, perm, phase, participant, snapshot, web,
    ids: participant ? sample.ids : [], roles: participant ? sample.roles : [] });
}

let seeded = Number(seed) >>> 0;
function pick(n) {
  seeded = (Math.imul(1664525, seeded) + 1013904223) >>> 0;
  return Math.floor(seeded / 2 ** 32 * n);
}
const flag = () => Boolean(pick(2));
const words = ['', 'a', 'A', '한🚀', 'é', 'é', 'x\0y', 'a b\n', 'host-admin', '/path'];
const word = () => words[pick(words.length)];
const list = () => Array.from({ length: pick(17) }, word);
for (let i = 0; i < Number(random); i++) {
  const has = flag();
  const participant = has && flag();
  const ids = participant ? list() : [];
  const paths = list();
  check({ remote: flag(), has, perm: pick(3), phase: pick(phases.length), participant,
    snapshot: flag(), web: flag(), known: flag() ? null : list(), id: word(), ids,
    roles: ids.map(() => 1 + pick(2)), folder: word(), paths, pids: paths.map(word),
    name: word(), blankPermission: flag() });
}

// Fixed boundaries the generators rarely isolate.
const before = cases.length;
const base = { remote: true, has: true, perm: 1, phase: 1, participant: false, snapshot: false, web: false,
  known: null, id: 'a', ids: [], roles: [], folder: '/x', paths: [], pids: [], name: 'host-admin' };
for (const remote of flags) check({ ...base, remote, has: false });
for (const phase of phases.keys()) for (const perm of [0, 1, 2]) check({ ...base, phase, perm });
const member = { ...base, perm: 2, participant: true, paths: ['/x'], pids: ['a'] };
check(member);
check({ ...member, ids: ['a'], roles: [1] });
check({ ...member, ids: ['a'], roles: [2] });
check({ ...member, ids: ['a', 'a'], roles: [2, 1] });
check({ ...member, ids: ['a', 'a'], roles: [1, 2] });
check({ ...member, id: '', ids: [''], roles: [1], pids: [''] });
check({ ...member, ids: ['a'], roles: [1], folder: '/missing' });
check({ ...member, ids: ['a', 'b'], roles: [2, 1], paths: ['/x', '/x'], pids: ['a', 'b'] });
check({ ...member, ids: ['a', 'b'], roles: [1, 2], paths: ['/x', '/x'], pids: ['a', 'b'] });
for (const known of [null, [], ['host-admin']]) for (const remote of flags) check({ ...base, remote, known });
check({ ...base, remote: false, web: true });
check({ ...base, remote: false, web: false });
console.log(JSON.stringify({ fixed: cases.length - before, cases }));
