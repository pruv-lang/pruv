// LMAP-AY / LMAP-ZP output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line
// per case. run.py's lair copy holds lair.ts (the exact source lines of src/backend/provider-accounts.ts at dc75b4738,
// asserted by line number and sha256: MAX_REDACTED_VALUE, REDACTED, everKeys / everKeysEscaped / rememberRedacted /
// addRedacted, registerRedactedValue, stderrDiagnosticTail, redactProviderKeys .. failureTable, plus a glue tail:
// `tablesOf` = a fresh failureTable (the Lair one caches it per form, same table), the module sets exported, a `setKeys`
// that fills them) and spec.ts = lair.ts with the port's rules (README KD-1: `trim()` is ASCII 9..13 and 32; KD-3: a
// pair cut by `slice(-max)` is dropped whole). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes; a text list is `L` + `,`-joined hex
// items; an int list is `I` + `,`-joined decimals; a bool is 0 / 1. A merged run list is the flat [start, end, ..] list.
// failureTable is judged over the UTF-8 bytes of the pattern (each byte a char of a binary string): the port's table is
// over bytes, the alphabet its KMP runs on (README "Bytes and units").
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
const ints = l => (l === '-' ? [] : l.split(',').map(Number));
const L = v => 'L' + v.map(hx).join(',');
const I = v => 'I' + Array.from(v).join(',');
const bytes = s => Buffer.from(s, 'utf8').toString('latin1');

const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

function one(m, c) {
  const w = c.split(' ');
  let bad = false;
  const well = s => { if (!s.isWellFormed()) bad = true; return s; };
  let out;
  switch (w[0]) {
    case 'R': { // redactProviderKeys(text) with everKeys = keys, everKeysEscaped = escaped
      m.setKeys(list(w[1]), list(w[2]));
      out = hx(well(m.redactProviderKeys(unhex(w[3]))));
      break;
    }
    case 'F': { // redactFoundValues(text, values, mark, failureTable)
      out = hx(well(m.redactFoundValues(unhex(w[3]), list(w[1]), unhex(w[2]), m.failureTable)));
      break;
    }
    case 'S': { // stderrDiagnosticTail(buffer, cap, max) with everKeys = keys, everKeysEscaped = escaped
      m.setKeys(list(w[1]), list(w[2]));
      out = hx(well(m.stderrDiagnosticTail(unhex(w[5]), Number(w[3]), Number(w[4]))));
      break;
    }
    case 'T': out = I(m.failureTable(bytes(unhex(w[1])))); break;
    case 'M': out = I(m.mergeRunLists(ints(w[1]), ints(w[2]))); break;
    case 'G': { // the registerRedactedValue guard: did it register anything from empty sets
      m.setKeys([], []);
      m.registerRedactedValue(unhex(w[1]));
      out = m.everKeys.size > 0 ? '1' : '0';
      break;
    }
    case 'A': { // rememberRedacted(value) over everKeys = known: the forms and escaped forms it adds, in order
      const known = list(w[1]);
      m.setKeys(known, known.map(k => JSON.stringify(k).slice(1, -1)).filter((e, i) => e !== known[i]));
      const k0 = m.everKeys.size;
      const e0 = m.everKeysEscaped.size;
      m.rememberRedacted(unhex(w[2]));
      out = L([...m.everKeys].slice(k0)) + '|' + L([...m.everKeysEscaped].slice(e0));
      break;
    }
    case 'C': out = String(m.MAX_REDACTED_VALUE) + '|' + hx(m.REDACTED); break;
    default: throw new Error('bad case ' + w[0]);
  }
  return [out, bad];
}

const lines = cases.map(c => {
  const [a, badA] = one(ts, c);
  const [b, badB] = one(spec, c);
  // the TS and spec columns differ: KD3 (only the TS result holds a lone surrogate) or KD1 (Unicode trim); LS: a
  // result holds a lone surrogate on both sides (no case should)
  const kd = a !== b ? (badA && !badB ? 'KD3' : 'KD1') : (badA || badB) ? 'LS' : '-';
  return `${a}\t${b}\t${kd}`;
});
process.stdout.write(lines.join('\n') + '\n');
