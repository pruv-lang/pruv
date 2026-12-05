import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, seed, randomCount] = process.argv.slice(2);
const excerpts = [
  [
    "activity-kinds.ts",
    [
      [
        10,
        [
          "const ORDER: KindGroup[] = ['changed', 'command', 'read', 'app', 'delegate', 'web'];"
        ]
      ],
      [
        13,
        [
          "const OPEN_BY_DEFAULT = new Set<KindGroup>(['changed']);"
        ]
      ],
      [
        15,
        [
          "export function kindGroupOf(activity: Activity): KindGroup {",
          "  switch (activity.kind) {",
          "    case 'file-change': return 'changed';",
          "    case 'web-search': return 'web';",
          "    case 'agent': return 'delegate';",
          "    // \ub9cc\ub4e0 \uadf8\ub9bc(\uc0dd\uc131 \ubb38\uad6c \ud0a4\uac00 \uc788\uc74c)\ub9cc \uc571 \ub3d9\uc791. \uc5f4\uc5b4 \ubcf8 \uadf8\ub9bc\uc740 \uc61b \uae30\ub85d(\uacbd\ub85c \uce78 \uc5c6\uc74c)\ub3c4 \uc77d\uc740 \uac83.",
          "    case 'image': return activity.titleI18n ? 'app' : 'read';",
          "    case 'command': case 'tool': return activity.action === 'read' || activity.action === 'search' || activity.action === 'list' ? 'read' : activity.kind === 'command' ? 'command' : 'app';",
          "    default: return 'app';",
          "  }",
          "}"
        ]
      ],
      [
        59,
        [
          "export function activityFilePath(activity: Activity): string | undefined {",
          "  const path = (activity as Activity & { path?: unknown }).path;",
          "  if (typeof path === 'string' && path) return path;",
          "  // \uacbd\ub85c \uce78\uc774 \uc5c6\ub294 \uc5d4\uc9c4\uc740 \uc81c\ubaa9\uc774 \ud30c\uc77c \ud558\ub098\uc758 \uc808\ub300 \uacbd\ub85c\uc77c \ub54c\ub9cc \uadf8 \uacbd\ub85c\ub85c \ubcf8\ub2e4. \uc5ec\ub7ec \ud30c\uc77c\uc774\uac70\ub098 \ubb38\uc7a5\uc774\uba74 \uc77c\ubc18 \ud589\uc774\ub2e4.",
          "  const title = activity.title.trim();",
          "  return /^(?:\\/|[A-Za-z]:[\\\\/])/.test(title) && !title.includes(', ') && !title.includes(' \u2192 ') ? title : undefined;",
          "}"
        ]
      ],
      [
        68,
        [
          "export function fileRowKey(path: string): string {",
          "  return `\\u0000file\\u0000${path}`;",
          "}"
        ]
      ],
      [
        73,
        [
          "export function collectFileRows(files: Map<string, FileRow>, activity: Activity, mark: FileRow['mark'], keyOf: (path: string) => string = path => path): boolean {",
          "  const path = activityFilePath(activity);",
          "  if (!path) return false;",
          "  const key = keyOf(path);",
          "  const file = files.get(key) ?? { path, calls: 0, last: activity, mark, counted: true };",
          "  file.calls++;",
          "  file.last = activity;",
          "  file.mark = mark;",
          "  if (!activity.diffStat) file.counted = false;",
          "  if (file.counted && activity.diffStat) {",
          "    file.stat ??= { added: 0, removed: 0 };",
          "    file.stat.added += activity.diffStat.added;",
          "    file.stat.removed += activity.diffStat.removed;",
          "  } else file.stat = undefined;",
          "  files.set(key, file);",
          "  return true;",
          "}"
        ]
      ]
    ]
  ],
  [
    "git-mark.ts",
    [
      [
        17,
        [
          "const RANK: Record<GitDirMark, number> = { '!': 3, M: 2, U: 1 };"
        ]
      ],
      [
        20,
        [
          "export function markOf(entry: Pick<ChangeEntry, 'mark' | 'kind' | 'untracked'>): GitMark {",
          "  if (entry.mark) return entry.mark;",
          "  return entry.kind === 'conflict' ? '!' : entry.kind === 'deleted' ? 'D' : entry.kind === 'added' ? (entry.untracked ? 'U' : 'A') : 'M';",
          "}"
        ]
      ],
      [
        26,
        [
          "export function dirMarkOf(mark: GitMark): GitDirMark | undefined {",
          "  return mark === 'D' ? undefined : mark === '!' ? '!' : mark === 'M' ? 'M' : 'U';",
          "}"
        ]
      ],
      [
        30,
        [
          "export function strongerDir(a: GitDirMark | undefined, b: GitDirMark | undefined): GitDirMark | undefined {",
          "  return !a ? b : !b ? a : RANK[b] > RANK[a] ? b : a;",
          "}"
        ]
      ]
    ]
  ]
];

