// R-7-9a-d on the engine-import package (pkgs/engineimport). Run by check.py with UV_THREADPOOL_SIZE=1.
// argv: the default addon and the addon with --napi-async inspect and codex_page.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const sync = require(process.argv[2]);
const lazy = require(process.argv[3]);
const SHADOW = path.resolve(__dirname, '../../../bench/l3/engineimport');  // the case generator
const KiB = 1024;
const MiB = 1024 * KiB;
const PATHS = {
  claude: '/home/projects/-work/abc.jsonl',
  qwen: '/home/projects/-work/chats/abc.jsonl',
  grok: '/home/sessions/%2Fwork/abc',
};
const ENGINES = new Set(['claude', 'qwen', 'grok', 'codex', 'opencode']);
const invalid = { code: 'InvalidArg' };
// The limits passed on every call.
const HOST_LIMITS = { window: 8 * MiB, line: MiB, turns: 200, reply: 32 * KiB, total: 2 * MiB, head: 64 * KiB, items: 30, text: 200 };
let gen;
let dir;

// The harness inputs: the selected spans of the file, the metadata and the activity record.
function inputs(c) {
  const file = path.join(dir, c.name);
  fs.writeFileSync(file, c.input);
  const active = c.active ? Buffer.from(JSON.stringify(c.active)) : Buffer.alloc(0);
  return { file, meta: c.meta, active, size: c.input.length };
}

function rest(c, size, now = gen.NOW, lim = HOST_LIMITS) {
  return [73, gen.FOLDER, gen.THREAD, PATHS[c.engine] ?? '', gen.MTIME, now, size, lim];
}

function syncInspect(c, x, now) {
  const { prefix, suffix } = sync.ranges(c.engine, x.size, HOST_LIMITS);
  const b = Buffer.concat([c.input.subarray(0, prefix), c.input.subarray(c.input.length - suffix)]);
  return sync.inspect(c.engine, b, x.meta, x.active, ...rest(c, x.size, now));
}

// The asynchronous build reads the spans into PruvBytes without a JS copy.
async function lazyRead(c, x) {
  const { prefix, suffix } = lazy.ranges(c.engine, x.size, HOST_LIMITS);
  const read = await lazy.readPruvBytes(x.file, { head: prefix, tail: suffix });
  assert.equal(read.size, x.size);
  assert.equal(read.bytes.byteLength, prefix + suffix);
  return read;
}

function lazyParse(c, x, read, now) {
  return lazy.inspect(c.engine, read.bytes, lazy.copyPruvBytes(x.meta), lazy.copyPruvBytes(x.active),
    ...rest(c, read.size, now));
}

async function lazyInspect(c, x, now) {
  return lazyParse(c, x, await lazyRead(c, x), now);
}

// The caller's limits: the applied values come back, a value above a ceiling is rejected by name and
// every entry refuses it, and smaller limits change the read.
function limits() {
  const over = { ...HOST_LIMITS, window: 16 * MiB + 1 };
  for (const mod of [sync, lazy]) {
    assert.deepEqual(mod.effectiveLimits(HOST_LIMITS), { applied: HOST_LIMITS, rejected: '' });
    assert.deepEqual(mod.effectiveLimits(over), { applied: over, rejected: 'window' });
    assert.equal(mod.effectiveLimits({ ...HOST_LIMITS, line: 4096 }).rejected, 'line');
    assert.equal(mod.effectiveLimits({ ...HOST_LIMITS, text: 0 }).rejected, 'text');
    assert.throws(() => mod.ranges('claude', 10, over), invalid);
    assert.throws(() => mod.codexStart(Buffer.from('{}'), gen.FOLDER, gen.THREAD, over), invalid);
    assert.deepEqual(mod.ranges('claude', 3 * MiB, { ...HOST_LIMITS, window: MiB, head: KiB }), { prefix: KiB, suffix: MiB });
  }
  let checked = 0;
  for (const c of gen.generateCases()) {
    if (c.engine !== 'claude') continue;
    const b = c.input;
    const full = sync.inspect('claude', b, c.meta, Buffer.alloc(0), ...rest(c, b.length));
    if (full.read.error !== '' || full.read.turns.length < 3) continue;
    assert.throws(() => sync.inspect('claude', b, c.meta, Buffer.alloc(0), ...rest(c, b.length, gen.NOW, { ...HOST_LIMITS, turns: 0 })), invalid);
    const two = sync.inspect('claude', b, c.meta, Buffer.alloc(0), ...rest(c, b.length, gen.NOW, { ...HOST_LIMITS, turns: 2 }));
    assert.equal(two.read.turns.length, 2, c.name);
    assert.deepEqual(two.read.turns, full.read.turns.slice(-2), c.name);
    assert.equal(two.read.omitted, true, c.name);
    checked += 1;
  }
  assert.ok(checked > 0);
  return checked;
}

