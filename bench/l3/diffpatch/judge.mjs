import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Verbatim excerpts from Lair 8bd72631.
const pieces = [
  [
    60,
    [
      "const CONTEXT_LINES = 3;"
    ]
  ],
  [
    92,
    [
      "const folderKey = (folder: string) => folder.replace(/[\\\\/]+$/, '');"
    ]
  ],
  [
    252,
    [
      "function splitLines(text: string): string[] {",
      "  const lines = text.split('\\n');",
      "  if (lines[lines.length - 1] === '') lines.pop();",
      "  return lines;",
      "}"
    ]
  ],
  [
    262,
    [
      "function unifiedDiff(label: string, oldLabel: string, before: string, after: string, diffItems: (a: string[], b: string[]) => Range[]): string {",
      "  const a = splitLines(before);",
      "  const b = splitLines(after);",
      "  const ranges = diffItems(a, b);",
      "  const headers = [`--- a/${oldLabel}`, `+++ b/${label}`];",
      "  if (!ranges.length) return before === after ? '' : [...headers, `# ${composerText('composer.mention.diffEol')}`].join('\\n');",
      "  const out = headers;",
      "  let from = 0;",
      "  while (from < ranges.length) {",
      "    let to = from;",
      "    while (to + 1 < ranges.length && ranges[to + 1].fromA - ranges[to].toA <= CONTEXT_LINES * 2) to++;",
      "    const first = ranges[from];",
      "    const last = ranges[to];",
      "    const startA = Math.max(0, first.fromA - CONTEXT_LINES);",
      "    const startB = startA + (first.fromB - first.fromA);",
      "    const endA = Math.min(a.length, last.toA + CONTEXT_LINES);",
      "    const body: string[] = [];",
      "    let at = startA;",
      "    let removed = 0;",
      "    let added = 0;",
      "    for (let index = from; index <= to; index++) {",
      "      const range = ranges[index];",
      "      for (; at < range.fromA; at++) body.push(` ${a[at]}`);",
      "      for (let line = range.fromA; line < range.toA; line++) body.push(`-${a[line]}`);",
      "      for (let line = range.fromB; line < range.toB; line++) body.push(`+${b[line]}`);",
      "      removed += range.toA - range.fromA;",
      "      added += range.toB - range.fromB;",
      "      at = range.toA;",
      "    }",
      "    for (; at < endA; at++) body.push(` ${a[at]}`);",
      "    const lengthA = endA - startA;",
      "    out.push(`@@ -${startA + 1},${lengthA} +${startB + 1},${lengthA - removed + added} @@`, ...body);",
      "    from = to + 1;",
      "  }",
      "  return out.join('\\n');",
      "}"
    ]
  ],
  [
    300,
    [
      "function workFileSize(entry: ChangeEntry): number | null {",
      "  const match = entry.group === 'unstaged' ? /^\\d+:(\\d+)$/.exec(entry.stamp ?? '') : null;",
      "  return match ? Number(match[1]) : null;",
      "}"
    ]
  ],
  [
    343,
    [
      "function turnFilesMarkdown(folder: string, files: TurnFileRow[]): string {",
      "  const root = folderKey(folder);",
      "  const relative = (path: string) => (path.startsWith(`${root}/`) || path.startsWith(`${root}\\\\`) ? path.slice(root.length + 1) : path);",
      "  const lines = files.map(file => `- ${relative(file.path)}${file.counted ? ` (+${file.added} −${file.removed})` : ''}`);",
      "  return `# ${composerText('composer.mention.changesTurn')}\\n\\n${lines.join('\\n')}\\n`;",
      "}"
    ]
  ]
];

const source = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const excerpts = pieces.map(([start, lines]) => {
  const actual = source.slice(start - 1, start - 1 + lines.length);
  assert.deepEqual(actual, lines, 'source drift at line ' + start);
  assert.equal(source.filter((_, i) => lines.every((line, j) => source[i + j] === line)).length, 1);
  return actual.join('\n');
});
const bind = new Function('composerText', stripTypeScriptTypes(excerpts.join('\n')) +
  '\nreturn { unifiedDiff, workFileSize, turnFilesMarkdown };');

function evaluate(row) {
  const [op, ...args] = row.split(' ');
  let cursor = 0;
  const next = () => args[cursor++];
  const text = () => {
    const word = next();
    return word === '-' ? '' : Buffer.from(word, 'hex').toString('utf8');
  };
  const array = read => Array.from({length: Number(next())}, read);
  if (op === 'diff' || op === 'clamp') {
    const label = text(), old = text(), before = text(), after = text(), note = text();
    const [fa, ta, fb, tb] = Array.from({length: 4}, () => array(() => BigInt(next())));
    if (op === 'clamp') return ['KD-2', ''];
    const count = Math.min(fa.length, ta.length, fb.length, tb.length);
    const fakeDiff = (a, b) => {
      let endA = 0, endB = 0;
      return Array.from({length: count}, (_, i) => {
        const [fromA, toA, fromB, toB] = [fa[i], ta[i], fb[i], tb[i]].map(Number);
        assert(endA <= fromA && fromA <= toA && toA <= a.length);
        assert(endB <= fromB && fromB <= toB && toB <= b.length);
        endA = toA;
        endB = toB;
        return {fromA, toA, fromB, toB};
      });
    };
    return ['Node', bind(key => {
      assert.equal(key, 'composer.mention.diffEol');
      return note;
    }).unifiedDiff(label, old, before, after, fakeDiff)];
  }
  if (op === 'size') {
    const stamp = text();
    const unstaged = next() === '1';
    const original = bind().workFileSize({stamp, group: unstaged ? 'unstaged' : 'staged'});
    const match = unstaged && /^\d+:(\d+)$/.exec(stamp);
    if (match && BigInt(match[1]) > 2n ** 53n) return ['KD-1', String(2 ** 53)];
    return ['Node', String(original ?? -1)];
  }
  assert.equal(op, 'files');
  const folder = text(), title = text();
  const paths = array(text);
  const counted = array(() => next() === '1');
  const added = array(() => BigInt(next()));
  const removed = array(() => BigInt(next()));
  const count = Math.min(paths.length, counted.length, added.length, removed.length);
  const files = Array.from({length: count}, (_, i) => ({
    path: paths[i], counted: counted[i], added: added[i], removed: removed[i],
  }));
  return ['Node', bind(key => {
    assert.equal(key, 'composer.mention.changesTurn');
    return title;
  }).turnFilesMarkdown(folder, files)];
}

for (const row of readFileSync(0, 'utf8').split('\n').filter(Boolean)) {
  const [kind, value] = evaluate(row);
  console.log(kind + '\t' + (Buffer.from(value).toString('hex') || '-'));
}
