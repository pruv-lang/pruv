// LMAP-DH output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout.
// run.py's lair copy holds lair.ts: the exact source lines at 125f84be (src/backend/app-action-descriptions.ts 350-406
// and 425-584, src/logic/request-raise.ts 4-14, src/logic/mcp-secret-key.ts 5 and 13), asserted line by line, plus two
// stubs for the text helpers the file imports (`text(ko, en)` and `pick(text, language)`, reason / place only) and one
// export line for the private tables. Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same):
//   `T` -> the member bits of READ_CORRECTIONS, LOW_CHANGES, PERMISSION_WIDENING, CARDLESS_ACTIONS, PLAN_ALONE_ACTIONS,
//          NARROW_ONLY and mayCloseByArgs, 0|1 each, `,`-joined
//   `A` -> alwaysAskAction 0|1
//   `F` -> `<effect code>,<rule code>`: effect 0 read, 1 low, 2 change, 3 closed; rule 100 + the closedByArgs branch
//          (TS order), else the CLOSED_RULES index of the first rule whose test passes, else -1
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

if (m.CLOSED_RULES.length !== 28) throw new Error(`CLOSED_RULES has ${m.CLOSED_RULES.length} rules, the port has 28`);

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
// a tagged value: ['s', hex] a string, ['b', 0|1], ['n', number], ['null'], ['u'] undefined, ['arr'], ['obj', {..}]
const valueOf = v => v[0] === 's' ? unhex(v[1]) : v[0] === 'b' ? !!v[1] : v[0] === 'n' ? v[1] : v[0] === 'null' ? null
  : v[0] === 'u' ? undefined : v[0] === 'arr' ? [] : argsOf(v[1]);
// args: absent fields are absent; a ['u'] field is present with the value undefined ('account' in args holds)
const argsOf = a => Object.fromEntries(Object.entries(a).map(([k, v]) => [k, valueOf(v)]));

// the closedByArgs branches in TS order, told apart by the reason each returns for a call that takes it
const BRANCHES = [
  ['request.set-new-chat-approval', { consent: true }],
  ['request.settings-proposal', { action: 'apply' }],
  ['request.set-session-approval', { approval: null }],
  ['request.secret-store', { target: 'host' }],
  ['request.set-notifications', { target: 'host' }],
].map(([name, args]) => m.closedByArgs(name, args).reason.en);
const EFFECTS = ['read', 'low', 'change', 'closed'];

function ruleOf(name, args) {
  const byArgs = m.closedByArgs(name, args);
  if (byArgs) {
    const k = BRANCHES.indexOf(byArgs.reason.en);
    if (k < 0) throw new Error(`unknown closedByArgs branch for ${name}`);
    return 100 + k;
  }
  return m.CLOSED_RULES.findIndex(rule => rule.test(name, args));
}

function one(c) {
  const name = unhex(c.name);
  switch (c.p) {
    case 'T': return [m.READ_CORRECTIONS, m.LOW_CHANGES, m.PERMISSION_WIDENING, m.CARDLESS_ACTIONS,
      m.PLAN_ALONE_ACTIONS, m.NARROW_ONLY].map(s => s.has(name) ? 1 : 0).concat(m.mayCloseByArgs(name) ? 1 : 0).join(',');
    case 'A': return m.alwaysAskAction(name, argsOf(c.args)) ? '1' : '0';
    case 'F': {
      const args = argsOf(c.args);
      const r = m.appActionEffect(name, args, c.base === 2 ? 'change' : 'read');
      const rule = ruleOf(name, argsOf(c.args));
      if ((r.effect === 'closed') !== (rule >= 0)) throw new Error(`closed / rule disagree for ${name}`);
      return `${EFFECTS.indexOf(r.effect)},${rule}`;
    }
    default: throw new Error(`bad case ${c.p}`);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(one).join('\n') + '\n');
