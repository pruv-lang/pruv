// LMAP-DU output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout.
// run.py's lair copy holds lair.ts: a stub prelude (the imports engine-blocked.ts names: ENGINE_LABELS, withJosa, wire,
// WireError, wireLocal, AGENTS, engineInstallOnlyJob, installingError, detailNotSentError, which build texts or read module
// state and are not ported) then the exact source lines at 74dc1179 (src/shared/contracts.ts 472-473, src/logic/engines.ts
// 7-9, src/backend/engine-blocked.ts 9-13 and 23-39, src/backend/engine-active-count.ts 19-35), asserted line by line, so
// no Electron / node import of those files is loaded. Node strips the types and runs the lines as written. No spec.ts:
// the port has no known difference (README).
// Encodings (harness.rs prints the same):
//   L -> the login command, hex UTF-8 (`-` empty)
//   B -> the verdict code (0 installing, 1 detail, 2 missing, 3 login grok, 4 login in-app, 5 login terminal), and for 5
//        `:<command hex>`
//   R -> the count
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const hex = s => s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex');
const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const id = k => m.ENGINE_IDS[k];

// the reported loginCommand: undefined (no field), null, or a text
function info(c, extra) {
  const x = { available: false, state: 'ready', detail: 'd', minimumVersion: '0', ...extra };
  if (c.rep === 'NULL') x.loginCommand = null;
  else if (c.rep !== null) x.loginCommand = unhex(c.rep);
  return x;
}

function verdict(err) {
  if (err.verdict !== undefined) return String(err.verdict);
  if (!(err instanceof m.WireError)) {             // the plain Error of the missing branch (no detailI18n)
    if (!err.message.includes('찾지 못해')) throw new Error('unexpected plain error ' + err.message);
    return '2';
  }
  switch (err.w.key) {
    case 'wireEngine.blocked.missing': return '2';
    case 'wireEngine.blocked.loginGrok': return '3';
    case 'wireEngine.blocked.loginInApp': return '4';
    case 'wireEngine.blocked.loginTerminal': return `5:${hex(err.w.args.command)}`;
    default: throw new Error('unknown key ' + err.w.key);
  }
}

function runCount(c) {
  const sessions = new Map(c.sessions.map((s, k) => [`s${k}`, s]));
  const session = sid => {
    const s = sessions.get(sid);
    if (!s) return undefined;
    const turns = s.turns.map(([tid, e]) => e === 'noexec' ? { id: tid } : e === null ? { id: tid, execution: {} } : { id: tid, execution: { engine: id(e) } });
    const out = { turns, def: s.def };
    if (s.delegs !== null) {
      out.delegations = s.delegs.map(([did, e, attempts]) => {
        const d = { id: did };
        if (e !== null) d.engine = id(e);
        if (attempts !== null) d.write = { attempts: attempts.map(([status, ae]) => ({ status, engine: id(ae) })) };
        return d;
      });
    }
    return out;
  };
  return String(m.engineRunCount(id(c.e), {
    active: c.active.map(([sid, turnId]) => [sid, turnId === null ? {} : { turnId }]),
    session,
    engineOf: s => s.def === null ? undefined : id(s.def),
    delegations: c.druns.map(([did, sid]) => [did, { sessionId: sid }]),
  }));
}

function one(c) {
  switch (c.p) {
    case 'L': return hex(m.terminalLoginCommand(id(c.e), info(c, {})));
    case 'B': {
      m.CASE.inst = c.inst;
      const extra = { state: c.state };
      if (c.locate !== null) extra.locate = c.locate;
      if (c.i18n) extra.detailI18n = { key: 'k' };
      return verdict(m.engineBlockedError(id(c.e), info(c, extra), c.app));
    }
    case 'R': return runCount(c);
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);
