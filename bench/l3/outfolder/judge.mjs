// LMAP-EL output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts. lair.ts is a host prelude (posix join/basename/resolve, a settable
// process.platform, the constants output-folder.ts imports, and a per-case fs world for real / sound / mkdir) and then the
// source lines of output-folder.ts, path-compare.ts and the constants they import at the pinned commit (asserted by
// number and sha256, run.py RANGES), with one export line. spec.ts is lair.ts with the port's rules (README KD rows). Node strips the types and runs the lines as
// written. Output forms: harness.rs `case!`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const ENGINES = ['other', 'claude', 'codex', 'agy', 'qwen', 'opencode', 'grok', 'kiro', 'unknown-8', 'gemini', 'copilot',
  'cursor'];
const MODES = ts.REQUEST_MODES;
const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hexList = h => h === '-' ? [] : h.split(',').map(k => unhex(k.length === 1 ? '-' : k.slice(1)));
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig).
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
const list = xs => xs.map(x => 'k' + dig(x)).join(',') || '-';
const tf = b => b ? 'T' : 'F';
const engine = n => ENGINES[n] ?? 'other';
const mode = n => MODES[n] ?? 'other';
const turnsOf = h => hexList(h).map(f => ({ execution: { outputFolder: f || undefined } }));

async function one(m, c) {
  switch (c.p) {
    case 'A': return tf(m.applies({ off: !!c.off, workspacePath: unhex(c.ws) || undefined, mode: mode(c.mode),
      engine: engine(c.engine), temporary: !!c.temp, terminal: !!c.term, settingsAssistant: !!c.assist, participantRun: !!c.part }));
    case 'O': return dig(m.outputFolderPath(unhex(c.root), unhex(c.sid), unhex(c.at)));
    case 'I': return tf(m.withinPath(unhex(c.a), unhex(c.b), true));
    case 'S': {
      const r = m.saveRootScope({ outputRoot: unhex(c.o) || undefined, worktreeRoot: unhex(c.t) || undefined }, unhex(c.path));
      return r ? 'S' + dig(r.path) : 'N';
    }
    case 'R': {
      const r = m.runFoldersOf(c.has ? { folders: hexList(c.folders), outputFolder: unhex(c.out) || undefined } : undefined);
      return r ? list(r) : 'U';
    }
    case 'V': {
      const r = m.previousOutputFolder({ turns: turnsOf(c.turns) }).previous;
      return r === undefined ? 'N' : dig(r);
    }
    case 'D': return dig(m.delegationBase({ id: unhex(c.sid), createdAt: unhex(c.at), projectPath: unhex(c.proj),
      turns: turnsOf(c.turns) }, unhex(c.target)));
    case 'P': {
      const rk = hexList(c.rk), rv = hexList(c.rv);
      m.setWorld(rk.map((k, i) => [k, rv[i]]), hexList(c.sound), hexList(c.mkfail));
      const turns = turnsOf(c.turns);
      const r = await m.prepareOutputFolder({
        off: !!c.off, workspacePath: unhex(c.ws) || undefined, mode: mode(c.mode), engine: engine(c.engine),
        temporary: false, terminal: false, settingsAssistant: false, participantRun: false,
        outputRoot: c.hor ? unhex(c.oroot) : undefined, dataDirectory: unhex(c.data), projectPath: unhex(c.proj),
        projectOrigin: unhex(c.origin) || undefined, extraFolders: hexList(c.extras),
        sessionId: unhex(c.sid), createdAt: unhex(c.at),
        previous: () => m.previousOutputFolder({ turns }).previous, isChatFolderRoot: () => !!c.chat,
      });
      if (r.skip) return 'S';
      if (r.path !== undefined) return 'D' + dig(r.path);
      return r.problem.text === 'P' ? 'P' : 'M' + dig(r.problem.text.slice(1));
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${await one(ts, c)}\t${await one(spec, c)}\n`);
process.stdout.write(out.join(''));
