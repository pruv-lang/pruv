// LMAP-DF output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout.
// run.py's lair copy holds lair.ts, cut by line number + sha256 from Lair dc75b4738: src/shared/contracts.ts 466, 469,
// 472, 474, 476; src/logic/engines.ts 4-6; src/shared/engine-text.ts 54-58 and 1368-1369; src/logic/records.ts 4, 7-9,
// 15-17; src/backend/engine-names.ts 10-40; plus the glue run.py names (MODE_NAMES_* stubs, the ENGINE_TEXT.names
// wrapper, and wire / wireKo stubs that keep the key and the params). Node strips the types.
// Case files name engines, languages, modes and kinds by position (kind -1 = undefined).
// Encodings (harness.rs prints the same; texts hex UTF-8):
//   C -> ENGINE_IDS | RETIRED_ENGINE_IDS | ENGINE_LABELS in ENGINE_IDS order | the 14 MODE_BLOCK_KEYS (research then plan,
//        tool then the kinds)   (each `,`-joined)
//   T -> 0|1   S -> hex   Z -> 0|1   M -> <wire key>|<hex of params.tool, or ~ when no params>   O / R -> hex
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const LANGS = ['ko', 'en'];
const MODES = ['research', 'plan'];
const KINDS = ['checkDelegation', 'writeDelegation', 'commandDelegation', 'fileChange', 'commandRun', 'mcpTool'];
// a turn field the case names: absent, undefined, null, '', a text, 0, 1, an object, false, true
const FIELD = { u: undefined, n: null, e: '', s: 'turn-1', 0: 0, 1: 1, o: { id: 'x' }, f: false, t: true };
const redact = t => `<${t}>`;
const keyOf = (mode, tool, kind) => m.modeBlockTitle(mode, tool, kind, redact).titleI18n;

function one(c) {
  switch (c.p) {
    case 'C': {
      const keys = MODES.flatMap(md => [keyOf(md, undefined, undefined).key, ...KINDS.map(k => keyOf(md, undefined, k).key)]);
      return `${m.ENGINE_IDS.join(',')}|${m.RETIRED_ENGINE_IDS.join(',')}|${m.ENGINE_IDS.map(e => m.ENGINE_LABELS[e]).join(',')}|${keys.join(',')}`;
    }
    case 'T': {
      const turn = {};
      if (c.copiedFrom !== 'a') turn.copiedFrom = FIELD[c.copiedFrom];
      if (c.imported !== 'a') turn.imported = FIELD[c.imported];
      return m.copiedTurn(turn) ? '1' : '0';
    }
    case 'S': return hex(c.account === '~' ? m.threadSlot(m.ENGINE_IDS[c.engine]) : m.threadSlot(m.ENGINE_IDS[c.engine], unhex(c.account)));
    case 'Z': return m.summarizesThread(m.ENGINE_IDS[c.engine]) ? '1' : '0';
    case 'M': {
      const r = m.modeBlockTitle(MODES[c.mode], c.tool === '~' ? undefined : unhex(c.tool), c.kind < 0 ? undefined : KINDS[c.kind], redact);
      if (r.title !== r.titleI18n.key) throw new Error('wireKo stub');
      return `${r.titleI18n.key}|${r.titleI18n.params === undefined ? '~' : hex(r.titleI18n.params.tool)}`;
    }
    case 'O': return hex(m.originLabel(unhex(c.id), LANGS[c.language]));
    case 'R': return hex(m.engineText(m.ENGINE_TEXT.names, LANGS[c.language]).retired(unhex(c.name)));
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);
