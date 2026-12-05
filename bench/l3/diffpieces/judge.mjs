import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const expected = `const CONTEXT_LINES = 3;
const GAP_MIN_LINES = 4;
function planPieces(cmp: CodeCompare, context: boolean): Piece[] {
  const out: Piece[] = [];
  cmp.items.forEach((item, idx) => {
    if (item.hunk >= 0 || !context) { out.push({ hunk: item.hunk, rows: item.rows }); return; }
    const head = idx > 0 ? CONTEXT_LINES : 0;
    const tail = idx < cmp.items.length - 1 ? CONTEXT_LINES : 0;
    const hidden = item.rows.length - head - tail;
    if (hidden < GAP_MIN_LINES) { out.push({ hunk: -1, rows: item.rows }); return; }
    if (head) out.push({ hunk: -1, rows: item.rows.slice(0, head) });
    out.push({ hunk: -1, rows: item.rows.slice(head, head + hidden), gap: true });
    if (tail) out.push({ hunk: -1, rows: item.rows.slice(head + hidden) });
  });
  return out;
}
function hunkKind(rows: Row[]): CodeChangeKind {
  if (rows.every(r => r.kind === 'add')) return 'add';
  if (rows.every(r => r.kind === 'del')) return 'del';
  return 'mod';
}
function chipText(rows: Row[], options: CodeViewOptions): string | undefined {
  if (!options.labels || !options.labelText) return undefined;
  let k = -1;
  for (const row of rows) {
    if (row.ni < 0) continue;
    const v = options.labels[row.ni];
    if (v !== undefined && v > k) k = v;
  }
  return k < 0 ? undefined : options.labelText(k) || undefined;
}`.split('\n');
const [copy, input] = process.argv.slice(2);
const source = readFileSync(join(copy, 'src/renderer/md-changes/code-diff.ts'), 'utf8').split('\n');
const numbers = [[13, 14], [306, 319], [322, 326], [329, 338]]
    .flatMap(([first, last]) => Array.from({ length: last - first + 1 }, (_, i) => first + i));
assert.equal(numbers.length, expected.length);
const lines = numbers.map((line, i) => {
    assert.equal(source[line - 1], expected[i], `Lair code-diff.ts:${line}`);
    return source[line - 1];
});
const { planPieces, hunkKind, chipText } = runInNewContext(
    stripTypeScriptTypes(lines.join('\n') + '\n;({ planPieces, hunkKind, chipText })')
);

const kinds = ['same', 'mod', 'add', 'del'];
for (const [op, values, arg, end, labels] of JSON.parse(readFileSync(input, 'utf8'))) {
    let result;
    let wire;
    switch (op) {
        case 'P': {
            let next = 0;
            const items = values.map((hunk, i) => ({
                hunk,
                rows: Array.from({ length: arg[i] }, () => ({ index: next++ })),
            }));
            let first = 0;
            result = planPieces({ items }, end).flatMap(piece => {
                assert.deepEqual(Array.from(piece.rows, row => row.index),
                    Array.from({ length: piece.rows.length }, (_, i) => first + i));
                const tuple = [piece.hunk, first, piece.rows.length, Number(!!piece.gap)];
                first += piece.rows.length;
                return tuple;
            });
            assert.equal(first, next);
            wire = [op, +end, values.join(' '), arg.join(' ')];
            break;
        }
        case 'H':
            result = [kinds.indexOf(hunkKind(values.slice(arg, end).map(kind => ({ kind: kinds[kind] }))))];
            wire = [op, arg, end, values.join(' ')];
            break;
        case 'C': {
            const sparse = new Array(labels.length);
            labels.forEach((value, i) => { if (value !== -1) sparse[i] = value; });
            const label = chipText(values.slice(arg, end).map(ni => ({ ni })),
                { labels: sparse, labelText: k => String(k) });
            result = [label === undefined ? -1 : Number(label)];
            wire = [op, arg, end, values.join(' '), labels.join(' ')];
            break;
        }
        default:
            throw new Error(`Unknown operation ${op}`);
    }
    console.log(JSON.stringify([result.join(' '), wire.join('|')]));
}
