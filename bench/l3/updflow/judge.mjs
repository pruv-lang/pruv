// Lair 813f560de src/server/update.ts. Evaluates the exact source lines (no tar, no files, no service) and prints judged cases as JSON.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '813f560de';
const file = 'src/server/update.ts';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 400);
const source = copy
  ? readFileSync(posix.join(copy, file), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${file}`], { encoding: 'utf8', maxBuffer: 1 << 28 });
const digest = createHash('sha256').update(source).digest('hex');
if (digest !== '4558c5ff64656d76f1433053c7843c042e7f8dd4fdb7fcf99ee0dad15619de0d') throw Error(`Expected ${file} at ${commit}`);
const lines = source.split('\n');
function block(first, last, starts) {
  const text = lines.slice(first - 1, last).join('\n');
  if (!text.trimStart().startsWith(starts)) throw Error(`Lair ${commit} cut changed at ${first}`);
  return text.replace(/^export /gm, '');
}
const folderPart = block(29, 29, 'const FOLDER_PART');
const listingLoop = block(316, 325, 'const specials');
const matchLine = block(332, 332, 'const match = names.length === 1');
const machineLine = block(340, 340, 'if (info.platform !== machine)');
const stageLines = block(343, 349, 'if (info.release !== Number(match[1])');
const healthLines = block(392, 398, 'const problems');
const pruneFn = block(411, 429, 'async function pruneVersions');
const rollbackFn = block(511, 544, 'async function rollback');
const waitLines = block(621, 622, 'const waitMinutes');
const applyLines = block(686, 692, 'if (to.storeVersion < current.storeVersion)');
const recoverFn = block(851, 917, 'async function cmdRecover');

const lair = eval(stripTypeScriptTypes(`
  const state = { names: [], kinds: new Map(), ps: [], psCode: 0, calls: [], journal: null, target: 'X', format: 1, hostState: null, systemd: false, via: false, started: false };
  const join = (...p) => posix.join(...p);
  ${folderPart}
  const DEFAULT_WAIT_MINUTES = 30;
  const SERVICE_UNIT_NAME = 'u';
  const SYSTEMCTL_SLOW_TIMEOUT_MS = 1;
  const run = async () => ({ code: state.psCode, stdout: state.ps.join('\\n'), stderr: '' });
  const readdirSync = () => [...state.names];
  const lstatOrNull = path => { const kind = state.kinds.get(path.split('/').pop()); return kind === undefined ? null : { isSymbolicLink: () => kind === 'link', isDirectory: () => kind === 'dir' }; };
  const rmSync = () => {};
  const log = () => {};
  const stopAndLock = async () => {};
  const readStoreFormat = () => { if (state.format === null) throw new Error('bad'); return state.format; };
  const releaseDataLock = () => {};
  const pointCurrent = () => {};
  const resetFailed = async () => {};
  const systemctl = async () => { state.started = true; return { code: 0, stderr: '' }; };
  const waitHealthy = async () => { state.calls.push('health'); return { ok: true }; };
  const systemdTarget = async () => state.systemd;
  const saveJournal = () => {};
  const stuck = async (r, message) => ({ tag: 'stuck', message });
  const settle = async (r, result) => { state.calls.push('settle:' + result); return { tag: 'settle', ok: true }; };
  const summary = (r, result) => { state.calls.push('stay'); return { ok: true }; };
  const refuseRoot = () => {};
  const readBuildInfo = () => ({});
  const describeInstall = () => ({ installDir: 'inst' });
  const requireDataDir = flags => flags.get('data-dir');
  const resolveDataDirectory = async path => ({ path });
  const takeInstallLock = () => () => {};
  const readJournal = () => state.journal;
  const supplementHistory = () => { state.calls.push('supp'); return false; };
  const readCurrentTarget = () => state.target;
  const hostState = async () => state.hostState;
  const abortRun = async () => { state.calls.push('abort'); return { ok: true }; };
  const cancelMaintenance = async () => { state.calls.push('unwind'); };
  const console = { log() {} };
  const isFailedRelease = () => state.failed ? { reason: 'r' } : undefined;
  ${pruneFn}
  ${rollbackFn.replace(/^async function rollback/, 'async function rollbackOrig')}
  ${recoverFn.replace(/^async function cmdRecover/, 'async function cmdRecoverOrig').replace(/rollback\(/g, 'rollbackStub(')}
  const rollbackStub = async (r, why) => { state.calls.push('rollback:' + why); return { ok: true }; };
  function listingFn(stdout) { const listing = { stdout }; ${listingLoop}
    return specials; }
  function rootFn(names) { ${matchLine}
    return match; }
  function machineFn(info, machine) { ${machineLine}
    return 'ok'; }
  function stageFn(info, match, expected) { ${stageLines}
    return 'ok'; }
  function healthFn(s, want) { ${healthLines}
    return problems; }
  function waitFn(waitFlag) { ${waitLines}
    return 'ok'; }
  function applyFn(to, current, force, history, fromFolder) { ${applyLines}
    return 'ok'; }
  ({ state, folderTest: build => FOLDER_PART.test(build), listingFn, rootFn, machineFn, stageFn, healthFn, waitFn, applyFn, pruneVersions, rollbackOrig, cmdRecoverOrig })
`));
const { state } = lair;

const hexOf = v => Buffer.from(v).toString('hex');
const txt = v => 'x' + hexOf(v);
const opt = v => v == null ? '-' : txt(v);
const cases = [];
function emit(name, fields, answer, kd = '') { cases.push({ name, packet: [name, ...fields].join(' '), answer, kd }); }

const KIND = { Unparsed: 'U', NotPlain: 'N', ModeBits: 'M', HardLink: 'H' };
function listCase(ls) {
  const out = lair.listingFn(ls.join('\n'));
  // rows: re-derive the line index and kind from the pushed messages, in order (blank lines are not pushed)
  const idx = [];
  ls.forEach((line, i) => { if (line.trim()) idx.push(i); });
  // map pushed messages back to lines: a pushed message ends with the (sliced) line text
  const rows = [];
  let at = 0;
  for (const message of out) {
    let found = -1;
    for (let k = at; k < ls.length; k++) {
      const line = ls[k];
      if (!line.trim()) continue;
      const tail120 = line.slice(0, 120), tail160 = line.slice(0, 160);
      if (message === `목록 줄을 해석하지 못했어: ${tail120}` || message.endsWith(`: ${tail160}`)) { found = k; break; }
    }
    if (found < 0) throw Error('cannot map listing row');
    at = found + 1;
    const kind = message.startsWith('목록 줄을') ? 'U' : message.startsWith('일반 파일') ? 'N' : message.startsWith('특수 권한') ? 'M' : 'H';
    rows.push(`${found}:${kind}`);
  }
  emit('list', [ls.length, ...ls.map(txt)], rows.join(','));
}
const PLAT = { 'linux-x64': 'L', 'linux-arm64': 'A', 'darwin-arm64': 'D' };
function rootCase(names) {
  const m = lair.rootFn(names);
  const digits = m ? m[1] : '';
  const kd = m && digits.length > 15 ? 'KD-TW1' : '';
  const answer = m && digits.length <= 15 ? `${Number(digits)}:${PLAT[m[2]]}` : '-';
  emit('root', [names.length, ...names.map(txt)], answer, kd);
}
function folderCase(build) { emit('folder', [txt(build)], lair.folderTest(build) ? '1' : '0'); }
function machineCase(platform, machine) {
  let answer = '1';
  try { lair.machineFn({ platform }, machine); } catch { answer = '0'; }
  emit('machine', [txt(platform), txt(machine)], answer);
}
const STAGE = { '꾸러미 폴더': 'N', 'build 이름(': 'B', '꾸러미 build(': 'A', '꾸러미 build.json': 'F' };
// info: {platform, release, build, version, store}; expect: {asset: build|null, feed: {release, version, store}|null}
function stageCase(info, rootRelease, rootPlat, expect) {
  let answer = '-';
  try {
    lair.stageFn({ platform: info.platform, release: info.release, build: info.build, version: info.version, storeVersion: info.store },
      [null, String(rootRelease), rootPlat],
      { ...(expect.asset == null ? {} : { asset: { build: expect.asset } }), ...(expect.feed ? { feed: { release: expect.feed.release, version: expect.feed.version, storeVersion: expect.feed.store } } : {}) });
  } catch (error) { answer = Object.entries(STAGE).find(([k]) => error.message.startsWith(k))[1]; }
  emit('stage', [txt(info.platform), info.release, txt(info.build), txt(info.version), info.store, rootRelease, txt(rootPlat),
    expect.asset == null ? 0 : 1, txt(expect.asset ?? ''), expect.feed ? 1 : 0, expect.feed?.release ?? 0, txt(expect.feed?.version ?? ''), expect.feed?.store ?? 0], answer);
}
// jval: ['A'] absent, ['N'] null, ['X', text], ['I', n], ['O'] non-integer, ['T'], ['F'], ['B'] object, ['R'] array
const jsOf = v => ({ A: undefined, N: null, X: v[1], I: v[1], O: 1.5, T: true, F: false, B: {}, R: [] })[v[0]];
const jtok = v => v[0] === 'X' ? 'X' + hexOf(v[1]) : v[0] === 'I' ? 'I' + v[1] : v[0];
function healthCase(running, boot, ready, build, release, remote, web, want) {
  const s = { running, backendReady: ready, webAssetsReady: web };
  for (const [k, v] of [['bootNonce', boot], ['build', build], ['release', release], ['remoteState', remote]]) if (v[0] !== 'A') s[k] = jsOf(v);
  const problems = lair.healthFn(s, { build: want.build, release: want.release, notBootNonce: want.notBoot, remoteOn: want.remoteOn });
  const has = text => problems.some(p => p.includes(text));
  const answer = [has('running'), has('bootNonce'), has('백엔드'), has('실행 중인 버전'), has('원격 문'), has('웹 자원')].map(b => b ? '1' : '0').join('');
  emit('health', [Number(running), jtok(boot), Number(ready), jtok(build), jtok(release), jtok(remote), Number(web), txt(want.build), want.release, opt(want.notBoot), Number(want.remoteOn)], answer);
}
async function pruneCase(installDir, rows, keep, ps) {
  state.names = rows.map(r => r.name);
  state.kinds = new Map(rows.map(r => [r.name, r.kind]));
  state.ps = ps; state.psCode = 0;
  const out = await lair.pruneVersions(installDir, new Set(keep));
  const picks = [];
  rows.forEach((r, i) => { if (out.kept.includes(r.name)) picks.push(`${i}:K`); else if (out.removed.includes(r.name)) picks.push(`${i}:R`); });
  emit('prune', [txt(posix.join(installDir, 'versions')), rows.length, ...rows.flatMap(r => [txt(r.name), r.kind === 'dir' ? 1 : 0]), keep.length, ...keep.map(txt), ps.length, ...ps.map(txt)], picks.join(','));
}
async function rollbackCase(format, fromStore, via) {
  state.format = format; state.systemd = via; state.started = false; state.calls.length = 0;
  const r = { journal: { service: 'systemd', from: { storeVersion: fromStore, folder: 'F', build: 'b', release: 1 }, remoteStateBefore: 'on' }, env: { dataDir: '/d', installDir: 'inst' } };
  const out = await lair.rollbackOrig(r, 'why');
  const answer = out.tag === 'stuck' && out.message.includes('데이터 형식이') ? 'T' : out.tag === 'settle' && state.started ? 'V' : out.tag === 'settle' ? 'S' : '?';
  emit('rollback', [format, fromStore, Number(via)], answer);
}
function waitCase(text) {
  const n = Number(text);
  let answer = '0';
  try { lair.waitFn(text); } catch { answer = '1'; }
  emit('wait', [Number.isNaN(n) ? 'nan' : n === Infinity ? 'inf' : n === -Infinity ? '-inf' : String(n)], answer);
}
function applyCase(toStore, curStore, toRelease, curRelease, force, failed, toFolder, fromFolder) {
  state.failed = failed;
  let answer = '-';
  try { lair.applyFn({ storeVersion: toStore, release: toRelease, build: 'b', folder: toFolder }, { storeVersion: curStore, release: curRelease }, force, {}, fromFolder); }
  catch (error) { answer = error.message.includes('저장 형식') ? 'S' : error.message.includes('크지 않아') ? 'N' : error.message.includes('전에 실패') ? 'F' : 'M'; }
  emit('apply', [toStore, curStore, toRelease, curRelease, Number(force), Number(failed), txt(toFolder), txt(fromFolder)], answer);
}
const PHASES = ['prepared', 'draining', 'backed-up', 'switched', 'restarting', 'healthy', 'rolled-back', 'stuck', 'aborted'];
const RECOVER = { nojournal: 'N', supp: 'S', mismatch: 'D', rollback_restore: 'R', stay: 'Y', abort: 'A', unknown: 'U', health: 'H', unwind: 'W', rollback_stopped: 'P', settle_switched: 'C' };
async function recoverCase(jr, sameDir, phase, switched, format, fromStore, hs, runMatches, systemd) {
  state.calls.length = 0;
  state.journal = jr === 0 ? null : { id: 'j', phase: PHASES[phase], dataDir: sameDir ? '/d' : '/other', settled: jr === 1, service: 'systemd', remoteStateBefore: 'on',
    to: { build: 'cb', release: 7, folder: 'T' }, from: { storeVersion: fromStore, folder: 'F', build: 'b', release: 1 } };
  state.target = switched ? 'T' : 'X';
  state.format = format; state.systemd = systemd;
  state.hostState = hs === 0 ? { kind: 'running', status: runMatches ? { build: 'cb', release: 7 } : { build: 'zz', release: 6 } } : hs === 1 ? { kind: 'stopped' } : { kind: 'unknown', error: 'e' };
  let answer;
  try {
    await lair.cmdRecoverOrig(new Map([['data-dir', '/d']]));
    const first = state.calls[0];
    answer = first === undefined ? 'nojournal' : first === 'supp' ? 'supp' : first === 'abort' ? 'abort' : first === 'stay' ? 'stay' : first === 'health' ? 'health' : first === 'unwind' ? 'unwind'
      : first.startsWith('rollback:') ? (first.includes('복원으로') ? 'rollback_restore' : 'rollback_stopped') : first === 'settle:switched' ? 'settle_switched' : first;
  } catch (error) { answer = error.message.includes('데이터 폴더') ? 'mismatch' : error.message.includes('서버 상태') ? 'unknown' : error.message; }
  emit('recover', [jr, Number(sameDir), phase, Number(switched), format == null ? '-' : format, fromStore, hs, Number(runMatches), Number(systemd)], RECOVER[answer] ?? answer);
}

let st = seed >>> 0;
const pick = max => { st = (Math.imul(st, 1664525) + 1013904223) >>> 0; return (st >>> 8) % max; };
const many = (f, max) => Array.from({ length: pick(max) }, f);
const atoms = ['a', 'b', '1', '2', ' ', '.', '-', '_', '+', '/', '가', '😀', ' ', '　', '﻿', ' ', '\r', 'x', 'v', 'l'];
const text = n => many(() => atoms[pick(atoms.length)], n).join('');
const pickOf = xs => xs[pick(xs.length)];

if (mode === 'perf') {
  const modeStr = (i) => ['-rw-r--r--', 'drwxr-xr-x', '-rwxr-xr-x'][i % 3];
  const plain = i => `${modeStr(i)} user/user ${100 + i} 2026-12-08 10:00 lair-server-7-linux-x64/lib/file${i}.js`;
  listCase(Array.from({ length: 2000 }, (_, i) => plain(i)));
  listCase(Array.from({ length: 20000 }, (_, i) => plain(i)));
  const names = Array.from({ length: 20 }, (_, i) => ({ name: `7-build${i}`, kind: 'dir' }));
  const ps = Array.from({ length: 500 }, (_, i) => `${1000 + i} /usr/bin/node /home/u/inst/versions/9-other${i % 50}/server/main.js --data-dir=/data/dir${i} --flag value value value value value value value value`.padEnd(200, ' '));
  await pruneCase('/home/u/inst', names, ['7-build0', '7-build1'], ps);
  healthCase(true, ['X', 'boot'], true, ['X', 'cb'], ['I', 7], ['X', 'on'], true, { build: 'cb', release: 7, notBoot: 'old', remoteOn: true });
  stageCase({ platform: 'linux-x64', release: 7, build: 'abc.1', version: '1.2.3', store: 5 }, 7, 'linux-x64', { asset: 'abc.1', feed: { release: 7, version: '1.2.3', store: 5 } });
  await recoverCase(2, true, 4, true, null, 5, 0, true, false);
  rootCase(['lair-server-7-linux-x64']);
} else {
  const LS = {
    plain: '-rw-r--r-- user/user 100 2026-12-08 10:00 lair-server-7-linux-x64/a.js',
    dir: 'drwxr-xr-x user/user 0 2026-12-08 10:00 lair-server-7-linux-x64/',
    link: 'lrwxrwxrwx user/user 0 2026-12-08 10:00 a -> b',
    hard: 'hrw-r--r-- user/user 0 2026-12-08 10:00 a link to b',
    setuid: '-rwsr-xr-x user/user 0 2026-12-08 10:00 a',
    sticky: 'drwxrwxrwt user/user 0 2026-12-08 10:00 a',
    hardlinkText: '-rw-r--r-- user/user 0 2026-12-08 10:00 a link to b',
    mac: '-rw-r--r--@ user 0 a', plus: '-rw-r--r--+ user 0 a', dot: '-rw-r--r--. user 0 a',
  };
  const variants = Object.values(LS);
  for (const a of variants) { listCase([a]); listCase(['', a, '  ', a]); listCase([' ', a]); }
  listCase([]); listCase(['']); listCase(['   ']); listCase(['﻿ ']);
  listCase(['-rw-r--r--', '-rw-r--r-- ', '-rw-r--r--\t', '-rw-r--r-- x', '-rw-r--r--　x', '-rw-r--r--\u0085x', '-rw-r--r--@x', '-rw-r--r--@ ', '-rw-r--r--@@ x', '-rw-r--r-- ',
    '-rw-r--r-', '-rw-r--r-- ', 'xrw-r--r-- a', '-rw-r--r-z a', '-Rw-r--r-- a', 'prw-r--r-- a', 'srw-r--r-- a', 'brw-r--r-- a', 'crw-r--r-- a', 'drw-r--r-- a', 'hrw-r--r-- a', 'lrw-r--r-- a',
    '-rwxrwxrwx a', '-rwSrwSrwT a', '-rw-r--r-T a', '-rw-r--r-t a', '-rwSr--r-- a', '-rw-r-sr-- a', 'drw-r--r-T a', '-rw-r--r-T+ a', '-rw-r--r-- a link to b', '-rw-r--r-- alink to b', '-rw-r--r-- a link to', '-rw-r--r-- a Link to b',
    '-rw-r--r-- 가 link to 나', '😀 -rw-r--r-- a']);
  for (const l of ['-rw-r--r-T a', '-rw-r--r-t a', '-rwSr--r-- a', '-rw-r-sr-- a', 'drw-r--r-T a', '-rw-r--r-T+ a', '-rw-r--r-x a', '-rwxr-xr-x a link to b']) listCase([l]);
  for (const n of [9, 10, 11, 12, 25]) listCase(Array.from({ length: n }, (_, i) => i % 3 === 1 ? LS.plain : i % 3 === 0 ? LS.setuid : 'junk' + i));
  listCase(Array.from({ length: 12 }, (_, i) => i % 2 ? '' : LS.link));
  for (const rel of ['0', '7', '007', '123456789012345', '1234567890123456', '12345678901234567890']) for (const plat of ['linux-x64', 'linux-arm64', 'darwin-arm64', 'darwin-x64', 'win32-x64', '']) rootCase([`lair-server-${rel}-${plat}`]);
  rootCase([]); rootCase(['a', 'b']); rootCase(['lair-server-7-linux-x64', 'lair-server-7-linux-x64']);
  for (const n of ['lair-server--linux-x64', 'lair-server-7-linux-x64\n', 'lair-server-7-linux-x64 ', ' lair-server-7-linux-x64', 'lair-server-7-linux-x6', 'lair-server-7-linux-x644', 'Lair-server-7-linux-x64',
    'lair-server-７-linux-x64', 'lair-server-7a-linux-x64', 'lair-server-7-', 'lair-server-7', 'lair-server-', 'lair-server', 'lair-server-7-linux-arm64x', 'lair-server-1-2-linux-x64', 'lair-server-7-darwin-arm64'])
    rootCase([n]);
  for (const b of ['', 'a', 'abc.1_2+3-4', 'a'.repeat(80), 'a'.repeat(81), 'a b', 'a/b', 'a\n', '\na', 'é', '가', 'a~', 'A-Z0-9', '.', '..', '+', '_', '-', 'a:b', 'a@b', 'a\u0000']) folderCase(b);
  for (const [p, m] of [['linux-x64', 'linux-x64'], ['linux-x64', 'darwin-arm64'], ['', ''], ['a', ''], ['가', '가'], ['a', 'A']]) machineCase(p, m);
  const base = { platform: 'linux-x64', release: 7, build: 'abc', version: '1.0', store: 5 };
  for (const rr of [7, 8]) for (const rp of ['linux-x64', 'linux-arm64']) for (const build of ['abc', 'a b', '']) for (const asset of [null, 'abc', 'zzz']) for (const feed of [null, { release: 7, version: '1.0', store: 5 }, { release: 8, version: '1.0', store: 5 }, { release: 7, version: '2.0', store: 5 }, { release: 7, version: '1.0', store: 6 }])
    stageCase({ ...base, build }, rr, rp, { asset, feed });
  const jv = [['A'], ['N'], ['X', ''], ['X', 'on'], ['X', 'off'], ['X', 'cb'], ['X', 'old'], ['I', 7], ['I', 6], ['I', 0], ['O'], ['T'], ['F'], ['B'], ['R']];
  for (const boot of jv) for (const build of jv) for (const release of jv) healthCase(true, boot, true, build, release, ['X', 'on'], true, { build: 'cb', release: 7, notBoot: 'old', remoteOn: true });
  for (const remote of jv) for (const remoteOn of [false, true]) healthCase(true, ['X', 'old'], true, ['X', 'cb'], ['I', 7], remote, true, { build: 'cb', release: 7, notBoot: remoteOn ? '' : null, remoteOn });
  for (const bits of Array.from({ length: 8 }, (_, i) => i)) healthCase(!!(bits & 1), ['X', 'old'], !!(bits & 2), ['X', 'cb'], ['I', 7], ['X', 'on'], !!(bits & 4), { build: 'cb', release: 7, notBoot: 'old', remoteOn: true });
  healthCase(true, ['X', ''], true, ['X', 'cb'], ['I', 7], ['X', 'on'], true, { build: 'cb', release: 7, notBoot: '', remoteOn: false });
  healthCase(true, ['X', 'old'], true, ['X', 'cb'], ['I', 7], ['X', 'on'], true, { build: 'cb', release: 7, notBoot: null, remoteOn: false });
  healthCase(true, ['X', '가'], true, ['X', '가'], ['I', -3], ['X', 'on'], true, { build: '가', release: -3, notBoot: '가', remoteOn: true });
  const dirRows = names => names.map(n => ({ name: n, kind: 'dir' }));
  await pruneCase('/i', [], [], []);
  await pruneCase('/i', dirRows(['a', 'b', 'c']), [], []);
  await pruneCase('/i', dirRows(['a', 'b', 'c']), ['b'], []);
  await pruneCase('/i', dirRows(['a', '.hidden', '.', 'c.']), ['.hidden'], []);
  await pruneCase('/i', dirRows(['a', 'b']), [], ['1 /i/versions/a/server', '2 other']);
  await pruneCase('/i', dirRows(['a', 'b']), [], ['1 /i/versions/a', '2 /i/versions/b/x']);
  await pruneCase('/i', dirRows(['a', 'b']), [], ['/versions/a/', '/versions/b']);
  await pruneCase('/i', dirRows(['a', 'b']), [], ['x/i/versions/ay', 'x /i/versions/b y', '/i/versions/bb/']);
  await pruneCase('/i', dirRows(['a']), [], ['/j/versions/a/x', '/i/versions/a']);
  await pruneCase('/i', dirRows(['가', '나']), [], ['/i/versions/가/x', '나']);
  await pruneCase('/i', [{ name: 'f', kind: 'file' }, { name: 'l', kind: 'link' }, { name: 'm', kind: 'missing' }, { name: 'd', kind: 'dir' }], ['l'], []);
  await pruneCase('/i', [{ name: 'f', kind: 'file' }, { name: 'l', kind: 'link' }, { name: 'm', kind: 'missing' }], ['f', 'm'], ['/i/versions/l/']);
  await pruneCase('/home/u/inst', dirRows(['7-a', '8-b']), ['7-a'], ['9 /home/u/inst/versions/8-b/lair', '']);
  await pruneCase('/i', dirRows(['a', 'a b', 'b']), [], ['/i/versions/a b/x']);
  for (const [f, s, v] of [[1, 1, false], [1, 1, true], [2, 1, false], [2, 1, true], [0, 1, false], [-1, 1, true], [1, 2, false], [5, 5, true], [6, 5, true], [4, 5, false]]) await rollbackCase(f, s, v);
  for (const t of ['30', '1', '1440', '1441', '0', '-1', '', ' ', 'abc', '1e400', '-1e400', '1e-7', '0.5', '1440.0000001', '1439.9999', ' 5 ', '0x10', '1,5', 'Infinity', 'NaN', '5e-324', '-0', '+7', '1_0', '24e1', '１２']) waitCase(t);
  for (const toStore of [4, 5, 6]) for (const rel of [[6, 7], [7, 7], [8, 7]]) for (const force of [false, true]) for (const failed of [false, true]) for (const [tf, ff] of [['a', 'b'], ['a', 'a'], ['', ''], ['가', '가']])
    applyCase(toStore, 5, rel[0] + 0, rel[1], force, failed, tf, ff);
  for (const jr of [0, 1, 2]) for (const same of [false, true]) for (let phase = 0; phase < 9; phase++) for (const sw of [false, true]) for (const hs of [0, 1, 2]) for (const rm of [false, true]) for (const sd of [false, true])
    await recoverCase(jr, same, phase, sw, 3, 5, hs, rm, sd);
  for (const fmt of [null, -1, 0, 1, 4, 5, 6]) for (const hs of [0]) for (const sw of [false, true]) await recoverCase(2, true, 7, sw, fmt, 5, hs, false, false);
  for (const fmt of [0, 1, 5]) for (const from of [0, 1, 5]) await recoverCase(2, true, 7, false, fmt, from, 2, true, true);
  const mk = n => text(n);
  for (let i = 0; i < count; i++) {
    const modes = ['-rw-r--r--', 'drwxr-xr-x', '-rwsr-xr-x', 'lrwxrwxrwx', '-rw-r--r--@', '-rw-r--r--+', 'hrw-r--r--', '-rwxrwxrwt', 'xrw-r--r--', '-rw-r--r-', 'prw-r--r--'];
    listCase(many(() => pick(6) === 0 ? mk(4) : `${pickOf(modes)}${pickOf([' ', ' ', ' ', '', '\t', '　'])}u/u ${pick(100)} ${pickOf(['', ' link to ', 'link to', mk(3)])}${mk(4)}`, pick(8) ? 6 : 30));
    rootCase(pick(8) === 0 ? many(() => mk(6), 3) : [`lair-server-${pickOf(['7', '0', '12', '123456789012345', '1234567890123456', '', 'x', mk(2)])}-${pickOf(['linux-x64', 'linux-arm64', 'darwin-arm64', 'win32', mk(3)])}${pickOf(['', '', '', mk(2), '\n'])}`]);
    folderCase(pickOf(['', 'a', mk(4), mk(90), 'abc.1+2_3-4', 'a'.repeat(pick(90))]));
    const info = { platform: pickOf(['linux-x64', 'linux-arm64', mk(3)]), release: pick(4), build: pickOf(['abc', 'ab c', '', mk(4)]), version: pickOf(['1', '2']), store: pick(4) };
    stageCase(info, pick(4), pickOf(['linux-x64', 'linux-arm64', mk(3)]), { asset: pickOf([null, 'abc', mk(3)]), feed: pick(2) ? null : { release: pick(4), version: pickOf(['1', '2']), store: pick(4) } });
    const j = () => pickOf([['A'], ['N'], ['X', pickOf(['', 'on', 'cb', 'old', mk(3)])], ['I', pick(9) - 1], ['O'], ['T'], ['F'], ['B'], ['R']]);
    healthCase(pick(3) > 0, j(), pick(3) > 0, j(), j(), j(), pick(3) > 0, { build: pickOf(['cb', '', mk(3)]), release: pick(9) - 1, notBoot: pickOf([null, '', 'old', mk(3)]), remoteOn: pick(2) === 0 });
    const uniq = new Set();
    const rows = many(() => { let n = pickOf([mk(5), mk(5), '.' + mk(3), 'v' + pick(30)]).replace(/\//g, '_'); if (!n || uniq.has(n)) n = 'u' + uniq.size + n; uniq.add(n); return { name: n, kind: pickOf(['dir', 'dir', 'dir', 'file', 'link', 'missing']) }; }, 10);
    const names = rows.map(r => r.name);
    const inst = pickOf(['/i', '/home/u/inst', '/가/나', '/a b']);
    const psLines = many(() => pick(3) === 0 ? mk(6) : `${pick(999)} ${pickOf(['/versions/', inst + '/versions/', '/x/'])}${names.length ? pickOf(names) : 'z'}${pickOf(['/', '', '/m', ' '])} ${mk(3)}`, 6).map(l => l.replace(/\n/g, ' '));
    await pruneCase(inst, rows, many(() => names.length && pick(2) ? pickOf(names) : mk(3), 3), psLines);
    await rollbackCase(pick(8) - 1, pick(6), pick(2) === 0);
    waitCase(pickOf(['30', mk(2), String(pick(3000) - 100), String(pick(100) / 7), '1e' + (pick(400) - 20), '']));
    applyCase(pick(4), pick(4), pick(4), pick(4), pick(2) === 0, pick(2) === 0, pickOf(['a', 'b', '', mk(2)]), pickOf(['a', 'b', '', mk(2)]));
    await recoverCase(pick(3), pick(2) === 0, pick(9), pick(2) === 0, pick(5) === 0 ? null : pick(8) - 1, pick(6), pick(3), pick(2) === 0, pick(2) === 0);
  }
}
process.stdout.write(JSON.stringify(cases));
