// LMAP-AW output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<kd1>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (the source ranges at dc75b4738, asserted by line number and sha256: src/shared/
// engine-import.ts lines 7-14, src/backend/engine-import/plan.ts lines 6 and 16-27 (fit) and 160-164 (codexPlan),
// src/desktop/browser/tab-tidy.ts lines 10-34, plus one appended line exporting the private `fit` and LAST_TAB_LIMIT),
// kd1.ts (lair.ts with README KD-1: `trim()` and `\s` of ASCII white space only) and spec.ts (kd1.ts with KD-2: a cut
// that would end inside a surrogate pair leaves the whole pair out). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex (`-` for empty); `L` -> `items,text,lastTab`;
// `F` / `X` -> `N0,0` for undefined, else `S<more>|` and the items `,`-joined as `<hex>:<status code>` (`F`) or `<hex>`
// (`X`); `T` -> the chosen tab indices `,`-joined; `P` -> `<hex key>:<count>` `,`-joined.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('lair.ts'), await load('kd1.ts'), await load('spec.ts')];

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
// chunks `<hex>*<count>` joined by `,` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
const NAMES = ['pending', 'in_progress', 'completed'];
const codeOf = s => s === undefined ? -1 : NAMES.indexOf(s);
const fail = (why, c) => { throw new Error(why + ': ' + JSON.stringify(c).slice(0, 300)); };

// `fit` / `codexPlan` result; `at` is checked to pass through unchanged (the host keeps it, README)
function plan(r, at, c, withStatus) {
  if (r === undefined) return 'N0,0';
  if (at ? r.at !== at : 'at' in r) fail('at did not pass through', c);
  if ('more' in r && !(r.more > 0)) fail('more present but not positive', c);
  if (!withStatus && r.items.some(i => 'status' in i)) fail('codexPlan item has a status', c);
  return `S${r.more ?? 0}|` + r.items.map(i => withStatus ? `${hex(i.text)}:${codeOf(i.status)}` : hex(i.text)).join(',');
}

function one(m, c) {
  switch (c.p) {
    case 'L': return `${m.LAST_PLAN_LIMITS.items},${m.LAST_PLAN_LIMITS.text},${m.LAST_TAB_LIMIT}`;
    case 'F': {
      const entries = c.texts.map((t, k) => ({ text: textOf(t), ...(c.st[k] >= 0 ? { status: NAMES[c.st[k]] } : {}) }));
      return plan(m.fit(entries, c.at), c.at, c, true);
    }
    case 'X': return plan(m.codexPlan(textOf(c.text), c.at), c.at, c, false);
    case 'T': {
      const tabs = c.ids.map((id, k) => ({ id: unhex(id), projectKey: 'p' + (k % 3), humanGen: k, blocked: !!c.bl[k] }));
      const r = m.planTidy(tabs, c.has ? unhex(c.last) : null);
      for (const p of r) {
        const t = tabs[p.humanGen];
        if (p.id !== t.id || p.projectKey !== t.projectKey) fail('planTidy did not copy the tab', c);
      }
      return r.map(p => p.humanGen).join(',');
    }
    case 'P': return m.countByProject(c.keys.map(k => ({ projectKey: unhex(k) }))).map(e => `${hex(e.projectKey)}:${e.count}`).join(',');
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(mods.map(m => one(m, c)).join('\t') + '\n');
