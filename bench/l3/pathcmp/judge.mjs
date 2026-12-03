// LMAP-Y output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout:
//   <TS as written>\t<TS with normalize() = identity>\t<TS with normalize() = identity and ASCII toLowerCase()>
// The third column is the spec judge of the known differences (README.md): the port takes NFC input on darwin (KD-2)
// and folds case by ASCII rules (KD-1). path-compare.ts imports only node:fs and node:path, so the file at 657ef63e is
// imported as written (Node strips the types); nothing in it is cut or stubbed.
import { readFileSync, copyFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const judged = join(lair, 'judged-path-compare.ts');
copyFileSync(join(lair, 'src/backend/path-compare.ts'), judged);
const { windowsForm, comparePaths, samePath, pathPieces, withinKey } = await import(pathToFileURL(judged).href);

const PLATFORM = ['win32', 'darwin', 'linux'];
const hex = s => (s === '' ? '~' : Buffer.from(s, 'utf8').toString('hex'));

function line(c) {
  const p = PLATFORM[c.plat];
  switch (c.p) {
    case 'W': { const r = windowsForm(c.a); return r === null ? 'N' : 'S' + hex(r); }
    case 'C': return comparePaths(c.a, c.b, p);
    case 'S': return String(samePath(c.a, c.b, p));
    case 'K': return String(withinKey(c.a, c.b, c.allow, p));
    case 'P': return '[' + pathPieces(c.a, c.has ? c.b : undefined, p).map(hex).join(',') + ']';
    default: throw new Error(`bad case ${c.p}`);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const cols = [cases.map(line)];
const normalize = String.prototype.normalize;
String.prototype.normalize = function () { return String(this); };
cols.push(cases.map(line));
String.prototype.toLowerCase = function () { return String(this).replace(/[A-Z]/g, ch => String.fromCharCode(ch.charCodeAt(0) + 32)); };
cols.push(cases.map(line));
String.prototype.normalize = normalize;
process.stdout.write(cases.map((_, i) => cols.map(col => col[i]).join('\t')).join('\n') + '\n');