const source = excerpts.flatMap(([file, ranges]) => {
  const pinned = readFileSync(join(lair, 'src/renderer', file), 'utf8').split(/\r?\n/);
  return ranges.flatMap(([start, lines]) => lines.map((line, i) => {
    assert.equal(pinned[start + i - 1], line, file + ':' + (start + i));
    return line;
  }));
}).join('\n');
const oracle = new Function(stripTypeScriptTypes(source).replace(/^export /gm, '') +
  '\nreturn { ORDER, OPEN_BY_DEFAULT, kindGroupOf, activityFilePath, fileRowKey, collectFileRows, RANK, markOf, dirMarkOf, strongerDir };')();

const groups = ['read', 'changed', 'command', 'app', 'delegate', 'web'];
const kinds = ['file-change', 'web-search', 'agent', 'image', 'command', 'tool', 'other'];
const actions = ['read', 'search', 'list', undefined];
const marks = [undefined, 'M', 'U', 'A', 'D', 'R', '!'];
const dirs = [undefined, 'M', 'U', '!'];
const gitKinds = ['conflict', 'deleted', 'added', 'other'];
const hex = text => Buffer.from(text).toString('hex') || '-';
const cases = [];
function add(label, args, expected) {
  cases.push({ label, input: [label, ...args].join(' '), expected: expected.map(String) });
}

for (let i = -1; i <= groups.length; i++) {
  add('order', [i], [groups.indexOf(oracle.ORDER[i])]);
  add('open', [i], [+oracle.OPEN_BY_DEFAULT.has(groups[i])]);
}
for (const [k, kind] of kinds.entries()) {
  for (const [a, action] of actions.entries()) {
    for (const titleI18n of [undefined, 'image.generated']) {
      add('group', [k, a, +Boolean(titleI18n)], [groups.indexOf(oracle.kindGroupOf({ kind, action, titleI18n }))]);
    }
  }
}
for (const [m, mark] of marks.entries()) {
  for (const [k, kind] of gitKinds.entries()) {
    for (const untracked of [false, true]) {
      add('mark', [m, k, +untracked], [marks.indexOf(oracle.markOf({ mark, kind, untracked }))]);
    }
  }
  if (mark !== undefined) add('dir', [m], [dirs.indexOf(oracle.dirMarkOf(mark))]);
}
for (const [a, first] of dirs.entries()) {
  add('rank', [a], [oracle.RANK[first] ?? 0]);
  for (const [b, second] of dirs.entries()) {
    add('stronger', [a, b], [dirs.indexOf(oracle.strongerDir(first, second))]);
  }
}

