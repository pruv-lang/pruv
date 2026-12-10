// LMAP-BM output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds lair.ts: the exact source lines of src/backend/grok-home.ts at dc75b4738 (ASK_TOOLS ..
// grokAsks, CONFIG, hookCommand / hookFile, WORKER_SANDBOX, RG_START_FAILURE .. isGrepTool, stderrText ..
// grepStartFailure, toolOutputText, workerSandboxToml) and of src/backend/provider-accounts.ts (the keyredact ranges:
// redactProviderKeys and what it calls), asserted by line number and sha256, plus a glue tail (engineText returns the hook texts set
// by `setHook`, the module-private names exported, `setKeys` fills the key sets). spec.ts = lair.ts with the port's
// rules (README KD-1, KD-S). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes; a text list is `L` + `,`-joined hex
// items; a bool is 0 / 1. The verdict is `<kind>|<text hex>` with kind 0 undefined, 1 start, 2 error.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const list = l => (l === '-' ? [] : l.split(',').map(k => unhex(k.slice(1))));
const L = v => 'L' + v.map(hx).join(',');
const b = x => (x ? '1' : '0');
// the port's platform code: 2 is win32, every other code a non-Windows platform
const PLATFORM = ['darwin', 'linux', 'win32', 'freebsd'];
const setPlatform = code => Object.defineProperty(process, 'platform', { value: PLATFORM[code], configurable: true });

const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

function one(m, c) {
  const w = c.split(' ');
  let bad = false;
  const well = s => { if (!s.isWellFormed()) bad = true; return s; };
  let out;
  switch (w[0]) {
    case 'C': out = [L(m.ASK_TOOLS), L(m.DENY_TOOLS), hx(m.CONFIG), hx(m.WORKER_SANDBOX), hx(m.REDACTED)].join('|'); break;
    case 'K': out = b(m.grokAsks(unhex(w[1]))); break;
    case 'H': setPlatform(Number(w[3])); out = hx(well(m.hookCommand(unhex(w[1]), unhex(w[2])))); break;
    case 'J': setPlatform(Number(w[3])); m.setHook(unhex(w[1]), unhex(w[2])); out = hx(well(m.hookFile())); break;
    case 'P': { const t = unhex(w[1]); out = b(m.RG_START_FAILURE.test(t)) + '|' + b(m.isRipgrepStartFailure(t)); break; }
    case 'I': out = b(m.isGrepTool(w[1] === '1' ? unhex(w[2]) : undefined)); break;
    case 'V': { // grepStartFailure({ content: body, rawOutput: { exit_code?, stderr: err } }) with the key sets
      m.setKeys(list(w[6]), list(w[7]));
      const raw = { stderr: unhex(w[4]) };
      if (w[1] === '1') raw.exit_code = Number(w[2]);
      const r = m.grepStartFailure({ content: unhex(w[5]), rawOutput: raw });
      out = r === undefined ? '0|' : (r.kind === 'start' ? '1|' : '2|') + hx(well(r.text));
      break;
    }
    case 'T': out = hx(well(m.workerSandboxToml(unhex(w[1])))); break;
    default: throw new Error('bad case ' + w[0]);
  }
  return [out, bad];
}

const lines = cases.map(c => {
  const [a, badA] = one(ts, c);
  const [s, badS] = one(spec, c);
  // KDS: the TS text is cut through a surrogate pair (ill-formed); KD1: Unicode whitespace (trim / \s); LS: a result
  // holds a lone surrogate with no difference (no case should)
  const kd = a !== s ? (badA ? 'KDS' : 'KD1') : (badA || badS) ? 'LS' : '-';
  return `${a}\t${s}\t${kd}`;
});
process.stdout.write(lines.join('\n') + '\n');
