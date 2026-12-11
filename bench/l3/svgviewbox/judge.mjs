import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const REVISION = '1f721b8cbb1aa173a92073f4153a8ff3426b502e';
const PREVIEW = 'src/desktop/file-preview.ts';
const RASTER = 'src/desktop/svg-raster.ts';
const PINS = new Map([
  [PREVIEW, 'dab054e9aa16eaf2c134da914d0de638e8a594d96426ac4bd525d0de4d6348a1'],
  [RASTER, '2694babfa1d0774062e4532a481d122efc39d23e4fc2512d51520f6a977bb8f5'],
]);

function loadOracle(mode, root) {
  assert(mode === 'git' || mode === 'copy', `unknown oracle mode ${mode}`);
  function load(path) {
    const source = mode === 'git'
      ? execFileSync('git', ['-C', root, 'show', `${REVISION}:${path}`])
      : readFileSync(join(root, path));
    assert.equal(createHash('sha256').update(source).digest('hex'), PINS.get(path), path);
    return source.toString('utf8').split('\n');
  }
  const preview = load(PREVIEW);
  const raster = load(RASTER);
  const view = preview.slice(22, 27).join('\n').replace(
    'function viewBox(width: number, height: number, side: number): { width: number; height: number }',
    'function viewBox(width, height, side)',
  );
  const side = raster.slice(33, 36).join('\n').replace(
    'export function rasterSide(value: number): number', 'function rasterSide(value)',
  );
  function compile(rasterSource, viewSource) {
    return new Function(`${preview.slice(8, 12).join('\n')}\n${rasterSource}\n${viewSource}
      return { viewBox, rasterSide, sides: [VIEW_SIDE, VIEW_RETRY_SIDE] };`)();
  }
  return { ...compile(side, view), compile, side, view };
}

const ieee = Buffer.alloc(8);
function fromBits(bits) {
  ieee.writeBigUInt64LE(bits);
  return ieee.readDoubleLE();
}
function adjacent(value, step) {
  ieee.writeDoubleLE(value);
  return fromBits(ieee.readBigUInt64LE() + BigInt(step));
}
function hex(value) {
  ieee.writeDoubleLE(value);
  return ieee.toString('hex');
}
function show(value) {
  return Object.is(value, -0) ? '-0' : String(value);
}

function random(seed) {
  let state = seed >>> 0;
  assert(state !== 0, 'xorshift32 seed must be a nonzero u32');
  return () => {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
  };
}

// The records below are test input only. The core sees three f64s or a single f64.
function encode(rows) {
  const bytes = Buffer.alloc(rows.length * 25);
  rows.forEach(({ entry, values }, index) => {
    const offset = index * 25;
    bytes[offset] = entry === 'viewBox' ? 0 : 1;
    values.forEach((value, lane) => bytes.writeDoubleLE(value, offset + 1 + 8 * lane));
  });
  return bytes;
}

