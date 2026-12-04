// LMAP-BL output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds provider-accounts.ts (the exact lines of src/backend/provider-accounts.ts at a82308fe that
// redactProviderKeys needs: REDACTED, everKeys .. addRedacted, redactProviderKeys .. failureTable, plus a glue tail:
// `tablesOf` = a fresh failureTable, a `setKeys` that fills the module sets), lair.ts (the exact lines of
// src/backend/mcp-import-sources.ts at a82308fe: parseJsonc, removeTrailingCommas, samePathText, McpVariableKind,
// findVariables, SECRET_FLAG, commandKinds, secretLooking, each asserted line by line, plus an import of
// redactProviderKeys and an export line) and spec.ts = lair.ts with the port's rule (README KD-1 / KD-2). Node strips
// the types and runs the lines as written; node:fs, node:path, node:os and the rest of the file are never loaded.
// parseJsonc's text step: JSON.parse is swapped for a recorder while the case runs, so the judged value is exactly the
// string Lair hands to JSON.parse (removeTrailingCommas of the stripped text), or a throw (an unclosed block comment).
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes; an int list is `I` + `,`-joined
// decimals; a bool is 0 / 1. Kinds: input 0, file-ref 1, variable 2, command-variable 3.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
const load = f => import(pathToFileURL(join(lair, f)).href);
const pa = await load('provider-accounts.ts');
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const list = l => (l === '-' ? [] : l.split(',').map(k => unhex(k.slice(1))));
const CODE = { input: 0, 'file-ref': 1, variable: 2, 'command-variable': 3 };
const I = v => 'I' + v.map(k => CODE[k]).join(',');
const PLATFORM = ['linux', 'darwin', 'win32'];
const realParse = JSON.parse;

function one(m, c) {
  const w = c.split(' ');
  switch (w[0]) {
    case 'J': { // parseJsonc(text) up to JSON.parse: `ok|hex(the string JSON.parse gets)`, `0|` on a throw
      let got;
      JSON.parse = s => { got = s; return null; };
      try {
        m.parseJsonc(unhex(w[1]));
        return '1|' + hx(got);
      } catch (e) {
        if (!(e instanceof SyntaxError)) throw e;
        return '0|';
      } finally {
        JSON.parse = realParse;
      }
    }
    case 'C': return hx(m.removeTrailingCommas(unhex(w[1])));
    case 'P': return m.samePathText(unhex(w[2]), unhex(w[3]), PLATFORM[Number(w[1])]) ? '1' : '0';
    case 'V': return I(m.findVariables(unhex(w[1])));
    case 'K': return I(m.commandKinds(unhex(w[1])));
    case 'F': return m.SECRET_FLAG.test(unhex(w[1])) ? '1' : '0';
    case 'S': { // secretLooking(args) with everKeys = keys, everKeysEscaped = escaped
      pa.setKeys(list(w[1]), list(w[2]));
      return m.secretLooking(list(w[3])) ? '1' : '0';
    }
    default: throw new Error('bad case ' + w[0]);
  }
}

// a TS / spec difference is KD-2 for samePathText, KD-1 everywhere else (the only spec edits are `\s` and the fold)
const lines = cases.map(c => {
  const a = one(ts, c);
  const b = one(spec, c);
  const kd = a === b ? '-' : c[0] === 'P' ? 'KD2' : 'KD1';
  return `${a}\t${b}\t${kd}`;
});
process.stdout.write(lines.join('\n') + '\n');
