import assert from 'node:assert/strict';
import fs, { constants } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import path from 'node:path';
import vm from 'node:vm';

const [copy, caseFile] = process.argv.slice(2);
const relative = 'src/server/data-life.ts';
const lines = fs.readFileSync(path.join(copy, relative), 'utf8').replaceAll('\r\n', '\n').split('\n');
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8').replaceAll('\r\n', '\n');
const ranges = [[10, 12], [123, 148], [169, 198]];
const header = '// @source src/server/data-life.ts 10-12, 123-148, 169-198\n';
assert.equal(excerpt, header + ranges.map(([start, end]) =>
    lines.slice(start - 1, end).join('\n')).join('\n\n') + '\n');

let stat;
const source = ranges.map(([start, end]) => lines.slice(start - 1, end).join('\n')).join('\n\n');
const script = new vm.Script(stripTypeScriptTypes(source + '\n' +
    'Object.assign(globalThis, { maxSock: MAX_SOCK_PATH, maxLine: MAX_LINE, actions: Array.from(ALLOWED) });'));
function makeContext(platform) {
    const context = vm.createContext({
        Buffer, constants, process: { platform }, join: path.posix.join,
        lstatSync: () => stat,
        MANAGE_DIR: 'private', MANAGE_SOCK: 'manage.sock',
    });
    script.runInContext(context);
    return context;
}
const sandbox = makeContext('linux');
const darwin = makeContext('darwin');

const sizeError = '요청 크기가 128KiB를 넘어.';
const requestErrors = [
    '요청 JSON 형식이 올바르지 않아.',
    '허용되지 않은 관리 동작이야.',
    'server boot nonce가 맞지 않아.',
];
const directoryErrors = [
    '관리 폴더가 올바르지 않아.',
    '관리 폴더 권한이 0700이 아니야.',
    '관리 폴더 소유자가 현재 사용자와 달라.',
];
const socketErrors = [
    '관리 소켓 경로에 심볼릭 링크가 있어.',
    '관리 소켓 파일 종류가 맞지 않아.',
    '관리 소켓 권한이 0600이 아니야.',
    '관리 소켓 소유자가 현재 사용자와 달라.',
];

function verdict(operation, messages) {
    try {
        operation();
        return 0;
    } catch (error) {
        const index = messages.indexOf(error.message);
        assert.notEqual(index, -1, error.stack);
        return index + 1;
    }
}

function parse(fields) {
    return sandbox.parseRequest(JSON.stringify({ action: 'status', bootNonce: '', ...fields }), '');
}

function reasonResult(text, splitOnly) {
    const { reason } = parse({ reason: text });
    const high = unit => 0xd800 <= unit && unit <= 0xdbff;
    const low = unit => 0xdc00 <= unit && unit <= 0xdfff;
    const split = high(reason.charCodeAt(reason.length - 1));
    assert.equal(split, high(text.charCodeAt(199)) && low(text.charCodeAt(200)));
    if (split) {
        assert.equal(reason.length, 200);
        assert.equal(reason.charCodeAt(199), text.charCodeAt(199));
    }
    return splitOnly ? Number(split) : Buffer.byteLength(split ? reason.slice(0, -1) : reason);
}

function modeVerdict(entry, symlink, dir, mode, uid, matched) {
    sandbox.process.getuid = uid ? () => 42 : undefined;
    stat = { isSymbolicLink: () => symlink, isDirectory: () => dir, mode, uid: matched ? 42 : 43 };
    if (entry === 'manage_dir_code') {
        return verdict(() => sandbox.assertManageDirectory('/private'), directoryErrors);
    }
    return verdict(() => sandbox.assertSocketFile('/private/manage.sock'), socketErrors);
}

const handlers = {
    max_sock_path: mac => (mac ? darwin : sandbox).maxSock,
    max_line: () => sandbox.maxLine,
    request_line_ok: line => {
        const code = verdict(() => sandbox.parseRequest(line, ''), [sizeError, ...requestErrors]);
        return Number(code !== 1);
    },
    sock_path_ok: (dir, mac) => {
        const context = mac ? darwin : sandbox;
        const max = context.maxSock;
        const socket = path.posix.join(dir, 'private', 'manage.sock');
        return 1 - verdict(() => assert.equal(context.managePaths(dir).socket, socket),
            ['관리 소켓 경로가 너무 길어(' + Buffer.byteLength(socket) + ' > ' + max + ').']);
    },
    action_code: action => {
        const code = verdict(() => parse({ action }), requestErrors);
        if (code === 0) {
            const index = sandbox.actions.indexOf(action);
            assert.ok(index >= 0);
            return index + 1;
        }
        assert.equal(code, 2);
        return 0;
    },
    nonce_ok: (nonce, boot, missing) => {
        const payload = { action: 'status' };
        if (!missing) payload.bootNonce = nonce;
        const code = verdict(() => sandbox.parseRequest(JSON.stringify(payload), boot), requestErrors);
        assert.ok(code === 0 || code === 3);
        return Number(code === 0);
    },
    reason_cut_len: text => reasonResult(text, false),
    reason_cut_split: text => reasonResult(text, true),
    address_units: text => Math.min(text.length, 301),
    addresses_ok: addresses => Number(Object.hasOwn(parse({ addresses }), 'addresses')),
    manage_dir_code: (...args) => modeVerdict('manage_dir_code', ...args),
    socket_file_code: (symlink, ...args) => modeVerdict('socket_file_code', symlink, false, ...args),
    request_field_ok: (action, nonce, boot, missingAction, missingNonce) => {
        const payload = {};
        if (!missingAction) payload.action = action;
        if (!missingNonce) payload.bootNonce = nonce;
        return verdict(() => sandbox.parseRequest(JSON.stringify(payload), boot), requestErrors);
    },
    forget_code: forget => [undefined, 'terminal-helper', 'last-cleanup'].indexOf(parse({ forget }).forget),
};

const results = JSON.parse(fs.readFileSync(caseFile, 'utf8'))
    .map(([entry, ...args]) => {
        const result = handlers[entry](...args);
        assert.ok(Number.isInteger(result) && result >= 0, entry);
        return result;
    });
globalThis.process.stdout.write(results.join('\n') + '\n');
