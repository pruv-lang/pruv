import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed = '1', random = '600'] = process.argv.slice(2);
// Lair 15d7f777, exact source lines.
const file = 'src/desktop/remote-ai-actions.ts';
const pinned = [
  [
    18,
    [
      "/** 이름(기기·호스트)의 글자 수 상한. remote-host 의 저장 정규화와 같다. */",
      "const NAME_CHARS = 80;",
      "/** 기기 목록 칸에서 길 수 있는 글(웹 기기의 os 는 브라우저 식별 글이다)의 상한 */",
      "const OS_CHARS = 80;",
      "const VERSION_CHARS = 40;",
      "",
      "/** 원격 상태·점검 결과의 주소·설명 글 상한과 줄 수 */",
      "const DETAIL_CHARS = 160;",
      "const CHECK_ROWS = 8;",
      ""
    ]
  ],
  [
    51,
    [
      "function listenFields(status: RemoteStatus): { listen?: 'ok' | 'failed'; listenFailed?: Array<'tailscale' | 'cloudflare'> } {",
      "  if (status.state !== 'on') return {};",
      "  const failed = (['tailscale', 'cloudflare'] as const).filter(tunnel => status.settings[tunnel].enabled && status.listening[tunnel] !== null);",
      "  return failed.length ? { listen: 'failed', listenFailed: failed } : { listen: 'ok' };",
      "}",
      "",
      "/** 전체 해제가 거둘 것의 수(해제 안 된 기기, 열린 초대). 확인 카드 미리보기와 실행이 같이 쓴다. */",
      "function revocable(status: RemoteStatus): { devices: number; invites: number } {",
      "  return { devices: status.devices.filter(device => !device.revokedAt).length, invites: (status.invites ?? []).filter(invite => invite.state === 'open').length };",
      "}",
      ""
    ]
  ],
  [
    80,
    [
      "function deviceIdOf(value: unknown): string {",
      "  if (typeof value !== 'string' || !value || value.length > 200) throw new WireError(wire('wireRemote.app.remoteDeviceIdInvalid'), 'deviceId 는 remote-devices 결과의 문자열이어야 합니다.');",
      "  return value;",
      "}",
      "",
      "/** 앞뒤 공백을 뺀 1~80자 이름. 길면 잘라 저장하지 않고 거절한다. */",
      "function nameOf(value: unknown, field: string): string {",
      "  const name = typeof value === 'string' ? value.trim() : '';",
      "  if (!name || name.length > NAME_CHARS) throw new WireError(wire('wireRemote.app.remoteNameInvalid', { field, max: NAME_CHARS }), `${field} 은 앞뒤 공백을 뺀 1~${NAME_CHARS}자여야 합니다.`);",
      "  return name;",
      "}"
    ]
  ],
  [
    99,
    [
      "function tailscaleServeFields(state: TailscaleServeState, approvalOpened: boolean, notOwnedOff: boolean) {",
      "  const needsHuman = notOwnedOff || approvalOpened || ['needs-approval', 'needs-login', 'needs-machine-auth', 'stopped', 'missing', 'denied', 'conflict'].includes(state.phase);",
      "  return { phase: state.phase, address: state.address, servePort: state.servePort ?? null, owned: state.owned ?? null, httpsAllowed: state.httpsAllowed ?? null, approvalOpened, needsHuman };",
      "}"
    ]
  ],
  [
    105,
    [
      "function liveDevice(status: RemoteStatus, deviceId: string): DeviceView {",
      "  const device = status.devices.find(item => item.deviceId === deviceId);",
      "  if (!device || device.revokedAt) throw new WireError(wire('wireRemote.app.remoteDeviceGone'), '그 기기는 등록돼 있지 않거나 이미 해제됐습니다. remote-devices 로 다시 확인하세요.');",
      "  return device;",
      "}",
      "",
      "/**",
      " * 변경 호출을 하고 결과 칸을 만든다. 호출이 예외로 끝났을 때 부르기 전엔 목표가 아니었고 지금은 목표 상태이면(저장 뒤 연결 정리 실패 등)",
      " * 오류로 돌리지 않고 {partial:true, 반영된 칸, unconfirmed:'connection-cleanup'} 로 알린다(사람 글을 싣지 않아 영어 계획 카드에도 판정 이름만 보인다). 부르기 전에 이미 목표였거나 반영되지 않았으면 예외를 그대로 던진다.",
      " * 예외 뒤에는 최신 상태를 한 번 받아 host.status 를 갱신해 본다(저장 뒤 자격 전달 확인이 실패하면 status 가 옛 스냅숏일 수 있다).",
      " */",
      "async function settle<T extends object>(host: RemoteAiHost, run: () => Promise<unknown>, reflected: () => boolean, fields: () => T): Promise<T | (T & { partial: true; unconfirmed: 'connection-cleanup' })> {",
      "  const before = reflected();",
      "  try { await run(); }",
      "  catch (error) {",
      "    if (before) throw error;",
      "    // 원격 문이 꺼져 있으면 status 도 오류다. 갱신하지 못해도 지금 값으로 판정한다.",
      "    try { await host.handle({ kind: 'host', request: { op: 'status' } }); } catch { /* 무시 */ }",
      "    if (!reflected()) throw error;",
      "    return { partial: true, ...fields(), unconfirmed: 'connection-cleanup' as const };",
      "  }",
      "  return fields();",
      "}"
    ]
  ]
];
const lines = readFileSync(join(copy, file), 'utf8').split(/\r?\n/);
for (const [start, expected] of pinned) {
    expected.forEach((line, i) => assert.equal(lines[start + i - 1], line, file + ':' + (start + i)));
}
const range = (start, end) => lines.slice(start - 1, end).join('\n');

