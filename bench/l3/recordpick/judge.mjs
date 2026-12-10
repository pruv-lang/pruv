// LMAP-DQ / LMAP-ZC output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec1>\t<spec>` line per
// case. run.py's lair copy holds record.ts: the Lair lines at dc75b4738, each range asserted by line number and sha256:
// src/shared/turn-diff.ts l31 / l33 (RECORD_VIEW_RECENT_RESULTS, RESULT_AREA_MODES) and
// src/backend/session-record-view.ts l16 (timeOf), l23-43 (pickDelegations), l51-69 (pickCompactions), l72-80
// (readRecordScope), l86-97 (pickRecords), plus one export line (the imports are not copied). Node strips the types and
// runs the lines as written. spec_1.ts is record.ts with KD-1 patched in, spec.ts with KD-1 and KD-2 (README.md
// "Intent / bug / accident"). Run with TZ=UTC (KD-1 texts without a zone are local time).
//
//   T case: timeOf(present ? text : undefined), `MIN` for -Infinity
//   A case: readRecordScope({ anchor: [a, b] }) defined -> 1, else 0
//   R case: pickRecords(session, shown turns, turns, id => pending has id, scope) ->
//           `<delegation indices>|<compaction indices>|<counts.delegations>,<counts.compactions>,<anchor 0/1>`
//           (indices by object identity in the session's arrays)
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('record.ts'), await load('spec_1.ts'), await load('spec.ts')];

function run(m, c) {
  if (c.p === 'T') {
    const v = m.timeOf(c.present ? c.text : undefined);
    return v === -Infinity ? 'MIN' : String(v);
  }
  if (c.p === 'A') return m.readRecordScope({ anchor: [c.a, c.b] }) ? '1' : '0';
  const pending = new Set(c.pending);
  const shown = c.shown.map(i => c.turns[i]);
  const r = m.pickRecords(c.session, shown, c.turns, id => pending.has(id), c.scope);
  const ds = c.session.delegations ?? [], cs = c.session.compactions ?? [];
  const anchor = r.counts.anchor;
  if (anchor && (anchor[0] !== c.scope.anchor[0] || anchor[1] !== c.scope.anchor[1])) return 'ANCHOR';
  return r.delegations.map(d => ds.indexOf(d)).join(',') + '|' + r.compactions.map(x => cs.indexOf(x)).join(',') + '|'
    + `${r.counts.delegations},${r.counts.compactions},${anchor ? 1 : 0}`;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => mods.map(m => run(m, c)).join('\t')).join('\n') + '\n');
