// LMAP-ACS output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout, in the
// harness format. run.py's lair copy holds budget.ts: the judged line ranges of Lair dc75b4738, cut by number and
// asserted by sha256 (BUDGET_COUNTERS, BUDGET_COUNT_KEYS, DEFAULT_BUDGET, engineText and the budget text fns of
// backend/request-budget.ts). Node strips the types and runs the lines as written.
// There is no spec copy: no known difference needs one (README). Text results are hex, as the harness prints them.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'budget.ts')).href);

const hx = s => Buffer.from(s, 'utf8').toString('hex');
const LANG = ['ko', 'en'];  // InstructionLanguage
// the RequestBudget fields the pieces read: unlimited, used.activeMs, used.<count>, limits.timeMinutes, limits.<count>
function budget(c) {
  const used = { activeMs: c.ms };
  m.BUDGET_COUNT_KEYS.forEach((k, i) => { used[k] = c.u[i]; });
  const limits = { timeMinutes: c.l[0] };
  m.BUDGET_COUNT_KEYS.forEach((k, i) => { limits[k] = c.l[i + 1]; });
  return { unlimited: c.unl === 1, used, limits };
}

function one(c) {
  switch (c.p) {
    case 'R': {
      const reason = m.BUDGET_COUNTERS[c.r];
      const b = budget(c);
      const lang = LANG[c.lang];
      const w = m.refusalWire(reason, b);
      return `${hx(m.refusal(reason, b, lang))} ${hx(m.continueText(reason, b, lang))} ${hx(w.key)} ${w.args.used} ${w.args.limit}`;
    }
    case 'L': return hx(m.limitText({ unlimited: c.unl === 1 }, c.lim, LANG[c.lang]));
    case 'C': return hx(m.cardMissing(LANG[c.lang]));
    case 'B': {
      const setting = c.has === 1
        ? { timeMinutes: c.l[0], delegations: c.l[1], commands: c.l[2], reviews: c.l[3], checks: c.l[4] } : undefined;
      const u = m.budgetUnitOf(setting);
      return `${u.timeMinutes} ${u.delegations} ${u.commands} ${u.reviews} ${u.checks} ${u.defaultUnlimited ? 1 : 0}`;
    }
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(one).join('\n') + '\n');
