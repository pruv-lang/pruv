import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [copy, seed = '1', random = '600'] = process.argv.slice(2);
const pinned = {
  "src/renderer/view-only.ts": [
    [
      13,
      "export function guestMayChange(state: GuestGate | null | undefined): boolean {\n  return state?.permission === 'full' && state.phase === 'connected';\n}"
    ],
    [
      21,
      "export function guestBlockReason(state: GuestGate | null | undefined, input = false): string {\n  if (guestMayChange(state)) return '';\n  if (state?.phase === 'revoked') return attentionText(input ? 'attention.guest.revoked' : 'attention.guest.revokedAction');\n  if (!state || !state.permission) return attentionText(input ? 'attention.guest.checking' : 'attention.guest.checkingAction');\n  if (state.phase !== 'connected') return attentionText(input ? 'attention.guest.disconnected' : 'attention.guest.disconnectedAction');\n  return attentionText(input ? 'attention.guest.viewOnly' : 'attention.guest.viewOnlyAction');\n}"
    ],
    [
      38,
      "export function guestConnected(): boolean { return !remoteWindow() || connection?.phase === 'connected'; }"
    ],
    [
      44,
      "export function guestLinked(): boolean { return guestConnected() && (!remoteWindow() || Boolean(connection?.permission)); }"
    ],
    [
      47,
      "export function inputOpen(): boolean {\n  return !remoteWindow() || guestMayChange(connection);\n}"
    ],
    [
      52,
      "export function inputBlockReason(input = false): string {\n  return remoteWindow() ? guestBlockReason(connection, input) : '';\n}"
    ],
    [
      81,
      "export function participantMode(): boolean { return Boolean(connection?.participant) || snapshotParticipant; }"
    ],
    [
      87,
      "export function participantRole(projectId: string | null | undefined): 'editor' | 'viewer' | null {\n  if (!projectId) return null;\n  return connection?.participant?.access.find(entry => entry.projectId === projectId)?.role ?? null;\n}"
    ],
    [
      93,
      "export function projectEditable(projectId: string | null | undefined): boolean {\n  if (!participantMode()) return inputOpen();\n  return connection?.phase === 'connected' && participantRole(projectId) === 'editor';\n}"
    ],
    [
      148,
      "export function folderEditable(folder: string, projects: ReadonlyArray<{ id: string; path: string }>): boolean {\n  if (!participantMode()) return true;\n  return projectEditable(projects.find(project => project.path === folder)?.id);\n}"
    ]
  ],
  "src/renderer/host-features.ts": [
    [
      41,
      "export function hostFeaturesKnown(): boolean {\n  if (window.lair.remote.mode === 'local') return true;\n  wire();\n  if (!asked) refresh();\n  return known !== null;\n}"
    ],
    [
      49,
      "export function hostSupports(name: string): boolean {\n  if (window.lair.remote.mode === 'local') return true;\n  wire();\n  if (!asked) refresh();\n  return Boolean(known?.includes(name));\n}"
    ],
    [
      57,
      "export function orgSettingsAllowed(): boolean {\n  return window.lair.appInfo.version !== 'web' && !participantMode() && hostSupports(GUEST_FEATURE_HOST_ADMIN);\n}"
    ]
  ],
  "src/remote/shared.ts": [
    [
      255,
      "export const GUEST_FEATURE_HOST_ADMIN = 'host-admin';"
    ]
  ]
};
const verified = Object.entries(pinned).flatMap(([file, blocks]) => {
  const lines = readFileSync(join(copy, file), 'utf8').split(/\r?\n/);
  return blocks.map(([start, text]) => text.split('\n').map((line, i) => {
    assert.equal(lines[start + i - 1], line, `${file}:${start + i}`);
    return lines[start + i - 1];
  }).join('\n'));
});

// Strip TypeScript signatures after verifying the source. Inject only the state
// and effects these functions reference. No Electron modules are loaded.
const js = verified.join('\n')
  .replace(/\bexport /g, '')
  .replace(/state: GuestGate \| null \| undefined/g, 'state')
  .replace(/projectId: string \| null \| undefined/g, 'projectId')
  .replace('folder: string, projects: ReadonlyArray<{ id: string; path: string }>', 'folder, projects')
  .replace('name: string', 'name')
  .replace(/\): (?:boolean|string|'editor' \| 'viewer' \| null) \{/g, ') {');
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
const reasons = ['', ...[
  'revoked', 'checking', 'disconnected', 'viewOnly',
].flatMap(key => [`attention.guest.${key}`, `attention.guest.${key}Action`])];
const phases = ['connecting', 'connected', 'reconnecting', 'revoked', 'version-mismatch', 'failed'];
const cases = [];
const text = value => Buffer.from(value).toString('hex') || '-';
function add(op, expected, ...args) {
  const encode = value => Array.isArray(value) ? [value.length, ...value.flatMap(encode)]
    : typeof value === 'string' ? [text(value)] : [+value];
  cases.push({ input: [op, ...args.flatMap(encode)].join(' '), expected: String(+expected) });
}

function check({ remote, has, perm, phase, participant, snapshot, web, known, id, ids, roles,
                 folder, paths, pids, name, blankPermission = false }) {
  const permission = [blankPermission ? '' : null, 'full', 'read-only'][perm];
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
  const gate = [remote, has, perm, phase];
  const scoped = [...gate, participant, snapshot];
  const reason = value => {
    const code = reasons.indexOf(value);
    assert(code >= 0, value);
    return code;
  };
  add('guest_may_change', lair.guestMayChange(connection), has, perm, phase);
  add('guest_connected', lair.guestConnected(), remote, has, phase);
  add('guest_linked', lair.guestLinked(), ...gate);
  add('input_open', lair.inputOpen(), ...gate);
  for (const input of [false, true]) {
    add('block_reason', reason(lair.guestBlockReason(connection, input)), has, perm, phase, input);
    add('input_block_reason', reason(lair.inputBlockReason(input)), ...gate, input);
  }
  add('participant_mode', lair.participantMode(), participant, snapshot);
  add('participant_role', [null, 'editor', 'viewer'].indexOf(lair.participantRole(id)), id, ids, roles);
  add('project_editable', lair.projectEditable(id), ...scoped, id, ids, roles);
  add('folder_editable', lair.folderEditable(folder, projects), ...scoped, folder, paths, pids, ids, roles);
  add('host_features_known', lair.hostFeaturesKnown(), local, known !== null);
  add('host_supports', lair.hostSupports(name), local, name, known ?? []);
  add('org_settings_allowed', lair.orgSettingsAllowed(), web, local, participant, snapshot, known ?? []);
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

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const flag = () => Boolean(pick(2));
const words = ['', 'a', 'A', '한🚀', 'e\u0301', 'é', 'x\0y', 'a b\n', 'host-admin', '/path'];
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
console.log(JSON.stringify(cases));
