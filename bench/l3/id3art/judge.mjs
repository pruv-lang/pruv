import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';

const [source, copy, payload, seed, randomCount] = process.argv.slice(2);
const raw = await readFile(source, 'utf8');
assert.equal(createHash('sha256').update(raw).digest('hex'),
  '68063676f57033207268d320610f8e89f0f4dd49a69a814e782e77ddc65f384a');
const lines = raw.split('\n');
function exact(first, expected) {
  const wanted = expected.split('\n');
  const original = lines.slice(first - 1, first - 1 + wanted.length);
  original.forEach((line, index) => assert.equal(line.trim(), wanted[index]));
  return original.join('\n');
}
const flac = exact(165, [
  'let offset = 4;',
  'if (offset + 4 <= block.length) offset += 4 + block.readUInt32BE(offset);',
  'if (offset + 4 <= block.length) offset += 4 + block.readUInt32BE(offset) + 16;',
  'if (offset + 4 <= block.length) {',
  'const bytes = block.readUInt32BE(offset);',
  'if (offset + 4 + bytes <= block.length) pictures.push({ type: block.readUInt32BE(0), data: block.subarray(offset + 4, offset + 4 + bytes) });',
  '}',
].join('\n'));
const dispatch = [
  exact(193, "if (head.length === 10 && head.toString('latin1', 0, 3) === 'ID3' && head[3] >= 2 && head[3] <= 4) {").trim().slice(4, -3),
  exact(195, 'const length = 10 + syncsafe(head, 6);').trim().slice(15, -1),
  exact(196, 'if (length <= TAG_LIMIT) url = best(id3Pictures(await readAt(handle, 0, length)));').trim().split(')')[0].slice(4),
  exact(197, 'after = length + (head[3] === 4 && head[5] & 0x10 ? 10 : 0);').trim().slice(8, -1),
  exact(200, "if (!url && (await readAt(handle, after, 4)).toString('latin1') === 'fLaC') url = await flacArt(handle, after, source.size);").trim().split(') url')[0].slice(12).replace('(await readAt(handle, after, 4))', 'probe'),
  exact(201, "else if (!url && after === 0 && head.toString('latin1', 4, 8) === 'ftyp') url = await mp4Art(handle, source.size);").trim().split(') url')[0].slice(17),
];

function clone(first, last, changes) {
  const code = lines.slice(first - 1, last).join('\n');
  let traced = code;
  for (const [from, to] of changes) {
    assert.equal(traced.split(from).length, 2, from);
    traced = traced.replace(from, to);
  }
  return traced;
}

// Trace where the original parser's borrowed buffers came from, including unused arena bytes.
const tracedId3 = clone(76, 109, [
  ['function id3Pictures(tag: Buffer): Picture[] {', 'export function tracedId3(tag: Buffer, arena: Buffer[]): Picture[] {'],
  ['body = resync(body);', '{ body = resync(body); arena.push(body); }'],
  ['frame = resync(frame);', '{ frame = resync(frame); arena.push(frame); }'],
]);
const tracedBest = clone(27, 36, [
  ['function best(pictures: Picture[]): string | null {', 'export function tracedBest(pictures: Picture[]): number {'],
  ["return \`data:\${type};base64,\${data.toString('base64')}\`;", "return pictures.indexOf(picture) * 4 + (type === 'image/jpeg' ? 1 : 2);"],
  ['return null;', 'return -1;'],
]);
const covr = lines.slice(142, 150).join('\n');
await writeFile(copy, raw + '\nexport { best, syncsafe, resync, pictureFrame, id3Pictures, box, mp4Art, flacArt };\n'
  + tracedId3 + '\n' + tracedBest
  + '\nexport function covrPictures(items: Buffer) {\n' + covr + '\nreturn pictures;\n}\n'
  + '\nexport function flacBlock(block: Buffer) { const pictures: Picture[] = [];\n' + flac + '\nreturn pictures[0];\n}\n'
  + '\nexport function dispatch(head: Buffer, probe: Buffer) { const length = ' + dispatch[1]
  + '; const after = ' + dispatch[3] + '; return [+(' + dispatch[0] + '), length, +(' + dispatch[2]
  + '), after, +(' + dispatch[4] + '), +(' + dispatch[5] + '), +(' + dispatch[5].replace('after', '0') + ')]; }\n');
