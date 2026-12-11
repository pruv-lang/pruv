// LMAP-BI output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>\t<host>` line
// per case.
// run.py's lair copy holds (all asserted against the Lair checkout at fc7754176, README "Pieces"):
//   lair.ts       src/backend/runtime-log.ts lines 1-74 as written, the two import lines (2-3) pointed at the copies
//                 below, plus one appended export line (EXPECTED_REFUSALS and the two setters)
//   provider.ts   the provider-accounts.ts ranges bench/l3/keyredact judges + its glue (`setKeys` fills everKeys /
//                 everKeysEscaped)
//   diagnostics.ts the diagnostics.ts ranges asserted here (LMAP-AZ ranges at fc7754176) + a `homedir` stand-in and `setHome`
//   spec1.ts      lair.ts with KD-1 (`trim()` is ASCII 9..13 and 32)
//   spec.ts       spec1.ts with KD-3 (`slice(0, maximum)` does not split a surrogate pair)
// The kd column: KD1 when lair.ts and spec1.ts differ, KD3 when spec1.ts and spec.ts differ, LS when a spec result holds
// a lone surrogate (no case should), '-' otherwise. The port is judged against spec.ts.
// `host` is what the host side computes before the port runs (F cases): `has_stack,stack hex,text hex` from the
// Error object (`error.stack?.replace(error.message, loggable(error.message))`, `loggable(message or String(error))`);
// '-' for other cases.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes ('-' when empty), a bool 0 / 1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec1 = await load('spec1.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));
const list = l => (l === '-' ? [] : l.split(',').map(k => unhex(k.slice(1))));

// the thrown value of an F / Q case, from the case fields (run.py `error_kind`):
// E plain Error, T TypeError (stack kept: `stack` replaces the default), U TypeError with no stack, S a string,
// O an object with `code` and a toString giving `message`, N an object whose code is a number, Z null
function thrown(c) {
  const message = unhex(c.message);
  let e;
  switch (c.err) {
    case 'E': e = new Error(message); break;
    case 'T': e = new TypeError(message); e.stack = unhex(c.stack); break;
    case 'U': e = new TypeError(message); Object.defineProperty(e, 'stack', { value: undefined }); break;
    case 'S': return message;
    case 'O': return { code: unhex(c.code), toString: () => message };
    case 'N': return { code: 5, toString: () => message };
    case 'Z': return null;
    default: throw new Error('bad err ' + c.err);
  }
  if (c.has_code) e.code = unhex(c.code);
  return e;
}

// loggable: the host's text filter (identity here; `$&`-like text in a message still reaches String.replace)
const loggable = s => s;

function capture(f) {
  const out = [];
  const saved = [console.log, console.error, console.warn];
  console.log = s => out.push('L|' + s);
  console.error = s => out.push('E|' + s);
  console.warn = s => out.push('W|' + s);
  let r;
  try { r = f(); } finally { [console.log, console.error, console.warn] = saved; }
  return [r, out];
}

function one(m, c) {
  switch (c.p) {
    case 'C': return [...m.EXPECTED_REFUSALS].map(hx).join(',') + '|' + m.EXPECTED_REFUSALS.size;
    case 'L': { // logText(text) when maximum is -1 (the default), else logText(text, maximum)
      m.setKeys(list(c.keys), list(c.escaped));
      m.setHome(unhex(c.home));
      const t = unhex(c.text);
      return c.max < 0 ? m.logText(t) : m.logText(t, c.max);
    }
    case 'N': {
      m.setKeys(list(c.keys), list(c.escaped));
      m.setHome(unhex(c.home));
      const [, out] = capture(() => m.logNotice(unhex(c.text)));
      if (out.length !== 1 || !out[0].startsWith('W|')) throw new Error('logNotice wrote ' + out);
      return out[0].slice(2);
    }
    case 'Q': {
      const r = m.refusalCode(thrown(c), () => c.pending === 1);
      return (r === undefined ? '0|' : '1|') + hx(r ?? '');
    }
    case 'F': {
      m.setKeys(list(c.keys), list(c.escaped));
      m.setHome(unhex(c.home));
      const [r, out] = capture(() => m.logRequestFailure(unhex(c.kind), thrown(c), loggable, () => c.pending === 1));
      if (out.length !== 1) throw new Error('logRequestFailure wrote ' + out);
      const [tag, line] = [out[0][0], out[0].slice(2)];
      if ((tag === 'L') !== r) throw new Error('return and line disagree');
      return (r ? 'R|' : 'E|') + line;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

// the host-side params of an F case, as logRequestFailure computes them before its logText call
function host(c) {
  if (c.p !== 'F') return '-';
  const error = thrown(c);
  const text = loggable(error instanceof Error ? error.message : String(error));
  const stack = error instanceof TypeError || error instanceof ReferenceError || error instanceof RangeError || error instanceof SyntaxError
    ? error.stack?.replace(error.message, loggable(error.message)) : undefined;
  return `${stack === undefined ? 0 : 1},${hx(stack ?? '')},${hx(text)}`;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => {
  const raw = [ts, spec1, spec].map(m => one(m, c));
  if (c.expected !== undefined && raw[2] !== c.expected) {
    throw new Error(`fixed ${c.p}: expected ${JSON.stringify(c.expected)}, got ${JSON.stringify(raw[2])}`);
  }
  const bad = raw.slice(1).some(s => !s.isWellFormed());
  const kd = raw[0] !== raw[1] ? 'KD1' : raw[1] !== raw[2] ? 'KD3' : bad ? 'LS' : '-';
  const [a, , b] = raw.map(s => (c.p === 'L' || c.p === 'N' ? hx(s) : c.p === 'F' ? s.slice(0, 2) + hx(s.slice(2)) : s));
  return `${a}\t${b}\t${kd}\t${host(c)}`;
});
process.stdout.write(lines.join('\n') + '\n');
