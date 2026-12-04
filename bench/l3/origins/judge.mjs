// LMAP-V output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds shared.ts (GUEST_FEATURE_SESSION_PROJECT, hostKnowsSessionProject, channelOrigin,
// sshTunnelOrigin, guestChannelOrigin, developmentLoopbackOrigin of remote/shared.ts at 657ef63e, the exact source
// lines asserted line by line, so the other imports of that 4k-line file are not loaded) and spec_shared.ts, the same
// with the Unicode trim / toLowerCase spots in ASCII form (KD-1 in README.md). Node strips the types and runs the lines
// as written. sshTunnelOrigin is not exported; the G cases reach it through guestChannelOrigin.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('shared.ts');
const spec = await load('spec_shared.ts');

const hex = h => Buffer.from(h.slice(1), 'hex').toString('utf8');
// an Option<String> result: `-` for null, else `x` + hex
const opt = r => (r === null ? '-' : 'x' + Buffer.from(r, 'utf8').toString('hex'));

function run(m, c) {
  switch (c.p) {
    case 'O': return opt(m.channelOrigin(hex(c.v)));
    case 'G': return opt(m.guestChannelOrigin(hex(c.v)));
    case 'D': return opt(m.developmentLoopbackOrigin(hex(c.v)));
    case 'K': {
      const f = c.state === 0 ? null : c.state === 1 ? undefined : c.list.map(hex);
      return m.hostKnowsSessionProject(f) ? '1' : '0';
    }
  }
  return null;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => `${run(ts, c)}\t${run(spec, c)}`).join('\n') + '\n');
