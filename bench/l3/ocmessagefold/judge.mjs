// Usage: node judge.mjs <pinned source tree> <cases>
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import assert from 'node:assert/strict';

const SOURCES = {
  tail: [530, [
    [104, 112, 'cbcd3861ddfdabb1', 'type RecordValue ='],
    [131, 134, '8a8233913ef5ee91', '/** 줄바꿈을 공백으로 접고'],
  ]],
  opencode: [305, [
    [32, 32, 'c97a52a0a0d344d9', 'export const OPEN_WINDOW_MS'],
    [61, 67, '120fff6646d93a34', 'export function folderKey('],
    [70, 73, '0590e543496f442b', 'function cleanTitle('],
    [157, 157, '4b441a1f1acc6645', '      ...(row.updatedMs > 0'],
    [239, 248, '2ccc6d66c0d6e4cd', 'function textOf('],
    [251, 286, 'b01be4a54828db6b', 'function convert('],
  ]],
};

const [lair, cases] = process.argv.slice(2);
const extracted = {};
for (const [file, [count, ranges]] of Object.entries(SOURCES)) {
  const lines = readFileSync(join(lair, 'src/backend/engine-import', file + '.ts'), 'utf8').split('\n');
  assert.equal(lines.length, count, file);
  for (const [first, last, hash, prefix] of ranges) {
    const label = file + ':' + first;
    assert(lines[first - 1].startsWith(prefix), label);
    const source = lines.slice(first - 1, last).join('\n') + '\n';
    assert.equal(createHash('sha256').update(source).digest('hex').slice(0, 16), hash, label);
    extracted[label] = source;
  }
}

let currentMessage, rows, planRows;
class TurnCollector {
  begin(prompt) { rows.push([2, currentMessage, 0, prompt]); }
  answer(answer) { rows.push([3, currentMessage, 0, answer]); }
  tool(count) { rows.push([4, currentMessage, count, '']); }
  finish() { return { turns: [], trimmed: false }; }
}
class EngineImportError extends Error {}
function isoOf(value) {
  if (value !== undefined) {
    currentMessage = value;
    return String(value);
  }
}
function opencodePlan(planInput) {
  planRows = planInput.map(({ at }) => [1, Number(at), 0, '']);
}

const expr = extracted['opencode:157'].match(/\.\.\.\((.*?) \? \{ maybeOpen:/)?.[1];
assert.equal(expr, 'row.updatedMs > 0 && now - row.updatedMs < OPEN_WINDOW_MS');
const platform = 'process.platform';
assert.equal(extracted['opencode:61'].split(platform).length, 2);
const functions = [
  extracted['tail:104'], extracted['tail:131'], extracted['opencode:32'],
  extracted['opencode:61'].replace(platform, 'platform'),
  extracted['opencode:70'], extracted['opencode:239'], extracted['opencode:251'],
  'function maybeOpen(row, now) { return ' + expr + '; }',
].join('\n').replace(/^export /gm, '');
const load = new Function('TurnCollector', 'EngineImportError', 'isoOf', 'opencodePlan', 'platform',
  stripTypeScriptTypes(functions) + '\nreturn { OPEN_WINDOW_MS, folderKey, cleanTitle, textOf, convert, maybeOpen };');
const makeApi = platform => load(TurnCollector, EngineImportError, isoOf, opencodePlan, platform);
const posix = makeApi('linux');
const win = makeApi('win32');
const text = token => token === '!' ? null : token === '-' ? '' : Buffer.from(token, 'hex').toString('utf8');
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const list = token => token === '-' ? [] : token.split(',').map(item => item.split(':'));
const flag = value => value === '1' ? true : Number(value);
const bool = value => value ? 'T' : 'F';
const partsOf = token => list(token).map(([kind, body, synthetic, ignored]) => ({
  type: ['other', 'text', 'tool'][Number(kind)], text: text(body), synthetic: flag(synthetic), ignored: flag(ignored),
}));

function judge(line) {
  const [op, a, b, c, d] = line.split(' ');
  switch (op) {
    case 'W': return String(posix.OPEN_WINDOW_MS);
    case 'O': return bool(posix.maybeOpen({ updatedMs: Number(a) }, Number(b)));
    case 'K': {
      const folder = text(b);
      return a === '1' ? hex(win.folderKey(folder)) + '\t' + hex(folder.toLowerCase()) : hex(posix.folderKey(folder));
    }
    case 'C': {
      // Match the UTF-8 port when the UTF-16 slice retains a lone high surrogate.
      return hex(posix.cleanTitle(text(a) ?? undefined).replace(/[\ud800-\udbff]$/u, ''));
    }
    case 'B': return bool(!text(a).trim());
    case 'T': return hex(posix.textOf(partsOf(d).slice(Number(b), Number(c)), a === '1'));
    case 'F': {
      const parts = partsOf(b);
      const modelKeys = [];
      let lo = 0;
      const messages = list(a).map(([rawRole, summary, provider, model, end], i) => {
        const hi = Math.max(lo, Math.min(parts.length, Number(end)));
        const messageParts = parts.slice(lo, hi);
        lo = hi;
        // Unique IDs preserve truthiness and make the chosen message index observable.
        const providerID = text(provider);
        const modelID = text(model) ? String(i) : text(model);
        modelKeys.push(providerID && modelID ? providerID + '/' + modelID : undefined);
        return { info: { role: ['other', 'user', 'assistant'][Number(rawRole)],
          summary: flag(summary), providerID, modelID, time: { created: i } }, parts: messageParts };
      });
      rows = [];
      planRows = [];
      const result = posix.convert({ messages }, '');
      const model = result.model === undefined ? -1 : modelKeys.indexOf(result.model);
      if (result.model !== undefined) assert(model >= 0);
      // convert passes planInput in bulk at the end. Restore its per-message position.
      const ordered = [...planRows, ...rows].sort((left, right) => left[1] - right[1]);
      return [model, ...ordered.map(([kind, i, count, body]) => [kind, i, count, hex(body)].join(':'))].join(',');
    }
    default: throw new Error('unknown case ' + op);
  }
}

const lines = readFileSync(cases, 'utf8').split('\n').filter(Boolean);
process.stdout.write(lines.map(judge).join('\n') + '\n');
