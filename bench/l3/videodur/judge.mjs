import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { posix, win32 } from 'node:path';
import { pathToFileURL } from 'node:url';

const [source, copy, payload, seed, randomCount] = process.argv.slice(2);
const raw = await readFile(source, 'utf8');
const lines = raw.trimEnd().split('\n');
const hash = text => createHash('sha256').update(text).digest('hex').slice(0, 16);
assert.equal(lines.length, 97);
assert.equal(hash(raw), '0b183ab6d16f955d');
for (const [first, last, prefix, digest] of [
  [7, 17, 'const VIDEO_EXTENSIONS', '7f682d2f17851215'],
  [19, 47, 'async function readAt', '37bb869f7b0cafae'],
  [49, 71, 'function durationOf', '58cce4a0f559d988'],
  [73, 97, "  try {", '6a8aee75addbb210'],
]) {
  assert.ok(lines[first - 1].startsWith(prefix));
  assert.equal(hash(lines.slice(first - 1, last).join('\n') + '\n'), digest);
}
await writeFile(copy, raw + '\nexport { boxAt, durationOf };\n');
const { boxAt, durationOf, readVideoDurationMs } = await import(pathToFileURL(copy));
const max = Number.MAX_SAFE_INTEGER;
const moovMax = 512 * 1024 * 1024;
const empty = Buffer.alloc(0);
const hex = value => Buffer.from(value).toString('hex') || '-';
const joined = (...parts) => Buffer.concat(parts);
const extensions = new Set(['.mp4', '.mov', '.m4v']);

let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const pick = list => list[rand(list.length)];
const bytes = n => Buffer.from(Array.from({ length: n }, () => rand(256)));

// The declared end lives outside the backing buffer. Reads also exercise readAt's partial-read loop.
function handle(data, origin = 0, chunk = 5) {
  return {
    async read(target, offset, length, position) {
      const start = position - origin;
      if (start < 0 || start >= data.length) return { bytesRead: 0 };
      return { bytesRead: data.copy(target, offset, start, Math.min(data.length, start + length, start + chunk)) };
    },
  };
}

function header(type, field, wide = 0n) {
  const head = Buffer.alloc(field === 1 ? 16 : 8);
  head.writeUInt32BE(field);
  head.write(type, 4, 4, 'latin1');
  if (field === 1) head.writeBigUInt64BE(BigInt(wide), 8);
  return head;
}

function box(type, data = empty, form = 'normal') {
  if (form === 'wide') return joined(header(type, 1, data.length + 16), data);
  return joined(header(type, form === 'rest' ? 0 : data.length + 8), data);
}

function body(version, ts, duration) {
  const data = Buffer.alloc(version === 0 ? 20 : 32);
  data[0] = version;
  data.writeUInt32BE(ts, version === 0 ? 12 : 20);
  if (version === 0) data.writeUInt32BE(Number(duration), 16);
  else data.writeBigUInt64BE(BigInt(duration), 24);
  return data;
}

function exactBody(data) {
  let scale;
  let duration;
  if (data[0] === 0 && data.length >= 20) {
    scale = data.readUInt32BE(12);
    duration = BigInt(data.readUInt32BE(16));
    if (duration === 0xffffffffn) return -1;
  } else if (data[0] === 1 && data.length >= 32) {
    scale = data.readUInt32BE(20);
    duration = data.readBigUInt64BE(24);
    if (duration > BigInt(max)) return -1;
  } else {
    return -1;
  }
  if (scale === 0) return -1;
  const ts = BigInt(scale);
  const ms = (2n * duration * 1000n + ts) / (2n * ts);
  return ms > 0n && ms <= BigInt(max) ? Number(ms) : -1;
}

