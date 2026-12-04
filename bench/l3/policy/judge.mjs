// LMAP-K output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case on stdout.
// The six functions are cut out of the Lair sources at 657ef63e as written (each `export function NAME` up to its
// closing `}` line, exactly one match) into one module that Node runs with the types stripped. The functions read no
// other value, so no import is needed. Cases are JSON objects in which a missing key stays missing (`undefined`) and
// `null` stays `null`. There is no known difference, so the spec column equals the TS column.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const PIECES = [
  ['src/backend/first-run-route.ts', 'firstRunRoute'],
  ['src/backend/schedules.ts', 'runsReached'],
  ['src/backend/recovery-turn.ts', 'recoveryAllowed'],
  ['src/backend/codex-home.ts', 'codexStoreBlocked'],
  ['src/backend/codex-home.ts', 'codexManagedStoreBlocked'],
  ['src/backend/budget-ref.ts', 'sameBudgetRef'],
];
let text = '';
for (const [file, name] of PIECES) {
  const src = readFileSync(join(lair, file), 'utf8');
  const head = `export function ${name}(`;
  const at = src.indexOf(head);
  if (at < 0 || src.indexOf(head, at + 1) >= 0) throw new Error(`${name}: expected exactly one definition`);
  const end = src.indexOf('\n}\n', at);
  if (end < 0) throw new Error(`${name}: no closing line`);
  text += src.slice(at, end + 3) + '\n';
}
const mod = join(lair, 'pieces.ts');
writeFileSync(mod, text);
const P = await import(pathToFileURL(mod).href);

// Build an object from [key, value] pairs, dropping the ones marked missing.
const MISSING = '__missing__';
const obj = pairs => Object.fromEntries(pairs.filter(([, v]) => v !== MISSING));

function judge(c) {
  if (c.p === 'F') {
    const r = P.firstRunRoute(obj([['step', c.step], ['route', c.route], ['trustedRoot', c.trustedRoot], ['firstRequest', c.firstRequest]]));
    return r === null ? '0' : r === 'local' ? '1' : r === 'remote' ? '2' : `bad:${r}`;
  }
  if (c.p === 'N') {
    const stop = c.stop === MISSING ? MISSING : obj([['maxRuns', c.stop.maxRuns]]);
    return String(P.runsReached(obj([['stop', stop], ['startedRuns', c.startedRuns]])));
  }
  if (c.p === 'R') {
    return String(P.recoveryAllowed(c.kind, { autoResume: c.autoResume, onLimit: c.onLimit, overloadFallback: c.overloadFallback, order: [] }));
  }
  if (c.p === 'C') {
    const s = c.store === MISSING ? undefined : c.store;
    return String((P.codexStoreBlocked(s) ? 10 : 0) + (P.codexManagedStoreBlocked(s) ? 1 : 0));
  }
  if (c.p === 'B') {
    const ref = x => (x === MISSING ? undefined : { sessionId: x[0], budgetId: x[1] });
    return String(P.sameBudgetRef(ref(c.a), ref(c.b)));
  }
  throw new Error(`bad case ${c.p}`);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => { const v = judge(c); return `${v}|${v}`; }).join('\n') + '\n');