// Each limit at min-1, min, max and max+1: the value outside the range is rejected by name and every entry
// refuses it, the value inside is accepted.
const RANGE = {
  window: [1, 16 * MiB], line: [8192, 16 * MiB], turns: [1, 100000], reply: [1, 16 * MiB],
  total: [1, 256 * MiB], head: [1, 16 * MiB], items: [1, 100000], text: [1, 100000],
};

function fields() {
  const dir = [...gen.generateCases()].find(c => c.engine === 'directory');
  const head = Buffer.from('{"type":"user","cwd":"/work"}\n');
  let checked = 0;
  for (const mod of [sync, lazy]) {
    for (const [name, [lo, hi]] of Object.entries(RANGE)) {
      for (const v of [lo - 1, lo, hi, hi + 1]) {
        const lim = { ...HOST_LIMITS, [name]: v };
        const bad = v < lo || v > hi;
        assert.deepEqual(mod.effectiveLimits(lim), { applied: lim, rejected: bad ? name : '' }, `${name}=${v}`);
        const calls = [
          () => mod.ranges('claude', 10, lim),
          () => mod.directory(dir.input, '/work', gen.NOW, lim),
          () => mod.windowRead(head, 'claude', '', '', lim),
          () => mod.windowEdge(head, 'qwen', true, lim),
          () => mod.codexStart(Buffer.from('{}'), gen.FOLDER, gen.THREAD, lim),
        ];
        if (mod === sync) calls.push(() => sync.inspect('claude', head, Buffer.alloc(0), Buffer.alloc(0), ...rest({ engine: 'claude' }, head.length, gen.NOW, lim)));
        for (const call of calls) {
          if (bad) assert.throws(call, invalid, `${name}=${v}`); else call();
        }
        checked += 1;
      }
    }
  }
  return checked;
}

// The spans of ranges joined, as inspect takes them, read the same as the whole file for window_read,
// window_edge (both ends) and inspect, also when head is larger than window.
function joined(c, lim) {
  const { prefix, suffix } = sync.ranges(c.engine, c.input.length, lim);
  return Buffer.concat([c.input.subarray(0, prefix), c.input.subarray(c.input.length - suffix)]);
}

