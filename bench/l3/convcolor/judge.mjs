// LMAP-CC output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` holds (asserted against the Lair checkout at cabeafa5, README "Pieces"):
//   src/shared/conversation-color.ts lines 1-37 (the whole file: constants and types) and
//   src/backend/conversation-color.ts lines 4-17 (PRESETS, LEGACY, isConversationColor, normalizeConversationColor) as
//   written; the backend's import line 2 is dropped because both files sit in one module. The TS has no known
//   differences (README), so there is no spec copy.
// Case encodings (harness.rs reads the same): a text is the hex of its UTF-8 bytes ('-' when empty). The value kind is
// s (a string, the text), w (new String(text)), n (42), u (undefined), l (null), a (['red']), o ({}), b (true); the
// port gets (kind == 's', text or ''). Results: C the constants joined by '|' (lists as hexes joined by ','), I 0 / 1,
// N 'S' + hex of the color or 'N' for undefined.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const list = l => l.map(hx).join(',') || '-';

function value(kind, h) {
  switch (kind) {
    case 's': return unhex(h);
    case 'w': return new String(unhex(h));
    case 'n': return 42;
    case 'u': return undefined;
    case 'l': return null;
    case 'a': return ['red'];
    case 'o': return {};
    case 'b': return true;
    default: throw new Error('bad kind ' + kind);
  }
}

function one(line) {
  const w = line.split(' ');
  switch (w[0]) {
    case 'C': return [list(m.CONVERSATION_COLORS), list(m.CONVERSATION_LEGACY_COLORS), hx(m.DEFAULT_CONVERSATION_COLOR),
      String(m.CONVERSATION_TAG_NAME_MAX), String(m.CONVERSATION_TAG_MAX), list(m.CONVERSATION_COLOR_STYLES),
      list(m.CONVERSATION_COLOR_STRENGTHS), hx(m.DEFAULT_CONVERSATION_COLOR_STRENGTH)].join('|');
    case 'I': return m.isConversationColor(value(w[1], w[2])) ? '1' : '0';
    case 'N': { const r = m.normalizeConversationColor(value(w[1], w[2])); return r === undefined ? 'N' : 'S' + hx(r); }
    default: throw new Error('bad case ' + line);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