const oracle = await import(pathToFileURL(copy));
const empty = Buffer.alloc(0);
const jpeg = Buffer.from('ffd8ff0000000000', 'hex');
const png = Buffer.from('89504e470d0a1a0a', 'hex');
const hex = b => b.toString('hex') || '-';
const pack = b => b.length > 4096 && b.subarray(8).every(x => x === 0)
  ? '@' + b.length + ':' + hex(b.subarray(0, 8)) : hex(b);
const nums = row => row.join(',') || '-';
const join = (...parts) => Buffer.concat(parts);
const fourcc = text => Buffer.from(text, 'latin1').readUInt32BE();
function be(value, width = 4) {
  const b = Buffer.alloc(width);
  b.writeUIntBE(value, 0, width);
  return b;
}
const sync = n => Buffer.from([n >>> 21, (n >>> 14) & 127, (n >>> 7) & 127, n & 127]);
const tag = (v, flags, body = empty, size = body.length) =>
  join(Buffer.from([73, 68, 51, v, 0, flags]), sync(size), body);
const stuff = b => Buffer.from([...b].flatMap(x => x === 255 ? [255, 0] : [x]));
function picture(v, image = jpeg, type = 3, enc = 0, desc = empty) {
  return join(Buffer.from([enc]), Buffer.from(v === 2 ? 'JPG' : 'image/jpeg\0'),
    Buffer.from([type]), desc, Buffer.alloc(enc === 1 || enc === 2 ? 2 : 1), image);
}
function frame(v, body, format = 0, id = v === 2 ? 'PIC' : 'APIC', size = body.length) {
  return join(Buffer.from(id), v === 2 ? be(size, 3) : v === 4 ? sync(size) : be(size),
    v === 2 ? empty : Buffer.from([0, format]), body);
}
function atom(type, size, wide) {
  const header = join(be(size), Buffer.from(type));
  if (size !== 1 || wide === undefined) return header;
  const ext = Buffer.alloc(8);
  ext.writeBigUInt64BE(BigInt(wide));
  return join(header, ext);
}
const dataBox = (image, type = 'data') => join(atom(type, 16 + image.length), Buffer.alloc(8), image);
const flacBlock = (image, mime = empty, desc = empty, type = 3) =>
  join(be(type), be(mime.length), mime, be(desc.length), desc, Buffer.alloc(16), be(image.length), image);
function file(data) {
  return { async read(target, offset, length, position) {
    return { bytesRead: data.copy(target, offset, Math.min(position, data.length),
      Math.min(position + length, data.length)) };
  }};
}

const cases = [];
const expected = [];
function add(op, args, result) {
  cases.push([op, ...args].join(' '));
  expected.push(String(result));
}
const pfields = (p, data) => p
  ? [1, p.type, p.data.byteOffset - data.byteOffset, p.data.length] : [0, 0, 0, 0];
