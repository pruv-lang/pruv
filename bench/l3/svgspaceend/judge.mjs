import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, posix } from 'node:path';

const [root, mode, replayFile] = process.argv.slice(2);
const require = createRequire(import.meta.url);
const ts = require(process.env.GROK_TS_TRANSPILER || 'typescript');
const target = 'src/desktop/theme/icon-import.ts';
const source = readFileSync(join(root, target), 'utf8');
const walk = /while \(at < text\.length && (\/\\s\/).test\(text\[at\]\)\) at\+\+;/g;
const walks = [...source.matchAll(walk)];
assert.equal(walks.length, 2);
const re = new RegExp(walks[0][1].slice(1, -1));
const unitsOf = text => Array.from({ length: text.length }, (_, i) => text.charCodeAt(i));
const row = (units, start) => [start, ...units].join(' ');
const output = (start, end) => `${end} ${+(end > start)}`;
const oracle = new Function('text', 'at', `${walks[0][0]} return at;`);

function parser(candidate) {
  const modules = new Map();
  function load(path) {
    if (modules.has(path)) return modules.get(path);
    let text = path === target ? source : readFileSync(join(root, path), 'utf8');
    if (path === target) {
      if (candidate) text = text.replace(walk, 'at = advance(text, at);');
      text += '\nexport { importOne };';
    }
    const js = ts.transpileModule(text, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
      fileName: path,
    }).outputText;
    const exports = {};
    modules.set(path, exports);
    new Function('require', 'exports', 'advance', js)(
      spec => load(posix.normalize(posix.join(posix.dirname(path), spec + '.ts'))),
      exports, candidate,
    );
    return exports;
  }
  return load(target).importOne;
}

const svg = [
  ['minimal', '<svg viewBox="0 0 24 24"><path d="M0 0 L2 2"/></svg>', true],
  ['comments', '\t<!-- lead --><svg viewBox="0 0 24 24">\n<!-- between --><path d="M0 0 L2 2"/>\uFEFF </svg><!--tail-->\r', true],
  ['around equals', '<svg\uFEFFviewBox\t=\n "0 0 24 24" \u2028><path d \u2029=\u00a0"M0 0 L2 2" /></svg\t>', true],
  ['adjacent attributes', '<svg viewBox="0 0 24 24"fill="none"><path d="M0 0 L2 2"/></svg>', false],
  ['NEL separator', '<svg\u0085viewBox="0 0 24 24"><path d="M0 0 L2 2"/></svg>', false],
  ['zero-width separator', '<svg\u200bviewBox="0 0 24 24"><path d="M0 0 L2 2"/></svg>', false],
  ['unfinished comment', '<svg viewBox="0 0 24 24"><!--unfinished</svg>', false],
  ['trailing junk', '<svg viewBox="0 0 24 24"><path d="M0 0 L2 2"/></svg>\tX', false],
  ['inside attribute', '<svg viewBox="0 0 24 24"><path d="M0 0 L2 2" fill= "black"/></svg>', true],
  ['declaration', '<?xml version="1.0"?>\u2003<svg viewBox="0 0 24 24"><path d="M0 0 L2 2"/></svg>', true],
];
const original = parser();
const expected = svg.map(([name, text, valid]) => {
  const result = original(text);
  assert.equal(!('code' in result), valid, name);
  return result;
});

if (mode === 'replay') {
  const parts = JSON.parse(readFileSync(replayFile, 'utf8'));
  let seen = 0;
  const candidate = parser((text, start) => {
    const [input, answer] = parts[seen++];
    assert.equal(row(unitsOf(text), start), input, 'parser cursor call');
    return Number(answer.split(' ')[0]);
  });
  assert.deepEqual(svg.map(([, text]) => candidate(text)), expected);
  assert.equal(seen, parts.length);
  console.log(`${svg.length} full parser results, ${seen} native cursor calls`);
} else if (mode === 'cases') {
  const rows = [];
  const add = (text, start) => {
    const end = oracle(text, start);
    rows.push([row(unitsOf(text), start), output(start, end)]);
  };
  const singletons = Array.from({ length: 65536 }, (_, i) => String.fromCharCode(i));
  for (const singleton of singletons) {
    assert.equal(oracle(singleton, 0), Number(re.test(singleton)));
    add(singleton, 0);
  }
  const fixed = [
    ['', 0], ['abc', 3], [' \t\uFEFF', 0], ['x\t\n', 1],
    ['x\uFEFF\u00a0=', 1], ['x\u0085 ', 1], ['x\u200b ', 1],
    [' \ud800 ', 0], [' \udfff ', 0], [' \ud83d\ude00 ', 0],
    ['\ud83d\ude00\tX', 1], ['\ud83d\ude00\tX', 2],
    ['X' + ' '.repeat(8192) + '<', 1], ['\n>', 0],
  ];
  for (const [text, start] of fixed) add(text, start);

  const spaces = singletons.filter(unit => re.test(unit));
  let seed = 0xa711c0de;
  const next = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0);
  for (let i = 0; i < 20000; i++) {
    const prefix = 'X'.repeat((next() >>> 16) % 10);
    const count = (next() >>> 16) % 80;
    let text = prefix;
    for (let j = 0; j < count; j++) text += spaces[(next() >>> 16) % spaces.length];
    if (i % 3) text += singletons[next() >>> 16] + '\uFEFFx';
    add(text, prefix.length);
  }

  const traced = [];
  const instrumented = parser((text, start) => {
    add(text, start);
    traced.push(rows.at(-1));
    return oracle(text, start);
  });
  assert.deepEqual(svg.map(([, text]) => instrumented(text)), expected);
  const mutants = [
    ['omit BOM', '\uFEFF>', (unit) => unit !== '\uFEFF' && re.test(unit), false],
    ['accept NEL', '\u0085>', (unit) => unit === '\u0085' || re.test(unit), false],
    ['consume delimiter', ' >', (unit) => re.test(unit), true],
  ];
  for (const [name, text, predicate, consume] of mutants) {
    let at = 0;
    while (at < text.length && predicate(text[at])) at++;
    if (consume && at < text.length) at++;
    assert.notEqual(at, oracle(text, 0), name);
  }
  console.log(JSON.stringify({ rows, traceCount: traced.length, fixed: fixed.length,
    singletons: singletons.length, random: 20000, svg: svg.length, mutants: mutants.map(m => m[0]) }));
} else {
  throw new Error('expected cases or replay');
}