function prepare(mode, root, seed, count, directory) {
  assert(Number.isSafeInteger(count) && count >= 0, 'invalid generated count');
  assert(Number.isSafeInteger(seed) && seed > 0 && seed <= 0xffff_ffff, 'invalid u32 seed');
  const oracle = loadOracle(mode, root);
  const { viewBox, rasterSide, sides } = oracle;
  assert.deepEqual(sides, [2048, 1024]);
  const [primary, retry] = sides;
  const min = Number.MIN_VALUE, max = Number.MAX_VALUE;
  const rows = [];
  function view(name, group, width, height, side, witness) {
    assert([width, height, side].every(value => Number.isFinite(value) && value > 0));
    const output = viewBox(width, height, side);
    const expected = [output.width, output.height];
    if (witness) assert.deepEqual(expected, witness, name);
    rows.push({ name, group, entry: 'viewBox', values: [width, height, side], expected });
  }
  function raster(name, group, value, witness) {
    const output = rasterSide(value);
    if (witness !== undefined) assert(Object.is(output, witness), name);
    rows.push({ name, group, entry: 'rasterSide', values: [value], expected: [output] });
  }

  view('unit-retry', 'ordinary', 1, 1, retry, [1024, 1024]);
  view('square-primary', 'ordinary', 31, 31, primary, [2048, 2048]);
  view('landscape-swap', 'ordinary', 16, 9, primary, [2048, 1152]);
  view('portrait', 'ordinary', 9, 16, primary, [1152, 2048]);
  view('thin-minimum', 'ordinary', 0.25, retry, retry, [2, 1024]);
  view('thin-transpose', 'ordinary', retry, 0.25, retry, [1024, 2]);
  view('primary-odd-scaled', 'ordinary', 2048, 1023, primary, [2048, 1024]);
  view('retry-even-scaled', 'ordinary', 1024, 1022, retry, [1024, 1022]);
  for (const [label, step, output] of [['below', -1, 2], ['tie', 0, 4], ['above', 1, 4]]) {
    view(`half-${label}`, 'ordinary', adjacent(3, step), retry, retry, [output, 1024]);
    view(`half-transpose-${label}`, 'ordinary', retry, adjacent(3, step), retry, [1024, output]);
    raster(`raster-half-${label}`, 'raster-finite', adjacent(3, step), output);
  }
  view('direct-area-4096', 'direct-area', 1, 1, 4096, [2048, 2048]);
  view('direct-area-portrait', 'direct-area', 2, 8, 4096, [1024, 4096]);
  view('direct-area-landscape', 'direct-area', 8, 2, 4096, [4096, 1024]);
  view('direct-area-odd', 'direct-area', 9, 16, 4097, [1536, 2730]);
  view('subnormal-square', 'extreme', min, min, primary, [Infinity, Infinity]);
  view('subnormal-landscape', 'extreme', 4 * min, min, retry, [Infinity, Infinity]);
  view('subnormal-viewport', 'extreme', 1, 1, min, [2, 2]);
  view('product-underflows', 'extreme', 1e-200, 1e-200, retry, [1024, 1024]);
  view('product-underflows-unequal', 'extreme', 1e-200, 2e-200, primary, [1024, 2048]);
  view('product-overflows', 'extreme', max, max, primary, [2, 2]);
  view('product-overflows-thin', 'extreme', max, 2, retry, [2, 2]);
  view('infinite-product-times-zero', 'extreme', max, max, min, [2, 2]);
  view('overflow-scale-product', 'extreme', 1e-300, 1e-100, max, [Infinity, Infinity]);
  view('mixed-extremes', 'extreme', min, max, primary, [2, 2048]);
  raster('raster-minimum', 'raster-finite', 0, 2);
  raster('raster-negative-zero', 'raster-finite', -0, 2);
  raster('raster-negative-tie', 'raster-finite', -3, 2);
  raster('raster-subnormal', 'raster-finite', min, 2);
  raster('raster-largest-finite', 'raster-finite', max, max);
  raster('raster-nan', 'raster-nonfinite', NaN, NaN);
  raster('raster-infinity', 'raster-nonfinite', Infinity, Infinity);
  raster('raster-negative-infinity', 'raster-nonfinite', -Infinity, 2);
  const fixed = rows.length;
  const mutationResults = checkMutants(oracle, rows);

  const next = random(seed);
  function positive() {
    const exponent = BigInt(next() % 2047);
    const fraction = (BigInt(next() & 0x0f_ffff) << 32n) | BigInt(next());
    const bits = (exponent << 52n) | fraction;
    return fromBits(bits || 1n);
  }
  for (let i = 0; i < count; i++) {
    const side = sides[next() & 1];
    const name = `seed-view-${i}`;
    switch (i % 5) {
      case 0:
        view(name, 'ordinary', (next() % 100_000 + 1) / 8, (next() % 100_000 + 1) / 8, side);
        break;
      case 1: {
        const odd = (next() % (side / 2)) * 2 + 1;
        const edge = adjacent(odd, next() % 3 - 1);
        const axes = next() & 1 ? [side, edge] : [edge, side];
        view(name, 'ordinary', ...axes, side);
        break;
      }
      case 2:
        view(name, 'extreme', positive(), positive(), side);
        break;
      case 3:
        view(name, 'direct-area', next() % 1024 + 1024, next() % 1024 + 1024, 4096);
        break;
      case 4:
        view(name, 'extreme', positive(), positive(), positive());
        break;
    }
    raster(`seed-raster-${i}`, 'raster-finite', (next() & 1 ? 1 : -1) * positive());
  }

  const groups = {};
  for (const { group, expected } of rows) {
    const totals = (groups[group] ??= { cases: 0, nonfinite: 0 });
    totals.cases++;
    if (!expected.every(Number.isFinite)) totals.nonfinite++;
  }
  function writeCases(prefix, cases) {
    writeFileSync(join(directory, `${prefix}cases.bin`), encode(cases));
    writeFileSync(join(directory, `${prefix}expected.json`), JSON.stringify(cases.map(row => ({
      name: row.name, expected: row.expected.map(hex),
    }))));
  }
  writeCases('', rows);
  writeCases('raster-', rows.filter(row => row.entry === 'rasterSide'));
  console.log(`JS ${process.version} via ${mode} at ${REVISION}, seed 0x${seed.toString(16)}`);
  for (const [path, digest] of PINS) console.log(`${path} SHA-256 ${digest}`);
  console.log(`${fixed} fixed + ${count} generated viewBox + ${count} generated rasterSide; ${JSON.stringify(groups)}`);
  for (const report of mutationResults) console.log(report);
}

