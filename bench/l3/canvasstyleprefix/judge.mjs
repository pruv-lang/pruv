import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { open, stat } from 'node:fs/promises';
import { registerHooks, stripTypeScriptTypes } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Readable } from 'node:stream';
import { isDeepStrictEqual } from 'node:util';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const entry = 'src/desktop/canvas.ts';
const [mode, root, seedText, countText, perfInput, ...runners] = process.argv.slice(2);
const copy = mode === 'copy';
const blob = path => copy ? readFileSync(join(root, path)) :
  execFileSync('git', ['-C', root, 'show', `${pin}:${path}`]);
const source = blob(entry);
const hash = createHash('sha256').update(source).digest('hex');
assert.equal(hash, '81b377b99537552b04e6aca773188ca65942c0400445cf47469bb11acaf3b9ef');
console.log(`PIN ${mode} ${pin} ${entry} ${hash}`);
if (seedText === undefined) process.exit(0);

const site = 'Math.min(size, CANVAS_STYLE_SCAN)';
const styleBranch = '    if (style) {';
assert.ok(source.toString().split('\n')[199].includes(site));
assert.equal(source.toString().split('\n')[196], styleBranch);

async function importPinned(path, variant = '') {
  const ns = 'lmap-ajz:';
  const hooks = registerHooks({
    resolve(specifier, context, next) {
      if (specifier.startsWith(ns)) return { url: specifier, shortCircuit: true };
      if (context.parentURL?.startsWith(ns)) {
        if (specifier === 'electron') return { url: `${ns}/electron`, shortCircuit: true };
        if (context.parentURL.startsWith(`${ns}/${entry}`) && specifier === 'node:fs/promises') {
          return { url: `${ns}/recording-file`, shortCircuit: true };
        }
        if (specifier.startsWith('.')) {
          return { url: new URL(specifier + '.ts', context.parentURL).href, shortCircuit: true };
        }
      }
      return next(specifier, context);
    },
    load(url, context, next) {
      if (!url.startsWith(ns)) return next(url, context);
      const { pathname, search } = new URL(url);
      const file = pathname.slice(1);
      if (file === 'electron') {
        return { format: 'module', source: 'export const protocol = {};', shortCircuit: true };
      }
      if (file === 'recording-file') {
        return {
          format: 'module', shortCircuit: true,
          source: `export const open = (...args) => globalThis.ajzFile.open(...args);
                   export const stat = (...args) => globalThis.ajzFile.stat(...args);`,
        };
      }
      let text = file === entry ? source.toString() : blob(file).toString();
      if (file === entry) {
        const patches = {
          '?extra': 'Math.min(size, CANVAS_STYLE_SCAN + 1)',
          '?unconditional': 'CANVAS_STYLE_SCAN',
        };
        if (search === '?lane') {
          text = text.replace(site, `(Number.isSafeInteger(size) ? globalThis.ajzLength(size) : ${site})`);
        } else if (search === '?no-head') {
          text = text.replace(styleBranch, "    if (style && method !== 'HEAD') {");
        } else if (search) {
          assert.ok(patches[search]);
          text = text.replace(site, patches[search]);
        }
        text += '\nexport { serve as testServe };';
      }
      return { format: 'module', source: stripTypeScriptTypes(text), shortCircuit: true };
    },
  });
  try {
    return await import(`${ns}/${path}${variant}`);
  } finally {
    hooks.deregister();
  }
}

