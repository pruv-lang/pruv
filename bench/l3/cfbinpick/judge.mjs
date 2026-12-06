import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
const file = 'src/desktop/remote-routes/cloudflared-bin.ts';
const ranges = [[18, 26], [39, 39], [87, 88], [106, 117], [123, 135]];
const original = fs.readFileSync(path.join(copy, file), 'utf8').split(/\r?\n/);
const excerpts = ranges.map(([start, end]) => original.slice(start - 1, end).join('\n'));
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
assert.equal(excerpt, ranges.map(([start, end], i) =>
    '// @source ' + file + ' ' + (start === end ? start : start + '-' + end) + '\n' + excerpts[i]
).join('\n\n') + '\n');

// The two handlers run against fake streams, and binary selection runs against fake file/version checks.
const source = stripTypeScriptTypes([
    excerpts[0], excerpts[1], excerpts[3], excerpts[4],
    'function tails(prev, chunk) {',
    "let stdout = prev, stderr = prev; const stream = { on(event, cb) { cb(chunk); } };",
    'const child = { stdout: stream, stderr: stream };',
    excerpts[2],
    'return [stdout, stderr]; }',
    '({ cloudflareDirOf, cloudflareHomeOf, appBinaryPath, systemCandidates, findCloudflared, tails, OUTPUT_CAP });',
].join('\n').replaceAll('export ', ''));

function oracle(platform) {
    const { join, delimiter } = platform === 'win32' ? path.win32 : path.posix;
    const process = { platform, env: {} };
    const appDir = platform === 'win32' ? 'D:\\app-data' : '/app-data';
    const positions = new Map();
    let flags;
    const context = vm.createContext({
        join, delimiter, process, CLOUDFLARED_MIN_VERSION: 'host-minimum',
        isRegularFile: candidate => Boolean(flags[positions.get(candidate)] & 1),
        readCloudflaredVersion: candidate => flags[positions.get(candidate)] & 2 ? 'eligible' : 'old',
        versionAtLeast: version => version === 'eligible',
    });
    const api = vm.runInContext(source, context);
    assert.equal(api.OUTPUT_CAP, 65536);
    const candidates = (text, pf, pf86, useFallback = false) => {
        process.env = { [useFallback ? 'Path' : 'PATH']: text, ProgramFiles: pf, 'ProgramFiles(x86)': pf86 };
        return Array.from(api.systemCandidates());
    };
    return {
        ...api, candidates,
        tail(prev, chunk) {
            const [stdout, stderr] = api.tails(prev, chunk);
            assert.equal(stdout, stderr);
            return stdout;
        },
        async pick(app, oks) {
            flags = [app ? 3 : 1, ...oks.map((ok, i) => ok ? 3 : i % 2 ? 1 : 2)];
            const dirs = oks.map((_, i) => join(appDir, 'sys-' + i));
            candidates(dirs.join(delimiter), '', '');
            const paths = [api.appBinaryPath(appDir), ...api.systemCandidates()];
            positions.clear();
            paths.forEach((candidate, i) => positions.set(candidate, i));
            const result = await api.findCloudflared({ dataDirectory: appDir, env: {} });
            return result === null ? -1 : positions.get(result.path);
        },
    };
}

const posix = oracle('linux');
const windows = oracle('win32');
const rows = [];
const values = [];
const counts = {};
const encode = s => 's' + Buffer.from(s).toString('hex');
const list = arr => 'v' + arr.map(encode).join(',');
function add(entry, args, expected) {
    rows.push([entry, ...args].join('\t'));
    values.push(typeof expected === 'string' ? encode(expected) : Array.isArray(expected) ? list(expected) : String(expected));
    counts[entry] = (counts[entry] ?? 0) + 1;
}

const pathEntries = {
    cloudflare_dir_of: 'cloudflareDirOf',
    cloudflare_home_of: 'cloudflareHomeOf',
    app_binary_path: 'appBinaryPath',
};
for (const [win, api, dirs] of [
    [0, posix, ['/', '/a', '/a/', 'relative', 'relative/', '/설치/폴더']],
    [1, windows, ['C:\\', 'C:\\a', 'C:\\a\\', 'relative', 'relative\\', 'D:\\설치\\폴더']],
]) {
    for (const dir of dirs) {
        for (const [entry, name] of Object.entries(pathEntries)) add(entry, [encode(dir), win], api[name](dir));
    }
}

