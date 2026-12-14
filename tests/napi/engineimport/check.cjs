// R-7-9a-d on the engine-import shadow. Run by check.py with UV_THREADPOOL_SIZE=1.
// argv: the default addon and the addon with --napi-async inspect and codex_page.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const sync = require(process.argv[2]);
const lazy = require(process.argv[3]);
const SHADOW = path.resolve(__dirname, '../../../bench/l3/engineimport');
const KiB = 1024;
const MiB = 1024 * KiB;
const PATHS = {
  claude: '/home/projects/-work/abc.jsonl',
  qwen: '/home/projects/-work/chats/abc.jsonl',
  grok: '/home/sessions/%2Fwork/abc',
};
const ENGINES = new Set(['claude', 'qwen', 'grok', 'codex', 'opencode']);
const invalid = { code: 'InvalidArg' };
let gen;
let dir;

// The harness inputs: the selected spans of the file, the metadata and the activity record.
function inputs(c) {
  const file = path.join(dir, c.name);
  fs.writeFileSync(file, c.input);
  const active = c.active ? Buffer.from(JSON.stringify(c.active)) : Buffer.alloc(0);
  return { file, meta: c.meta, active, size: c.input.length };
}

function rest(c, size, now = gen.NOW) {
  return [73, gen.FOLDER, gen.THREAD, PATHS[c.engine] ?? '', gen.MTIME, now, size];
}

function syncInspect(c, x, now) {
  const { prefix, suffix } = sync.ranges(c.engine, x.size);
  const b = Buffer.concat([c.input.subarray(0, prefix), c.input.subarray(c.input.length - suffix)]);
  return sync.inspect(c.engine, b, x.meta, x.active, ...rest(c, x.size, now));
}

// The asynchronous build reads the spans into PruvBytes without a JS copy.
async function lazyInspect(c, x, now) {
  const { prefix, suffix } = lazy.ranges(c.engine, x.size);
  const read = await lazy.readPruvBytes(x.file, { head: prefix, tail: suffix });
  assert.equal(read.size, x.size);
  assert.equal(read.bytes.byteLength, prefix + suffix);
  return lazy.inspect(c.engine, read.bytes, lazy.copyPruvBytes(x.meta), lazy.copyPruvBytes(x.active),
    ...rest(c, read.size, now));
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
  for (const c of shapes) {
    const x = inputs(c);
    assert.deepEqual(await lazyInspect(c, x), syncInspect(c, x), c.name);
    if (c.engine === 'opencode') big.padded = x;
  }

  // A contract failure rejects. The default build throws.
  const c = shapes[0];
  const x = inputs(c);
  assert.throws(() => syncInspect(c, x, -1), invalid);
  await assert.rejects(lazyInspect(c, x, -1), invalid);

  // The event loop runs while the pool reads and inspects the 32 MiB export.
  const last = shapes.at(-1);
  let ticks = 0;
  let done = false;
  const work = Promise.all([0, 1, 2, 3].map(() => lazyInspect(last, big.padded))).finally(() => { done = true; });
  await new Promise(resolve => {
    const tick = () => {
      ticks += 1;
      if (done) resolve(); else setImmediate(tick);
    };
    setImmediate(tick);
  });
  const results = await work;
  for (const r of results) assert.deepEqual(r, results[0]);
  assert.ok(ticks > 1, `event loop ticks ${ticks}`);
  return { shapes: shapes.length, ticks };
}

// Feeds Codex pages newest first until the reader stops. Each page is parsed once.
async function incremental(mod, head, pages) {
  const state = mod.codexStart(head, gen.FOLDER, gen.THREAD);
  let used = 0;
  let more = pages.length > 0;
  while (more && used < pages.length) {
    const page = Buffer.from(JSON.stringify(pages[used++]));
    const step = await mod.codexPage(state, mod === lazy ? lazy.copyPruvBytes(page) : page);
    more = step.more;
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
  // The pages after the stop do not change the one-shot result.
  if (Array.isArray(doc.pages)) assert.deepEqual(oneShot({ ...doc, pages: pages.slice(0, runs[0].used) }), want, name);
  return { used: runs[0].used, want };
}

async function codex() {
  let compared = 0;
  for (const c of gen.generateCases()) {
    if (c.engine !== 'codex') continue;
    const doc = JSON.parse(c.input);
    await codexDoc(doc, c.name);
    compared += 1;
  }
  assert.equal(compared, 23);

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

  // One page in flight per state. A cancelled queued page leaves the state usable.
  const head = Buffer.from(JSON.stringify({ thread: base.thread, list: base.list }));
  const pages = pagesOf(3, 2, small);
  const state = lazy.codexStart(head, gen.FOLDER, gen.THREAD);
  const page = i => lazy.copyPruvBytes(Buffer.from(JSON.stringify(pages[i])));
  const first = lazy.codexPage(state, page(0));
  assert.throws(() => lazy.codexPage(state, page(1)), { message: 'state busy' });
  assert.deepEqual(await first, { more: true });
  const stop = new AbortController();
  stop.abort();
  await assert.rejects(lazy.codexPage(state, page(1), stop.signal), { name: 'AbortError' });
  assert.deepEqual(await lazy.codexPage(state, page(1)), { more: true });
  assert.deepEqual(await lazy.codexPage(state, page(2)), { more: false });
  assert.deepEqual(lazy.codexFinish(state), oneShot({ ...base, pages }));
  return compared + budgets.length;
}

(async () => {
  gen = await import(pathToFileURL(path.join(SHADOW, 'generator.mjs')).href);
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pruv-ei-'));
  try {
    const compared = await cases();
    const edges = await boundaries();
    const pages = await codex();
    console.log(`engineimport napi: ${compared} inspect cases, ${edges.shapes} size boundaries, ` +
      `${pages} Codex page runs, ${edges.ticks} event loop ticks`);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
})().catch(e => { console.error(e); process.exitCode = 1; });