const addPicture = (v, b) => add('picture', [v, pack(b)], nums(pfields(oracle.pictureFrame(b, v), b)));
const addFlac = b => add('flac', [pack(b)], nums(pfields(oracle.flacBlock(b), b)));
const addSync = (b, at) => add('sync', [pack(b), at], oracle.syncsafe(b, at));
const addResync = b => add('resync', [pack(b)], hex(oracle.resync(b)));
function bestRows(rows, data, arena) {
  const pics = [];
  const ids = [];
  for (let row = 0; row + 4 <= rows.length; row += 4) {
    const [type, source, start, size] = rows.slice(row, row + 4);
    const backing = source === 0 ? data : source === 1 ? arena : null;
    if (!backing || start < 0 || start > backing.length || size < 0 || size > backing.length - start) continue;
    pics.push({ type, data: backing.subarray(start, start + size) });
    ids.push(row);
  }
  const result = oracle.tracedBest(pics);
  const url = oracle.best(pics);
  assert.equal(url, result < 0 ? null : 'data:image/' + (result % 4 === 1 ? 'jpeg' : 'png')
    + ';base64,' + pics[result >> 2].data.toString('base64'));
  return result < 0 ? -1 : ids[result >> 2] + result % 4;
}
function addId3(b) {
  const arena = [];
  let status = 0;
  let pics;
  try {
    pics = oracle.id3Pictures(b);
  } catch (error) {
    assert.ok(error instanceof RangeError);
    assert.ok(b[3] > 2 && b[3] !== 4 && (b[5] & 64) !== 0);
    status = 1;
  }
  let traced;
  try {
    traced = oracle.tracedId3(b, arena);
  } catch (error) {
    assert.equal(status, 1);
    assert.ok(error instanceof RangeError);
    traced = [];
  }
  assert.deepEqual(traced, pics ?? []);
  const rows = [];
  for (const p of traced) {
    let base = 0;
    let found = false;
    for (const chunk of arena) {
      const at = p.data.byteOffset - chunk.byteOffset;
      if (chunk.buffer === p.data.buffer && at >= 0 && at + p.data.length <= chunk.length) {
        rows.push(p.type, 1, base + at, p.data.length);
        found = true;
        break;
      }
      base += chunk.length;
    }
    if (!found) {
      const at = p.data.byteOffset - b.byteOffset;
      assert.ok(b.buffer === p.data.buffer && at >= 0 && at + p.data.length <= b.length);
      rows.push(p.type, 0, at, p.data.length);
    }
  }
  const bytes = join(...arena);
  add('id3', [pack(b)], [nums([status, ...rows]), hex(bytes), bestRows(rows, b, bytes)].join('/'));
}
async function addBox(b, at, end, type = 'covr') {
  const range = await oracle.box(file(b), at, end, type);
  add('box', [pack(b), at, end, fourcc(type)], nums(range ? [range.start, range.end] : [-1, -1]));
}
function addCovr(b) {
  const rows = oracle.covrPictures(b).flatMap(p => [p.type, 0, ...pfields(p, b).slice(2)]);
  add('covr', [pack(b)], [nums(rows), bestRows(rows, b, empty)].join('/'));
}
const addBest = (rows, data, arena = empty) =>
  add('best', [nums(rows), pack(data), pack(arena)], bestRows(rows, data, arena));
const addDispatch = (head, probe) => add('dispatch', [pack(head), pack(probe)], nums(oracle.dispatch(head, probe)));

