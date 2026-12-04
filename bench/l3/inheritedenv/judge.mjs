// LMAP-BS output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds lair.ts: a prelude (`path` / `process.platform` set per case by `setPlat`, path.resolve
// taking the case's cwd), the exact source lines of src/host/inherited-env.ts at e148099a (l18-43: SESSION_ONLY ..
// isUnder; and inside small export fns the l67-69 session flags, the l78-84 key loop, the l88-89 fake homes, the
// l121-127 account-dir loop, the l132-136 PATH filter, the l142-148 XDG loop), asserted line by line, plus an export
// tail. spec2.ts = lair.ts with KD-2 (Windows lower case is ASCII only); spec.ts = spec2.ts with KD-3 too (the port's
// Windows path.resolve model). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes (`-` empty); a text list is `L` +
// `,`-joined hex items; a bool is 0 / 1. In case lines a text list is `-` or `k<hex>` items joined by `,`, and an
// optional text is `u` (undefined) or a text.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec2 = await load('spec2.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const opt = h => (h === 'u' ? undefined : unhex(h));
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const list = l => (l === '-' ? [] : l.split(',').map(k => unhex(k.length === 1 ? '-' : k.slice(1))));
const L = v => 'L' + v.map(hx).join(',');
const b = x => (x ? '1' : '0');

const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

function one(m, c) {
  const w = c.split(' ');
  switch (w[0]) {
    case 'C': return L(m.XDG_KEYS);
    case 'S': { const k = unhex(w[1]); return b(m.SESSION_ONLY.test(k)) + '|' + b(m.LAIR_RUNNER.test(k)); }
    case 'H': return b(m.PROFILE_HOME_PART.test(unhex(w[1])));
    case 'N': m.setPlat(w[1] === '1', unhex(w[2])); return hx(m.normalizeDir(unhex(w[3])));
    case 'U': m.setPlat(w[1] === '1', unhex(w[2])); return b(m.isUnder(unhex(w[3]), unhex(w[4])));
    case 'F': { // the session flags over env values (undefined, empty or set)
      const names = ['CLAUDECODE', 'CLAUDE_CODE_ENTRYPOINT', 'CLAUDE_CODE_SESSION_ID', 'CODEX_THREAD_ID', 'CODEX_SANDBOX',
        'LAIR_SESSION_RUNNER', 'LAIR_DELEGATION_LEASE_FILE', 'LAIR_RUNNER_SESSION_FILE'];
      const env = {};
      names.forEach((n, i) => { const v = opt(w[1 + i]); if (v !== undefined) env[n] = v; });
      return m.flags(env).map(b).join('|');
    }
    case 'D': { // one key through the l78-84 loop
      const k = unhex(w[1]);
      return b(m.dropKeys({ [k]: 'v' }, w[2] === '1', w[3] === '1', w[4] === '1').length === 1);
    }
    case 'P': m.setPlat(w[1] === '1', '/'); return m.fakeOf(w[1] === '1', opt(w[2]), opt(w[3])).map(b).join('|');
    case 'A': { // CODEX_HOME and CLAUDE_CONFIG_DIR both `value` through the l121-127 loop
      m.setPlat(w[1] === '1', unhex(w[2]));
      const v = opt(w[3]);
      const env = v === undefined ? {} : { CODEX_HOME: v, CLAUDE_CONFIG_DIR: v };
      const marks = m.accountDrop(env, list(w[4]), []);
      return b(marks.includes('CODEX_HOME')) + '|' + b(marks.includes('CLAUDE_CONFIG_DIR'));
    }
    case 'X': { // the four XDG values through the l142-148 loop
      m.setPlat(w[1] === '1', unhex(w[2]));
      const env = {};
      m.XDG_KEYS.forEach((k, i) => { const v = opt(w[3 + i]); if (v !== undefined) env[k] = v; });
      return L(m.xdgDrop(env, list(w[7]), []));
    }
    case 'K': m.setPlat(w[1] === '1', unhex(w[2])); return b(m.pathKept([unhex(w[3])], list(w[4])).length === 1);
    case 'Q': m.setPlat(w[1] === '1', unhex(w[2])); return L(m.pathKept(list(w[3]), list(w[4])));
    default: throw new Error('bad case ' + w[0]);
  }
}

const lines = cases.map(c => {
  const a = one(ts, c);
  const s2 = one(spec2, c);
  const s = one(spec, c);
  // KD2: Windows lower case beyond ASCII; KD3: the Windows path.resolve model (UNC, drive-relative, ...)
  const kd = a === s ? '-' : a !== s2 ? 'KD2' : 'KD3';
  return `${a}\t${s}\t${kd}`;
});
process.stdout.write(lines.join('\n') + '\n');