function checkMutants({ compile, side, view }, fixed) {
  const cases = [
    ['swap-fields', view, 'width: rasterSide(width * scale), height: rasterSide(height * scale)',
      'width: rasterSide(height * scale), height: rasterSide(width * scale)', 'landscape-swap'],
    ['omit-area-cap', view, 'if (width * height * scale * scale > VIEW_PIXELS)',
      'if (false)', 'direct-area-4096'],
    ['floor-rounding', side, 'Math.round', 'Math.floor', 'half-tie'],
    ['omit-minimum', side, 'Math.max(2, Math.round(value / 2) * 2)',
      'Math.round(value / 2) * 2', 'thin-minimum'],
  ];
  return cases.map(([mutant, source, old, replacement, witness]) => {
    assert.equal(source.split(old).length, 2, `${mutant} must have one mutation site`);
    const mutated = source.replace(old, replacement);
    const changed = source === view ? compile(side, mutated) : compile(mutated, view);
    const { entry, values, expected } = fixed.find(row => row.name === witness);
    const output = changed[entry](...values);
    const actual = entry === 'viewBox' ? [output.width, output.height] : [output];
    assert(!expected.every((value, i) => Object.is(value, actual[i])), `${mutant} survived ${witness}`);
    return `JS mutant ${mutant} killed by ${witness}: [${actual.map(show)}] != [${expected.map(show)}]`;
  });
}

function compare(expectedPath, actualPath) {
  const rows = JSON.parse(readFileSync(expectedPath, 'utf8'));
  const bytes = readFileSync(actualPath);
  assert.equal(bytes.length, rows.length * 16, 'complete output count');
  const differences = [];
  rows.forEach(({ name, expected }, index) => {
    const wanted = expected.map(word => Buffer.from(word, 'hex').readDoubleLE());
    const actual = wanted.map((_, lane) => bytes.readDoubleLE(16 * index + 8 * lane));
    if (!wanted.every((value, lane) => Object.is(value, actual[lane]))) {
      differences.push({ name, actual: actual.map(show), wanted: wanted.map(show) });
    }
  });
  assert.equal(differences.length, 0, JSON.stringify(differences.slice(0, 4)));
  console.log(`${rows.length} outputs match pinned JS with Object.is`);
}

const [action, ...args] = process.argv.slice(2);
if (action === 'prepare') {
  const [mode, root, seed, count, directory] = args;
  prepare(mode, root, Number(seed), Number(count), directory);
} else if (action === 'compare') {
  compare(...args);
} else {
  throw new Error(`unknown judge action ${action}`);
}
