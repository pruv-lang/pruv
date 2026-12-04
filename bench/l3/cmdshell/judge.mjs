// LMAP-EX output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case.
// run.py's lair copy `lair.ts` holds a stub (not Lair lines: a fake fork child, fake fs calls driven by globals, a
// `process` with a settable platform, a `console` that records, fake timers, i18n / claudeEnvironment / shellScripts /
// systemPowerShellPath stand-ins), then the exact Lair lines (asserted line by line against 5ee126a9, README "Pieces"):
// src/backend/shell-delegation-guard.ts l13-75 and src/backend/command-run.ts l11-218, then an export line for the
// guard's internal fns (not Lair lines). Node strips the types and runs the lines as written. Texts are `-` for '' else
// the hex of their UTF-8 bytes; `U` is undefined where a case allows it. Platforms: 0 darwin, 1 linux, 2 win32, 3 freebsd.
// S cases set shellGuardFolder() through `__setPrepared` (stub tail, not a Lair line).
// `S plat given real isfile zsh sh guard cmd` -> chooseShell: hex(shell),hex(label),hex(arg)* (real `T`: realpath throws;
//                                              isfile 2: stat throws; zsh / sh: whether existsSync says the file is there)
// `V n key*`                                  -> commandEnvironment over an env with those keys: 1 kept / 0 removed each
// `F path`                                    -> commandResultFile, hex
// `C sendfail ev*`                            -> runCommand driven by events (sendfail 0 none, 1 the run send throws,
//                                              2 a stop send throws; ev `T` fork throws (first only), `R` ready, `M` the
//                                              ready timer fires, `S` stop(), `X<r><s>` exit report (r 0 reaped:false,
//                                              1 true, 2 absent, 3 'no'; s 0 stopped absent, 1 true, 2 false), `E<u>` exit
//                                              with spawnError (u 0 absent, 1 true, 2 'true'), `ER` child error, `EX` child
//                                              exit): `event:phase:stopped:reaped` of the settled outcome (event from the
//                                              failure text, 6 = report; phase 0 not-started 1 reported 2 unconfirmed) or
//                                              `pending`
// `T win32`                                   -> scriptText, hex
// `N win32 name`                              -> guardFileName, hex
// `I kind match`                              -> isGuardFile on a file of kind (0 none, 1 file, 2 folder, 3 read throws)
//                                              whose content is (match 0) text + 'x', (1) text, (2) '', (3) text with
//                                              its last byte `\n` as `x`: -1 / 0 / 1
// `W kind match mode`                         -> writeIfChanged on file `f` (hex 66): ops (`w:66:mode`, `c:66:mode`, `l`),
//                                              `,` between, `-` none
// `P win32 rdfail mkfail n name* k (name kind match)*` -> prepareShellDelegationGuard ops (`r:<hex>`, `m`, `w:<hex>:mode`,
//                                              `c:<hex>:mode`, `l`) `/` whether shellGuardFolder() is set
// The spec column is the TS column: no KD row (README "Unit choice").
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const G = globalThis;

const PLATFORMS = ['darwin', 'linux', 'win32', 'freebsd'];
const text = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const opt = h => (h === 'U' ? undefined : text(h));
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const FAILURES = ['명령 감독 프로세스를 띄우지 못했어', '명령 감독 프로세스가 준비되지 않았어', '명령을 감독 프로세스에 보내지 못했어',
  '셸을 띄우지 못했어', '명령 감독 프로세스 오류', '명령 감독 프로세스가 결과를 알리지 않고 끝났어'];
const PHASES = { 'not-started': 0, reported: 1, unconfirmed: 2 };

// a fake fs over file names under one folder: name -> {kind, content}
function files(entries) {
  G.__fs = new Map(entries.map(([n, kind, content]) => [n, { kind, content }]));
}