const whitespace = [...'\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
const titles = ['', '/', ' \t/', 'relative/x', 'C:', 'A:/', 'z:\\', '0:/a', '\u00e9:/a',
  '\\\\server\\share', '/a, b', '/a,b', '/x \u2192 y', '/x\u2192y', '/,', '/, ', '/x \u2192 ',
  '\u0000/a', '/nul\u0000', '/\u{1f408}\u00e9',
  ...[...whitespace, '\u0085', '\u180e'].flatMap(w => [w, w + '/a', '/a' + w, w + 'C:\\\u00e9' + w, '/a' + w + 'b'])];

function pathCase(path, title) {
  const result = oracle.activityFilePath({ path, title });
  let expected = [0, 0, 0];
  if (result !== undefined) {
    if (typeof path === 'string' && path) expected = [1, 0, 0];
    else {
      const start = Buffer.byteLength(title.slice(0, title.length - title.trimStart().length));
      expected = [2, start, start + Buffer.byteLength(result)];
    }
  }
  add('path', [hex(typeof path === 'string' ? path : ''), hex(title)], expected);
}

for (const title of titles) {
  for (const path of [undefined, '', null, 12, ' ', '/explicit, x', 'relative']) pathCase(path, title);
  add('key', [hex(title)], [hex(oracle.fileRowKey(title))]);
}

function rows(activities) {
  const files = new Map();
  const fields = [];
  activities.forEach((activity, i) => {
    activity.index = i;
    const path = oracle.activityFilePath(activity);
    const key = activity.key ?? path;
    oracle.collectFileRows(files, activity, ['ok', 'failed', 'running', 'waiting'][i % 4], () => key);
    const { diffStat } = activity;
    fields.push(hex(typeof activity.path === 'string' ? activity.path : ''), hex(activity.title),
      hex(key ?? 'ignored'), +Boolean(diffStat), diffStat?.added ?? 0, diffStat?.removed ?? 0);
  });
  const result = [...files.values()].flatMap(file => {
    const first = activities.findIndex(a => {
      const path = oracle.activityFilePath(a);
      return path !== undefined && (a.key ?? path) === (file.last.key ?? oracle.activityFilePath(file.last));
    });
    assert.equal(file.path, oracle.activityFilePath(activities[first]));
    assert.equal(file.mark, ['ok', 'failed', 'running', 'waiting'][file.last.index % 4]);
    return [first, file.calls, file.last.index, +file.counted, +Boolean(file.stat), file.stat?.added ?? 0, file.stat?.removed ?? 0];
  });
  add('rows', [activities.length, ...fields], result);
}

rows([]);
for (const title of ['', '/', '\u00a0/a\u00a0']) {
  rows([{ title }]);
  rows([{ title, path: '/field', diffStat: { added: 1000000000, removed: 0 } }]);
}
rows([
  { title: '/a', key: '', diffStat: { added: 2, removed: 3 } },
  { title: 'invalid', key: '' },
  { title: '/b', diffStat: { added: 1000000000, removed: 2 } },
  { title: '/alias', key: '' },
  { title: '/b', diffStat: { added: 1000000000, removed: 3 } },
  { title: '/a', key: '', diffStat: { added: 7, removed: 11 } },
]);
for (let column = 0; column < 6; column++) add('mismatch', [column], []);

let state = Number(seed) >>> 0;
const roll = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state * n / 2 ** 32);
};
const pick = values => values[roll(values.length)];
const pieces = [...whitespace, '\u0085', '\u180e', '/a', 'Z:\\', ', ', ' \u2192 ', 'x', '\u{1f408}', '\0'];
const randomTitle = () => Array.from({ length: roll(12) }, () => pick(pieces)).join('');
for (let i = 0; i < Number(randomCount); i++) {
  const title = randomTitle();
  pathCase(pick([undefined, 42, '', randomTitle()]), title);
  add('key', [hex(title)], [hex(oracle.fileRowKey(title))]);
  rows(Array.from({ length: roll(25) }, () => ({
    path: pick([undefined, '', 12, '/field', 'relative']),
    title: pick([randomTitle(), '/x', 'a:\\y']),
    key: pick([undefined, '', 'A', 'B', '\u{1f408}']),
    diffStat: roll(3) === 0 ? undefined : { added: roll(1000000001), removed: roll(1000000001) },
  })));
}
process.stdout.write(JSON.stringify(cases));