const ts = [
    range(18, 26), range(51, 55), range(58, 60), range(80, 90),
    range(99, 102), range(105, 109), range(116, 127),
    'return { NAME_CHARS, OS_CHARS, VERSION_CHARS, DETAIL_CHARS, CHECK_ROWS,'
        + ' listenFields, revocable, deviceIdOf, nameOf, tailscaleServeFields, liveDevice, settle };',
].join('\n');
class WireError extends Error {}
const evaluate = (params, body) =>
    new Function('return ' + stripTypeScriptTypes(`(function (${params}) {\n${body}\n})`))();
const oracle = evaluate('WireError, wire', ts)(WireError, x => x);
const idLimit = Number(lines[80].match(/value\.length > (\d+)/)[1]);

const cases = [];
const flag = x => Number(x);
const hex = x => Buffer.from(x, 'utf8').toString('hex') || '-';
const list = x => x.join(',') || '-';
const add = (op, args, expected) => cases.push({
    input: [op, ...args].join(' '), expected: String(expected),
});
const code = fn => {
    try {
        fn();
        return 0;
    } catch (error) {
        if (!(error instanceof WireError)) throw error;
        return 1;
    }
};
function texts(value) {
    const isText = typeof value === 'string';
    const args = [flag(isText), hex(isText ? value : '')];
    add('device_id_code', args, code(() => oracle.deviceIdOf(value)));
    add('name_code', args, code(() => oracle.nameOf(value, 'name')));
    if (isText) {
        // nameOf computes trim before rejecting invalid lengths. Evaluate that exact initializer.
        add('name_trimmed', [hex(value)], hex(trim(value)));
    }
}
const trim = evaluate('value', range(87, 87) + '\nreturn name;');
function counts(revoked, open) {
    const result = oracle.revocable({
        devices: revoked.map(x => ({ revokedAt: x ? 'date' : null })),
        invites: open?.map(x => ({ state: x ? 'open' : 'closed' })),
    });
    add('live_devices', [list(revoked)], result.devices);
    add('open_invites', [list(open ?? [])], result.invites);
}
function human(phase, approval, off) {
    const result = oracle.tailscaleServeFields({ phase }, approval, off);
    add('needs_human', [hex(phase), flag(approval), flag(off)], flag(result.needsHuman));
}
async function settle(failed, before, after) {
    const failure = new Error('run failed');
    let reflected = before;
    const host = { handle: async () => { reflected = after; } };
    let result;
    try {
        const fields = await oracle.settle(host, async () => { if (failed) throw failure; },
            () => reflected, () => ({}));
        result = fields.partial ? 2 : 0;
    } catch (error) {
        assert.equal(error, failure);
        result = 1;
    }
    add('settle_code', [flag(failed), flag(before), flag(after)], result);
}