const cases = [];
const answers = [];
let known = 0;
let smallest;
function add(input, ts, exact = ts) {
  cases.push(input);
  answers.push(String(exact));
  if (ts !== exact) known++;
}
function name(path) {
  for (const [windows, platform] of [posix, win32].entries()) {
    add(`N ${windows} ${hex(path)}`, Number(extensions.has(platform.extname(path).toLowerCase())));
  }
}
async function head(data, position, end) {
  const result = await boxAt(handle(data, position), position, end);
  const kind = result?.type === 'moov' ? 1 : result?.type === 'mvhd' ? 2 : 0;
  const length = Math.min(16, end - position);
  const read = length >= 8 && data.length >= length ? data.subarray(0, length) : empty;
  add(`H ${position} ${end} ${hex(read)}`, result ? `1,${kind},${result.size},${result.header}` : '0,0,0,0');
}
function duration(data) {
  const ts = durationOf(data) ?? -1;
  const exact = exactBody(data);
  add(`D ${hex(data)}`, ts, exact);
  if (ts !== exact) {
    const value = data.readBigUInt64BE(24);
    if (!smallest || value < smallest.value) {
      smallest = { value, scale: data.readUInt32BE(20), ts, exact };
    }
  }
}
async function file(data, size = data.length, path = 'clip.MP4', kdBody) {
  const ts = (await readVideoDurationMs(handle(data), path, size)) ?? -1;
  // For the fixed single-moov, single-mvhd KD fixture the host reaches this exact body.
  const exact = kdBody ? exactBody(kdBody) : ts;
  add(`F ${hex(path)} ${size} ${hex(data)}`, ts, exact);
}

const names = ['', '.', '..', '.mp4', '..mp4', 'a.mp4', 'a.M4V', 'a.MoV', 'a.mp4/', 'dir/.mp4',
  'a.mp4.txt', 'C:.mp4', 'C:a.mp4', '1:.mp4', 'É:.mp4', 'C:\\dir\\.mp4', '\\a.mov\\',
  'x\\.mp4', 'x/.mp4\\', '/.mp4//', '한글.MoV', 'a.mp4\0', 'a.mp4:stream', '//server/share/.mov'];
names.forEach(name);
for (const position of [0, 11, max - 24, max - 8, max]) {
  for (const gap of [0, 7, 8, 15, 16, 24, max]) {
    if (gap > max - position) continue;
    for (const [field, wide] of [[0], [1, 8], [1, 16], [1, max], [1, BigInt(max) + 1n], [2], [7], [8], [9], [24], [0xffffffff]]) {
      const data = joined(header('moov', field, wide), bytes(16));
      await head(data, position, position + gap);
    }
  }
}
for (const [version, scale, value] of [
  [0, 1000, 0], [0, 1, 1], [0, 1000, 123], [0, 1000, 0xffffffff], [0, 1000, 0xfffffffe],
  [0, 2000, 1], [0, 2001, 1], [0, 1999, 1], [0, 0, 123],
  [1, 1000, max], [1, 1000, BigInt(max) + 1n], [1, 999, max], [1, 0, max],
  [1, 1, Math.floor(max / 1000)], [1, 1, Math.floor(max / 1000) + 1],
  [2, 1000, 123],
]) {
  const data = body(version, scale, value);
  for (const length of [0, 1, 19, 20, 31, 32]) duration(data.subarray(0, length));
}

// For odd scales coprime with 1000, choose a residue just below half.
// Probe either side of the quotient's binary precision boundary for that scale.
for (let bits = 1; bits <= 31; bits++) {
  let scale = (1n << BigInt(bits)) + 1n;
  if (scale % 5n === 0n) scale += 2n;
  let residue = (scale - 1n) / 2n;
  while (residue % 1000n !== 0n) residue += scale;
  residue /= 1000n;
  const threshold = ((1n << BigInt(52 - bits)) * scale + 999n) / 1000n;
  const block = (threshold - residue) / scale;
  for (const offset of [-1n, 0n, 1n, 2n]) {
    duration(body(1, Number(scale), (block + offset) * scale + residue));
  }
}

// Sweep a nearby interval over adjacent timescales as well.
const center = Math.floor(2 ** 52 / 1000 * 1.125);
const firstMismatchByScale = new Set();
for (let offset = -2048; offset <= 2048; offset++) {
  for (let scale = 769; scale <= 1281; scale++) {
    const value = center + offset;
    const scaled = value * 1000;
    // Only compute BigInt near a half-integer where f64 can disagree.
    const roundedInput = scaled / scale;
    if (Math.abs(roundedInput % 1 - 0.5) > 0.002) continue;
    const data = body(1, scale, value);
    if ((durationOf(data) ?? -1) === exactBody(data)) continue;
    if (!firstMismatchByScale.has(scale)) {
      firstMismatchByScale.add(scale);
      duration(data);
    }
  }
}
assert.ok(smallest, 'adversarial search must exercise KD-1');
const kd = body(1, smallest.scale, smallest.value);
await file(box('moov', box('mvhd', kd)), undefined, undefined, kd);

