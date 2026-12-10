// LMAP-U output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds route.ts (16 line ranges of src/remote/cloudflare-route.ts at dc75b4738, asserted by number
// and sha256: parseCloudflaredVersion, versionParts, versionAtLeast, loginArgs, createArgs, routeDnsArgs, deleteArgs,
// runArgs, runTokenArgs, parseLoginUrl, tunnelCnameTarget, LABEL, isSubdomainLabel, isDomainName, defaultSubdomain,
// fqdnOf) and spec.ts, which is route.ts with the Unicode rules in their ASCII forms (KD-1, KD-2) and BigInt version
// parts (KD-3), made by regex edits; README.md has the rows. Node strips the types and runs the lines as written. Text
// results are hex, as the harness prints them.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('route.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const opt = v => (v === null ? 'N' : 'S' + hx(v));
const words = a => 'W' + a.map(hx).join(',');

function one(m, c) {
  switch (c.p) {
    case 'V': return opt(m.parseCloudflaredVersion(unhex(c.t)));
    case 'U': return opt(m.parseLoginUrl(unhex(c.t)));
    case 'A': return m.versionAtLeast(unhex(c.a), unhex(c.b)) ? '1' : '0';
    case 'N': {
      const v = unhex(c.v);
      return `${m.isSubdomainLabel(v) ? 1 : 0} ${m.isDomainName(v) ? 1 : 0} ${hx(m.tunnelCnameTarget(v))}`;
    }
    case 'D': return hx(m.defaultSubdomain(unhex(c.a), unhex(c.b)));
    case 'F': return hx(m.fqdnOf(unhex(c.a), unhex(c.b)));
    case 'G': {
      const [x, y, z] = c.s.map(unhex);
      switch (c.k) {
        case 0: return words(m.loginArgs());
        case 1: return words(m.createArgs(x, y, z));
        case 2: return words(m.routeDnsArgs(x, y, z));
        case 3: return words(m.deleteArgs(x, y));
        case 4: return words(m.runArgs({ metricsPort: c.port, configPath: x, tunnelId: y }));
        default: return words(m.runTokenArgs({ metricsPort: c.port }));
      }
    }
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
