// Lair 6abd85a4d src/remote/registry.ts record checks (+ shared.ts AUDIT_ACTIONS, backend/input-limits.ts AUDIT_ID_TEXT).
// Evaluates consecutive source cuts without loading the service; every Invalid message maps to one `Bad` label.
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
  'src/backend/input-limits.ts': 'dbd3fba241db07412a38be8b4a194b8384f921e4486e1f08180852c439c26e01',
};
const load = file => {
  const source = copy
    ? readFileSync(posix.join(copy, file), 'utf8')
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${file}`], { encoding: 'utf8', maxBuffer: 1 << 26 });
  if (createHash('sha256').update(source).digest('hex') !== pins[file]) throw Error(`Expected ${file} at ${commit}`);
  return source.split('\n');
};
const cutFrom = lines => (first, last, starts) => {
  const block = lines.slice(first - 1, last).join('\n');
  if (!block.trimStart().startsWith(starts)) throw Error(`Lair ${commit} cut changed at ${first}`);
  return block;
};
const cut = cutFrom(load('src/remote/registry.ts'));
const cutShared = cutFrom(load('src/remote/shared.ts'));
const cutLimits = cutFrom(load('src/backend/input-limits.ts'));
const strip = text => text.replace(/^export /, '');

const head = [cutShared(461, 471, 'export const AUDIT_ACTIONS'), cutLimits(6, 6, 'export const AUDIT_ID_TEXT')].map(strip).join('\n');
const parts = [
  cut(246, 247, 'const UUID'), cut(249, 250, 'class Invalid'), cut(252, 260, 'const ISO_TIME'), cut(262, 266, 'function webCredentialOf'),
  cut(268, 272, 'function personIdOf'), cut(274, 281, 'const OIDC_TEXT_MAX'), cut(283, 286, 'function signInOf'), cut(288, 294, 'function identityOf'),
  cut(296, 326, 'function device'), cut(328, 336, 'const PERSON_KEYS'), cut(338, 356, 'function personRecord'),
  cut(359, 384, 'const AUDIT_TARGET_KEYS'), cut(386, 391, 'function auditOutboxOf'), cut(393, 408, 'function inviteRecord'),
  cut(410, 417, 'function reissueRecord'), cut(420, 427, 'function spentList'), cut(429, 434, 'function devicesOf'),
  cut(437, 459, 'function validRegistry'),
].map(strip).join('\n');
const lair = new Function(stripTypeScriptTypes(`${head}\n${parts}\n`) +
  '\nreturn { time, text, UUID, HEX64, AUDIT_ID_TEXT, AUDIT_ACTIONS, Invalid, device, personRecord, inviteRecord, reissueRecord, spentList, auditEventOf, validRegistry };')();

// the Invalid message of each throw site -> the `Bad` variant (sites with one message share a variant)
const BAD = {
  '웹 자격이 올바르지 않아.': 'WcObj', '웹 자격 모드가 올바르지 않아.': 'WcMode', '웹 자격 만료 값이 시각 모양이 아니야.': 'WcExpires',
  '기기의 참여자 번호가 올바르지 않아.': 'PersonIdBad', '참여자 기기의 권한이 올바르지 않아.': 'PersonPerm',
  '공급자 로그인 기록이 올바르지 않아.': 'SignInObj', '공급자 로그인 발급자 값이 올바르지 않아.': 'SignInIssuer', '공급자 로그인 계정 값이 올바르지 않아.': 'SignInSubject',
  '공급자 로그인 기록이 비었어.': 'SignInEmpty', '공급자 로그인 기록에 모르는 칸이 있어.': 'SignInUnknownKey',
  '참여자 신원 기록이 올바르지 않아.': 'IdentityObj', '참여자 신원 발급자 값이 올바르지 않아.': 'IdentityIssuer', '참여자 신원 계정 값이 올바르지 않아.': 'IdentitySubject',
  '참여자 신원 기록이 비었어.': 'IdentityEmpty', '참여자 신원에 모르는 칸이 있어.': 'IdentityUnknownKey', '참여자 신원 이메일이 올바르지 않아.': 'IdentityEmail',
  '신원 묶은 시각 값이 시각 모양이 아니야.': 'IdentityBoundAt',
  '기기 기록이 올바르지 않아.': 'DevObj', '기기 번호 값이 올바르지 않아.': 'DevIdText', '기기 번호가 올바르지 않아.': 'DevIdUuid',
  '기기 이름 값이 올바르지 않아.': 'DevNameText', '기기 이름이 비었어.': 'DevNameEmpty', '기기 종류가 올바르지 않아.': 'DevKind',
  '열쇠 대조값 값이 올바르지 않아.': 'DevKeyText', '열쇠 대조값이 올바르지 않아.': 'DevKeyHex', '권한이 올바르지 않아.': 'DevPermission',
  '통로가 올바르지 않아.': 'DevTunnel', '등록한 방식이 올바르지 않아.': 'DevVia', '통로 신원이 올바르지 않아.': 'DevIdentity',
  '공급자 로그인 기기 기록이 맞지 않아.': 'DevSignInTie', '운영체제 값이 올바르지 않아.': 'DevOs', '앱 버전 값이 올바르지 않아.': 'DevAppVersion',
  '등록 시각 값이 시각 모양이 아니야.': 'DevRegisteredAt', '해제 시각 값이 시각 모양이 아니야.': 'DevRevokedAt',
  '참여자 기록이 올바르지 않아.': 'PersonObj', '참여자 기록에 모르는 칸이 있어.': 'PersonUnknownKey', '참여자 번호 값이 올바르지 않아.': 'PersonIdInvalid',
  '참여자 이름 값이 올바르지 않아.': 'PersonNameText', '참여자 기록이 비었어.': 'PersonEmpty', '참여자 세대가 올바르지 않아.': 'PersonGeneration',
  '참여자 소속이 올바르지 않아.': 'PersonAccessList', '참여자 소속 기록이 올바르지 않아.': 'PersonAccessRow', '프로젝트 번호 값이 올바르지 않아.': 'PersonProjectText',
  '소속 시각 값이 시각 모양이 아니야.': 'PersonGrantedAt', '같은 프로젝트 소속이 둘 있어.': 'PersonDupProject',
  '참여자 만든 시각 값이 시각 모양이 아니야.': 'PersonCreatedAt', '참여자 뺀 시각 값이 시각 모양이 아니야.': 'PersonRemovedAt',
  '감사 대기열 기록이 올바르지 않아.': 'AuditObj', '감사 대기열 기록에 모르는 칸이 있어.': 'AuditKeys', '감사 사건 번호가 올바르지 않아.': 'AuditId',
  '감사 사건 종류가 올바르지 않아.': 'AuditKind', '감사 사건 행위자가 올바르지 않아.': 'AuditActor', '감사 사건 대상이 올바르지 않아.': 'AuditTarget',
  '감사 사건 내용이 올바르지 않아.': 'AuditDetail', '감사 사건 시각 값이 시각 모양이 아니야.': 'AuditAt',
  '초대 기록이 올바르지 않아.': 'InviteObj', '초대 기록에 모르는 칸이 있어.': 'InviteUnknownKey', '초대 번호 값이 올바르지 않아.': 'InviteIdInvalid',
  '초대 대조값 값이 올바르지 않아.': 'InviteHashText', '초대 이름 값이 올바르지 않아.': 'InviteNameText', '초대 프로젝트 값이 올바르지 않아.': 'InviteProjectText',
  '초대 역할이 올바르지 않아.': 'InviteRole', '초대 프로젝트와 역할이 맞지 않아.': 'InviteProjectRole', '초대 참여자 값이 올바르지 않아.': 'InvitePersonInvalid',
  '초대 이름이 비었어.': 'InviteNameEmpty', '프로젝트 없는 초대는 참여자가 필요해.': 'InviteNoPerson', '초대 만든 시각 값이 시각 모양이 아니야.': 'InviteCreatedAt',
  '초대 만료 값이 시각 모양이 아니야.': 'InviteExpiresAt', '초대 쓴 시각 값이 시각 모양이 아니야.': 'InviteUsedAt', '초대 쓴 기기 값이 올바르지 않아.': 'InviteUsedByInvalid',
  '초대 취소 시각 값이 시각 모양이 아니야.': 'InviteRevokedAt',
  '다시 받기 기록이 올바르지 않아.': 'ReissueObj', '다시 받기 요청 번호가 올바르지 않아.': 'ReissueRequest', '다시 받기 대조값이 올바르지 않아.': 'ReissueHash',
  '다시 받기 기기 번호가 올바르지 않아.': 'ReissueDevice', '다시 받기 종류가 올바르지 않아.': 'ReissueKind', '다시 받기 만료 값이 시각 모양이 아니야.': 'ReissueExpires',
  '쓴 번호가 올바르지 않아.': 'SpentBad', '쓴 번호 기한 값이 시각 모양이 아니야.': 'SpentUntil',
  '모르는 등록부 버전이야.': 'RegVersion', '다시 받기 기록이 없어.': 'RegReissueMissing', '기기 목록이 없어.': 'DevicesMissing', '같은 기기 번호가 둘 있어.': 'DevDup',
  '감사 대기열이 올바르지 않아.': 'OutboxBad', '같은 감사 사건 번호가 둘 있어.': 'OutboxDup', '2버전에 참여자 칸이 있어.': 'RegV2Fields',
  '3버전의 참여자·초대 목록이 없어.': 'RegV3Lists', '정책 표식이 올바르지 않아.': 'RegPolicy', '3버전에 4버전 칸이 있어.': 'RegV3Four',
  '같은 참여자 번호가 둘 있어.': 'RegDupPerson', '같은 초대 번호가 둘 있어.': 'RegDupInvite', '기기의 참여자가 목록에 없어.': 'RegOrphan',
  '같은 공급자 신원이 두 참여자에 묶여 있어.': 'RegDupIdentity',
};
const verdict = f => {
  try { f(); return '-'; } catch (err) {
    if (!(err instanceof lair.Invalid)) throw err;
    const label = BAD[err.message];
    if (!label) throw Error(`unmapped Invalid message: ${err.message}`);
    return label;
  }
};

// ---- packet encoding of a JSON value ----
const hexOf = v => Buffer.from(v, 'utf8').toString('hex');
const hexs = s => 'x' + hexOf(s);
const isObj = v => typeof v === 'object' && v !== null && !Array.isArray(v);
const J = v => {
  if (v === undefined) return 'A';
  if (v === null) return 'N';
  if (typeof v === 'string') return 'T' + hexOf(v);
  if (typeof v === 'number') return Number.isSafeInteger(v) ? 'I' + (Object.is(v, -0) ? 0 : v) : 'F';
  if (typeof v === 'boolean') return v ? 'Y' : 'Z';
  if (Array.isArray(v)) return v.every(x => typeof x === 'string') ? 'L' : 'X';
  if (isObj(v)) return 'O';
  return 'X';
};
const F = b => (b ? 1 : 0);
const keysIn = (v, allowed) => isObj(v) && Object.keys(v).every(k => allowed.includes(k));
const at = (v, k) => (isObj(v) ? v[k] : undefined);
const PERSON_KEYS = ['id', 'name', 'createdAt', 'removedAt', 'generation', 'access', 'identity'];
const INVITE_KEYS = ['id', 'codeHash', 'personId', 'name', 'projectId', 'role', 'createdAt', 'expiresAt', 'usedAt', 'usedByDevice', 'revokedAt'];
const AUDIT_KEYS = ['v', 'id', 'at', 'source', 'category', 'action', 'actor', 'target', 'detail'];
const TARGET_KEYS = ['projectId', 'personId', 'deviceId', 'inviteId', 'sessionId', 'shareId'];

const devPacket = d => [F(isObj(d)), ...['id', 'name', 'kind', 'os', 'appVersion', 'keyHash', 'permission', 'registeredAt', 'identity', 'tunnel', 'via', 'admission',
  'revokedAt', 'webOrigin', 'webOriginId', 'personId'].map(k => J(at(d, k))),
  J(at(d, 'webCredential')), J(at(at(d, 'webCredential'), 'version')), J(at(at(d, 'webCredential'), 'mode')), J(at(at(d, 'webCredential'), 'expiresAt')),
  J(at(d, 'signIn')), F(keysIn(at(d, 'signIn'), ['issuer', 'subject'])), J(at(at(d, 'signIn'), 'issuer')), J(at(at(d, 'signIn'), 'subject'))];
const accessPacket = (a, owner) => [owner, F(isObj(a)), F(keysIn(a, ['projectId', 'role', 'grantedAt', 'run'])),
  J(at(a, 'projectId')), J(at(a, 'role')), J(at(a, 'run')), J(at(a, 'grantedAt'))];
const accessRows = (p, owner) => (isObj(p) && Array.isArray(p.access) ? p.access.map(a => accessPacket(a, owner)) : []);
const personPacket = p => [F(isObj(p)), F(keysIn(p, PERSON_KEYS)), J(at(p, 'id')), J(at(p, 'name')), J(at(p, 'generation')), F(Array.isArray(at(p, 'access'))),
  J(at(p, 'createdAt')), J(at(p, 'removedAt')),
  J(at(p, 'identity')), F(keysIn(at(p, 'identity'), ['issuer', 'subject', 'email', 'boundAt'])), J(at(at(p, 'identity'), 'issuer')), J(at(at(p, 'identity'), 'subject')),
  J(at(at(p, 'identity'), 'email')), J(at(at(p, 'identity'), 'boundAt'))];
const invitePacket = i => [F(isObj(i)), F(keysIn(i, INVITE_KEYS)), ...['id', 'codeHash', 'name', 'projectId', 'role', 'personId', 'createdAt', 'expiresAt', 'usedAt', 'usedByDevice', 'revokedAt'].map(k => J(at(i, k)))];
const reissuePacket = r => [F(isObj(r)), ...['requestId', 'contentHash', 'deviceId', 'kind', 'expiresAt'].map(k => J(at(r, k)))];
const spentPacket = s => [F(isObj(s)), J(at(s, 'requestId')), J(at(s, 'until'))];
const targetRows = (e, owner) => (isObj(e) && isObj(e.target) ? Object.entries(e.target).map(([k, v]) => [owner, F(TARGET_KEYS.includes(k)), J(v)]) : []);
const detailRows = (e, owner) => (isObj(e) && isObj(e.detail) ? Object.values(e.detail).map(v => [owner, J(v)]) : []);
const auditPacket = e => [F(isObj(e)), J(at(e, 'v')), J(at(e, 'source')), F(keysIn(e, AUDIT_KEYS)), J(at(e, 'id')), J(at(e, 'category')), J(at(e, 'action')),
  J(at(e, 'actor')), isObj(at(e, 'actor')) ? Object.keys(e.actor).length : 0, J(at(at(e, 'actor'), 'kind')), J(at(at(e, 'actor'), 'deviceId')),
  J(at(at(e, 'actor'), 'personId')), J(at(at(e, 'actor'), 'via')), J(at(e, 'target')), J(at(e, 'detail')), J(at(e, 'at'))];
const rowsOf = (list, packet) => (Array.isArray(list) ? [list.length, ...list.flatMap(packet)] : [0]);

const cases = [];
const emit = (name, fields, answer, kd = '') => cases.push({ name, packet: [name, ...fields.flat()].join(' '), answer, kd });
// a lone surrogate cannot come out of JSON text, and the packet carries UTF-8
const wellFormed = v => typeof v !== 'string' || v.isWellFormed();

function scalarCases() {
  const hx = s => 'T' + hexOf(s);
  const ok = f => { try { f(); return 1; } catch (err) { if (!(err instanceof lair.Invalid)) throw err; return 0; } };
  const timeOk = s => ok(() => lair.time(s, 'x'));
  for (const t of TIMES.filter(t => typeof t === 'string' && wellFormed(t))) emit('iso_time_ok', [hexs(t)], String(timeOk(t)));
  for (const t of UUIDS.filter(t => typeof t === 'string')) emit('uuid_ok', [hexs(t)], String(lair.UUID.test(t) ? 1 : 0));
  for (const t of HEXES.filter(t => typeof t === 'string')) emit('hex64_ok', [hexs(t)], String(lair.HEX64.test(t) ? 1 : 0));
  for (const t of IDTEXTS) emit('id_text_ok', [hexs(t)], String(lair.AUDIT_ID_TEXT.test(t) ? 1 : 0));
  for (const max of [0, 1, 2, 40, 64, 80, 200, 254, 255, 300, 2048]) {
    for (const t of ['', 'a', 'a'.repeat(max), 'a'.repeat(max + 1), '😀'.repeat(Math.floor(max / 2)), '😀'.repeat(Math.floor(max / 2) + 1),
      '가'.repeat(max), '가'.repeat(max + 1), 'é'.repeat(max), 'ab😀'.repeat(Math.floor(max / 3) + 1)]) {
      emit('text_ok', [max, hexs(t)], String(ok(() => lair.text(t, max, 'x'))));
    }
  }
  for (const category of [...Object.keys(lair.AUDIT_ACTIONS), 'Remote', '', 'unknown', 'remote ', 'oidc2']) {
    for (const action of ['enable', 'disable', 'view-outside-file', 'register', 'revoke', 'revoke-all', 'rename', 'permission', 'expire', 'create', 'use', 'set-role',
      'set-run', 'remove-project', 'remove', 'identity-bind', 'identity-clear', 'change', 'configure', 'update', 'oidc', 'failed', 'start', 'end', '', 'Enable']) {
      emit('action_ok', [hexs(category), hexs(action)], String(lair.AUDIT_ACTIONS[category]?.includes(action) ? 1 : 0));
    }
  }
}

// ---- value pools ----
const U = i => (i * 2654435761 >>> 0).toString(16).padStart(8, '0') + '-1234-5678-9abc-' + (i * 40503 >>> 0).toString(16).padStart(12, '0');
const H = i => (i * 2654435761 >>> 0).toString(16).padStart(8, '0').repeat(8);
const TIMES = ['2026-12-08T00:00:00Z', '2026-12-08T00:00:00.5Z', '2026-12-08T00:00:00.12Z', '2026-12-08T00:00:00.123Z', '2026-12-08T00:00:00.1234Z', '2026-12-08',
  '2026-12-08T00:00:00', '2026-12-08T00:00:00+09:00', '2026-13-08T00:00:00Z', '2026-00-08T00:00:00Z', '2026-12-00T00:00:00Z', '2026-12-32T00:00:00Z', '2026-02-30T00:00:00Z',
  '2026-02-31T00:00:00Z', '2025-02-29T00:00:00Z', '2024-02-29T00:00:00Z', '2026-12-08T24:00:00Z', '2026-12-08T24:00:01Z', '2026-12-08T25:00:00Z', '2026-12-08T00:60:00Z',
  '2026-12-08T00:00:60Z', '0000-01-01T00:00:00Z', '9999-12-31T23:59:59.999Z', '1970-01-01T00:00:00Z', '1969-12-31T23:59:59.999Z', '2026-12-08t00:00:00z', '2026-12-08T00:00:00z',
  '٢٠٢٦-12-08T00:00:00Z', ' 2026-12-08T00:00:00Z', '2026-12-08T00:00:00Z ', '2026-12-08T00:00:00Z\n', '2026-12-08T00:00:00.Z', '2026-12-08T00:00:00.1234567Z', '2026-1-8T00:00:00Z',
  '', 'x', '2026-12-08T00:00:00.000Z', '2026-12-08T00:00:00.00Z', '2026-12-08T00:00:00.0Z', '2026-12-08T23:59:59Z', 'abcdefghijklmnopqrstuvwxyz', '2026-12-08T00:00:00Z😀',
  '2026-12-08T00:00:00.é23Z', '2026-12-08T00:00:00Zé'];
const UUIDS = [U(1), U(2).toUpperCase(), U(3).replace(/^./, 'g'), U(4).slice(1), U(5) + '0', U(6).replace(/-/g, ''), U(7) + '\n', '', 'x', U(8).replace(/-/g, '_'),
  U(9).replace(/9/g, 'ſ'), U(10).replace(/a/g, 'K'), U(11).slice(0, 35) + 'é', U(12).replace('-', '–')];
const HEXES = [H(1), H(2).toUpperCase(), H(3).slice(1), H(4) + '0', H(5).replace(/^./, 'g'), '', H(6).slice(0, 63) + '\n', H(7).replace(/^./, 'é')];
const IDTEXTS = ['', 'a', 'A.b_c:d-e', 'x'.repeat(120), 'x'.repeat(121), 'a b', 'a\n', 'é', 'a/b', '-', ':', '.', '😀', 'a'.repeat(60) + '가' + 'b'.repeat(59), 'ab\u0000'];
const COMMON = [undefined, null, '', 'x', 0, 1, -1, 1.5, 2 ** 53, true, false, [], ['a'], [1], {}, { a: 1 }];

// ---- valid bases ----
const NOW = Date.parse('2026-12-08T00:00:00.000Z');
const iso = ms => new Date(ms).toISOString();
const t0 = iso(NOW);
const t1 = iso(NOW + 86400000);
const devBase = (i = 1, extra = {}) => ({ id: U(i), name: 'Phone ' + i, kind: 'phone', os: 'iOS 19', appVersion: '1.2.3', keyHash: H(i), permission: 'full', tunnel: null,
  via: 'code', identity: null, registeredAt: t0, revokedAt: null, ...extra });
const devVariants = () => [
  devBase(1), devBase(2, { tunnel: 'tailscale', admission: 'tailscale', webOrigin: 'https://a.example', webOriginId: 3, kind: 'desktop', via: 'password' }),
  devBase(3, { webCredential: { version: 1, mode: 'remembered', expiresAt: t1 } }),
  devBase(4, { permission: 'view-only', personId: U(100), via: 'recovery' }),
  devBase(5, { permission: 'view-only', personId: U(100), via: 'oidc', signIn: { issuer: 'https://idp.example', subject: 'sub-1' }, identity: 'node' }),
  devBase(6, { revokedAt: t0, identity: 'abc' }),
];
const accessBase = (i = 1, role = 'editor') => ({ projectId: 'proj-' + i, role, grantedAt: t0, ...(role === 'editor' && i % 2 ? { run: true } : {}) });
const personBase = (i = 100, extra = {}) => ({ id: U(i), name: 'Person ' + i, createdAt: t0, removedAt: null, generation: 0, access: [accessBase(1), accessBase(2, 'viewer')], ...extra });
const personVariants = () => [personBase(100), personBase(101, { access: [] }), personBase(102, { removedAt: t1, generation: 3 }),
  personBase(103, { identity: { issuer: 'https://idp.example', subject: 'sub-1', email: null, boundAt: t0 } }),
  personBase(104, { identity: { issuer: 'https://idp.example', subject: 'sub-2', email: 'a@b.example', boundAt: t0 } }),
  personBase(105, { access: [accessBase(1), accessBase(2, 'viewer'), accessBase(1)] }), personBase(106, { access: [accessBase(1), accessBase(2, 'viewer'), accessBase(3), accessBase(2, 'viewer')] })];
const inviteBase = (i = 200, extra = {}) => ({ id: U(i), codeHash: H(i), personId: null, name: 'Invite', projectId: 'proj-1', role: 'editor', createdAt: t0, expiresAt: t1,
  usedAt: null, usedByDevice: null, revokedAt: null, ...extra });
const inviteVariants = () => [inviteBase(200), inviteBase(201, { projectId: null, role: null, personId: U(100) }), inviteBase(202, { personId: U(100), name: '' }),
  inviteBase(203, { usedAt: t1, usedByDevice: U(1) }), inviteBase(204, { revokedAt: t1, role: 'viewer' })];
const reissueBase = (i = 300) => ({ requestId: U(i), contentHash: H(i), deviceId: U(1), kind: 'code', expiresAt: t1 });
const spentBase = (i = 400) => ({ requestId: U(i), until: t1 });
const auditBase = (i = 500, extra = {}) => ({ v: 1, id: 'evt-' + i, at: t0, source: 'door', category: 'device', action: 'register', actor: { kind: 'owner-window' }, ...extra });
const auditVariants = () => [auditBase(500), auditBase(501, { actor: { kind: 'owner-device', deviceId: U(1) }, target: { deviceId: U(1), projectId: 'p' }, detail: { n: 1, s: 'x', b: true, z: null, l: ['a'] } }),
  auditBase(502, { actor: { kind: 'participant', personId: U(100) } }), auditBase(503, { actor: { kind: 'participant', personId: U(100), deviceId: U(1) } }),
  auditBase(504, { actor: { kind: 'anonymous', via: 'web' }, category: 'signin', action: 'failed' }), auditBase(505, { actor: { kind: 'system' }, category: 'person', action: 'set-run', target: {}, detail: {} })];
const regBase = (version = 4) => ({ version, reissue: [reissueBase()], devices: [devBase(1), devBase(2)], spent: [spentBase()], auditOutbox: [auditBase(500), auditBase(501)],
  ...(version >= 3 ? { people: [personBase(100), personBase(101)], invites: [inviteBase(200)] } : {}) });

// ---- mutation ----
const clone = v => structuredClone(v);
function setPath(obj, path, value) {
  const out = clone(obj);
  let at = out;
  for (const key of path.slice(0, -1)) {
    if (!isObj(at[key]) && !Array.isArray(at[key])) return null;
    at = at[key];
  }
  const last = path[path.length - 1];
  if (value === undefined) { if (Array.isArray(at)) return null; delete at[last]; } else at[last] = value;
  return out;
}
const poolFor = kind => {
  switch (kind[0]) {
    case 'time': return [...COMMON, ...TIMES];
    case 'ntime': return [...COMMON, ...TIMES];
    case 'uuid': return [...COMMON, ...UUIDS];
    case 'hex': return [...COMMON, ...HEXES];
    case 'id': return [...COMMON, ...IDTEXTS];
    case 'text': { const max = kind[1]; return [...COMMON, 'a'.repeat(max), 'a'.repeat(max + 1), '😀'.repeat(Math.floor(max / 2)), '😀'.repeat(Math.floor(max / 2) + 1), ' ', ' ', ' ', '\u0085', '﻿', '᠎', '　x', '\t\n']; }
    case 'enum': return [...COMMON, ...kind[1], ...kind[1].map(s => s.toUpperCase()), 'x'];
    default: return COMMON;
  }
};
const DEV_FIELDS = [[['id'], ['uuid']], [['id'], ['text', 64]], [['name'], ['text', 80]], [['kind'], ['enum', ['phone', 'desktop']]], [['os'], ['text', 200]], [['appVersion'], ['text', 80]],
  [['keyHash'], ['hex']], [['permission'], ['enum', ['full', 'view-only']]], [['registeredAt'], ['time']], [['identity'], ['text', 20]], [['tunnel'], ['enum', ['tailscale', 'cloudflare']]],
  [['via'], ['enum', ['code', 'password', 'recovery', 'oidc']]], [['admission'], ['enum', ['tailscale']]], [['revokedAt'], ['time']], [['webOrigin'], ['text', 300]],
  [['webOriginId'], ['any']], [['personId'], ['uuid']], [['webCredential'], ['any']], [['webCredential', 'version'], ['any']], [['webCredential', 'mode'], ['enum', ['remembered', 'public']]],
  [['webCredential', 'expiresAt'], ['time']], [['signIn'], ['any']], [['signIn', 'issuer'], ['text', 2048]], [['signIn', 'subject'], ['text', 255]], [['signIn', 'extra'], ['any']]];
const PERSON_FIELDS = [[['id'], ['uuid']], [['name'], ['text', 40]], [['createdAt'], ['time']], [['removedAt'], ['time']], [['generation'], ['any']], [['access'], ['any']],
  [['identity'], ['any']], [['identity', 'issuer'], ['text', 2048]], [['identity', 'subject'], ['text', 255]], [['identity', 'email'], ['text', 254]], [['identity', 'boundAt'], ['time']],
  [['identity', 'extra'], ['any']], [['extra'], ['any']], [['access', 0], ['any']], [['access', 0, 'projectId'], ['text', 200]], [['access', 0, 'role'], ['enum', ['editor', 'viewer']]],
  [['access', 0, 'grantedAt'], ['time']], [['access', 0, 'run'], ['any']], [['access', 0, 'extra'], ['any']], [['access', 1, 'projectId'], ['text', 200]]];
const INVITE_FIELDS = [[['id'], ['uuid']], [['codeHash'], ['hex']], [['personId'], ['uuid']], [['name'], ['text', 40]], [['projectId'], ['text', 200]], [['role'], ['enum', ['editor', 'viewer']]],
  [['createdAt'], ['time']], [['expiresAt'], ['time']], [['usedAt'], ['time']], [['usedByDevice'], ['uuid']], [['revokedAt'], ['time']], [['extra'], ['any']]];
const REISSUE_FIELDS = [[['requestId'], ['uuid']], [['contentHash'], ['hex']], [['deviceId'], ['uuid']], [['kind'], ['enum', ['code']]], [['expiresAt'], ['time']], [['extra'], ['any']]];
const SPENT_FIELDS = [[['requestId'], ['uuid']], [['until'], ['time']], [['extra'], ['any']]];
const AUDIT_FIELDS = [[['v'], ['any']], [['id'], ['id']], [['at'], ['time']], [['source'], ['enum', ['door', 'app', 'backend']]], [['category'], ['enum', Object.keys(lair.AUDIT_ACTIONS)]],
  [['action'], ['enum', ['register', 'create', 'failed', 'change', 'enable']]], [['actor'], ['any']], [['actor', 'kind'], ['enum', ['owner-window', 'owner-device', 'system', 'participant', 'anonymous']]],
  [['actor', 'deviceId'], ['id']], [['actor', 'personId'], ['id']], [['actor', 'via'], ['enum', ['web', 'desktop']]], [['actor', 'extra'], ['any']], [['target'], ['any']],
  [['target', 'deviceId'], ['id']], [['target', 'projectId'], ['id']], [['target', 'other'], ['id']], [['detail'], ['any']], [['detail', 'n'], ['any']], [['detail', 'l'], ['any']], [['extra'], ['any']]];
// category names that are keys of Object.prototype make Lair throw a TypeError (AUDIT_ACTIONS['constructor'].includes); outside the judged range
const PROTO = ['constructor', 'toString', 'hasOwnProperty', 'valueOf', '__proto__', 'isPrototypeOf', 'toLocaleString', 'propertyIsEnumerable', '__defineGetter__', '__lookupGetter__'];
const keep = v => !(typeof v === 'string' && PROTO.includes(v)) && wellFormed(v);

function mutations(variants, fields) {
  const out = [];
  for (const base of variants()) for (const [path, kind] of fields) for (const v of poolFor(kind)) {
    if (!keep(v)) continue;
    const m = setPath(base, path, v);
    if (m) out.push(m);
  }
  return out;
}

// ---- rng ----
let state = seed >>> 0;
const pick = max => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return (state >>> 8) % max; };
const choose = xs => xs[pick(xs.length)];
function randomMutate(base, fields, hits) {
  let out = base;
  for (let k = 0; k < hits; k++) {
    const [path, kind] = choose(fields);
    const v = choose(poolFor(kind).filter(keep));
    out = setPath(out, path, v) ?? out;
  }
  return out;
}

const personCase = p => emit('check_person', [personPacket(p), rowsOf(p?.access, a => accessPacket(a, 0))], verdict(() => lair.personRecord(p)));
const deviceCase = d => {
  let out = null; const err = verdict(() => { out = lair.device(d); });
  const flags = err === '-' ? `${F('admission' in out)}${F('webOrigin' in out)}${F('webOriginId' in out)}` : '000';
  emit('check_device', [devPacket(d)], `${err};${flags}`);
};
const inviteCase = i => emit('check_invite', [invitePacket(i)], verdict(() => lair.inviteRecord(i)));
const reissueCase = r => emit('check_reissue', [reissuePacket(r)], verdict(() => lair.reissueRecord(r)));
const spentCase = s => emit('check_spent', [spentPacket(s)], verdict(() => lair.spentList([s])));
const auditCase = e => emit('check_audit_event', [auditPacket(e), targetCount(e), detailCount(e)], verdict(() => lair.auditEventOf(e)));
const targetCount = e => { const rows = targetRows(e, 0); return [rows.length, ...rows.flat()]; };
const detailCount = e => { const rows = detailRows(e, 0); return [rows.length, ...rows.flat()]; };
const runsCase = access => emit('access_runs', [rowsOf(access, a => accessPacket(a, 0))],
  access.map(a => (isObj(a) && a.run === true && a.role === 'editor' ? '1' : '0')).join(''));

function regPacket(raw) {
  const r = isObj(raw) ? raw : {};
  const outbox = r.auditOutbox === undefined ? 0 : Array.isArray(r.auditOutbox) ? 2 : 1;
  const flat = (list, owner) => (Array.isArray(list) ? list.flatMap((x, i) => owner(x, i)) : []);
  const accessAll = Array.isArray(r.people) ? r.people.flatMap((p, i) => accessRows(p, i)) : [];
  const tAll = Array.isArray(r.auditOutbox) ? r.auditOutbox.flatMap((e, i) => targetRows(e, i)) : [];
  const dAll = Array.isArray(r.auditOutbox) ? r.auditOutbox.flatMap((e, i) => detailRows(e, i)) : [];
  return [F(isObj(raw)), J(r.version), F(Array.isArray(r.reissue)), F(Array.isArray(r.devices)), outbox, F(Array.isArray(r.spent)), F(r.people !== undefined), F(r.invites !== undefined),
    F(Array.isArray(r.people)), F(Array.isArray(r.invites)), J(r.policyActive),
    rowsOf(r.devices, devPacket), rowsOf(r.auditOutbox, auditPacket), rowsOf(r.reissue, reissuePacket), rowsOf(r.spent, spentPacket), rowsOf(r.people, personPacket),
    rowsOf(r.invites, invitePacket), [accessAll.length, ...accessAll.flat()], [tAll.length, ...tAll.flat()], [dAll.length, ...dAll.flat()]].flat();
}
const regCase = raw => emit('check_registry', [regPacket(raw)], verdict(() => lair.validRegistry(raw)));

// ---- bulk registries for perf ----
function bigRegistry(devices, people, access, invites, reissue, spent, outbox) {
  const accessOf = i => Array.from({ length: access }, (_, k) => ({ projectId: `proj-${i}-${k}`, role: k % 2 ? 'viewer' : 'editor', grantedAt: t0, ...(k % 2 ? {} : { run: true }) }));
  return {
    version: 4,
    devices: Array.from({ length: devices }, (_, i) => devBase(1000 + i, i % 3 === 0 ? { permission: 'view-only', personId: U(5000 + (i % people)), via: 'code' } : { tunnel: 'tailscale', admission: 'tailscale', webOrigin: 'https://a.example', webOriginId: i + 1 })),
    people: Array.from({ length: people }, (_, i) => personBase(5000 + i, { access: accessOf(i), identity: { issuer: 'https://idp.example', subject: 'sub-' + i, email: null, boundAt: t0 } })),
    invites: Array.from({ length: invites }, (_, i) => inviteBase(9000 + i)),
    reissue: Array.from({ length: reissue }, (_, i) => reissueBase(20000 + i)),
    spent: Array.from({ length: spent }, (_, i) => spentBase(30000 + i)),
    auditOutbox: Array.from({ length: outbox }, (_, i) => auditBase(40000 + i, i % 2 ? { actor: { kind: 'owner-device', deviceId: U(1) }, target: { deviceId: U(1), projectId: 'p' }, detail: { n: 1, s: 'x', l: ['a'] } } : {})),
    policyActive: true,
  };
}

if (mode === 'perf') {
  const timeCase = t => emit('iso_time_ok', [hexs(t)], '1');
  timeCase('2026-12-08T00:00:00.12Z');
  emit('uuid_ok', [hexs(U(7))], '1');
  deviceCase(devBase(2, { tunnel: 'tailscale', admission: 'tailscale', webOrigin: 'https://a.example', webOriginId: 3, webCredential: { version: 1, mode: 'public', expiresAt: t1 } }));
  regCase(bigRegistry(200, 50, 5, 100, 50, 500, 200));
  regCase(bigRegistry(2000, 500, 5, 1000, 500, 5000, 2000));
} else {
  scalarCases();
  for (const d of mutations(devVariants, DEV_FIELDS)) deviceCase(d);
  for (const p of mutations(personVariants, PERSON_FIELDS)) personCase(p);
  for (const i of mutations(inviteVariants, INVITE_FIELDS)) inviteCase(i);
  for (const r of mutations(() => [reissueBase()], REISSUE_FIELDS)) reissueCase(r);
  for (const s of mutations(() => [spentBase()], SPENT_FIELDS)) spentCase(s);
  for (const e of mutations(auditVariants, AUDIT_FIELDS)) auditCase(e);
  for (const v of [null, undefined, 0, 'x', [], [1], true]) { deviceCase(v); personCase(v); inviteCase(v); reissueCase(v); spentCase(v); auditCase(v); }
  for (const access of [[], [{ role: 'editor', run: true }], [{ role: 'viewer', run: true }, { role: 'editor', run: false }, { role: 'editor' }, { role: 'editor', run: 1 }, null]]) runsCase(access);
  // registry level: valid bases, single mutations of every top-level shape, then the cross-record rules
  for (const v of [2, 3, 4]) regCase(regBase(v));
  for (const v of [2, 3, 4, 1, 5, '3', null, undefined, 3.5, [], {}]) regCase({ ...regBase(3), version: v });
  for (const raw of [null, undefined, 0, 'x', [], true]) regCase(raw);
  const withReg = (version, f) => { const r = clone(regBase(version)); f(r); return r; };
  for (const version of [2, 3, 4]) for (const key of ['reissue', 'devices', 'spent', 'auditOutbox', 'people', 'invites', 'policyActive']) {
    for (const v of [undefined, null, [], {}, 'x', 0, true, false, [1], 1]) regCase(withReg(version, r => { if (v === undefined) delete r[key]; else r[key] = v; }));
  }
  // cross-record rules
  regCase(withReg(4, r => { r.devices[1].id = r.devices[0].id; }));
  regCase(withReg(4, r => { r.auditOutbox[1].id = r.auditOutbox[0].id; }));
  regCase(withReg(4, r => { r.people[1].id = r.people[0].id; }));
  regCase(withReg(4, r => { r.invites.push(inviteBase(200)); }));
  regCase(withReg(4, r => { r.devices.push(devBase(9, { permission: 'view-only', personId: U(777) })); }));
  regCase(withReg(4, r => { r.devices.push(devBase(9, { permission: 'view-only', personId: U(777), revokedAt: t0 })); }));
  regCase(withReg(4, r => { r.devices.push(devBase(9, { permission: 'view-only', personId: U(100) })); }));
  regCase(withReg(2, r => { r.devices.push(devBase(9, { permission: 'view-only', personId: U(100) })); }));
  for (const key of ['people', 'invites', 'policyActive']) regCase(withReg(2, r => { r[key] = key === 'policyActive' ? true : []; }));
  regCase(withReg(3, r => { r.policyActive = true; }));
  regCase(withReg(3, r => { r.people[0].identity = { issuer: 'i', subject: 's', email: null, boundAt: t0 }; }));
  regCase(withReg(3, r => { r.devices[0] = devBase(5, { permission: 'view-only', personId: U(100), via: 'oidc', signIn: { issuer: 'i', subject: 's' } }); }));
  regCase(withReg(4, r => { r.policyActive = false; }));
  const bound = (r, i, issuer, subject, removedAt = null) => { r.people[i].identity = { issuer, subject, email: null, boundAt: t0 }; r.people[i].removedAt = removedAt; };
  regCase(withReg(4, r => { bound(r, 0, 'i', 's'); bound(r, 1, 'i', 's'); }));
  regCase(withReg(4, r => { bound(r, 0, 'i', 's'); bound(r, 1, 'i', 's', t1); }));
  regCase(withReg(4, r => { bound(r, 0, 'i', 's'); bound(r, 1, 'i', 's2'); }));
  regCase(withReg(4, r => { bound(r, 0, 'i\ns', ''); bound(r, 1, 'i', 's'); }));
  regCase(withReg(4, r => { bound(r, 0, 'i', '\ns'); bound(r, 1, 'i\n', 's'); }));
  // error order: two broken parts at once
  const sections = ['reissue', 'devices', 'auditOutbox', 'spent', 'people', 'invites'];
  const breakers = {
    reissue: r => { r.reissue[0].kind = 'x'; }, devices: r => { r.devices[0].name = ''; }, auditOutbox: r => { r.auditOutbox[0].source = 'x'; }, spent: r => { r.spent[0].until = 'x'; },
    people: r => { r.people[0].name = ' '; }, invites: r => { r.invites[0].codeHash = 'x'; },
  };
  for (const a of sections) for (const b of sections) regCase(withReg(4, r => { breakers[a](r); breakers[b](r); }));
  for (const a of sections) for (const key of ['version', 'policy']) regCase(withReg(4, r => { breakers[a](r); if (key === 'version') r.version = 2; else r.policyActive = 1; }));
  // random single / multi mutations of the records inside a valid registry
  const spots = [['devices', DEV_FIELDS, devVariants], ['people', PERSON_FIELDS, personVariants], ['invites', INVITE_FIELDS, inviteVariants],
    ['reissue', REISSUE_FIELDS, () => [reissueBase()]], ['spent', SPENT_FIELDS, () => [spentBase()]], ['auditOutbox', AUDIT_FIELDS, auditVariants]];
  for (let i = 0; i < count; i++) {
    const version = choose([2, 3, 4, 4]);
    const r = clone(regBase(version));
    for (let k = pick(3); k >= 0; k--) {
      const [key, fields, variants] = choose(spots);
      if (!Array.isArray(r[key])) continue;
      const base = choose(variants());
      const row = randomMutate(base, fields, pick(3));
      if (pick(3) === 0) r[key].splice(pick(r[key].length + 1), 0, row); else if (r[key].length) r[key][pick(r[key].length)] = row;
    }
    regCase(r);
    // single-record random cases
    deviceCase(randomMutate(choose(devVariants()), DEV_FIELDS, pick(4)));
    personCase(randomMutate(choose(personVariants()), PERSON_FIELDS, pick(4)));
    inviteCase(randomMutate(choose(inviteVariants()), INVITE_FIELDS, pick(4)));
    auditCase(randomMutate(choose(auditVariants()), AUDIT_FIELDS, pick(4)));
    reissueCase(randomMutate(reissueBase(), REISSUE_FIELDS, pick(3)));
    spentCase(randomMutate(spentBase(), SPENT_FIELDS, pick(3)));
  }
}
process.stdout.write(JSON.stringify(cases));
