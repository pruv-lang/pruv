import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { posix as path } from 'node:path';

const [memoryPath, rulesPath, ...binaries] = process.argv.slice(2);
const memory = readFileSync(memoryPath, 'utf8');
const rules = readFileSync(rulesPath, 'utf8');
const SEED = 0x414c4201;
const DIR = '/synthetic/repo/memory';

function replaceOnce(text, from, to) {
  assert.equal(text.split(from).length, 2, from);
  return text.replace(from, () => to);
}

const limits = rules.match(/^export const (?:RULE_FILE_LIMIT|TOOL_FILES_LIMIT|READ_TOTAL_LIMIT) = .*;$/gm);
assert.equal(limits.length, 3);
const constants = limits.map(line => line.replace(/^export /, '')).join('\n');
const [FILE, TOOL, TOTAL] = new Function(
  `${constants}\nreturn [RULE_FILE_LIMIT, TOOL_FILES_LIMIT, READ_TOTAL_LIMIT];`,
)();
assert.deepEqual([FILE, TOOL, TOTAL], [262_144, 40, 8_388_608]);

function declaration(name) {
  const match = memory.match(new RegExp(`^(?:async )?function ${name}\\(.*?^}$`, 'ms'));
  assert.ok(match, name);
  return match[0];
}

function compile(variant) {
  let take = declaration('takeFile');
  const sum = 'ctx.read + info.size';
  if (variant === 'oracle') {
    take = replaceOnce(take, sum, `(observe(ctx.read, info.size), ${sum})`);
  } else {
    const quota = '(ctx.perTool.get(tool) ?? 0) >= TOOL_FILES_LIMIT';
    const reject = "{ ctx.more = true; return 'budget'; }";
    const comparison = variant === 'strict' ? '>=' : '>';
    take = replaceOnce(take, `if (${quota} || ${sum} > READ_TOTAL_LIMIT) ${reject}`,
      `if (${quota}) ${reject}
  const projected = project(ctx.read, info.size);
  if (projected ${comparison} READ_TOTAL_LIMIT) ${reject}`);
    if (variant === 'success-only') {
      take = replaceOnce(take, '  ctx.read += info.size;\n', '');
      take = replaceOnce(take, '    return { text:', '    ctx.read = projected;\n    return { text:');
    } else {
      take = replaceOnce(take, 'ctx.read += info.size;', 'ctx.read = projected;');
      if (variant === 'actual-length') {
        take = replaceOnce(take, '  if (bytes.length > RULE_FILE_LIMIT)',
          '  ctx.read += bytes.length - info.size;\n  if (bytes.length > RULE_FILE_LIMIT)');
      }
    }
  }
  const fold = memory.match(/^const foldPath = .*;$/m);
  assert.ok(fold);
  const code = stripTypeScriptTypes(
    [constants, fold[0], declaration('displayOf'), take, declaration('addFile')].join('\n'),
    { mode: 'strip' },
  );
  return new Function('lstat', 'realpath', 'readFile', 'join', 'relative', 'sep', 'isAbsolute',
    'withinPath', 'slash', 'observe', 'project', `${code}\nreturn addFile;`);
}

const TOOLS = ['codex', 'claude', 'cursor'];
const ordinary = Buffer.from('note');
const invalid = Buffer.from([0xed, 0xa0, 0x80]);
const exact = Buffer.alloc(FILE, 0x61);
const grown = Buffer.alloc(FILE + 1, 0x62);

function file(name, { tool = TOOLS[0], size = ordinary.length, bytes = ordinary, event = 'file' } = {}) {
  return { name, tool, size, bytes, event };
}

function snapshot(ctx) {
  return {
    read: ctx.read, more: ctx.more,
    seen: [...ctx.seen], perTool: [...ctx.perTool],
    problems: ctx.problems.slice(), sources: ctx.sources.slice(),
  };
}

