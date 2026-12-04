// LMAP-AQ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts] -> one expected line per case.
// The judge runs the exact source lines cut out of the 6b68cbdf copy of src/logic/elicitation.ts (LMAP-O form: run.py
// checks every cut line against the copy line by line), with the types stripped (node:module stripTypeScriptTypes), so
// the file's imports (contracts, i18n wire) are not loaded. The glue line after the pieces is not Lair code: it stands in
// for `wire(key, params)` (returns the key and `n`) and exports the private checks.
// Input: text as a string (`t`) or as UTF-16 units (`u`, lone surrogates included: KD-1 lane).
// Output: `true`/`false`, a number, or the text_problem reason code (README.md has the codes).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const src = readFileSync(join(lair, 'src/logic/elicitation.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(src, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (start, what) => cut(src, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line('export const ELICITATION_TEXT = ', 'ELICITATION_TEXT'),
  block('function points\\(', 'points'),
  block('function calendarDate\\(', 'calendarDate'),
  block('function validDate\\(', 'validDate'),
  block('function validDateTime\\(', 'validDateTime'),
  block('function validEmail\\(', 'validEmail'),
  block('function validUri\\(', 'validUri'),
  block('export function plain\\(', 'plain'),
  block('export function checkElicitationContent\\(', 'checkElicitationContent'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}
const glue = 'const wire = (key, params) => ({ key, n: params?.n }); export { points, calendarDate, validDate, validDateTime, validEmail, validUri };';
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(pieces.join('\n') + '\n' + glue)));

const FORMATS = [undefined, 'email', 'uri', 'date', 'date-time'];
const REASONS = { 'wireWork.elicit.issue.minLength': 2, 'wireWork.elicit.issue.email': 4, 'wireWork.elicit.issue.uri': 5,
  'wireWork.elicit.issue.date': 6, 'wireWork.elicit.issue.dateTime': 7 };
// The text branch of checkElicitationContent for one `string` field (keepEmpty, so '' reaches it too).
function textProblem(value, min, max, format) {
  const field = { name: 'f', label: 'f', required: false, type: 'string' };
  if (format !== 0) field.format = FORMATS[format];
  if (min !== -1) field.minLength = min;
  if (max !== -1) field.maxLength = max;
  const r = m.checkElicitationContent([field], { f: value }, true);
  if (r.ok) return 0;
  const e = r.errors.f;
  if (e.key === 'wireWork.elicit.issue.tooLong') return e.n === m.ELICITATION_TEXT ? 1 : 3;
  if (!(e.key in REASONS)) throw new Error(`judge: unexpected reason ${e.key}`);
  return REASONS[e.key];
}

const str = units => { let s = ''; for (let i = 0; i < units.length; i += 4096) s += String.fromCharCode(...units.slice(i, i + 4096)); return s; };
const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const t = c.u ? str(c.u) : c.t;
  switch (c.p) {
    case 'K': out.push(String(m.ELICITATION_TEXT)); break;
    case 'P': out.push(String(m.points(t))); break;
    case 'C': out.push(String(m.calendarDate(c.y, c.m, c.d))); break;
    case 'D': out.push(String(m.validDate(t))); break;
    case 'T': out.push(String(m.validDateTime(t))); break;
    case 'E': out.push(String(m.validEmail(t))); break;
    case 'U': out.push(String(m.validUri(t))); break;
    case 'X': out.push(String(textProblem(t, c.min, c.max, c.f))); break;
    default: throw new Error(`bad case ${c.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');
