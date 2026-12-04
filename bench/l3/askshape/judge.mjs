// LMAP-EA output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts | --spec] -> one line per case.
// The judge runs the exact source lines cut out of the 38275d93 copies of src/backend/approval-shapes.ts and
// src/logic/elicitation.ts (LMAP-O form: run.py checks every cut line against the copies line by line), with the types
// stripped (node:module stripTypeScriptTypes), so the files' imports are not loaded. The glue line after the pieces is
// not Lair code: it exports the private pieces.
// Cases: {p: 'Q', v} validQuestions, {p: 'A', q, v} validAnswers, {p: 'S', a, b} sameAnswers, {p: 'N', v} the field
// name rule, {p: 'P', v} parseElicitationSchema (`ok` / `undef`), {p: 'E', v} validElicitation. `v` is JSON text
// (so `1e400` reaches the code as Infinity). Output: `true` / `false` / `ok` / `undef`.
// --spec is the spec judge (NOTES KD rows): KD-1 `trim` on ASCII white space only, KD-2 sameAnswers as map equality,
// KD-3 validAnswers refuses any non-string answer.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath, flag] = process.argv.slice(2);
const shapes = readFileSync(join(lair, 'src/backend/approval-shapes.ts'), 'utf8');
const logic = readFileSync(join(lair, 'src/logic/elicitation.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (src, start, what) => cut(src, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (src, start, what) => cut(src, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line(logic, 'export const ELICITATION_TEXT = ', 'ELICITATION_TEXT'),
  block(logic, 'export function plain\\(', 'plain'),
  block(shapes, 'export function validQuestions\\(', 'validQuestions'),
  block(shapes, 'export function validAnswers\\(', 'validAnswers'),
  block(shapes, 'export function sameAnswers\\(', 'sameAnswers'),
  line(shapes, 'const ELICITATION_FIELDS = ', 'ELICITATION_FIELDS'),
  line(shapes, 'const ELICITATION_OPTIONS = ', 'ELICITATION_OPTIONS'),
  line(shapes, 'const ELICITATION_NAME = ', 'ELICITATION_NAME'),
  line(shapes, 'const RESERVED_NAMES = ', 'RESERVED_NAMES'),
  block(shapes, 'function onlyKeys\\(', 'onlyKeys'),
  block(shapes, 'function shortText\\(', 'shortText'),
  block(shapes, 'function count\\(', 'count'),
  block(shapes, 'export function parseElicitationSchema\\(', 'parseElicitationSchema'),
  block(shapes, 'export function validElicitation\\(', 'validElicitation'),
  block(shapes, 'function fieldSchema\\(', 'fieldSchema'),
];
if (flag === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}
const spec = flag === '--spec';
if (spec) {
  // KD-1: the port's blank test is ASCII white space (9..13, 32); the spec trims only that.
  String.prototype.trim = function () { return String(this).replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, ''); };
}
const glue = 'export { ELICITATION_NAME, RESERVED_NAMES };';
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(pieces.join('\n') + '\n' + glue)));

// KD-2 spec: the same keys with the same values (no ordering).
function sameSpec(a, b) {
  const x = a ?? {}, y = b ?? {};
  const kx = Object.keys(x), ky = Object.keys(y);
  return kx.length === ky.length && kx.every(k => Object.hasOwn(y, k) && y[k] === x[k]);
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const v = c.v === undefined ? undefined : JSON.parse(c.v);
  switch (c.p) {
    case 'Q': out.push(String(m.validQuestions(v))); break;
    case 'A': {
      const questions = c.q.map(question => ({ question, header: '', options: [], multiSelect: false }));
      const host = !(v && typeof v === 'object' && !Array.isArray(v)) || Object.values(v).every(x => typeof x === 'string');
      out.push(String(spec && !host ? false : m.validAnswers(questions, v)));
      break;
    }
    case 'S': {
      const a = c.a === undefined ? undefined : JSON.parse(c.a), b = c.b === undefined ? undefined : JSON.parse(c.b);
      out.push(String(spec ? sameSpec(a, b) : m.sameAnswers(a, b)));
      break;
    }
    case 'N': out.push(String(m.ELICITATION_NAME.test(v) && !m.RESERVED_NAMES.includes(v))); break;
    case 'P': out.push(m.parseElicitationSchema(v) === undefined ? 'undef' : 'ok'); break;
    case 'E': out.push(String(m.validElicitation(v))); break;
    default: throw new Error(`bad case ${c.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');
