import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

// The pinned TS lines (the cache, hasResultArea, autoReadIds, isLong, SHELL_WRAP / displayTarget and the whole of
// activitySection) run as they are, with the two shared constants. Only the DOM helpers are replaced: `node` builds a
// plain tree and `resultText` returns its key and arguments, so the judge reads the counts and runs back from the tree.
const body = (path, ranges) => ranges.map(range => pin[path][range].join('\n')).join('\n');
const code = [
  body('src/shared/turn-diff.ts', ['31:31', '33:33']),
  body('src/shared/schedule-lists.ts', ['19:20']),
  body('src/renderer/delegation-result.ts', ['15:20', '32:33', '73:76', '80:98', '117:117', '123:140', '142:147', '266:273', '279:324']),
].join('\n').replace(/^export /gm, '');

function node(tag, cls = '', text = '') {
  return { tag, cls, text, title: '', children: [], append(...kids) { this.children.push(...kids); } };
}
const resultText = (key, args) => (args === undefined ? key : `${key}|${JSON.stringify(args)}`);

// Every case runs on a freshly built module (empty cache).
function fresh() {
  return runInNewContext(stripTypeScriptTypes(`
  (() => {
    ${code}
    return { hasResultArea, cacheGet, cachePut, autoReadIds, isLong, displayTarget, activitySection,
      cache: () => cache, chars: () => cacheChars, KINDS: WORKER_ACTIVITY_KINDS, STATES: WORKER_ACTIVITY_STATES, MODES: RESULT_AREA_MODES };
  })()
`), { node, resultText });
}

const SEP = '\u001f';
const hex = text => Buffer.from(text, 'utf8').toString('hex');
const ALL_MODES = ['research', 'generate', 'command', 'write', 'check'];

function judgeCache(ops) {
  const m = fresh();
  const out = [];
  for (const op of ops) {
    if (op[0] === 'P') {
      const [, key, chars] = op;
      const before = [...m.cache().keys()];
      m.cachePut(key, { text: { length: chars } });
      const after = new Set(m.cache().keys());
      out.push('P' + before.filter(k => k !== key && !after.has(k)).join(','));
    } else {
      out.push('G' + (m.cacheGet(op[1]) ? 1 : 0));
    }
    out.push('R' + [...m.cache().entries()].map(([k, e]) => `${k}:${e.text.length}`).join(',') + ';' + m.chars());
  }
  return { out: out.join(SEP) };
}

function judgeAuto(items) {
  const m = fresh();
  const list = items.map((it, k) => ({ id: 'i' + k, status: it.status, hasResult: it.hasResult, completedAt: it.completedAt, mode: it.mode }));
  const facts = list.map(it => {
    const at = Date.parse(it.completedAt);
    return {
      completed: it.status === 'completed',
      hasResult: Boolean(it.hasResult),
      set: Boolean(it.completedAt),
      mode: ALL_MODES.indexOf(it.mode),
      at: Number.isFinite(at) ? at : null,
    };
  });
  const area = list.map(it => (m.hasResultArea(it) ? 1 : 0)).join('');
  const ids = [...m.autoReadIds(list)].map(id => id.slice(1));
  return { out: ['H' + area, 'A' + ids.join(',')].join(SEP), facts };
}

function judgeGroup(acts) {
  const m = fresh();
  const list = acts.map((a, k) => {
    const entry = { id: 'a' + k, kind: m.KINDS[a.kind], tool: a.tool, state: m.STATES[a.state], at: '' };
    if (a.target !== null) entry.target = a.target;
    if (a.output !== null) entry.outputTail = a.output;
    if (a.exit !== null) entry.exitCode = a.exit;
    return entry;
  });
  const facts = list.map(e => ({
    target: e.target ?? e.tool,
    output: Boolean(e.outputTail),
    exit: typeof e.exitCode === 'number',
  }));
  const counts = m.KINDS.map(() => 0);
  const runs = [];
  let failed = 0;
  const result = m.activitySection(list);
  if (list.length) {
    assert.equal(result.length, 4);
    const [, chips, , log] = result;
    for (const chip of chips.children) {
      const [key, json] = chip.text.split('|');
      assert.equal(key, 'result.deleg.activity.count');
      const args = JSON.parse(json);
      if (chip.cls.includes('is-error')) {
        assert.equal(args.name, 'result.deleg.activity.failed');
        failed = args.n;
      } else {
        counts[m.KINDS.indexOf(args.name.slice('result.deleg.activity.kind.'.length))] = args.n;
      }
    }
    let at = 0;
    for (const li of log.children[1].children) {
      const line = li.children[0];
      const [state, kind, target] = line.children;
      const exit = line.children.find(c => c.cls === 'ld-activity-exit' && c.text.startsWith('×'));
      const n = exit ? Number(exit.text.slice(1)) : 1;
      // The row stands for entries at .. at+n-1; its first entry has the row's state, kind and target.
      const first = list[at];
      assert.equal(li.cls, `ld-activity is-${first.state}`);
      assert.equal(state.text, `result.deleg.activity.state.${first.state}`);
      assert.equal(kind.text, `result.deleg.activity.kind.${first.kind}`);
      assert.equal(target.title, first.target ?? first.tool);
      runs.push(`${at}:${n}`);
      at += n;
    }
    assert.equal(at, list.length);
  } else {
    assert.equal(result.length, 0);
  }
  return { out: 'G' + runs.join(',') + '|' + counts.join(',') + '|' + failed, facts };
}

function judge(c) {
  switch (c.k) {
    case 'cache': return judgeCache(c.ops);
    case 'auto': return judgeAuto(c.items);
    case 'long': return { out: 'L' + (fresh().isLong(c.text) ? 1 : 0) };
    case 'display': return { out: 'D' + hex(fresh().displayTarget(c.text)) };
    case 'group': return judgeGroup(c.acts);
    default: throw new Error(c.k);
  }
}

const m0 = fresh();
assert.deepEqual([...m0.KINDS], ['read', 'search', 'list', 'command', 'web', 'edit', 'other']);
assert.deepEqual([...m0.STATES], ['started', 'ok', 'error', 'unknown']);
assert.deepEqual([...m0.MODES], ['research', 'generate', 'check']);
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(JSON.stringify(judge(c)));