const free = box('free');
const v0 = box('mvhd', body(0, 2000, 3));
const v1 = box('mvhd', body(1, 3001, 987654), 'wide');
for (const before of [0, 1, 62, 63, 64, 65]) {
  for (const inside of [0, 1, 62, 63, 64, 65]) {
    const data = joined(...Array(before).fill(free), box('moov', joined(...Array(inside).fill(free), v0)), free);
    await file(data);
  }
}
await file(joined(header('moov', moovMax), v0), moovMax);
await file(joined(header('moov', moovMax + 1), v0), moovMax + 1);
await file(joined(header('moov', 1, max), v0), max);
await file(joined(header('moov', 1, max), v0), max + 1);
await file(joined(header('moov', 1, BigInt(max) + 1n), v0), max);
await file(box('moov', v0), max);
await file(box('moov', v0), max + 1);
await file(box('moov', v0), 15);
await file(box('moov', v0), 16);
await file(box('moov', v0), undefined, '.mp4');
await file(joined(box('moov'), box('moov', v0)));
await file(box('moov', joined(box('mvhd'), v0)));
await file(box('moov', joined(box('mvhd', body(2, 1, 1)), v0)));
await file(box('moov', v1, 'wide'));
await file(box('moov', box('mvhd', body(0, 3, 2), 'rest'), 'rest'));

for (let i = 0; i < Number(randomCount); i++) {
  switch (i % 4) {
    case 0:
      name(pick(['', 'C:', 'Z:', '1:', 'dir/', 'dir\\', '.']) +
        pick(['', '.', 'clip', '영상', 'a.b', '\\p', 'a/']) +
        pick(['.MP4', '.m4V', '.mov', '.mpeg', '.']) + pick(['', '', '/', '\\', '//', '/\\']));
      break;
    case 1: {
      const field = pick([0, 1, 1, 7, 8, 9, 16, rand(80)]);
      const data = joined(header(pick(['moov', 'mvhd', 'free', '\0abc']), field,
        pick([rand(100), max, BigInt(max) + 1n])), bytes(16));
      const position = pick([0, rand(10000), max - 120]);
      await head(data.subarray(0, rand(data.length + 1)), position, position + rand(121));
      break;
    }
    case 2: {
      const version = rand(3);
      const value = pick([0, 1, rand(2 ** 32), version ? rand(2 ** 32) * 2 ** 20 : 0xffffffff]);
      const data = body(version, pick([0, 1, 1000, rand(2 ** 32)]), value);
      duration(rand(3) ? data : data.subarray(0, rand(data.length)));
      break;
    }
    case 3: {
      const form = () => pick(['normal', 'wide', 'rest']);
      const siblings = n => Array.from({ length: n }, () => box('free', bytes(rand(15)), pick(['normal', 'wide'])));
      const version = rand(3);
      const mvhd = box('mvhd', body(version, rand(4096), rand(2 ** 32)), form());
      const moov = box('moov', joined(...siblings(rand(5)), mvhd, ...siblings(rand(3))), form());
      const data = joined(...siblings(rand(8)), moov, ...siblings(rand(4)));
      const available = rand(4) ? data : data.subarray(0, rand(data.length));
      await file(available, rand(2) ? data.length : available.length, pick(['x.mp4', '..MOV', 'x.m4v/', 'x.txt']));
      break;
    }
  }
}

await writeFile(payload, cases.join('\n') + '\n');
console.error(`Oracle 7ef7449c: ${lines.length} lines, whole file and four ranges verified`);
console.error(`KD-1: ${known} differences; smallest duration found ${smallest.value}, timescale ${smallest.scale}, TS ${smallest.ts}, exact ${smallest.exact}`);
console.log(answers.join('\n'));
