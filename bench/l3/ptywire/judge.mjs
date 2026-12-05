import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
const pinned = [
  "// 숨긴 PTY 말 검사·변환(docs/notes/mid-features-2-2026-10-17.md B-168). 부모 두 곳(데스크톱 주 프로세스·서버 호스트)이 같이 쓴다. 모양은 src/shared/terminal-protocol.ts.",
  "import { HIDDEN_PTY_ID, type HiddenPtyEventMessage, type HiddenPtyRequest, type TerminalHostCommand, type TerminalHostEvent } from '../shared/terminal-protocol';",
  "",
  "const HIDDEN_ENV_KEYS = 1024;",
  "const HIDDEN_WRITE_MAX = 64 * 1024;",
  "",
  "/** 백엔드가 보낸 말의 모양을 확인해 복사한다. 틀리면 null. 부모 두 곳(데스크톱·서버)이 같은 검사를 쓴다. */",
  "export function parseHiddenPtyRequest(value: unknown): HiddenPtyRequest | null {",
  "  const message = value as Partial<Record<string, unknown>> | null;",
  "  if (!message || message.kind !== 'hidden-pty' || typeof message.id !== 'string' || !HIDDEN_PTY_ID.test(message.id)) return null;",
  "  const id = message.id;",
  "  if (message.op === 'kill') return { kind: 'hidden-pty', op: 'kill', id };",
  "  if (message.op === 'write') return typeof message.d === 'string' && message.d.length <= HIDDEN_WRITE_MAX ? { kind: 'hidden-pty', op: 'write', id, d: message.d } : null;",
  "  if (message.op !== 'start') return null;",
  "  const { file, args, cwd, env, cols, rows } = message;",
  "  if (typeof file !== 'string' || !file || file.length > 4096 || typeof cwd !== 'string' || !cwd || cwd.length > 4096) return null;",
  "  if (!Array.isArray(args) || args.length > 64 || !args.every(item => typeof item === 'string' && item.length <= 4096)) return null;",
  "  if (!env || typeof env !== 'object' || Array.isArray(env)) return null;",
  "  const copy: Record<string, string> = {};",
  "  const entries = Object.entries(env as Record<string, unknown>);",
  "  if (entries.length > HIDDEN_ENV_KEYS) return null;",
  "  for (const [key, item] of entries) {",
  "    if (typeof item !== 'string') return null;",
  "    copy[key] = item;",
  "  }",
  "  if (!Number.isInteger(cols) || !Number.isInteger(rows) || (cols as number) < 2 || (cols as number) > 1000 || (rows as number) < 1 || (rows as number) > 500) return null;",
  "  return { kind: 'hidden-pty', op: 'start', id, file, args: [...(args as string[])], cwd, env: copy, cols: cols as number, rows: rows as number };",
  "}",
  "",
  "/** 확인한 요청을 보조 프로세스 명령으로 바꾼다. */",
  "export function hiddenPtyCommand(request: HiddenPtyRequest): TerminalHostCommand {",
  "  if (request.op === 'start') return { type: 'hidden-create', id: request.id, file: request.file, args: request.args, cwd: request.cwd, env: request.env, cols: request.cols, rows: request.rows };",
  "  return request.op === 'write' ? { type: 'hidden-write', id: request.id, d: request.d } : { type: 'hidden-kill', id: request.id };",
  "}",
  "",
  "/** 보조 프로세스 사건을 백엔드로 보낼 말로 바꾼다. 숨긴 PTY 사건이 아니면 null. */",
  "export function hiddenPtyEvent(event: TerminalHostEvent): HiddenPtyEventMessage | null {",
  "  if (event.type === 'hidden-data') return { kind: 'hidden-pty-event', id: event.id, event: 'data', d: event.d };",
  "  if (event.type === 'hidden-exit') return { kind: 'hidden-pty-event', id: event.id, event: 'exit', code: event.code, signal: event.signal, ...(event.reason ? { reason: event.reason } : {}) };",
  "  if (event.type === 'hidden-failed') return { kind: 'hidden-pty-event', id: event.id, event: 'failed', error: event.error };",
  "  return null;",
  "}"
];
const pinnedId = 'export const HIDDEN_PTY_ID = /^h-[a-z0-9-]{8,64}$/;';
const lines = path => readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
const wire = lines('src/logic/hidden-pty-wire.ts');
assert.equal(wire.length, pinned.length + 1);
for (const [i, line] of pinned.entries()) assert.equal(wire[i], line, `wire line ${i + 1}`);
assert.equal(wire.at(-1), '');
const idLine = lines('src/shared/terminal-protocol.ts')[101];
assert.equal(idLine, pinnedId, 'protocol line 102');

// Execute the asserted bodies with the asserted regex and no application imports.
const oracle = stripTypeScriptTypes([idLine, ...wire.slice(2)].join('\n'));
const { HIDDEN_PTY_ID, parseHiddenPtyRequest, hiddenPtyCommand, hiddenPtyEvent } =
    await import('data:text/javascript;base64,' + Buffer.from(oracle).toString('base64'));

const ops = ['unknown', 'kill', 'write', 'start'];
const events = ['other', 'hidden-data', 'hidden-exit', 'hidden-failed'];
const index = (choices, value) => Math.max(0, choices.indexOf(value));
const text = value => typeof value === 'string' ? value : '';
const hex = value => Buffer.from(text(value)).toString('hex') || '-';
const flag = value => Number(Boolean(value));
const isString = value => typeof value === 'string';
const integer = value => Number.isInteger(value) ? BigInt(value).toString() : '0';

