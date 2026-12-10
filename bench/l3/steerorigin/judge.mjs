// LMAP-ACR output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds steer.ts: APPROVAL_RANK (shared/core-types.ts), sameSentFrom and narrowerApproval
// (backend/app-actions.ts) and adoptableOrigin, steerableOrigin, claimOrigin, releaseClaim (backend/steer-steps.ts) of
// Lair dc75b4738, the line ranges asserted by number and hash, so the other imports of those files are not loaded. Node
// strips the types and runs the lines as written. spec_steer.ts is the same text: no known difference needs a spec edit
// (README.md "Intent / bug / accident").
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('steer.ts');
const spec = await load('spec_steer.ts');

// JSON has no undefined: a null sender / turn / claim / budget is passed as undefined (absent)
const u = v => (v === null ? undefined : v);
const CODE = { ask: 0, workspace: 1, full: 2 };

function run(m, c) {
  switch (c.p) {
    case 'S': return m.sameSentFrom(u(c.a), u(c.b)) ? '1' : '0';
    case 'N': return String(CODE[m.narrowerApproval(c.a, c.b)]);
    case 'A': return m.adoptableOrigin(u(c.turn), u(c.claim), u(c.from)) ? '1' : '0';
    case 'T': {
      // approvalOf / budgetOf: the host's lazy reads (service.ts approvalFor / callerBudget), here closures over values
      return m.steerableOrigin(u(c.turn), u(c.claim), u(c.from), () => c.approval, () => u(c.budget)) ? '1' : '0';
    }
    case 'C': {
      const chain = { claim: u(c.claim) && structuredClone(c.claim) };
      m.claimOrigin(chain, c.turn, u(c.from));
      return String(chain.claim?.live ?? 0);
    }
    case 'R': {
      const chain = { claim: u(c.claim) && structuredClone(c.claim) };
      m.releaseClaim(chain, c.step);
      return String(chain.claim?.live ?? 0);
    }
  }
  return null;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(ts, c)}\t${run(spec, c)}`).join('\n') + '\n');
