// LMAP-AD output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// folder.ts, common.ts and ai-result.ts import node:fs, i18n and other app modules, so the judge cuts the exact source
// lines of each piece out of the 657ef63e copy (LMAP-O form: run.py checks every cut line against the copy line by
// line), strips the types (node:module stripTypeScriptTypes) and runs that text as is. Strings go out as hex of UTF-16
// units (4 hex digits per unit), so '|' and new lines in names stay inside one field.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const read = f => readFileSync(join(lair, f), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
// From a start line to the first line that is exactly `}` (a top-level function block).
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);

const folder = read('src/backend/transfer/folder.ts');
const common = read('src/backend/requests/common.ts');
const ai = read('src/backend/requests/ai-result.ts');
const sheets = read('src/documents/sheets.ts');
const phone = read('src/remote/phone-contract.ts');
const pieces = [
  block(folder, 'export function linkInside\\(', 'linkInside'),
  block(folder, 'export function entryPathValid\\(', 'entryPathValid'),
  line(folder, 'const RESERVED = ', 'RESERVED'),
  block(folder, 'function badWindowsName\\(', 'badWindowsName'),
  block(folder, 'function safeRootName\\(', 'safeRootName'),
  block(folder, 'export function safeComputerName\\(', 'safeComputerName'),
  block(common, 'export function cutTitle\\(', 'cutTitle'),
  line(ai, 'const isHighSurrogate = ', 'isHighSurrogate'),
  line(ai, 'const isLowSurrogate = ', 'isLowSurrogate'),
  block(ai, 'export function alignOffset\\(', 'alignOffset'),
  block(ai, 'export function clipChars\\(', 'clipChars'),
  block(sheets, 'export function colLetters\\(', 'colLetters'),
  block(sheets, 'export function csvName\\(', 'csvName'),
  block(phone, 'export function utf8ByteLength\\(', 'utf8ByteLength'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}
const source = [...pieces, 'export { badWindowsName, safeRootName };'].join('\n');
const js = stripTypeScriptTypes(source.replace(/: NodeJS\.Platform/g, ': string'));
const m = await import('data:text/javascript,' + encodeURIComponent(js));

const str = units => String.fromCharCode(...units);
const hex = s => [...Array(s.length).keys()].map(i => s.charCodeAt(i).toString(16).padStart(4, '0')).join('');

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  switch (c.p) {
    case 'P': out.push(String(m.entryPathValid(str(c.u)))); break;
    case 'L': out.push(String(m.linkInside(str(c.d), str(c.u), c.w))); break;
    case 'B': out.push(String(m.badWindowsName(str(c.u)))); break;
    case 'R': out.push(hex(m.safeRootName(str(c.u), c.win ? 'win32' : 'linux'))); break;
    case 'N': out.push(hex(m.safeComputerName(str(c.u)))); break;
    case 'T': out.push(hex(c.max === null ? m.cutTitle(str(c.u)) : m.cutTitle(str(c.u), c.max))); break;
    case 'A': out.push(String(m.alignOffset(str(c.u), c.off))); break;
    case 'C': out.push(String(m.clipChars(str(c.u), c.n).length)); break;
    case 'K': out.push(hex(m.colLetters(c.col))); break;
    case 'V': out.push(hex(m.csvName(str(c.u)))); break;
    case 'U': out.push(String(m.utf8ByteLength(str(c.u)))); break;
    default: throw new Error(`bad case ${c.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');