// window_read and window_edge with the caller's limits on Claude, Qwen and Grok: fewer turns give the last
// turns of the full read, a head smaller than the first line finds nothing, a value above a ceiling is
// refused, and the ranges buffer reads like the whole file.
function windows() {
  const over = { ...HOST_LIMITS, head: 16 * MiB + 1 };
  const line = JSON.stringify({ type: 'user', cwd: '/work', entrypoint: 'cli', timestamp: '2023-11-14T22:13:19.000Z',
    message: { role: 'user', content: 'hello there' } });
  const head = Buffer.from(line + '\n');
  for (const mod of [sync, lazy]) {
    const edge = mod.windowEdge(head, 'claude', false, HOST_LIMITS);
    assert.equal(edge.cwd, '/work');
    assert.equal(edge.hasCwd, true);
    assert.equal(edge.hasEntry, true);
    // The tail end gives the listing time (and title), not the start fields.
    const last = mod.windowEdge(head, 'claude', true, HOST_LIMITS);
    assert.equal(last.at, '2023-11-14T22:13:19.000Z');
    assert.equal(last.hasCwd, false);
    for (const tail of [false, true]) {
      assert.deepEqual(mod.windowEdge(head, 'claude', tail, { ...HOST_LIMITS, head: 16 }),
        { cwd: '', hasCwd: false, entry: '', hasEntry: false, title: '', at: '' });
      assert.throws(() => mod.windowEdge(head, 'claude', tail, over), invalid);
    }
    assert.throws(() => mod.windowRead(head, 'claude', '', '', over), invalid);
  }
  const sets = [
    HOST_LIMITS,
    { ...HOST_LIMITS, window: 4 * KiB, head: KiB },
    { ...HOST_LIMITS, window: KiB, head: 4 * KiB },  // head above window: the listing tail must stay whole
    { ...HOST_LIMITS, window: 256 * KiB, head: 2 * MiB },
  ];
  const count = { capped: 0, small: 0, large: 0, titled: 0, engines: new Set() };
  for (const c of gen.generateCases()) {
    if (!PATHS[c.engine]) continue;
    const full = sync.windowRead(c.input, c.engine, 'start', '', HOST_LIMITS);
    if (full.error === '' && full.turns.length >= 3) {
      const two = sync.windowRead(c.input, c.engine, 'start', '', { ...HOST_LIMITS, turns: 2 });
      assert.deepEqual(two.turns, full.turns.slice(-2), c.name);
      assert.equal(two.omitted, true, c.name);
      assert.deepEqual(lazy.windowRead(c.input, c.engine, 'start', '', { ...HOST_LIMITS, turns: 2 }), two, c.name);
      count.capped += 1;
      count.engines.add(c.engine);
    }
    for (const lim of sets) {
      const b = joined(c, lim);
      const whole = sync.windowRead(c.input, c.engine, 'start', 'm', lim);
      assert.deepEqual(sync.windowRead(b, c.engine, 'start', 'm', lim), whole, c.name);
      if (c.input.length > lim.window) assert.equal(whole.omitted, true, c.name);
      for (const tail of [false, true]) {
        assert.deepEqual(sync.windowEdge(b, c.engine, tail, lim), sync.windowEdge(c.input, c.engine, tail, lim), c.name);
        assert.deepEqual(lazy.windowEdge(b, c.engine, tail, lim), sync.windowEdge(b, c.engine, tail, lim), c.name);
      }
      const x = { meta: c.meta, active: Buffer.alloc(0) };
      const at = (buf) => sync.inspect(c.engine, buf, x.meta, x.active, ...rest(c, c.input.length, gen.NOW, lim));
      const got = at(b);
      assert.deepEqual(got, at(c.input), c.name);
      if (b.length < c.input.length) count.large += 1; else count.small += 1;
      if (lim.head > lim.window && b.length < c.input.length && got.list.length && got.list[0].title !== '') count.titled += 1;
    }
  }
  // The title and time sit between the last window and the last head bytes: a suffix of only `window`
  // bytes would lose both.
  const at = '2023-11-14T22:13:19.000Z';
  const filler = n => Array.from({ length: n }, (_, i) => JSON.stringify({ type: 'progress', n: i, pad: 'p'.repeat(60) }) + '\n').join('');
  const file = Buffer.from(line + '\n' + filler(200) + JSON.stringify({ type: 'custom-title', customTitle: 'Kept title' }) + '\n' +
    JSON.stringify({ type: 'user', timestamp: at, message: { role: 'user', content: 'later' } }) + '\n' + filler(30));
  const c = { name: 'claude-head-over-window', engine: 'claude', input: file, meta: Buffer.alloc(0) };
  const lim = { ...HOST_LIMITS, window: KiB, head: 4 * KiB };
  const b = joined(c, lim);
  assert.ok(b.length < file.length && file.length - file.indexOf('Kept title') < 4 * KiB && file.length - file.indexOf('later') > KiB);
  const edge = sync.windowEdge(b, 'claude', true, lim);
  assert.equal(edge.title, 'Kept title');
  assert.equal(edge.at, at);
  const listed = sync.inspect('claude', b, c.meta, Buffer.alloc(0), ...rest(c, file.length, gen.NOW, lim));
  assert.equal(listed.list[0].title, 'Kept title');
  assert.deepEqual(listed, sync.inspect('claude', file, c.meta, Buffer.alloc(0), ...rest(c, file.length, gen.NOW, lim)));
  assert.deepEqual([...count.engines].sort(), ['claude', 'grok', 'qwen']);
  assert.ok(count.small > 0 && count.large > 0 && count.titled > 0, JSON.stringify({ ...count, engines: 0 }));
  return count;
}

