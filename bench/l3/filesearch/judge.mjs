const pinnedRanges = [
  [
    11,
    [
      "const MAX_MATCHES = 200;",
      "const RECENT_FILES = 100;"
    ]
  ],
  [
    14,
    [
      "function comparable(value: string): string { return value.normalize('NFC').toLocaleLowerCase().split(sep).join('/'); }"
    ]
  ],
  [
    17,
    [
      "function byCodeUnits(a: string, b: string): number { return a < b ? -1 : a > b ? 1 : 0; }"
    ]
  ],
  [
    26,
    [
      "  const terms = comparable(query.replace(/\\\\/g, '/')).split(/\\s+/).filter(Boolean);"
    ]
  ],
  [
    59,
    [
      "function matches(file: ScannedFile, terms: string[]): boolean {",
      "  return !terms.length || terms.every(term => comparable(file.relative).includes(term));",
      "}"
    ]
  ],
  [
    64,
    [
      "function pickCandidates<T extends ScannedFile>(found: T[], terms: string[]): { candidates: T[]; cut: WorkspaceListing['cut'] } {",
      "  if (!terms.length) return { candidates: found, cut: undefined };",
      "  // \ud30c\uc77c\uba85 \uc77c\uce58\ub294 \ud6c4\ubcf4\ub9c8\ub2e4 \ud55c \ubc88\ub9cc \uacc4\uc0b0\ud574 \ube44\uad50\uc5d0\uc11c \uc7ac\uc0ac\uc6a9\ud55c\ub2e4. \ub9c8\uc9c0\ub9c9 \ub3d9\ub960\uc740 relative \ucf54\ub4dc \ub2e8\uc704 \ube44\uad50\ub85c \uac00\ub824 \uc785\ub825 \uc21c\uc11c\uc5d0 \uae30\ub300\uc9c0 \uc54a\ub294\ub2e4.",
      "  const ranked = found.map(file => ({ file, hit: Number(terms.every(term => comparable(file.name).includes(term))) }));",
      "  ranked.sort((a, b) => b.hit - a.hit || a.file.relative.length - b.file.relative.length || a.file.relative.localeCompare(b.file.relative) || byCodeUnits(a.file.relative, b.file.relative));",
      "  const sorted = ranked.map(entry => entry.file);",
      "  return sorted.length > MAX_MATCHES ? { candidates: sorted.slice(0, MAX_MATCHES), cut: 'matches' } : { candidates: sorted, cut: undefined };",
      "}"
    ]
  ],
  [
    76,
    [
      "function finishListing(root: string, terms: string[], items: ListedItem[], truncated: boolean, cutBefore: WorkspaceListing['cut']): WorkspaceListing {",
      "  let cut = cutBefore;",
      "  if (terms.length) items.sort((a, b) => a.order - b.order);",
      "  else {",
      "    items.sort((a, b) => b.modifiedMs - a.modifiedMs || a.relative.localeCompare(b.relative) || byCodeUnits(a.relative, b.relative));",
      "    if (items.length > RECENT_FILES) { items.length = RECENT_FILES; cut = 'recent'; }",
      "  }",
      "  const listing: WorkspaceListing = { root, truncated, items: items.map(({ order: _order, modifiedMs: _modified, ...file }) => file) };",
      "  if (cut) { listing.cut = cut; listing.limit = cut === 'recent' ? RECENT_FILES : MAX_MATCHES; }",
      "  return listing;",
      "}"
    ]
  ],
  [
    89,
    [
      "function answerFromIndex(root: string, terms: string[], files: IndexedFile[]): WorkspaceListing {",
      "  const picked = pickCandidates(files.filter(file => matches(file, terms)), terms);",
      "  const items = picked.candidates.map((file, order): ListedItem => ({ path: file.path, relative: file.relative, name: file.name,",
      "    size: file.size, modifiedAt: file.modifiedAt, order, modifiedMs: file.modifiedMs }));",
      "  return finishListing(root, terms, items, picked.cut !== undefined, picked.cut);",
      "}"
    ]
  ]
];