const { CANVAS_STYLE_SCAN: cap, CANVAS_SCROLLBAR_STYLE: style } = await importPinned('src/backend/canvas-scrollbar.ts');
assert.equal(cap, 1024);
const { testServe: oracle } = await importPinned(entry);
const { testServe: candidate } = await importPinned(entry, '?lane');
const dir = realpathSync(mkdtempSync(join(tmpdir(), 'lmap-ajz-files-')));
try {
  function fixture(name, text, options = {}) {
    return { name, bytes: Buffer.from(text), type: 'html', method: 'GET', range: null, ...options };
  }
  const near = ' '.repeat(1012) + '<html><head>';
  const atOrAfter = ' '.repeat(1013) + '<html><head>';
  const fixed = [
    fixture('zero', ''),
    fixture('one', ' '),
    fixture('1023', ' '.repeat(1023)),
    fixture('1024', ' '.repeat(1024)),
    fixture('1025', ' '.repeat(1025)),
    fixture('exact-marker', near),
    fixture('marker-before-cutoff', near + 'after'),
    fixture('marker-after-cutoff', atOrAfter + 'after'),
    fixture('incomplete-tag', '<html><head data-open="unfinished'),
    fixture('incomplete-comment', '<!-- incomplete'),
    fixture('ineligible', '<html><head>movie', { type: 'txt', disk: true }),
    fixture('head', '<html><head>head', { method: 'HEAD' }),
    fixture('partial-get', '<html><head>partial', { range: 'bytes=3-7' }),
    fixture('invalid-range', '<html><head>partial', { range: 'bytes=50-80' }),
    fixture('positive-short', '<html><head>short', { limits: [2, 3, 4] }),
    fixture('premature-zero', '<html><head>short', { limits: [2, 0] }),
    fixture('real-file', '<!doctype html><html><head>disk', { disk: true }),
    fixture('unsafe-size-head', '<html><head>', { method: 'HEAD', size: (2n ** 53n) + 1n }),
  ];
  for (const [type, text] of [['html', 'fixture'], ['txt', 'fixture']]) {
    writeFileSync(join(dir, `recorded.${type}`), text);
  }
  for (const sample of fixed.filter(sample => sample.disk)) {
    writeFileSync(join(dir, `${sample.name}.${sample.type}`), sample.bytes);
  }

  let state = Number(seedText) >>> 0;
  function next() {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state ^ (state >>> 16)) >>> 0;
  }
  const cases = [...fixed];
  for (let i = 0; i < Number(countText); i++) {
    const size = 1 + next() % 1536;
    const prefix = ['<html><head>', ' <!--x--><html> <head>', ' '.repeat(size), '<html><head x=">">'][next() % 4];
    const bytes = Buffer.alloc(size, 0x61 + next() % 26);
    bytes.write(prefix);
    const method = next() % 4 === 0 ? 'HEAD' : 'GET';
    const limits = next() % 4 === 0 ? [1, 3, 7] : [];
    cases.push(fixture(`seed-${i}`, bytes, { method, limits }));
  }

  async function observe(serve, sample, scalar) {
    const { name, bytes, type, method, range, disk, limits = [] } = sample;
    const basename = `${disk ? name : 'recorded'}.${type}`;
    const path = join(dir, basename);
    const info = { dev: 1n, ino: 5n, size: sample.size ?? BigInt(bytes.length), isFile: () => true };
    const reads = [];
    const ownership = [];
    let closed;
    let usedScalar = 0;
    globalThis.ajzLength = size => {
      usedScalar++;
      return scalar(size);
    };
    globalThis.ajzFile = {
      stat: async (...args) => disk ? stat(...args) : info,
      async open(...args) {
        assert.equal(args[0], path);
        const file = disk ? await open(...args) : undefined;
        return {
          stat: (...args) => file ? file.stat(...args) : info,
          async read(buffer, offset, length, position) {
            const limit = limits[reads.length] ?? length;
            const asked = Math.min(limit, length);
            const bytesRead = file ? (await file.read(buffer, offset, asked, position)).bytesRead :
              bytes.copy(buffer, offset, Math.min(position, bytes.length), Math.min(position + asked, bytes.length));
            reads.push({ offset, length, position, bytesRead });
            return { bytesRead };
          },
          async close() {
            ownership.push('handle-close');
            if (file) await file.close();
          },
          createReadStream(span) {
            ownership.push({ stream: span });
            const stream = file ? file.createReadStream(span) :
              Readable.from([bytes.subarray(span.start, span.end + 1)]);
            closed = new Promise(resolve => stream.once('close', () => {
              ownership.push('stream-close');
              resolve();
            }));
            return stream;
          },
        };
      },
    };
    const response = await serve({ root: dir, internet: false }, new URL(`lair-canvas://fixture/${basename}`), method, range);
    const body = Buffer.from(await response.arrayBuffer());
    await closed;
    if (scalar) assert.equal(usedScalar, +eligible(sample), `scalar calls for ${name}`);
    return { status: response.status, headers: [...response.headers], body, reads, ownership };
  }

  function eligible({ bytes, type, range, size }) {
    return bytes.length > 0 && type === 'html' && range === null && size === undefined;
  }

  const eligibleCases = cases.filter(eligible);
  const payload = eligibleCases.map(sample => sample.bytes.length).join('\n') + '\n';
  writeFileSync(perfInput, payload);
  const expected = [];
  for (const sample of fixed) expected.push(await observe(oracle, sample));

  function check(name, predicate) {
    const index = fixed.findIndex(sample => sample.name === name);
    assert.ok(index >= 0 && predicate(expected[index], fixed[index]),
              `${name}: ${JSON.stringify(expected[index], (key, value) => key === 'body' ? undefined : value)}`);
  }
  const length = result => Number(new Map(result.headers).get('content-length'));
  const inserted = result => result.body.includes(style);
  check('zero', result => result.status === 200 && length(result) === 0 && result.reads.length === 0 && result.ownership[0] === 'handle-close');
  check('one', result => inserted(result) && result.reads[0].length === 1);
  check('1023', result => inserted(result) && result.reads[0].length === 1023);
  check('1024', result => inserted(result) && result.ownership[0] === 'handle-close');
  check('1025', result => !inserted(result) && result.reads[0].length === cap);
  check('exact-marker', result => result.body.indexOf(style) === cap && result.ownership[0] === 'handle-close');
  check('marker-before-cutoff', result => result.body.indexOf(style) === cap && result.ownership[0].stream.start === cap);
  check('marker-after-cutoff', result => !inserted(result) && result.ownership[0].stream.start === 0);
  check('incomplete-tag', result => !inserted(result));
  check('incomplete-comment', result => !inserted(result));
  check('ineligible', result => !inserted(result) && result.reads.length === 0);
  check('head', (result, sample) => result.body.length === 0 && length(result) === sample.bytes.length + style.length &&
    result.reads.length === 1 && result.ownership[0] === 'handle-close');
  check('partial-get', (result, sample) => result.status === 206 && result.reads.length === 0 &&
    new Map(result.headers).get('content-range') === `bytes 3-7/${sample.bytes.length}` &&
    result.body.equals(sample.bytes.subarray(3, 8)));
  check('invalid-range', result => result.status === 416 && result.reads.length === 0 && result.ownership[0] === 'handle-close');
  check('positive-short', (result, sample) => inserted(result) && isDeepStrictEqual(
    result.reads.map(({ position, length, bytesRead }) => [position, length, bytesRead]),
    [[0, sample.bytes.length, 2], [2, sample.bytes.length - 2, 3],
     [5, sample.bytes.length - 5, 4], [9, sample.bytes.length - 9, sample.bytes.length - 9]],
  ));
  check('premature-zero', (result, sample) => result.body.equals(sample.bytes) && result.reads.length === 2 &&
    result.reads[1].bytesRead === 0 && result.ownership[0].stream.start === 0);
  check('real-file', result => inserted(result) && result.ownership.at(-1) === 'stream-close');
  check('unsafe-size-head', result => result.body.length === 0 && result.reads[0].length === cap);

  for (const sample of cases.slice(fixed.length)) expected.push(await observe(oracle, sample));

  for (const runner of runners) {
    const values = execFileSync(runner, { input: payload, encoding: 'utf8' }).trimEnd().split('\n').map(Number);
    assert.equal(values.length, eligibleCases.length);
    let cursor = 0;
    for (const [index, sample] of cases.entries()) {
      const actual = await observe(candidate, sample, () => values[cursor++]);
      assert.ok(isDeepStrictEqual(actual, expected[index]), `${runner}: ${sample.name}`);
    }
    assert.equal(cursor, values.length);
    console.log(`PASS ${runner.split('/').at(-1)}: ${fixed.length} fixed + ${countText} seeded complete responses, seed ${seedText}`);
  }
  const readCount = results => results.reduce((count, result) => count + result.reads.length, 0);
  console.log(`HOST prefix read calls per lane: fixed ${readCount(expected.slice(0, fixed.length))}, seeded ${readCount(expected.slice(fixed.length))}`);

  for (const [name, variant] of [
    ['extra-byte', '?extra'], ['unconditional-cap', '?unconditional'], ['skip-head', '?no-head'],
  ]) {
    const { testServe } = await importPinned(entry, variant);
    let witness;
    for (const [index, sample] of fixed.entries()) {
      if (!isDeepStrictEqual(await observe(testServe, sample), expected[index])) {
        witness = sample.name;
        break;
      }
    }
    assert.ok(witness, `mutant survived: ${name}`);
    console.log(`KILL ${name}: ${witness}`);
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
