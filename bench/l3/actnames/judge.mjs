// LMAP-EB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts: a two-line prelude standing in for the file's two imports (`noteTitle` from
// ./store calls the judge's stub; nothing else of store.ts is loaded) and then the exact source lines at 38275d93,
// asserted line by line: src/shared/contracts.ts RETIRED_ENGINE_LABELS / ENGINE_LABELS and
// src/backend/app-action-names.ts lines 6-89 (the probes interface, the two caps, `text`, `actionTargetNames`).
// spec.ts is lair.ts with the port's rules (README KD-1 ASCII trim, KD-2 own keys of ENGINE_LABELS only).
// Node strips the types and runs the lines as written.
// Cases carry `name`, `args` (any JSON, plus `{"$undef":1}` for an undefined element) and the probe answers `ans`.
// Output (harness.rs prints the same): `<names as hex, comma-joined, _ none>|<probe log>`, the log `;`-joined calls:
// N:id noteTitle probe, T:body store noteTitle, S:id schedule, P:id project, W:id:rowIds workFolders, U:id undoFolders,
// E:id sessionTitle, M:id mcpServerLabel, Q:id paneSetName, K:pkg:side paneSetPackageNames, C:ids cardBoards,
// B:ids boardNames (ids hex, lists comma-joined, `_` none). A throw prints `THROW`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const list = v => v.length ? v.map(hex).join(',') : '_';
const own = (o, k) => Object.hasOwn(o, k) ? o[k] : undefined;
const revive = v => Array.isArray(v) ? v.map(revive)
  : v && typeof v === 'object' ? (v.$undef === 1 ? undefined : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, revive(x)])))
  : v;

function one(m, c) {
  const a = c.ans;
  const log = [];
  globalThis.__noteTitle = body => { log.push(`T:${hex(body)}`); return a.storeTitle; };
  const probes = {
    noteTitle: id => { log.push(`N:${hex(id)}`); return own(a.note, id); },
    boardNames: ids => { log.push(`B:${list(ids)}`); return new Map(Object.entries(a.boards)); },
    cardBoards: ids => { log.push(`C:${list(ids)}`); return [...a.cards]; },
    scheduleName: id => { log.push(`S:${hex(id)}`); return own(a.sched, id); },
    project: id => { log.push(`P:${hex(id)}`); return own(a.proj, id); },
    workFolders: (scan, rows) => { log.push(`W:${hex(scan)}:${list(rows)}`); return [...a.work]; },
    undoFolders: id => { log.push(`U:${hex(id)}`); return [...a.undo]; },
    sessionTitle: id => { log.push(`E:${hex(id)}`); return own(a.sess, id); },
    mcpServerLabel: id => { log.push(`M:${hex(id)}`); return own(a.mcp, id); },
    paneSetName: id => { log.push(`Q:${hex(id)}`); return own(a.pane, id); },
    paneSetPackageNames: (pkg, side) => { log.push(`K:${hex(pkg)}:${side}`); return [...a.pkg]; },
  };
  try {
    return `${list(m.actionTargetNames(c.name, revive(c.args), probes))}|${log.join(';')}`;
  } catch {
    return 'THROW';
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));