async function cases() {
  let compared = 0;
  for (const c of gen.generateCases()) {
    if (!ENGINES.has(c.engine)) continue;
    const x = inputs(c);
    assert.deepEqual(await lazyInspect(c, x), syncInspect(c, x), c.name);
    fs.rmSync(x.file);
    compared += 1;
  }
  assert.equal(compared, 176);
  return compared;
}

// A claude history around the 8 MiB window and an OpenCode export around its 32 MiB limit.
async function boundaries() {
  const line = Buffer.from(JSON.stringify({
    type: 'user', sessionId: 'abc', cwd: '/work', timestamp: '2023-11-14T22:13:19.000Z',
    message: { role: 'user', content: 'x'.repeat(1000) },
  }) + '\n');
  const fill = (size, unit) => {
    const out = Buffer.alloc(size, 0x20);
    for (let at = 0; at + unit.length <= size; at += unit.length) unit.copy(out, at);
    return out;
  };
  let big;
  for (const c of gen.generateCases()) {
    if (c.engine === 'opencode' && (!big || c.input.length > big.input.length)) big = c;
  }
  assert.ok(big.input.length > 20 * MiB);
  const padded = size => {
    const out = Buffer.alloc(size, 0x20);
    big.input.copy(out);
    return out;
  };
  const shapes = [
    ...[8 * MiB, 8 * MiB + 64 * KiB, 8 * MiB + 64 * KiB + 1].map(size =>
      ({ name: `claude-size-${size}`, engine: 'claude', input: fill(size, line), meta: Buffer.alloc(0) })),
    ...[32 * MiB, 32 * MiB + 1].map(size =>
      ({ name: `opencode-size-${size}`, engine: 'opencode', input: padded(size), meta: big.meta })),
  ];
  let full;
  for (const c of shapes) {
    const x = inputs(c);
    assert.deepEqual(await lazyInspect(c, x), syncInspect(c, x), c.name);
    if (c.input.length === 32 * MiB) full = { c, x };
  }

  // A contract failure rejects. The default build throws.
  const c = shapes[0];
  const x = inputs(c);
  assert.throws(() => syncInspect(c, x, -1), invalid);
  await assert.rejects(lazyInspect(c, x, -1), invalid);

  // The event loop runs while the pool parses the whole 32 MiB export. The read finishes first, so
  // the ticks count only the parse.
  const read = await lazyRead(full.c, full.x);
  let ticks = 0;
  let done = false;
  let first = -1;
  const work = Promise.all([0, 1, 2, 3].map(() => lazyParse(full.c, full.x, read).then(r => {
    if (first < 0) first = ticks;
    return r;
  }))).finally(() => { done = true; });
  await new Promise(resolve => {
    const tick = () => {
      ticks += 1;
      if (done) resolve(); else setImmediate(tick);
    };
    setImmediate(tick);
  });
  const results = await work;
  for (const r of results) assert.deepEqual(r, results[0]);
  assert.equal(results[0].read.error, '');
  assert.ok(results[0].read.turns.length > 0);
  // A parse on the JS thread would settle the first result in a microtask, before any tick.
  assert.ok(first > 0 && ticks > first, `event loop ticks ${first} ${ticks}`);
  return { shapes: shapes.length, ticks };
}

