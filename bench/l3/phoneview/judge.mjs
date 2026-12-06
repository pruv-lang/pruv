import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [oracleFile, seed, randomCount] = process.argv.slice(2);
const source = stripTypeScriptTypes(readFileSync(oracleFile, 'utf8'));
const oracle = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'));
const key = 'wireRequests.service.branchInOtherWorktree';
const hex = s => 'x' + Buffer.from(s).toString('hex');
const rows = [];

function path(input) {
    const projected = oracle.branchesOf({ branches: [{ name: 'branch', usedBy: input }] }).branches[0];
    // The standalone path decision also accepts the empty string. In the branch
    // projection the host omits usedBy when the input is empty.
    rows.push(['path', 'path ' + hex(input), hex(projected.usedBy ?? '')]);
}

function refusal(k, dir, message) {
    const error = { message, i18n: { key: k, args: { dir, branch: 'feat' } } };
    const projected = oracle.otherWorktreeHidden(error);
    rows.push(['refusal', ['refusal', hex(k), hex(dir)].join(' '),
        projected ? hex(projected.i18n.args.dir) : '-']);
}

for (const input of [
    '', '/', '\\', '/\\/', 'plain', '🙂한글', 'a/b', 'a\\b', 'a/b\\',
    '/a//나//', '\\a\\\\끝\\\\', 'C:\\a\\🙂', 'a/b/c', 'a\\b/c\\d/',
    'a/.', 'a/..', 'a/  ', 'a/\0', 'a/\n', 'a/🧪\\', 'a/\u0301',
    'x'.repeat(1048576), '/'.repeat(1048576), '한' + '\\'.repeat(1048573),
]) path(input);

for (const [k, dir, message] of [
    [key, '/tmp/leaf', '/tmp/leaf and /tmp/leaf'],
    [key, 'C:\\한글\\leaf\\', 'C:\\한글\\leaf\\'],
    [key, '/\\/', ''],
    [key, '', ''],
    [key, 'relative', 41],
    [key, 'a/leaf', 'path absent'],
    [key + 'X', 'dir', ''],
    ['X' + key, 'dir', ''],
    [key.toLowerCase(), 'dir', ''],
    ['', 'dir', ''],
    ['other', '', ''],
]) refusal(k, dir, message);

let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return Math.floor(state * n / 4294967296);
}

const chars = [...'abZ/\\\\한🙂é \0\n.'];
for (let i = 0; i < Number(randomCount); i++) {
    const input = Array.from({ length: pick(41) }, () => chars[pick(chars.length)]).join('');
    path(input);
    const keys = [key, key.slice(0, pick(key.length)), 'x' + key, '', input];
    refusal(keys[pick(keys.length)], input, 'message ' + input + input);
}

for (const row of rows) console.log(JSON.stringify(row));
