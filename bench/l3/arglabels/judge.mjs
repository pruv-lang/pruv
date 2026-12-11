// LMAP-CV output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// run.py's lair copy holds (checked against the digests pinned at fc7754176):
//   app-action-arg-labels.ts  src/backend/app-action-arg-labels.ts whole, as written, plus one appended line that
//                             exports its module-private LABEL / ARG / REUSED / OWN / ARG_LABEL_KEYS (for the C case and
//                             the key-set check)
//   app-tool-names.ts         src/backend/app-tool-names.ts whole, as written (its only import is `import type`)
//   storage-copy-keys.ts      src/desktop/targets/storage-copy-keys.ts whole, as written
// Encodings (harness.rs prints the same): a text is the hex of its UTF-8 bytes ('-' when empty), an optional text is
// 'N' (undefined) or 'S' + hex, a bool 0 / 1.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const al = await load('app-action-arg-labels.ts');
const tn = await load('app-tool-names.ts');
const sc = await load('storage-copy-keys.ts');

// EngineId order, src/shared/core-types.ts (engine code 0..9; -1 = undefined)
const ENGINES = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const TOOLS = ['delegate', 'apply_delegation', 'work_card'];

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

assert.equal(al.OWN.length, 326);
assert.equal(Object.keys(al.REUSED).length, 11);
assert.equal(Object.keys(al.ARG_LABEL_KEYS).length, 337);
for (const name of ['watch', 'sampleId', 'templateId']) {
  assert.equal(al.argLabelKey(name), undefined, name);
}
for (const name of ['eventKey', 'schedule']) {
  assert.equal(al.argLabelKey(name), 'wireWork.appActionCard.arg.' + name, name);
}

// the port keeps two disjoint tables with REUSED checked first: that equals the spread only when no REUSED name is in OWN
for (const k of Object.keys(al.REUSED)) if (al.OWN.includes(k)) throw new Error('REUSED name also in OWN: ' + k);
// every Lair key is run as an A case (run.py takes the names from the hand tables; a key missing there is a port gap)
const asked = new Set(cases.filter(c => c.p === 'A').map(c => unhex(c.name)));
for (const k of Object.keys(al.ARG_LABEL_KEYS)) if (!asked.has(k)) throw new Error('Lair key not among the A cases: ' + k);

function one(c) {
  switch (c.p) {
    case 'C':
      return [hx(al.LABEL), hx(al.ARG), Object.keys(al.REUSED).length, al.OWN.length, hx(tn.APP_MCP_SERVER),
        sc.DEVICE_COPY_KEYS.map(hx).join(','), sc.DEVICE_COPY_KEYS.length, sc.COPY_MAX_KEYS, sc.COPY_MAX_CHARS].join('|');
    case 'A': { const r = al.argLabelKey(unhex(c.name)); return r === undefined ? 'N' : 'S' + hx(r); }
    case 'T': return hx(tn.appToolName(c.engine < 0 ? undefined : ENGINES[c.engine], TOOLS[c.tool]));
    case 'S': return hx(sc.hostSuffix(unhex(c.name)));
    case 'K': return sc.copiesToHost(unhex(c.key), unhex(c.name)) ? '1' : '0';
    default: throw new Error('bad case ' + c.p);
  }
}

process.stdout.write(cases.map(one).join('\n') + '\n');