// Feeds Codex pages newest first until the reader stops. Each page is parsed once.
async function incremental(mod, head, pages) {
  let state = mod.codexStart(head, gen.FOLDER, gen.THREAD, HOST_LIMITS);
  let used = 0;
  // A failed head needs no page, like readCodex, which makes no turns request then.
  let more = mod.codexMore(state);
  while (more && used < pages.length) {
    const page = Buffer.from(JSON.stringify(pages[used++]));
    const last = state;
    state = await mod.codexPage(state, mod === lazy ? lazy.copyPruvBytes(page) : page);
    assert.throws(() => mod.codexMore(last), { message: 'state consumed' });
    more = mod.codexMore(state);
  }
  assert.throws(() => mod.codexFinish({}), invalid);
  return { used, more, result: mod.codexFinish(state), state };
}

function oneShot(doc) {
  const c = { engine: 'codex', input: Buffer.from(JSON.stringify(doc)), meta: Buffer.alloc(0) };
  return sync.inspect('codex', c.input, c.meta, Buffer.alloc(0), ...rest(c, c.input.length));
}

async function codexDoc(doc, name) {
  const pages = Array.isArray(doc.pages) ? doc.pages : [];
  const head = Buffer.from(JSON.stringify({ thread: doc.thread, list: doc.list }));
  const want = oneShot(doc);
  const runs = [];
  for (const mod of [sync, lazy]) {
    const run = await incremental(mod, head, pages);
    assert.deepEqual(run.result, want, name);
    assert.throws(() => mod.codexFinish(run.state), { message: 'state consumed' });
    runs.push(run);
  }
  assert.equal(runs[0].used, runs[1].used, name);
  assert.equal(runs[0].more, runs[1].more, name);
  // The pages after the stop do not change the one-shot result.
  if (Array.isArray(doc.pages)) assert.deepEqual(oneShot({ ...doc, pages: pages.slice(0, runs[0].used) }), want, name);
  return { used: runs[0].used, more: runs[0].more, want };
}

