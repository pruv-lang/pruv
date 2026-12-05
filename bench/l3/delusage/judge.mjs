// LMAP-FD output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (a one-line type stub, then the exact source lines at 67a8cfa4, asserted piece by
// piece: records.ts 4, requests/common.ts 13, delegation-write.ts 905-909, delegation/usage.ts 8-146) and spec.ts
// (lair.ts with README KD-1: each cost rounded to micro-dollars once, summed exactly). Node strips the types and runs
// the lines as written.
// Encodings (harness.rs prints the same; costs are micro-dollars `Math.round(cost * 1e6)`, `-` when undefined):
//   T -> `runs/known/in/cached/out/cw/cost/ck` of delegationUsageTotal, or `none`
//   R -> `engine/requests/known/in/cached/out/cost/ck` of usageRowOf, or `none`
//   U -> `engines|compactions|delegations|roles|accounts|summaries` of usageOf; each list `;`-joined (`_` when the
//        field is absent): engines `engine/requests/known/in/cached/out/cost/ck`, delegations `engine/count/...`,
//        roles `role/runs/...`, accounts `engine/acc/runs/...` with acc `x<hex id>.x<hex name>` or `-`,
//        summaries `count/known/in/cached/out/cost/ck` or `_`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const opt = v => v === undefined ? '-' : String(v);
const micros = v => v === undefined ? '-' : String(Math.round(v * 1e6));
const tally = r => `${r.known}/${r.inputTokens}/${r.cachedInputTokens}/${r.outputTokens}/${micros(r.costUsd)}/${opt(r.costKnown)}`;
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const list = v => v === undefined ? '_' : v.join(';');

function one(m, c0) {
  const c = structuredClone(c0);
  switch (c.p) {
    case 'T': {
      const t = m.delegationUsageTotal(c.d);
      if (t === undefined) return 'none';
      return `${t.runs}/${t.known}/${t.inputTokens}/${t.cachedInputTokens}/${t.outputTokens}/${opt(t.cacheWriteTokens)}/${micros(t.costUsd)}/${opt(t.costKnown)}`;
    }
    case 'R': {
      const r = m.usageRowOf(c.t);
      return r === undefined ? 'none' : `${r.engine}/${r.requests}/${tally(r)}`;
    }
    case 'U': {
      const u = m.usageOf(c.s);
      return [list(u.engines.map(r => `${r.engine}/${r.requests}/${tally(r)}`)), u.compactions,
        list(u.delegations?.map(r => `${r.engine}/${r.count}/${tally(r)}`)),
        list(u.delegationRoles?.map(r => `${r.role}/${r.runs}/${tally(r)}`)),
        list(u.delegationAccounts?.map(r => `${r.engine}/${r.account === undefined ? '-' : `x${hex(r.account)}.x${hex(r.name)}`}/${r.runs}/${tally(r)}`)),
        u.summaries === undefined ? '_' : `${u.summaries.count}/${tally(u.summaries)}`].join('|');
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));