function withinPath(root, candidate, inclusive) {
  const relative = path.relative(root, candidate);
  return relative === '' ? inclusive :
    relative !== '..' && !relative.startsWith('../') && !path.isAbsolute(relative);
}

async function runCase(factory, { files, read = 0, counts = [], platform = 'linux' }, observe, project) {
  const ctx = {
    input: { folder: '/synthetic/repo', home: '/synthetic', platform },
    read, more: false, seen: new Set(), perTool: new Map(counts), problems: [], sources: [],
  };
  const timeline = [];
  let current;
  const record = (operation, filePath) => timeline.push([operation, filePath, ctx.read]);
  const addFile = factory(
    async filePath => {
      record('lstat', filePath);
      if (current.event === 'lstat-failure') throw new Error('scripted lstat');
      return { size: current.size, isSymbolicLink: () => current.event === 'link',
        isFile: () => current.event !== 'directory' };
    },
    async filePath => {
      record('realpath', filePath);
      if (current.event === 'realpath-failure') throw new Error('scripted realpath');
      return current.event === 'outside' ? '/elsewhere/note.md' : filePath;
    },
    async filePath => {
      record('readFile', filePath);
      if (current.event === 'read-failure') throw new Error('scripted read');
      return current.bytes;
    },
    path.join, path.relative, path.sep, path.isAbsolute, withinPath, value => value, observe, project,
  );
  const convert = text => ({ items: text ? [{ text }] : [], more: false });
  for (current of files) {
    await addFile(ctx, current.tool, 'repo', DIR, current.name, convert);
    timeline.push(['after', current.name, snapshot(ctx)]);
  }
  return timeline;
}

const failure = file('failed.md', { size: 23, event: 'read-failure' });
const invalidUtf8 = file('invalid.md', { size: 11, bytes: invalid });
const growth = file('growth.md', { size: 1, bytes: grown });
const accepted = (count, tool = TOOLS[0]) =>
  Array.from({ length: count }, (_, i) => file(`accepted-${i}.md`, { tool }));
const filling = Array.from({ length: TOTAL / FILE }, (_, i) => file(`fill-${i}.md`, {
  size: FILE, bytes: i === 0 ? exact : ordinary,
}));
const retry = file('retry.md', { tool: TOOLS[1], size: 1 });
const fixed = [
  { files: [...accepted(39), file('fortieth.md'), file('forty-first.md'),
    file('big-at-limit.md', { size: FILE + 1 }), file('other-tool.md', { tool: TOOLS[1] })] },
  { files: [...filling, retry, file('zero-at-full.md', { size: 0, bytes: Buffer.alloc(0), tool: TOOLS[2] }), retry] },
  { read: TOTAL - 1, files: [file('one-over.md', { size: 2 }), file('exact-total.md', { size: 1 })] },
  { files: [failure, invalidUtf8, growth, file('other-tool.md', { tool: TOOLS[1] }), failure] },
  { read: TOTAL - failure.size - 1, files: [failure,
    file('fits-after-failure.md', { tool: TOOLS[1], size: 1 }), retry] },
  { read: TOTAL - 1, files: [growth, file('denied-because-of-growth.md', { size: 1 })] },
  { files: [file('too-large.md', { size: FILE + 1 }), file('link.md', { event: 'link' }),
    file('dir.md', { event: 'directory' }), file('outside.md', { event: 'outside' }),
    file('missing.md', { event: 'lstat-failure' }), file('bad-realpath.md', { event: 'realpath-failure' }),
    file('bom.md', { size: 8, bytes: Buffer.from('\ufeff\ufeffok') })] },
  { platform: 'darwin', files: [file('Memory.md'), file('memory.md', { tool: TOOLS[1] })] },
];

