// LMAP-AN / LMAP-XT output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts] -> one expected line per case.
// The judge runs the exact source lines cut out of the dc75b4738 copy (LMAP-O form: run.py checks every cut line against
// the copy line by line), with the types stripped (node:module stripTypeScriptTypes). The one glue line after the
// pieces exports the two private functions of lair-link.ts; it is not Lair code.
// Input: text as a string (`t`), sentenceBefore text as UTF-16 units (`u`, lone surrogates included) and `start`.
// Output: string results as hex of their UTF-8 bytes (a lone surrogate encodes as U+FFFD), `null` for a null result,
// `true`/`false` for sessionTitleProblem.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const file = f => readFileSync(join(lair, f), 'utf8');
const src = {
  evidence: file('src/backend/evidence.ts'),
  skills: file('src/backend/skills-off.ts'),
  link: file('src/logic/lair-link.ts'),
  util: file('src/web/util.ts'),
  sessions: file('src/backend/inputs/sessions.ts'),
  common: file('src/backend/inputs/common.ts'),
  redact: file('src/desktop/browser/net-redact.ts'),
};

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  block(src.evidence, 'export function sentenceBefore\\(', 'sentenceBefore'),
  block(src.skills, 'export function tomlString\\(', 'tomlString'),
  line(src.link, 'const UNSAFE_TEXT = ', 'UNSAFE_TEXT'),
  block(src.link, 'export function stripUnsafeText\\(', 'stripUnsafeText'),
  block(src.link, 'function decodeConfigText\\(', 'decodeConfigText'),
  block(src.link, 'function encodeConfigText\\(', 'encodeConfigText'),
  block(src.util, 'export function base64urlEncode\\(', 'base64urlEncode'),
  line(src.common, 'export const CONTROL_CHARS = ', 'CONTROL_CHARS'),
  line(src.sessions, 'export const SESSION_TITLE_MAX = ', 'SESSION_TITLE_MAX'),
  block(src.sessions, 'export function sessionTitleProblem\\(', 'sessionTitleProblem'),
  line(src.redact, 'const PASSWORD_QUERY = ', 'PASSWORD_QUERY'),
  line(src.redact, 'export const redactPasswordQuery = ', 'redactPasswordQuery'),
  line(src.redact, 'const SECRET_QUERY = ', 'SECRET_QUERY'),
  line(src.redact, 'const QUERY_PAIR = ', 'QUERY_PAIR'),
  block(src.redact, 'export function redactUrlQuery\\(', 'redactUrlQuery'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}
const glue = 'export { decodeConfigText, encodeConfigText };';
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(pieces.join('\n') + '\n' + glue)));

const str = units => { let s = ''; for (let i = 0; i < units.length; i += 4096) s += String.fromCharCode(...units.slice(i, i + 4096)); return s; };
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  switch (c.p) {
    case 'S': out.push(hex(m.sentenceBefore(str(c.u), c.start))); break;
    case 'T': out.push(hex(m.tomlString(c.t))); break;
    case 'U': out.push(hex(m.stripUnsafeText(c.t))); break;
    case 'D': { const r = m.decodeConfigText(c.t); out.push(r === null ? 'null' : hex(r)); break; }
    case 'E': out.push(hex(m.encodeConfigText(c.t))); break;
    case 'B': out.push(hex(m.base64urlEncode(c.t))); break;
    case 'Q': out.push(String(m.sessionTitleProblem(c.t))); break;
    case 'R': out.push(hex(m.redactPasswordQuery(c.t))); break;
    case 'Y': out.push(hex(m.redactUrlQuery(c.t))); break;
    default: throw new Error(`bad case ${c.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');
