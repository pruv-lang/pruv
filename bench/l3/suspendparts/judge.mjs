// LMAP-AS output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (the exact source lines at 6b68cbdf, asserted line by line: src/desktop/browser/
// tab-suspend.ts lines 6-51 and src/remote/reply-parts.ts lines 5-17, plus one appended line exporting the four
// tab-suspend constants) and spec.ts, which is lair.ts with the port's rule (README KD-1: `trim()` of ASCII white space
// only). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex; `C` -> the six constants `,`-joined; `E` -> `budget,afterMs,idleMs`;
// `P` -> suspend ids (tab indices) `,`-joined `|` recheckAt or `-`; `R` -> `N0` for null, else `S<count>|` and the parts
// joined by U+0001 (JSON.stringify escapes it, so it never appears raw in a part).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
// chunks `<hex>*<count>` joined by `,` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');

function one(m, c) {
  switch (c.p) {
    case 'C': return [m.DEFAULT_BUDGET, m.DEFAULT_AFTER_MS, m.DEFAULT_IDLE_MS, m.RETRY_MS, m.REPLY_PART_MIN, m.REPLY_PART_SIZE].join(',');
    case 'E': {
      const env = {};
      const keys = ['LAIR_BROWSER_LIVE_BUDGET', 'LAIR_BROWSER_SUSPEND_AFTER_MS', 'LAIR_BROWSER_IDLE_SUSPEND_MS'];
      c.env.forEach(([set, raw], k) => { if (set) env[keys[k]] = unhex(raw); });
      const r = m.suspendConfig(env);
      return `${r.budget},${r.afterMs},${r.idleMs}`;
    }
    case 'P': {
      const idle = c.lu.map((lastUsed, k) => ({ id: String(k), lastUsed, agent: !!c.ag[k], blocked: !!c.bl[k] }));
      const before = JSON.stringify(idle);
      const r = m.planSuspend(idle, { budget: c.budget, afterMs: c.after, idleMs: c.idle }, c.now);
      if (JSON.stringify(idle) !== before) throw new Error('argument list changed: ' + JSON.stringify(c));
      return `${r.suspend.join(',')}|${r.recheckAt === null ? '-' : r.recheckAt}`;
    }
    case 'R': {
      const r = m.replyParts(unhex(c.id), textOf(c.text));
      return r === null ? 'N0' : `S${r.length}|${r.join('\x01')}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(ts, c)}\t${one(spec, c)}\n`);