let state = 0xfcb1029;
function random(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
for (let i = 0; i < 2048; i++) {
    const win = i % 2;
    const api = win ? windows : posix;
    const sep = win ? '\\' : '/';
    const delimiter = win ? ';' : ':';
    const dir = (win ? 'C:' : '') + sep + 'user-' + random(100) + sep + 'data' + (random(2) ? sep : '');
    for (const [entry, name] of Object.entries(pathEntries)) add(entry, [encode(dir), win], api[name](dir));

    const pool = win
        ? ['', '', 'C:\\bin', 'D:\\other', 'D:\\other\\', 'tools', 'C:\\bin\\', 'C:\\Program Files\\cloudflared']
        : ['', '', '/bin', '/bin/', '/opt/homebrew/bin', '/usr/local/bin/', '/usr/bin', '/설치/bin'];
    const text = Array.from({ length: random(24) }, () => pool[random(pool.length)]).join(delimiter);
    const pf = ['', 'C:\\Program Files', 'D:\\Programs\\'][random(3)];
    const pf86 = ['', pf, 'C:\\Program Files (x86)'][random(3)];
    add('system_candidates', [encode(text), win, encode(pf), encode(pf86)], api.candidates(text, pf, pf86, i % 3 === 0));
}
for (const [text, win, pf, pf86] of [
    ['', 0, '', ''],
    ['', 1, '', ''],
    ['', 1, 'C:\\pf', ''],
    ['', 1, 'C:\\pf', 'C:\\pf'],
    ['C:\\one;;D:\\two;', 1, 'C:\\pf', 'D:\\pf86'],
    [':/usr/bin:/usr/bin/::/opt/homebrew/bin:', 0, '', ''],
]) {
    add('system_candidates', [encode(text), win, encode(pf), encode(pf86)], (win ? windows : posix).candidates(text, pf, pf86));
}

for (const [p, c] of [[0, 0], [1, 0], [65535, 0], [65536, 0], [65536, 1], [32768, 32767],
    [32768, 32768], [32768, 32769], [0, 65535], [0, 65536], [0, 65537], [0, 1048576], [65536, 1048576]]) {
    const prev = 'a'.repeat(p);
    const chunk = ('0123456789'.repeat(Math.ceil(c / 10))).slice(0, c);
    add('tail_cap', [encode(prev), encode(chunk)], posix.tail(prev, chunk));
}
for (let i = 0; i < 128; i++) {
    const prev = 'a'.repeat(random(128));
    const chunk = 'b'.repeat(random(128));
    add('tail_cap', [encode(prev), encode(chunk)], posix.tail(prev, chunk));
}

for (let size = 0; size <= 12; size++) {
    for (let bits = 0; bits < 2 ** size; bits++) {
        const oks = Array.from({ length: size }, (_, i) => (bits >> i) & 1);
        for (const app of [0, 1]) {
            const api = bits % 2 ? windows : posix;
            add('pick_index', [app, ...oks], await api.pick(app, oks));
        }
    }
}

// Explicitly pin the port result as well as each difference with the source oracle.
for (const [dir, expected] of [
    ['/a/../b', '/a/../b/tools/cloudflared'],
    ['/a/./b', '/a/./b/tools/cloudflared'],
    ['/a//b', '/a//b/tools/cloudflared'],
]) {
    assert.notEqual(posix.appBinaryPath(dir), expected, 'KD-1 normalization');
    add('app_binary_path', [encode(dir), 0], expected);
}
const emptyDataDir = '';
assert.equal(emptyDataDir.length, 0, 'KD-1 empty data directory is outside the judged range');
assert.equal(posix.appBinaryPath(emptyDataDir), 'tools/cloudflared');
add('app_binary_path', [encode(emptyDataDir), 0], 'tools/cloudflared');

const mixed = 'C:\\Users/mixed';
const mixedExpected = 'C:\\Users/mixed\\tools\\cloudflared.exe';
assert.notEqual(windows.appBinaryPath(mixed), mixedExpected, 'KD-2 mixed separators');
add('app_binary_path', [encode(mixed), 1], mixedExpected);
const mixedCandidate = ['C:/bin\\cloudflared.exe'];
assert.notDeepEqual(windows.candidates('C:/bin', '', ''), mixedCandidate, 'KD-2 PATH join');
add('system_candidates', [encode('C:/bin'), 1, encode(''), encode('')], mixedCandidate);

for (const [prev, chunk, expected] of [
    ['', 'é' + 'x'.repeat(65535), 'x'.repeat(65535)],
    ['é', 'x'.repeat(65535), 'x'.repeat(65535)],
    ['', 'π'.repeat(65536), 'π'.repeat(32768)],
    ['', '🙂'.repeat(32768), '🙂'.repeat(16384)],
]) {
    assert.notEqual(posix.tail(prev, chunk), expected, 'KD-3 UTF-8 clipping');
    add('tail_cap', [encode(prev), encode(chunk)], expected);
}

assert.ok(rows.length >= 15000);
fs.writeFileSync(casesPath, rows.join('\n') + '\n');
process.stdout.write(JSON.stringify(counts) + '\n' + values.join('\n') + '\n');
