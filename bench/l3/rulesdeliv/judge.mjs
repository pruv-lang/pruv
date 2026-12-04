// LMAP-DE output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds rules.ts: a judge prelude (see run.py PRELUDE: `createHash` from node:crypto, a recording
// `cache` whose get() pushes the key it is asked for, an `appInstructions` stub returning '') and then the exact source
// lines of Lair 0db0d8f2 src/backend/app-rules-delivery.ts (DELIVERY_GENERATION, rulesOf, appInstructionsInfo, the
// Binding / RecordedTurns types, lastRequestDelivered, narrationDelivered, appRulesPending), asserted line by line, so the
// fs / path / app-instructions imports are not loaded. The prelude exports the recorded `keys`; a trailing
// `export { lastRequestDelivered, rulesOf }` exposes the private fns. spec_rules.ts is the same text: no known difference needs a spec edit.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('rules.ts');
const spec = await load('spec_rules.ts');

// JSON has no undefined: null binding / sections fields are passed as absent
const u = v => (v === null ? undefined : v);
const hex = s => Buffer.from(s, 'utf8').toString('hex');

function run(m, c) {
  switch (c.p) {
    case 'L': return m.lastRequestDelivered(u(c.binding), c.turns) ? '1' : '0';
    case 'N': return m.narrationDelivered(c.delivery, u(c.binding), c.turns) ? '1' : '0';
    case 'P': {
      const r = m.appRulesPending(c.delivery, u(c.binding), c.turns, c.current);
      return r === undefined ? 'u' : r ? '1' : '0';
    }
    case 'K': case 'I': {
      // the keys rulesOf asks the cache for: K = rulesOf's key; I = appInstructionsInfo's omitted list, the base key
      // it looks up after its own (none when nothing is omitted) and whether `base` is set
      m.keys.length = 0;
      const sections = c.sections === null ? undefined : Object.fromEntries(Object.entries(c.sections).filter(([, v]) => v !== null));
      if (c.p === 'K') {
        m.rulesOf(c.language, c.appActions, sections);
        return m.keys.map(hex).join(',');
      }
      const info = m.appInstructionsInfo(c.language, c.appActions, sections);
      const omitted = (info.omitted ?? []).join('+') || '-';
      return `${omitted}|${m.keys.slice(1).map(hex).join(',') || '-'}|${'base' in info ? 'b' : 'n'}`;
    }
  }
  return null;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(ts, c)}\t${run(spec, c)}`).join('\n') + '\n');