for (const b of [empty, Buffer.from([255]), Buffer.from([255, 0]), Buffer.from([255, 0, 0, 255, 255, 0]), jpeg, png]) {
  addResync(b);
  for (let at = 0; at <= b.length + 1; at++) addSync(b, at);
}
for (const v of [2, 3, 4]) {
  for (const enc of [0, 1, 2, 3]) {
    const p = picture(v, jpeg, 3, enc, Buffer.from(enc === 1 || enc === 2 ? [1, 0, 0, 2] : [65]));
    for (let cut = 0; cut <= p.length; cut++) addPicture(v, p.subarray(0, cut));
    addId3(tag(v, 0, frame(v, p)));
  }
  for (const flags of [0, 16, 64, 128, 192]) {
    const extended = flags & 64 && v > 2 ? (v === 4 ? sync(4) : be(0)) : empty;
    const body = join(extended, frame(v, picture(v, png, 0)), frame(v, picture(v, jpeg)));
    addId3(tag(v, flags, flags & 128 ? stuff(body) : body));
    for (let cut = 0; cut < 15; cut++) addId3(tag(v, flags, body).subarray(0, cut));
    for (const length of [0, 16777215, 16777216, 16777217, 268435465]) {
      addDispatch(tag(v, flags, empty, Math.max(0, length - 10)), Buffer.from('fLaC'));
    }
  }
  const valid = frame(v, picture(v));
  const prefix = join(frame(v, Buffer.alloc(0), 0, v === 2 ? 'T01' : 'T001'), valid);
  addId3(tag(v, 0, prefix));
  addId3(tag(v, 0, join(frame(v, empty, 0, v === 2 ? 'pIC' : 'aPIC'), valid)));
  addId3(tag(v, 0, join(frame(v, empty, 0, undefined, 1000), valid)));
}
for (const flag of [1, 2, 4, 8, 12, 32, 64, 67, 128, 192]) {
  for (const v of [3, 4]) {
    const prefix = v === 4 ? Buffer.alloc((flag & 64 ? 1 : 0) + (flag & 1 ? 4 : 0)) : Buffer.alloc(flag & 32 ? 1 : 0);
    const p = v === 4 && flag & 2 ? stuff(picture(v)) : picture(v);
    addId3(tag(v, 0, join(frame(v, join(prefix, p), flag), frame(v, picture(v, png), 2))));
    addId3(tag(v, 0, frame(v, Buffer.alloc(1), flag)));
  }
}
for (const size of [0, 1, 7, 8, 9, 16, 0xffffffff]) {
  for (const wide of [undefined, 15n, 16n, 17n, (1n << 53n) - 1n, 1n << 53n, (1n << 64n) - 1n]) {
    const b = join(atom('free', 8), atom('covr', size, wide));
    for (const end of [7, 16, b.length, b.length + 8, Number.MAX_SAFE_INTEGER]) await addBox(b, 0, end);
  }
}
for (let cut = 0; cut <= 16; cut++) await addBox(atom('covr', 1, 16).subarray(0, cut), 0, 16);
for (const wide of [(1n << 53n) - 1n, 1n << 53n]) {
  await addBox(atom('covr', 1, wide), 0, Number.MAX_SAFE_INTEGER);
}
await addBox(join(Buffer.alloc(3), atom('covr', 8)), 3, 11);
const cover = join(dataBox(empty, 'junk'), dataBox(png), dataBox(jpeg));
for (let cut = 0; cut <= cover.length; cut++) addCovr(cover.subarray(0, cut));
addCovr(join(dataBox(empty), dataBox(jpeg)));
const block = flacBlock(png, Buffer.from('image/png'), Buffer.from('cover'), 0xffffffff);
for (let cut = 0; cut <= block.length; cut++) addFlac(block.subarray(0, cut));
addFlac(flacBlock(empty));
addFlac(join(be(3), be(0xffffffff), Buffer.alloc(24)));
addBest([0, 0, 0, 8, 3, 1, 0, 8], jpeg, png);
addBest([3, 0, 0, 7, 0, 1, 0, 8], jpeg, png);
addBest([3, 0, -1, 8, 3, 0, 1, 8, 3, 7, 0, 8, 0, 0, 0, 8, 3], jpeg);
addBest([3, 0, 0, 8, 3, 0, 8, 8], join(png, jpeg));
addBest([], jpeg);
addBest([3, 0, 0], jpeg);
for (const size of [8388607, 8388608, 8388609]) {
  addBest([3, 0, 0, size], join(jpeg, Buffer.alloc(size - 8)));
}
for (const b of [empty, Buffer.from('....ftyp'), Buffer.from('....ftyp..'), tag(1, 0), tag(5, 0), tag(4, 0).subarray(0, 9)]) {
  for (const probe of [empty, Buffer.from('fLa'), Buffer.from('fLaC'), Buffer.from('fLaC.')]) addDispatch(b, probe);
}

let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const bytes = count => Buffer.from(Array.from({ length: count }, () => rand(256)));
for (let i = 0; i < Number(randomCount); i++) {
  const v = 2 + rand(3);
  const flags = rand(2) ? 128 : 0;
  let b;
  switch (i % 10) {
    case 0:
    case 1: {
      const body = frame(v, picture(v, rand(2) ? jpeg : png, rand(5), rand(4), bytes(rand(9))));
      b = tag(v, flags, flags ? stuff(body) : body);
      if (rand(2)) b[rand(b.length)] = rand(256);
      if (rand(2)) b = b.subarray(0, rand(b.length + 1));
      addId3(b);
      break;
    }
    case 2: addResync(bytes(rand(120))); break;
    case 3: addSync(bytes(rand(10)), rand(12)); break;
    case 4: addPicture(v, bytes(rand(40))); break;
    case 5: await addBox(join(atom('free', 8), atom('covr', rand(24)), bytes(rand(24))), 0, 8 + rand(50)); break;
    case 6: addCovr(join(dataBox(bytes(rand(12))), bytes(rand(33)))); break;
    case 7: addFlac(flacBlock(bytes(rand(80)), bytes(rand(8))).subarray(0, rand(64))); break;
    case 8: {
      const data = join(jpeg, png, bytes(rand(24)));
      const rows = Array.from({ length: rand(12) }, () =>
        [rand(5), rand(4) - 1, rand(3) * 8 - 8, rand(4) * 8]).flat();
      addBest(rows, data, png);
      break;
    }
    case 9: addDispatch(bytes(rand(12)), rand(2) ? Buffer.from('fLaC') : bytes(rand(6))); break;
  }
}
await writeFile(payload, cases.join('\n') + '\n');
process.stdout.write(expected.join('\n') + '\n');
console.error('Oracle SHA-256 verified; ' + cases.length + ' cases (seed ' + seed + ')');