import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const source = 'src/backend/workspace-files.ts';
const cutCode = cut => ({ undefined: 0, matches: 1, recent: 2 })[String(cut)];
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const bits = new DataView(new ArrayBuffer(8));
function mtimeKey(value) {
  assert(Number.isFinite(value));
  bits.setFloat64(0, value);
  const signed = bits.getBigInt64(0);
  return signed < 0n ? -(signed & 0x7fffffffffffffffn) : signed;
}

async function prepare(work, copy, seed, random) {
  const actual = readFileSync(join(copy, source), 'utf8').split(/\r?\n/);
  const blocks = pinnedRanges.map(([first, lines]) => {
    for (const [offset, line] of lines.entries()) {
      assert.equal(actual[first + offset - 1], line, source + ':' + (first + offset));
    }
    const block = lines.join('\n');
    return first === 26 ? 'function splitTerms(query: string) {\n' + block + '\nreturn terms;\n}' : block;
  });
  // LMAP-O: strip types from the checked excerpts without loading the original imports.
  const module = join(work, 'pinned-search.mjs');
  const ts = "const sep = '/';\n" + blocks.join('\n') +
    '\nexport { comparable, byCodeUnits, splitTerms, matches, pickCandidates, finishListing, answerFromIndex };';
  writeFileSync(module, stripTypeScriptTypes(ts));
  const { comparable, byCodeUnits, splitTerms, matches, pickCandidates, finishListing, answerFromIndex } =
    await import(pathToFileURL(module).href);
  const fixtures = [];
  function fixture(label, query, rows) {
    const files = rows.map(([relative, name, modifiedMs, order], i) => ({
      relative, name, modifiedMs, order, path: String(i), size: 0, modifiedAt: '',
    }));
    const byRelative = (a, b) => a.relative.localeCompare(b.relative) || byCodeUnits(a.relative, b.relative);
    const rank = [];
    const sorted = files.slice().sort(byRelative);
    let group = 0;
    for (let i = 0; i < sorted.length; ++i) {
      if (i && byRelative(sorted[i - 1], sorted[i])) ++group;
      rank[Number(sorted[i].path)] = group;
    }
    const comparableQuery = comparable(query.replace(/\\/g, '/'));
    const input = [files.length, hex(comparableQuery), ...files.flatMap(file => [
      hex(comparable(file.name)), hex(comparable(file.relative)), file.relative.length,
      rank[Number(file.path)], mtimeKey(file.modifiedMs), file.order,
    ])].join(' ');
    const terms = splitTerms(query);
    const picked = pickCandidates(files.filter(file => matches(file, terms)), terms);
    const search = finishListing('/', ['search'], files.slice(), false, undefined);
    const recent = finishListing('/', [], files.slice(), false, undefined);
    const answer = answerFromIndex('/', terms, files);
    assert.equal(answer.truncated, picked.cut !== undefined);
    const ids = xs => xs.map(file => Number(file.path));
    fixtures.push({ label, input, expected: [
      [...ids(picked.candidates), cutCode(picked.cut)], ids(search.items),
      [...ids(recent.items), cutCode(recent.cut)], [...ids(answer.items), cutCode(answer.cut)],
    ] });
  }

  const named = [
    ['A\u030a/REPORT.TXT', 'REPORT.TXT', -0.5, 4],
    ['Z/REPORT.TXT', 'REPORT.TXT', -0.25, -4],
    ['É/REPORT.TXT', 'REPORT.TXT', 0.125, 4],
    ['E\u0301/REPORT.TXT', 'REPORT.TXT', 0.125, -4],
    ['Z/REPORT.TXT', 'REPORT.TXT', -0.25, 4],
    ['report/a', 'a', 0, 0],
    ['long/folder/report.TXT', 'report.TXT', -0, 0],
    ['emoji/🦊report', '🦊report', 0.5, 1],
    ['emoji/a🦊/report', 'report', 0.5, 1],
    ['a\u0085report', 'a\u0085report', -0.125, 1],
    ['a\u180ereport', 'a\u180ereport', -0.125, 1],
    ['', '', 0, 0],
  ];
  fixture('empty index', '', []);
  fixture('empty index with terms', 'report', []);
  fixture('name hits, NFD lengths and rank ties', 'REPORT', named);
  fixture('separator and NFC', 'E\u0301\\REPORT', named);
  fixture('negative and fractional timestamps', '', named);
  fixture('no match', 'not-present', named);
  fixture('last byte alignment', '🦊report', named);
  fixture('U+0085 is not JS space', 'a\u0085report', named);
  fixture('U+180E is not JS space', 'a\u180ereport', named);
  const spaces = [
    '\t', '\n', '\v', '\f', '\r', ' ', '\u00a0', '\u1680',
    ...Array.from({ length: 11 }, (_, i) => String.fromCharCode(0x2000 + i)),
    '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff',
  ];
  for (const space of spaces) {
    fixture('whitespace U+' + space.charCodeAt(0).toString(16), space + 'RePoRt' + space + space + 'txt' + space, named);
  }
  fixture('all whitespace', spaces.join(''), named);
  for (const n of [99, 100, 101, 102, 199, 200, 201, 202, 257]) {
    const rows = Array.from({ length: n }, (_, i) => [
      'folder' + i % 7 + '/report', 'report', (i % 5 - 2) / 8, (n - i) % 11,
    ]);
    fixture('match limit ' + n, 'folder report', rows);
    fixture('recent limit ' + n, '', rows);
  }

  for (const n of [200, 201]) {
    const rows = Array.from({ length: 260 }, (_, i) => [
      i < n ? 'folder/report' : 'folder/skip', i < n ? 'report' : 'skip', i / 16, i % 3,
    ]);
    fixture('filtered match limit ' + n, 'report folder', rows);
    fixture('uncapped whitespace pick ' + n, spaces.join(''), rows);
  }

  let state = Number(seed) >>> 0;
  function next(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
  }
  const words = ['report', 'REPORT', 'İ', '🦊', 'É', 'e\u0301', 'a', 'Z', '', 'a\u0085b', 'Σ'];
  const choose = list => list[next(list.length)];
  for (let i = 0; i < Number(random); ++i) {
    const rows = Array.from({ length: next(i % 9 === 0 ? 260 : 40) }, () => {
      const name = choose(words);
      return [choose(words) + '/' + name, name, (next(65) - 32) / 16, next(13) - 6];
    });
    const query = choose(words) + choose(['', ...spaces, '\\']) + choose(['', '', ...words]);
    fixture('random ' + i, query, rows);
  }
  writeFileSync(join(work, 'cases.txt'), fixtures.map(f => f.input).join('\n') + '\n');
  writeFileSync(join(work, 'expected.json'), JSON.stringify(fixtures.map(({ label, expected }) => ({ label, expected }))));
  console.log(fixtures.length + ' cases, four entries per case');
}

function check(work, output) {
  const expected = JSON.parse(readFileSync(join(work, 'expected.json'), 'utf8'));
  const actual = readFileSync(output, 'utf8').trimEnd().split('\n').map(line => JSON.parse(line));
  assert.equal(actual.length, expected.length);
  let differences = 0;
  for (const [i, { label, expected: entries }] of expected.entries()) {
    assert.equal(actual[i].length, entries.length);
    for (const [k, entry] of entries.entries()) {
      if (JSON.stringify(actual[i][k]) !== JSON.stringify(entry)) {
        if (differences < 3) console.log(label + ', entry ' + k + ': expected ' +
          JSON.stringify(entry).slice(0, 160) + ', got ' + JSON.stringify(actual[i][k]).slice(0, 160));
        ++differences;
      }
    }
  }
  console.log(expected.length * 4 + ' comparisons, ' + differences + ' differences');
  process.exitCode = differences ? 1 : 0;
}

const [mode, work, arg, ...rest] = process.argv.slice(2);
if (mode === 'prepare') await prepare(work, arg, ...rest);
else if (mode === 'check') check(work, arg);
else throw new Error('Unknown judge mode: ' + mode);