function one(line) {
  const w = line.split(' ');
  G.__ops = [];
  G.__platform = 'darwin';
  if (w[0] === 'S') {
    const [, plat, given, real, isfile, zsh, sh, guard, cmd] = w;
    G.__real = real === 'T' ? undefined : text(real);
    G.__isfile = Number(isfile);
    G.__exists = { '/bin/zsh': zsh === '1', '/bin/sh': sh === '1' };
    m.__setPrepared(opt(guard));
    const env = {};
    if (given !== 'U') env.SHELL = text(given);
    const s = m.chooseShell(PLATFORMS[Number(plat)], env);
    return [s.shell, s.label, ...s.args(text(cmd))].map(hex).join(',');
  }
  if (w[0] === 'V') {
    const keys = w.slice(2).map(text);
    if (keys.length !== Number(w[1])) throw new Error('bad case');
    G.__env = Object.fromEntries(keys.map(k => [k, 'v']));
    const env = m.commandEnvironment();
    return keys.map(k => (Object.hasOwn(env, k) ? 1 : 0)).join('');
  }
  if (w[0] === 'F') return hex(m.commandResultFile(text(w[1])));
  if (w[0] === 'T') return hex(m.scriptText(w[1] === '1'));
  if (w[0] === 'N') return hex(m.guardFileName(text(w[2]), w[1] === '1'));
  const text0 = m.scriptText(false);
  const content = match => [text0 + 'x', text0, '', text0.slice(0, -1) + 'x'][Number(match)];
  if (w[0] === 'I') {
    files([['f', Number(w[1]), content(w[2])]]);
    const r = m.isGuardFile('/d/f', text0);
    return String(r === undefined ? -1 : r ? 1 : 0);
  }
  if (w[0] === 'W') {
    files([['f', Number(w[1]), content(w[2])]]);
    m.writeIfChanged('/d/f', text0, Number(w[3]));
    return G.__ops.join(',') || '-';
  }
  if (w[0] === 'P') {
    const win32 = w[1] === '1';
    G.__platform = win32 ? 'win32' : 'darwin';
    G.__rdfail = w[2] === '1';
    G.__mkfail = w[3] === '1';
    const n = Number(w[4]);
    G.__names = w.slice(5, 5 + n).map(text);
    const k = Number(w[5 + n]);
    const t = m.scriptText(win32);
    const ex = [];
    for (let i = 0; i < k; i++) {
      const [name, kind, match] = w.slice(6 + n + 3 * i, 9 + n + 3 * i);
      ex.push([text(name), Number(kind), [t + 'x', t, '', t.slice(0, -1) + 'x'][Number(match)]]);
    }
    if (w.length !== 6 + n + 3 * k) throw new Error('bad case');
    files(ex);
    G.__prepared = undefined;
    m.prepareShellDelegationGuard('/d');
    return `${G.__ops.join(',') || '-'}/${m.shellGuardFolder() === undefined ? 0 : 1}`;
  }
  if (w[0] === 'C') {
    G.__sendfail = Number(w[1]);
    G.__forkThrows = w[2] === 'T';
    G.__timers = [];
    G.__child = undefined;
    G.__env = {};
    let outcome;
    const run = m.runCommand({ command: 'echo hi', cwd: '/tmp', outputFile: '/tmp/o.txt' });
    run.done.then(o => { outcome = o; });
    const child = G.__child;
    const emit = (ev, arg) => child.emit(ev, arg);
    for (const ev of w.slice(2)) {
      if (ev === 'T') continue;
      if (ev === 'S') { run.stop(); continue; }
      if (!child) continue;
      if (ev === 'R') emit('message', { type: 'ready' });
      else if (ev === 'M') { const t = G.__timers[0]; if (t && !t.cleared) t.fn(); }
      else if (ev === 'ER') emit('error', new Error('boom'));
      else if (ev === 'EX') emit('exit');
      else if (ev[0] === 'X') {
        const msg = { type: 'exit', code: 0, signal: null, tail: '', truncated: false };
        if (ev[1] !== '2') msg.reaped = [false, true, , 'no'][Number(ev[1])];
        if (ev[2] !== '0') msg.stopped = ev[2] === '1';
        emit('message', msg);
      } else if (ev[0] === 'E') {
        const msg = { type: 'exit', spawnError: 'no shell' };
        if (ev[1] !== '0') msg.unconfirmed = ev[1] === '1' ? true : 'true';
        emit('message', msg);
      } else throw new Error('bad event ' + ev);
    }
    return { pending: () => outcome, line };
  }
  throw new Error('bad case ' + line);
}

function show(o) {
  if (o === undefined) return 'pending';
  const event = o.failure === undefined ? 6 : FAILURES.findIndex(f => o.failure.startsWith(f));
  return `${event}:${PHASES[o.phase]}:${o.stopped ? 1 : 0}:${o.reaped ? 1 : 0}`;
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
const out = [];
for (const line of cases) {
  let t = one(line);
  if (typeof t === 'object') {
    await Promise.resolve();
    await Promise.resolve();
    t = show(t.pending());
  }
  out.push(`${t}|${t}`);
}
process.stdout.write(out.join('\n') + '\n');
