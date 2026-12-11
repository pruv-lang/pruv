import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { open } from 'node:fs/promises';
import { registerHooks, stripTypeScriptTypes } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const entry = 'src/host/theme-assets.ts';
const [mode, root, seedText, countText, ...runners] = process.argv.slice(2);
const copy = mode === 'copy';
const blob = path => copy ? readFileSync(join(root, path)) :
  execFileSync('git', ['-C', root, 'show', `${pin}:${path}`]);
const source = blob(entry);
const hash = createHash('sha256').update(source).digest('hex');
assert.equal(hash, '4454e110be2edf4abf717ab05e51ca1cedc9188fd4adcdc77882f9c35df406fe');
console.log(`PIN ${mode} ${pin} ${entry} ${hash}`);
if (seedText === undefined) process.exit(0);

const site = 'Math.min(THEME_LIMITS.assetChunkBytes, found.bytes.byteLength - offset)';
assert.ok(source.toString().split('\n')[199].includes(site));
const catalog = await importPinned('src/shared/theme-catalog.ts');
const cap = catalog.THEME_LIMITS.assetChunkBytes;
assert.equal(cap, 1_048_576);

async function importPinned(path, variant = '') {
  const ns = 'lmap-ajy:';
  const hooks = registerHooks({
    resolve(specifier, context, next) {
      if (specifier.startsWith(ns)) return { url: specifier, shortCircuit: true };
      if (context.parentURL?.startsWith(ns) && specifier.startsWith('.')) {
        return { url: new URL(specifier + '.ts', context.parentURL).href, shortCircuit: true };
      }
      if (context.parentURL?.startsWith(`${ns}/${entry}`) && specifier === 'node:fs/promises') {
        return { url: `${ns}/fixture-open`, shortCircuit: true };
      }
      return next(specifier, context);
    },
    load(url, context, next) {
      if (!url.startsWith(ns)) return next(url, context);
      const { pathname, search } = new URL(url);
      const file = pathname.slice(1);
      if (file === 'fixture-open') {
        return {
          format: 'module', shortCircuit: true,
          source: `export { lstat, realpath } from 'node:fs/promises';
                   export const open = (...args) => globalThis.ajyOpen(...args);`,
        };
      }
      const text = file === entry ? source.toString() : blob(file).toString();
      const patched = search === '?lane' ? text.replace(site, 'globalThis.ajyLength(found.bytes.byteLength, offset)') :
        search === '?eof' ? text.replace('offset > found.bytes.byteLength', 'offset >= found.bytes.byteLength') : text;
      if (search) assert.notEqual(patched, text);
      return { format: 'module', source: stripTypeScriptTypes(patched), shortCircuit: true };
    },
  });
  try {
    return await import(`${ns}/${path}${variant}`);
  } finally {
    hooks.deregister();
  }
}

