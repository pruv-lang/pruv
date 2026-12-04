// LMAP-CE output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one output line per case.
// run.py's lair copy holds lair.ts: the exact lines of src/logic/terminal-settings.ts (l1-31, the whole file) at
// cabeafa5, asserted line by line, with an export line for LEGACY_STYLE (not used here). Nothing is imported.
// No known differences: the judge is the Lair source itself.
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes (`-` when empty); a bool is 0 / 1.
// A field token: `u` key absent, `U` key set to undefined, `s<hex>` a string, `i<int>` an integer number, `b0` / `b1`
// a boolean, `o<n>` OTHERS[n] (null, non-integer numbers, NaN, objects, ...). A list is `-` or `x<hex>,x<hex>,...`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const OTHERS = [null, 1.5, NaN, {}, [], Infinity, -Infinity, 1e20, -0.5, 13.5, 10n, { look: 'lair' }, ['lair'], () => 13,
  Symbol('lair'), new String('lair'), new Number(13), new Boolean(true), 23.999999, -1e20];
const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));
const b = x => (x ? 1 : 0);

function value(t) {
  switch (t[0]) {
    case 'u': case 'U': return undefined;
    case 's': return Buffer.from(t.slice(1), 'hex').toString('utf8');
    case 'i': return Number(t.slice(1));
    case 'b': return t === 'b1';
    case 'o': return OTHERS[Number(t.slice(1))];
    default: throw new Error('bad token ' + t);
  }
}
const list = t => (t === '-' ? [] : t.split(',').map(x => Buffer.from(x.slice(1), 'hex').toString('utf8')));
const FIELDS = ['shellId', 'fontSize', 'composer', 'look', 'theme', 'style'];

const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => {
  const w = c.split(' ');
  switch (w[0]) {
    case 'C': {
      const d = m.TERMINAL_SETTINGS_DEFAULTS;
      return [hx(m.TERMINAL_SETTINGS_KEY), hx(d.shellId), d.fontSize, b(d.composer), hx(d.look), hx(d.theme),
        m.TERMINAL_FONT_SIZE_MIN, m.TERMINAL_FONT_SIZE_MAX].join('|');
    }
    case 'F': return String(b(m.validTerminalFontSize(value(w[1]))));
    case 'R': {
      const saved = {};
      FIELDS.forEach((f, k) => { if (w[1 + k] !== 'u') saved[f] = value(w[1 + k]); });
      const r = m.readTerminalSettings(saved, list(w[7]), list(w[8]));
      return [hx(r.shellId), r.fontSize, b(r.composer), hx(r.look), hx(r.theme)].join('|');
    }
    default: throw new Error('bad case ' + w[0]);
  }
});
process.stdout.write(lines.join('\n') + '\n');
