// LMAP-W output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds route.ts (DEFAULT_TAILSCALE_SERVE_PORT, isValidServePort, the two tailscaleServe*Args and
// the two *Command fns of src/remote/route-guide.ts, remoteHost of src/backend/git-settings.ts and percentDecodedPath
// of src/backend/files.ts at dc75b4738, cut by line number with each range asserted by sha256) and spec.ts, which is
// route.ts with the Unicode rules
// in their ASCII forms (KD-1 trim / `\s`, KD-2 toLowerCase); README.md has the rows. Node strips the
// types and runs the lines as written. Text results are hex, as the harness prints them.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('route.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const opt = v => (v === undefined ? 'N' : 'S' + hx(v));
const words = a => 'W' + a.map(hx).join(',');

// Q: values with no i64 form (non-numbers, non-integers, ±Infinity, NaN). The TS returns false; the port takes an i64,
// so the spec column is `x` (not callable: the type check is the boundary, KD-4) and the harness prints `x` too.
const Q = { half: 1.5, str: '443', nan: NaN, inf: Infinity, ninf: -Infinity, nul: null, undef: undefined, big: 443n,
  neg0: -0, obj: { valueOf: () => 443 }, arr: [443], bool: true };

function one(m, c, isSpec) {
  switch (c.p) {
    case 'P': return m.isValidServePort(c.v) ? '1' : '0';
    case 'Q': return isSpec ? 'x' : (m.isValidServePort(Q[c.q]) ? '1' : '0');
    case 'S': {
      const a = c.d ? m.tailscaleServeArgs(c.port) : m.tailscaleServeArgs(c.port, c.sp);
      const t = c.d ? m.tailscaleServeCommand(c.port) : m.tailscaleServeCommand(c.port, c.sp);
      return `${words(a)} ${hx(t)}`;
    }
    case 'O': {
      const a = c.d ? m.tailscaleServeOffArgs() : m.tailscaleServeOffArgs(c.sp);
      const t = c.d ? m.tailscaleServeOffCommand() : m.tailscaleServeOffCommand(c.sp);
      return `${words(a)} ${hx(t)}`;
    }
    case 'H': return opt(m.remoteHost(unhex(c.t)));
    case 'D': return opt(m.percentDecodedPath(unhex(c.t)));
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c, false)}\t${one(spec, c, true)}`);
process.stdout.write(lines.join('\n') + '\n');