async function codex() {
  let compared = 0;
  const docs = {};
  for (const c of gen.generateCases()) {
    if (c.engine !== 'codex') continue;
    const doc = JSON.parse(c.input);
    const run = await codexDoc(doc, c.name);
    // Only a missing thread or another folder ends the read before the first page.
    assert.equal(run.used === 0, c.name === 'codex-meta-error' || c.name === 'codex-wrong-folder', c.name);
    docs[c.name] = doc;
    compared += 1;
  }
  assert.equal(compared, 23);
  // A failed head requests no page even when pages exist. An unreadable head fails the same way.
  for (const name of ['codex-meta-error', 'codex-wrong-folder']) {
    const doc = { ...docs[name], pages: [{ data: [] }] };
    const run = await codexDoc(doc, name);
    assert.equal(run.used, 0, name);
    assert.equal(run.want.read.error, 'not-found', name);
  }
  for (const mod of [sync, lazy]) {
    const state = mod.codexStart(Buffer.from('{'), gen.FOLDER, gen.THREAD, HOST_LIMITS);
    assert.equal(mod.codexMore(state), false);
    assert.equal(mod.codexFinish(state).read.error, 'read-failed');
  }

  // The 200-turn and 2 MiB budgets stop the reader on the same page as the one-shot path.
  const turn = (prompt, reply) => ({
    items: [{ type: 'userMessage', text: prompt }, { type: 'agentMessage', text: reply, phase: 'final_answer' }],
    startedAt: 1699999900000, completedAt: 1699999950000,
  });
  const pagesOf = (count, width, make) => Array.from({ length: count }, (_, p) => ({
    data: Array.from({ length: width }, (_, i) => make(p * width + i)),
    ...(p + 1 < count ? { nextCursor: `page-${p + 1}` } : {}),
  }));
  const base = JSON.parse([...gen.generateCases()].find(c => c.name === 'codex-trailing-slashes').input);
  const small = i => turn(`Prompt ${i}`, `Reply ${i}`);
  const large = i => turn(`${i}`.padEnd(32 * KiB, 'p'), 'r'.repeat(32 * KiB));
  const budgets = [
    ['turns-over', pagesOf(10, 25, small), 9, true],
    ['turns-exact', pagesOf(8, 25, small), 8, false],
    ['bytes-over', pagesOf(12, 4, large), 9, true],
    ['bytes-exact', pagesOf(8, 4, large), 8, false],
  ];
  for (const [name, pages, used, omitted] of budgets) {
    const run = await codexDoc({ ...base, pages }, name);
    assert.equal(run.used, used, name);
    assert.equal(run.want.read.omitted, omitted, name);
    assert.equal(run.want.read.error, '', name);
  }

  // Expectations written out by hand rather than taken from the one-shot path, which shares codex_step.
  const range = (n, f) => Array.from({ length: n }, (_, i) => f(i));
  const text = b => Buffer.from(b).toString();
  const onePerPage = count => range(count, p => ({ data: [small(p)], ...(p + 1 < count ? { nextCursor: `page-${p + 1}` } : {}) }));
  const planned = pagesOf(10, 25, i => i === 200
    ? { ...small(i), items: [...small(i).items, { type: 'plan', text: '- Over budget plan' }] } : small(i));
  const exact = [
    // 40 pages that end by themselves: every page read, nothing omitted.
    ['pages-40', onePerPage(40), 40, false, range(40, i => 39 - i), []],
    // A 41st page exists: the reader stops after 40 pages and marks older turns omitted.
    ['pages-41', onePerPage(41), 40, true, range(40, i => 39 - i), []],
    // Turns arrive newest first and come out oldest first. The 201st turn stops page 9,
    // but its plan is read before the budget applies.
    ['turns-201-plan', planned, 9, true, range(200, i => 199 - i), ['Over budget plan']],
  ];
  for (const [name, pages, used, omitted, order, plan] of exact) {
    const run = await codexDoc({ ...base, pages }, name);
    assert.equal(run.used, used, name);
    assert.equal(run.more, false, name);
    assert.equal(run.want.read.omitted, omitted, name);
    assert.equal(run.want.read.error, '', name);
    assert.deepEqual(run.want.read.turns.map(t => text(t.prompt)), order.map(i => `Prompt ${i}`), name);
    assert.deepEqual(run.want.read.turns.map(t => text(t.reply)), order.map(i => `Reply ${i}`), name);
    assert.deepEqual(run.want.read.plan.items.map(item => item.text), plan, name);
  }

  // A page takes the state at submission and resolves to the next one. An aborted call that never ran
  // gives the state back.
  const head = Buffer.from(JSON.stringify({ thread: base.thread, list: base.list }));
  const pages = pagesOf(3, 2, small);
  const start = lazy.codexStart(head, gen.FOLDER, gen.THREAD, HOST_LIMITS);
  const page = i => lazy.copyPruvBytes(Buffer.from(JSON.stringify(pages[i])));
  const first = lazy.codexPage(start, page(0));
  assert.throws(() => lazy.codexPage(start, page(1)), { message: 'state consumed' });
  let state = await first;
  assert.equal(lazy.codexMore(state), true);
  const stop = new AbortController();
  stop.abort();
  await assert.rejects(lazy.codexPage(state, page(1), stop.signal), { name: 'AbortError' });
  state = await lazy.codexPage(state, page(1));
  assert.equal(lazy.codexMore(state), true);
  state = await lazy.codexPage(state, page(2));
  assert.equal(lazy.codexMore(state), false);
  assert.deepEqual(lazy.codexFinish(state), oneShot({ ...base, pages }));
  return compared + 2 + budgets.length + exact.length;
}

(async () => {
  gen = await import(pathToFileURL(path.join(SHADOW, 'generator.mjs')).href);
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pruv-ei-'));
  try {
    const capped = limits();
    const bounded = fields();
    const windowed = windows();
    const compared = await cases();
    const edges = await boundaries();
    const pages = await codex();
    console.log(`engineimport napi: ${compared} inspect cases, ${edges.shapes} size boundaries, ` +
      `${pages} Codex page runs, ${edges.ticks} event loop ticks, ${capped} capped reads, ${bounded} limit values, ` +
      `window reads ${windowed.capped} capped, ${windowed.small} whole, ${windowed.large} split, ${windowed.titled} titled with head > window`);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
})().catch(e => { console.error(e); process.exitCode = 1; });