// Force a nonzero backing offset through the real stage/readRegularFile path.
globalThis.ajyOpen = async (...args) => {
  const file = await open(...args);
  return {
    stat: () => file.stat(),
    close: () => file.close(),
    async readFile() {
      const bytes = await file.readFile();
      const backing = Buffer.alloc(bytes.length + 24, 0xe7);
      bytes.copy(backing, 11);
      return backing.subarray(11, 11 + bytes.length);
    },
  };
};
const original = await importPinned(entry);
const candidate = await importPinned(entry, '?lane');
const eofMutant = await importPinned(entry, '?eof');
const dir = mkdtempSync(join(tmpdir(), 'lmap-ajy-files-'));
try {
  const fixtures = [];
  for (const [label, size, kind] of [
    ['empty', 0, 'icons'], ['small', 17, 'icons'], ['below-cap', cap - 1, 'icons'],
    ['at-cap', cap, 'icons'], ['above-cap', cap + 1, 'icons'], ['three-chunks', 2 * cap + 37, 'video'],
  ]) {
    const bytes = Buffer.alloc(size);
    for (let i = 0; i < size; i++) bytes[i] = (i * 29 + (i >>> 11) * 9 + 13) & 255;
    if (kind === 'video') bytes.write('ftyp', 4);
    const name = `${label}.${kind === 'video' ? 'mp4' : 'svg'}`;
    const path = join(dir, name);
    writeFileSync(path, bytes);
    fixtures.push({ label, path, bytes, kind, name: kind === 'video' ? name : undefined });
  }

  const cases = [];
  for (const fixture of fixtures) {
    const size = fixture.bytes.length;
    const offsets = [0, -0, 1, Math.floor(size / 2), cap - 1, cap, size - 1, size, size + 1,
                     -1, 0.5, NaN, Infinity, '0', null, undefined];
    for (const offset of offsets) cases.push({ fixture, offset });
  }
  const fixed = cases.length;
  let state = Number(seedText) >>> 0;
  function next() {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state ^ (state >>> 16)) >>> 0;
  }
  for (let index = 0; index < Number(countText); index++) {
    const fixture = fixtures[next() % fixtures.length];
    // Large fixed files contribute only short tail views to seeded trials.
    const size = fixture.bytes.length;
    const offset = size - next() % (Math.min(size, 63) + 1);
    cases.push({ fixture, offset });
  }

  const key = (total, offset) => `${total} ${offset}`;
  const inputs = [];
  const validRows = [];
  for (const [index, { fixture, offset }] of cases.entries()) {
    const total = fixture.bytes.length;
    if (Number.isSafeInteger(offset) && offset >= 0 && offset <= total) {
      inputs.push(key(total, offset));
      validRows.push(index);
    }
  }
  for (const { bytes } of fixtures) {
    for (let offset = 0; offset < bytes.length; offset += cap) inputs.push(key(bytes.length, offset));
    inputs.push(key(bytes.length, bytes.length));
  }
  const input = inputs.join('\n') + '\n';
  function loadLength(runner) {
    const values = execFileSync(runner, { input, encoding: 'utf8' }).trimEnd().split('\n').map(Number);
    assert.equal(values.length, inputs.length);
    for (const [i, index] of validRows.entries()) {
      assert.equal(values[i], Buffer.byteLength(expected.single[index].data, 'base64'),
                   `${runner}: scalar case ${index}`);
    }
    const map = new Map(inputs.map((key, i) => [key, values[i]]));
    return (total, offset) => {
      const amount = map.get(key(total, offset));
      assert.ok(Number.isSafeInteger(amount) && amount >= 0);
      return amount;
    };
  }

  async function observe(module, length) {
    globalThis.ajyLength = length;
    let now = 0;
    let serial = 0;
    const assets = module.createThemeAssets({ now: () => now, newId: () => `fixture-${++serial}` });
    const ids = new Map();
    for (const fixture of fixtures) {
      const result = await assets.stage(fixture.path, path => path === fixture.path, 'owner');
      assert.equal(result.ok, true, `${fixture.label}: ${JSON.stringify(result)}`);
      assert.equal(result.name, fixture.name);
      ids.set(fixture, result.assetId);
      assert.ok(assets.peek(result.assetId, fixture.kind, 'owner').bytes.byteOffset > 0);
    }
    function read({ fixture, offset }, session = 'owner', kind = fixture.kind) {
      try {
        return assets.read(ids.get(fixture), kind, offset, session);
      } catch (error) {
        if (!(error instanceof RangeError)) throw error;
        return { threw: error.code };
      }
    }
    const single = cases.map(item => read(item));

    const sequences = fixtures.map(fixture => {
      const chunks = [];
      let offset = 0;
      let eof;
      // Bound the loop so a zero-length non-EOF result or a mutant cannot hang the judge.
      for (let step = 0; step < 6; step++) {
        const result = read({ fixture, offset });
        if (!result.ok || result.total !== fixture.bytes.length) break;
        if (offset === result.total) { eof = result; break; }
        const chunk = Buffer.from(result.data, 'base64');
        chunks.push(chunk);
        if (!chunk.length) break;
        offset += chunk.length;
      }
      return { chunks, eof };
    });

    const fixture = fixtures[1];
    const id = ids.get(fixture);
    const invalid = { fixture, offset: -1 };
    const errors = [read(invalid), read(invalid, 'other'), read(invalid, 'owner', 'video')];
    assets.release(id, 'other');
    errors.push(read({ fixture, offset: 0 }, null));
    assets.release(id, 'owner');
    errors.push(read(invalid, 'owner', 'video'));
    now = module.THEME_ASSET_TTL_MS;
    errors.push(read({ fixture: fixtures[2], offset: -1 }, 'owner', 'video'));
    return { single, sequences, errors };
  }

  const expected = await observe(original);
  const bad = { ok: false, code: 'bad-request' };
  const missing = { ok: false, code: 'asset-expired' };
  assert.deepEqual(expected.errors, [
    bad, missing, bad, { ok: true, total: 17, data: fixtures[1].bytes.toString('base64') }, missing, missing,
  ]);
  for (const [index, fixture] of fixtures.entries()) {
    const { chunks, eof } = expected.sequences[index];
    assert.ok(Buffer.concat(chunks).equals(fixture.bytes), fixture.label);
    assert.deepEqual(chunks.map(chunk => chunk.length),
      Array.from({ length: Math.ceil(fixture.bytes.length / cap) },
                 (_, i) => Math.min(cap, fixture.bytes.length - i * cap)));
    assert.deepEqual(eof, {
      ok: true, total: fixture.bytes.length, data: '', ...(fixture.name ? { name: fixture.name } : {}),
    });
  }
  for (const [index, expectedResult] of expected.single.entries()) {
    const { fixture, offset } = cases[index];
    const total = fixture.bytes.length;
    const good = Number.isSafeInteger(offset) && offset >= 0 && offset <= total;
    const result = good ? {
      ok: true, total, data: fixture.bytes.subarray(offset, offset + cap).toString('base64'),
      ...(fixture.name ? { name: fixture.name } : {}),
    } : bad;
    assert.ok(isDeepStrictEqual(expectedResult, result), `oracle case ${index}`);
  }

  function difference(actual) {
    return actual.single.findIndex((result, i) => !isDeepStrictEqual(result, expected.single[i]));
  }
  for (const lane of runners) {
    const actual = await observe(candidate, loadLength(lane));
    assert.equal(difference(actual), -1, lane);
    assert.ok(isDeepStrictEqual(actual.sequences, expected.sequences), `${lane}: reassembly`);
    assert.deepEqual(actual.errors, expected.errors);
    console.log(`PASS ${lane.split('/').at(-1)}: ${fixed} fixed + ${countText} seeded reads, 6 sequences, 6 precedence cases, seed ${seedText}`);
  }

  for (const [name, module, length] of [
    ['total-without-offset', candidate, total => Math.min(cap, total)],
    ['eof-rejected', eofMutant, undefined],
    ['exact-cap-minus-one', candidate, (total, offset) => total - offset === cap ? cap - 1 : Math.min(cap, total - offset)],
  ]) {
    const first = difference(await observe(module, length));
    assert.ok(first >= 0, `mutant survived: ${name}`);
    console.log(`KILL ${name}: ${cases[first].fixture.label}, offset ${cases[first].offset}`);
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