function judge(message, commandOp = message?.op, eventType = 'hidden-exit', reason) {
    const { kind, id, op, d, file, cwd, args, env, cols, rows } = message ?? {};
    const request = parseHiddenPtyRequest(message);
    const command = hiddenPtyCommand({ op: commandOp });
    const event = hiddenPtyEvent({ type: eventType });
    const exit = hiddenPtyEvent({ type: 'hidden-exit', reason });
    const wanted = [
        flag(HIDDEN_PTY_ID.test(text(id))),
        index(ops, request?.op),
        ['hidden-create', 'hidden-write', 'hidden-kill'].indexOf(command.type) + 1,
        index([undefined, 'data', 'exit', 'failed'], event?.event),
        flag(Object.hasOwn(exit, 'reason')),
    ];
    const array = Array.isArray(args);
    const object = env !== null && typeof env === 'object' && !Array.isArray(env);
    const entries = object ? Object.values(env) : [];
    const fields = [
        flag(kind === 'hidden-pty'), flag(isString(id)), hex(id), index(ops, op),
        flag(isString(d)), hex(d), flag(isString(file)), hex(file), flag(isString(cwd)), hex(cwd),
        flag(array), array && args.length ? args.map(hex).join(',') : '~',
        flag(array && args.every(isString)), flag(object), entries.length, flag(entries.every(isString)),
        flag(Number.isInteger(cols)), integer(cols), flag(Number.isInteger(rows)), integer(rows),
        index(ops, commandOp), index(events, eventType), flag(reason !== undefined), hex(reason),
    ];
    console.log(wanted.join(',') + '\t' + fields.join(' '));
}

const start = { kind: 'hidden-pty', id: 'h-a0b1c2-d', op: 'start', file: 'sh',
    cwd: '/', args: [], env: {}, cols: 80, rows: 24 };
const add = changes => judge({ ...start, ...changes });
for (const m of [null, false, 0, 'hidden-pty', {}, start]) judge(m);
for (const op of [...ops, null, 2]) {
    for (const event of events) {
        for (const reason of [undefined, '', ' ', '🚀']) judge({ ...start, op, d: '' }, op, event, reason);
    }
}
for (const id of [null, 123, '', 'h', 'h-', 'h-abcdefg', 'h-abcdefgh', 'h-' + 'z'.repeat(64),
    'h-' + 'z'.repeat(65), 'H-abcdefgh', 'h_abcdefgh', 'h-Abcdefgh', 'h-abcdefg_', 'h-abcdefgé',
    'h-abcdefg🚀', 'h-abcdefgh\n', 'h-abcdefgh\r', 'h-abcdefgh\u2028', 'h---------']) add({ id });
for (const [key, values] of Object.entries({
    kind: ['', null, 'pty'], d: [null, false, {}, 0], file: ['', null, 1], cwd: ['', null, 1],
    args: [null, {}, 'x', [''], ['ok', 1], Array(64).fill(''), Array(65).fill('')],
    env: [null, [], '', 1, { X: '' }, { X: false }],
    cols: [null, '80', NaN, Infinity, 1, 2, 1000, 1001, 2.5, 2 ** 60],
    rows: [null, '24', NaN, Infinity, 0, 1, 500, 501, 1.5, -(2 ** 60)],
})) {
    for (const value of values) add({ [key]: value, ...(key === 'd' ? { op: 'write' } : {}) });
}
for (const n of [1023, 1024, 1025]) {
    const env = Object.fromEntries(Array.from({ length: n }, (_, i) => ['key' + i, '']));
    add({ env });
    add({ env: { ...env, ['key' + (n - 1)]: 0 } });
}
for (const unit of ['a', 'é', '한', '🚀', '\ud800']) {
    for (const delta of [-1, 0, 1]) {
        const boundary = cap => unit.repeat(Math.floor((cap + delta) / unit.length))
            + 'x'.repeat((cap + delta) % unit.length);
        add({ op: 'write', d: boundary(65536) });
        for (const key of ['file', 'cwd', 'args']) {
            const value = boundary(4096);
            add({ [key]: key === 'args' ? ['ok', value] : value });
        }
    }
}
add({ args: Array(64).fill('a'.repeat(4096)) });
add({ args: [...Array(63).fill('a'.repeat(4096)), 'a'.repeat(4097)] });

let state = Number(BigInt(seed) & 0xffffffffn);
function pick(values) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return values[(state >>> 8) % values.length];
}

for (let i = 0; i < Number(count); i++) {
    const message = { ...start, op: pick(['start', 'start', 'write', 'kill', 'other']), d: 'payload' };
    const variations = {
        kind: ['hidden-pty', 'bad'], id: ['h-qwerty-0', 'h-qwerty-🚀', null],
        d: ['', 'é🚀', false], file: ['', 'sh', '🚀', 0], cwd: ['', '/', '한', {}],
        args: [[], ['-c', 'ル🚀'], [null], { 0: 'x' }],
        env: [{ A: 'b' }, { A: 0 }, []], cols: [1, 2, 1000, 1001, 7.5], rows: [0, 1, 500, 501, 0.5],
    };
    for (let j = pick([0, 1, 1, 2, 3]); j > 0; j--) {
        const key = pick(Object.keys(variations));
        message[key] = pick(variations[key]);
    }
    judge(message, pick(ops), pick(events), pick([undefined, '', 'reason', '🚀']));
}