let state = SEED;
function random(bound) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % bound;
}
const events = ['file', 'file', 'file', 'link', 'outside', 'realpath-failure', 'read-failure', 'lstat-failure'];
const sizes = [0, 1, 2, 4, 5, 8, 11, FILE - 1, FILE, FILE + 1];
const generated = Array.from({ length: 20_000 }, () => {
  const read = random(2) ? random(TOTAL + 1) : TOTAL - sizes[random(9)];
  const counts = TOOLS.map(tool => [tool, TOOL - random(4)]);
  const files = Array.from({ length: 2 + random(5) }, () => file(`memory-${random(5)}.md`, {
    tool: TOOLS[random(TOOLS.length)], size: sizes[random(sizes.length)],
    event: events[random(events.length)], bytes: random(4) ? ordinary : invalid,
  }));
  return { read, counts, files };
});

const pairs = new Set([`0 0`, `${TOTAL} 0`, `${TOTAL} ${FILE}`]);
const observe = (used, charge) => pairs.add(`${used} ${charge}`);
const cases = fixed.concat(generated);
const oracle = compile('oracle');
const expected = [];
for (const test of cases) expected.push(await runCase(oracle, test, observe));

const after = (index, name) => expected[index].findLast(entry => entry[0] === 'after' && entry[1] === name)[2];
const reads = index => expected[index].filter(entry => entry[0] === 'readFile');
assert.equal(after(0, 'fortieth.md').perTool[0][1], TOOL);
assert.equal(after(0, 'forty-first.md').more, true);
assert.equal(after(0, 'big-at-limit.md').problems[0].code, 'too-large');
assert.equal(after(1, 'retry.md').read, TOTAL);
assert.ok(!after(1, 'retry.md').seen.some(key => key.endsWith('/retry.md')));
assert.equal(expected[1].filter(entry => entry[0] === 'lstat' && entry[1].endsWith('/retry.md')).length, 2);
assert.equal(reads(1).at(-1)[1], `${DIR}/zero-at-full.md`);
assert.equal(after(2, 'one-over.md').read, TOTAL - 1);
assert.equal(after(2, 'exact-total.md').read, TOTAL);
assert.deepEqual(reads(3).map(entry => entry[2]), [23, 34, 35, 39]);
assert.deepEqual(after(3, 'other-tool.md').problems.map(problem => problem.code),
  ['unreadable', 'not-utf8', 'too-large']);
assert.deepEqual(after(3, 'other-tool.md').perTool, [[TOOLS[1], 1]]);
assert.equal(after(4, 'fits-after-failure.md').read, TOTAL);
assert.equal(after(6, 'bom.md').sources[0].items[0].text, 'ok');

const input = [...pairs];
const payload = input.join('\n') + '\n';
const native = compile('native');
for (const binary of binaries) {
  const result = spawnSync(binary, { encoding: 'utf8', input: payload, maxBuffer: 16 * 1024 * 1024 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  const lines = result.stdout.trim().split('\n');
  assert.equal(lines.length, input.length);
  const totals = new Map();
  for (const [index, key] of input.entries()) {
    const [used, charge] = key.split(' ').map(Number);
    const value = Number(lines[index]);
    assert.equal(value, used + charge, key);
    totals.set(key, value);
  }
  const lookup = (used, charge) => {
    const key = `${used} ${charge}`;
    assert.ok(totals.has(key), `missing native projection: ${key}`);
    return totals.get(key);
  };
  for (const [index, test] of cases.entries()) {
    assert.deepEqual(await runCase(native, test, () => {}, lookup), expected[index],
      `${binary} case ${index}`);
  }
}

for (const [mutant, witness] of [['actual-length', 1], ['success-only', 3], ['strict', 2]]) {
  const actual = await runCase(compile(mutant), fixed[witness], () => {}, (used, size) => used + size);
  assert.notDeepEqual(actual, expected[witness], mutant);
  console.log(`killed ${mutant}: fixed case ${witness}`);
}
console.log(`ALB: ${fixed.length} fixed + ${generated.length} generated (seed 0x${SEED.toString(16)}), ${input.length} scalar pairs, ${binaries.length} lanes`);
