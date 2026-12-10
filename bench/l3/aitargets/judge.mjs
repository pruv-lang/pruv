// LMAP-DV / LMAP-ZX output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds, from the Lair source at dc75b4738 (each range asserted by line number and sha256):
//   pa.ts   - src/backend/provider-accounts.ts: REDACTED, everKeys .. addRedacted, redactProviderKeys .. failureTable
//             (the lines bench/l3/keyredact judges), plus keyredact's glue (`tablesOf`, `setKeys`);
//   lair.ts - src/logic/limit-now.ts lines 3-4 (LIMIT_STALE_MS, LIMIT_REFRESH_MS) and 10 (REQUEST_ONLY_WINDOW_IDS),
//             and src/backend/ai-targets.ts lines 13-16 (LIMITS_STALE_MS, LIMITS_RETRY_MS), 171-246 (constants ..
//             accountView), 287-292 (shouldRefreshLimits), with an import of redactProviderKeys from pa.ts and an export line;
//   spec.ts - lair.ts with the port's rules: every `Date.parse` is `isoParse` (README KD-1) and `slice(0, max)` does not
//             leave half a surrogate pair (README KD-2).
// Node strips the types and runs the lines as written.
// Outputs (harness.rs prints the same; the bit numbers of L and A are computed in the harness from the record fields):
// C -> constants joined by `|`; S / I -> hex of the result (`-` empty); W -> 1/0; L -> the limitsView verdict bits (1 known, 2 stale, 4 checking, 8 failed); A -> the accountView model bits
// (1 the engine list is shown, 2 the shown models carry speeds, 4 modelsSource saved, 8 reported); Q -> 1/0.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const pa = await load('pa.ts');
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const ENGINE = [{ id: 'engine-model', label: 'E', speeds: [{ id: 'fast', label: 'Fast' }] }];
const OWN = { id: 'own-model', label: 'O', speeds: [{ id: 'fast', label: 'Fast' }] };
const KINDS = ['default', 'extra', 'provider'];

function one(m, c) {
  switch (c.p) {
    case 'C': return [m.LIMITS_STALE_MS, m.LIMITS_RETRY_MS, m.NAME_MAX, m.LABEL_MAX, m.NOTE_MAX, hex(m.REDACTED),
      hex(m.safeText('a@b.c')), m.REQUEST_ONLY_WINDOW_IDS.map(hex).join(',')].join('|');
    case 'S': pa.setKeys(c.keys, c.escaped); return hex(m.safeText(c.value, c.max < 0 ? undefined : c.max));
    case 'I': pa.setKeys(c.keys, c.escaped); return hex(m.safeId(c.value));
    case 'W': return m.windowStale(c.checked, c.now) ? '1' : '0';
    case 'L': {
      const v = m.limitsView(c.limits, c.applicable, c.now);
      return String((v.known ? 1 : 0) + (v.stale ? 2 : 0) + (v.checking ? 4 : 0) + (v.failed ? 8 : 0));
    }
    case 'A': {
      const account = { id: c.id, name: 'n', kind: KINDS[c.kind], state: 'ready', available: true, limitsApplicable: false,
        policy: { allowed: true, ready: true } };
      if (c.models !== null) account.models = Array.from({ length: c.models }, () => OWN);
      if (c.allow) account.modelAllow = {};
      const v = m.accountView(account, 0, ENGINE, c.saved === null ? undefined : c.saved);
      const inherit = v.models.length > 0 && v.models[0].id === 'engine-model';
      const speeds = v.models.length > 0 && v.models[0].speeds !== undefined;
      return String((inherit ? 1 : 0) + (speeds ? 2 : 0) + ({ engine: 0, saved: 4, reported: 8 })[v.modelsSource]);
    }
    case 'Q': {
      const limits = { applicable: c.applicable, stale: c.stale, checking: c.checking };
      if (c.attempted !== null) limits.attemptedAt = c.attempted;
      return m.shouldRefreshLimits(limits, c.now) ? '1' : '0';
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));
