// LMAP-CB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout.
// run.py's lair copy holds lair.ts: the exact source lines at 653ace14 (src/shared/contracts.ts 472 and 475,
// src/logic/engines.ts 4-6, src/logic/session-mcp-servers.ts 6-37), asserted line by line, so no Electron / node import
// of those files is loaded. Node strips the types and runs the lines as written. No spec.ts: the port has no known
// difference (README).
// Encodings (harness.rs prints the same): `C` -> ENGINE_IDS `,`-joined `|` RETIRED_ENGINE_IDS `,`-joined; `E` ->
// `<engine code>,<isRetiredEngine 0|1>` (code: ENGINE_IDS position, a retired id 10 + its position); `U` / `S` ->
// `<count>|<server indices ,-joined>`; `L` -> 0|1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
// a value the case names: {k: 's', v: hex} a string, else undefined / null / a number / an object / true
const valueOf = x => x.k === 's' ? unhex(x.v) : x.k === 'u' ? undefined : x.k === 'n' ? null : x.k === 'i' ? 7
  : x.k === 'o' ? { id: 'codex' } : true;
const codeOf = r => {
  const k = m.ENGINE_IDS.indexOf(r);
  return k >= 0 ? k : 10 + m.RETIRED_ENGINE_IDS.indexOf(r);
};
// servers: one record per row; `engines` is the full McpEngineSet (10 flags in ENGINE_IDS order, agy included)
const serversOf = rows => rows.map(([id, enabled, flags, all, sp]) => ({
  id: unhex(id), label: 'S' + id, enabled: !!enabled,
  engines: Object.fromEntries(m.ENGINE_IDS.map((e, k) => [e, flags[k] === '1'])),
  scope: all ? { kind: 'all' } : { kind: 'project', projectId: unhex(sp) },
}));
const picked = (servers, r) => `${r.length}|${r.map(s => servers.indexOf(s)).join(',')}`;

function one(c) {
  switch (c.p) {
    case 'C': return `${m.ENGINE_IDS.join(',')}|${m.RETIRED_ENGINE_IDS.join(',')}`;
    case 'E': {
      const v = valueOf(c.value);
      return `${codeOf(m.engineIdOf(v))},${m.isRetiredEngine(v) ? 1 : 0}`;
    }
    case 'U': {
      const servers = serversOf(c.servers);
      return picked(servers, m.usableMcpServers(servers, m.ENGINE_IDS[c.engine], c.hasProject ? unhex(c.project) : undefined));
    }
    case 'S': {
      const servers = serversOf(c.servers);
      let session = null;
      if (c.session) {
        session = {};
        if (c.engine.k !== 'absent') session.engine = valueOf(c.engine);
        if (c.hasProject) session.projectId = unhex(c.project);
        if (c.temporary !== 'absent') session.temporary = c.temporary;
      }
      return picked(servers, m.sessionMcpServersOf(servers, session));
    }
    case 'L': {
      let session = null;
      if (c.session !== 'null') {
        session = {};
        if (c.session !== 'noturns') {
          session.turns = c.turns.map(t => t === null ? {} : { status: unhex(t) });
        }
      }
      return m.sessionMcpLocked(session, c.hasMode ? unhex(c.mode) : undefined) ? '1' : '0';
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);
