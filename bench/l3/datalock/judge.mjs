// LMAP-EV output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (a stub header for what the port does not take, then the exact lines of
// src/host/data-lock.ts at 5ee126a9, asserted piece by piece: 24, 26-39, 141-255, 269-345, 405-422, 510-551) and spec.ts
// (lair.ts with README KD-1 / KD-2 / KD-3). Node strips the types and runs the lines as written.
// The stub header stands in for the left-out lines (README "Host"): process.kill / readProcessStartId read the case's
// processes (by pid, or the current poll for probeTerminalHelper), readBootId moves the poll, lstatSync / readFileSync /
// statfsSync / realpath read the case's files.
// Encodings (harness.rs prints the same): a refusal is `kind:key` (key without `wireDoor.lock.`), ok / null otherwise;
//   H 1/0; P `presence.alive`; T `absent` or `presence.block` (1 running text, 2 unconfirmed text); B the carry mask
//   (1 nonce kept, 2 children, 4 terminalHelper, 8 lastCleanup, 16 backendProcess); Q `state|clears`; F `forgot|clears`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');
const META = '/data/.lair-host-lock.meta';

function refusal(m, e) {
  if (e instanceof m.DataLockError) return `${e.kind}:${(e.i18n?.key ?? '-').replace('wireDoor.lock.', '')}`;
  return `throw:${e?.message ?? e}`;
}

async function settle(m, f) {
  try {
    const r = await f();
    return r === null ? 'null' : 'ok';
  } catch (e) {
    return refusal(m, e);
  }
}

function lockOf(m, c) {
  return {
    backendProcess: () => (c.p === 'F' ? (c.present ? { id: c.current } : undefined)
      : c.entry ? { id: 'e1', pid: c.pid, startId: c.estart, bootId: c.eboot } : undefined),
    clearBackendProcess: id => { m.clearOne(); return c.p === 'F' ? id === c.current : true; },
  };
}

async function one(m, c) {
  switch (c.p) {
    case 'H':
      return m.HOST_ID.test(c.text) ? '1' : '0';
    case 'R': {
      const stats = { [c.real ?? '']: c.stat };
      if (c.real !== c.input) stats[c.input] = c.istat;
      m.setWorld({ real: c.real, stats, uidKnown: c.uidKnown, me: c.me, linux: c.linux, statfs: c.statfs });
      return settle(m, () => m.resolveDataDirectory(c.input));
    }
    case 'M':
      m.setWorld({ stats: { [META]: c.stat }, files: { [META]: c.read ? { err: c.read } : c.text }, uidKnown: c.uidKnown, me: c.me });
      return settle(m, () => m.readMetadata(META));
    case 'P':
      m.setWorld({ procs: { [c.pid]: c.proc } });
      return `${m.probeProcess(c.pid, c.start)}.${m.processAlive(c.pid, c.start) ? 1 : 0}`;
    case 'T': {
      m.setWorld({ polls: [{ boot: c.boot, ...c.proc }] });
      const entry = { pid: c.pid, startId: c.estart, bootId: c.ebook };
      const p = m.probeTerminalHelper(entry);
      if (p === 'absent') return p;
      return `${p}.${m.helperBlockMessage(entry, p).includes('아직 실행 중') ? 1 : 2}`;
    }
    case 'V':
      m.setWorld({ myPid: c.myPid, procs: c.procs });
      return settle(m, () => m.verifyPreviousOwner(c.meta));
    case 'N':
      m.setWorld({ myPid: c.myPid, procs: c.procs });
      return settle(m, () => m.assertNoRegisteredChildrenSurvive(c.meta));
    case 'B': {
      m.setWorld({ myPid: c.myPid, procs: c.procs });
      try {
        const r = m.buildMetadata(c.prev);
        return String((r.nonce === 'old-nonce') * 1 + ('children' in r) * 2 + ('terminalHelper' in r) * 4
          + ('lastCleanup' in r) * 8 + ('backendProcess' in r) * 16);
      } catch (e) {
        return refusal(m, e);
      }
    }
    case 'Q': {
      m.setWorld({ polls: c.polls });
      const r = await m.checkPreviousBackend(lockOf(m, c), c.wait, 0);
      return `${r.state}|${m.clears()}`;
    }
    case 'F': {
      m.setWorld({});
      const r = m.forgetPreviousBackend(lockOf(m, c), { id: c.entry });
      return `${r ? 1 : 0}|${m.clears()}`;
    }
  }
  throw new Error(`bad case ${c.p}`);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${await one(ts, structuredClone(c))}\t${await one(spec, structuredClone(c))}`);
process.stdout.write(out.join('\n') + '\n');
