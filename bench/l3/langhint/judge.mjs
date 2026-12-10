// LMAP-S output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout;
// node judge.mjs <lair copy dir> tables -> the TS HIGH_ENTROPY_HINT_NAMES as JSON (run.py checks the local tables).
// run.py's lair copy holds lang.ts (chromeAcceptLanguages of desktop/browser/accept-language.ts), hints.ts
// (HIGH_ENTROPY_HINT_NAMES and parseAcceptCh of desktop/browser/client-hints.ts) and web.ts (hostWithin of
// shared/web-sources.ts), the line ranges at dc75b4738 asserted by number and sha256, so the Electron imports of those
// files are not loaded; and spec_*.ts, the same text with every trim / toLowerCase call in ASCII form (KD-1 in
// README.md). Node strips the types and runs the lines as written.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = { ...(await load('lang.ts')), ...(await load('hints.ts')), ...(await load('web.ts')) };
const spec = { ...(await load('spec_lang.ts')), ...(await load('spec_hints.ts')), ...(await load('spec_web.ts')) };

if (casesPath === 'tables') {
  process.stdout.write(JSON.stringify([...ts.HIGH_ENTROPY_HINT_NAMES]) + '\n');
  process.exit(0);
}

const hex = h => Buffer.from(h.slice(1), 'hex').toString('utf8');

function run(m, c) {
  switch (c.p) {
    case 'A':
      return Buffer.from(m.chromeAcceptLanguages(c.v.map(hex)), 'utf8').toString('hex');   // hex: tags may hold tabs or newlines
    case 'H':
      return m.hostWithin(hex(c.host), c.sites.map(hex)) ? '1' : '0';
    case 'C':
      return m.parseAcceptCh(hex(c.v)).map(n => n + ';').join('');
  }
  return null;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(ts, c)}\t${run(spec, c)}`).join('\n') + '\n');
