// LMAP-DW / LMAP-ABQ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py writes activity.ts into <lair copy dir>: Lair dc75b4738 src/backend/delegation-activity.ts after its import
// lines, with the constant and list lines they name from src/shared/delegation-types.ts and src/shared/schedule-lists.ts
// in front (all taken by line number and checked by sha256, `export` dropped). Node strips the types and runs the lines
// as written. spec.ts is activity.ts with the six `slice` cuts replaced by headCut / tailCut, which drop the half of a
// surrogate pair a cut splits (KD-1, README.md "Intent / bug / accident"). Texts are compared as UTF-8 hex (a lone
// surrogate encodes as EF BF BD).
//
//   A case: attachActivity on `total` calls with `kept` details -> `n` nothing, `s` summary, `sd` summary + activity
//   C case: `<hex t.slice(0, units)>,<hex t.slice(-units)>`
//   F case: a tracker with isRunning -> true and notify a no-op; record(s, d, event) per event, markDropped(s, d) when
//           dropped, then take(d), progress(d) and attachActivity({}, take(d)) ->
//           `<details>|<summary>|<progress>|<attach>`
//           details: `hex(id):kind:state:hex(tool):hex(target)|-:exitCode|-:hex(outputTail)|-:1|-` joined by `,`
//           summary: total,read,search,list,command,web,edit,other,failed,unconfirmed,capped(0/1)
//           progress: `none` or `<tools>:<hex(last)>|-`; attach: `n` nothing, `s` summary, `sd` summary + activity
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('activity.ts'), await load('spec.ts')];
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const KINDS = ['read', 'search', 'list', 'command', 'web', 'edit', 'other'];
const STATES = ['started', 'ok', 'error', 'unknown'];

function run(m, c) {
  if (c.p === 'C') return `${hx(m.headCut(c.text, c.units))},${hx(m.tailCut(c.text, c.units))}`;
  if (c.p === 'A') {
    const item = {};
    m.attachActivity(item, { activity: Array.from({ length: c.kept }, () => ({})), summary: { total: c.total } });
    return item.activitySummary ? (item.activity ? 'sd' : 's') : 'n';
  }
  const tracker = m.createDelegationActivity({ isRunning: () => true, notify() {} });
  for (const e of c.events) tracker.record('s', 'd', e);
  if (c.dropped) tracker.markDropped('s', 'd');
  const taken = tracker.take('d');
  const details = taken.activity.map(a => [hx(a.id), KINDS.indexOf(a.kind), STATES.indexOf(a.state), hx(a.tool),
    a.target !== undefined ? hx(a.target) : '-', a.exitCode !== undefined ? String(a.exitCode) : '-',
    a.outputTail !== undefined ? hx(a.outputTail) : '-', a.outputTruncated ? '1' : '-'].join(':')).join(',');
  const s = taken.summary;
  const summary = [s.total, ...KINDS.map(k => s[k]), s.failed, s.unconfirmed, s.capped ? 1 : 0].join(',');
  const p = tracker.progress('d');
  const progress = p ? `${p.tools}:${p.last !== undefined ? hx(p.last) : '-'}` : 'none';
  const item = {};
  m.attachActivity(item, tracker.take('d'));
  const attach = item.activitySummary ? (item.activity ? 'sd' : 's') : 'n';
  tracker.drop('d');
  return `${details}|${summary}|${progress}|${attach}`;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => mods.map(m => run(m, c)).join('\t')).join('\n') + '\n');