for (const [op, expected] of Object.entries({
    name_chars: oracle.NAME_CHARS, os_chars: oracle.OS_CHARS, version_chars: oracle.VERSION_CHARS,
    detail_chars: oracle.DETAIL_CHARS, check_rows: oracle.CHECK_ROWS, device_id_max: idLimit,
})) add(op, [], expected);

const bools = [false, true];
for (const door of bools) for (const tsEnabled of bools) for (const tsNull of bools) {
    for (const cfEnabled of bools) for (const cfNull of bools) {
        const result = oracle.listenFields({
            state: door ? 'on' : 'off',
            settings: { tailscale: { enabled: tsEnabled }, cloudflare: { enabled: cfEnabled } },
            listening: { tailscale: tsNull ? null : '', cloudflare: cfNull ? null : 'message' },
        });
        const expected = result.listen === undefined ? 0 : result.listen === 'ok' ? 1
            : 2 + flag(result.listenFailed.includes('tailscale')) + 2 * flag(result.listenFailed.includes('cloudflare'));
        add('listen_state', [door, tsEnabled, tsNull, cfEnabled, cfNull].map(flag), expected);
    }
}
for (const found of bools) for (const revoked of bools) {
    const devices = found ? [{ deviceId: 'id', revokedAt: revoked ? 'date' : null }] : [];
    add('device_live_code', [flag(found), flag(revoked)], code(() => oracle.liveDevice({ devices }, 'id')));
}
for (const failed of bools) for (const before of bools) for (const after of bools) await settle(failed, before, after);

const phases = ['needs-approval', 'needs-login', 'needs-machine-auth', 'stopped', 'missing', 'denied',
    'conflict', 'ready', 'Needs-login', 'needs-login ', '', '한글'];
for (const phase of phases) for (const approval of bools) for (const off of bools) human(phase, approval, off);
counts([], undefined);
counts([0, 0, 1], [1, 1, 0]);
counts(Array(4096).fill(0), Array(4096).fill(1));
counts([1], [0]);

for (const value of [null, 0, false, {}, [], '', ' ', '\0', 'a|b\nc', '한글😀']) texts(value);
for (const limit of [oracle.NAME_CHARS, idLimit]) {
    for (const delta of [-1, 0, 1]) {
        const units = limit + delta;
        for (const char of ['a', '한', 'é']) texts(char.repeat(units));
        const emoji = '😀'.repeat(Math.floor(units / 2)) + 'a'.repeat(units % 2);
        texts(emoji);
        texts(' \uFEFF' + emoji + '\u2029\u00a0');
    }
}
const spaces = [...'\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
for (const space of spaces) {
    texts(space);
    texts(space + '😀' + space);
    texts('a' + space + 'b');
}
for (const near of ['\u0085', '\u180e', '\u200b', '\u202e', '\u2060', '\ufffe']) texts(' ' + near + ' ');

let state = Number(BigInt(seed) & 0xffffffffn);
const next = n => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor((state / 0x100000000) * n);
};
const pick = values => values[next(values.length)];
const alphabet = [...spaces, 'a', '한', '😀', 'é', '\u200b', '\0'];
for (let i = 0; i < Number(random); i++) {
    const length = next(216);
    const body = next(2) ? pick(alphabet).repeat(length)
        : Array.from({ length }, () => pick(alphabet)).join('');
    texts(pick(spaces).repeat(next(6)) + body + pick(spaces).repeat(next(6)));
    counts(Array.from({ length: next(64) }, () => next(2)),
        Array.from({ length: next(64) }, () => next(2)));
    human(pick(phases), Boolean(next(2)), Boolean(next(2)));
}
console.error('Lair 15d7f777 source pins checked');
console.log(JSON.stringify(cases));
