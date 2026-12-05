import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { stripTypeScriptTypes } from 'node:module';
import { deflateRawSync, inflateRawSync } from 'node:zlib';

const [lair, wire, seed, random, runner, lane] = process.argv.slice(2);
const source = readFileSync(join(lair, 'src/desktop/update/zip-entries.ts'), 'utf8');
const sha = '08f9ae21b2fb5a9a2b78cef704de89ce9149fbdc8c97205af496299fc9096c76';
if (createHash('sha256').update(source).digest('hex') !== sha) throw Error('Lair 8bd72631 source differs');
const keys = ['ok', 'zipUnreadable', 'zipUnsupported', 'entryExtraField', 'entryEncrypted',
  'entryKindBad', 'entryHeaderDiffers', 'linkTargetBad'];
const decode = bytes => new TextDecoder('utf-8', { fatal: true }).decode(bytes);
const sig = 0x08074b50;
let archive, rows, nameRange;
const open = async () => ({
  stat: async () => ({ size: archive.length }),
  read: async (buffer, offset, length, position) => ({
    bytesRead: archive.copy(buffer, offset, position, position + length),
  }),
  close: async () => {},
});
const t = (key, context) => JSON.stringify([keys.indexOf(key.split('.').at(-1)), context?.name]);
const js = stripTypeScriptTypes(source.replace(/^import .*\n/gm, '').replace('export async', 'async'))
  .replace('name = decodeUtf8(nameBytes);', `name = decodeUtf8(nameBytes);
    const start = centralOffset + pos + CENTRAL_FIXED;
    setNameRange([start + (nameBytes.subarray(0, 3).equals(bom) ? 3 : 0), start + nameLength]);`)
  .replace('entries.push(entry);', `record([['file', 'dir', 'link'].indexOf(kind), method,
    compressedSize, originalSize, crc, localOffset, dataStart], entry);`);
const bom = Buffer.from('efbbbf', 'hex');
const { readZipEntries, checkExtra, findEndRecord } = new Function(
  'open', 't', 'inflateRawSync', 'record', 'bom', 'setNameRange',
  js + '\nreturn { readZipEntries, checkExtra, findEndRecord };',
)(open, t, inflateRawSync, (row, entry) => rows.push([[...nameRange, ...row], entry]), bom, range => { nameRange = range; });

const empty = Buffer.alloc(0);
function zip(entries, order = entries.map((_, i) => i), comment = empty) {
  const locals = [], centrals = [];
  let offset = 0;
  for (const e of entries) {
    const name = Buffer.from(e.name ?? 'f');
    const raw = Buffer.from(e.raw ?? '');
    const method = e.method ?? 0;
    const payload = e.payload ?? (method === 8 ? deflateRawSync(raw) : raw);
    const extra = e.extra ?? empty;
    const localExtra = e.localExtra ?? empty;
    const flags = (e.flags ?? 0) | (e.descriptor ? 8 : 0);
    const crc = e.crc ?? 0;
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50);
    local.writeUInt16LE(flags, 6);
    local.writeUInt16LE(method, 8);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(payload.length, 18);
    local.writeUInt32LE(e.original ?? raw.length, 22);
    local.writeUInt16LE(name.length, 26);
    local.writeUInt16LE(localExtra.length, 28);
    const tail = Buffer.alloc(e.descriptor === 'signed' ? 16 : e.descriptor ? 12 : 0);
    if (tail.length) {
      if (tail.length === 16) tail.writeUInt32LE(sig);
      tail.writeUInt32LE(crc, tail.length - 12);
      tail.writeUInt32LE(payload.length, tail.length - 8);
      tail.writeUInt32LE(e.original ?? raw.length, tail.length - 4);
    }
    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50);
    central[5] = e.host ?? 3;
    central.writeUInt16LE(flags, 8);
    central.writeUInt16LE(method, 10);
    central.writeUInt32LE(crc, 16);
    central.writeUInt32LE(payload.length, 20);
    central.writeUInt32LE(e.original ?? raw.length, 24);
    central.writeUInt16LE(name.length, 28);
    central.writeUInt16LE(extra.length, 30);
    central.writeUInt32LE((e.mode ?? 0) * 65536, 38);
    central.writeUInt32LE(offset, 42);
    locals.push(Buffer.concat([local, name, localExtra, payload, tail]));
    centrals.push(Buffer.concat([central, name, extra]));
    offset += locals.at(-1).length;
  }
  const central = Buffer.concat(order.map(i => centrals[i]));
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50);
  end.writeUInt16LE(order.length, 8);
  end.writeUInt16LE(order.length, 10);
  end.writeUInt32LE(central.length, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(comment.length, 20);
  return Buffer.concat([...locals, central, end, comment]);
}

const link = { mode: 0o120000 };
const base = zip([{ raw: 'abc' }]);
const mixed = zip([{ name: '\ufeffé🦉', raw: 'hello', method: 8 }, { name: 'd/', mode: 0o040000 },
  { ...link, raw: 'dir/é', descriptor: 'signed' }, { ...link, raw: 'target', method: 8, descriptor: 'unsigned', crc: sig },
  { name: 'x', extra: Buffer.from('5558010078', 'hex'), localExtra: Buffer.from('75780000', 'hex') }], [3, 1, 4, 0, 2]);
const cases = [];
const add = (label, data, op = 'E', a = 0, b = data.length) => cases.push({ label, data, op, a, b });
add('empty', zip([]));
add('size21', Buffer.alloc(21));
add('size22', Buffer.alloc(22));
add('stored', base);
add('shuffled', mixed);
add('unsigned-signature-crc-with-following-span', zip([{ descriptor: 'unsigned', crc: sig }, {}]));
add('BOM-only', zip([{ name: '\ufeff' }]));
add('BOM-only-encrypted', zip([{ name: '\ufeff', flags: 1 }]));
add('double-BOM', zip([{ name: '\ufeff\ufefff' }]));
add('central-length', zip([{}], []));
add('duplicate-span', zip([{}], [0, 0]));
add('first-local-nonzero', zip([{}, {}], [1]));
add('span-gap', zip([{}, {}, {}], [0, 2]));
add('span-trailing', zip([{}, {}], [0]));
const badDescriptor = zip([{ descriptor: 'signed' }]);
badDescriptor[35] = 1;
add('descriptor-mismatch', badDescriptor);
const shortDescriptor = zip([{}]);
shortDescriptor.writeUInt16LE(8, 6);
shortDescriptor.writeUInt16LE(8, 31 + 8);
add('descriptor-missing', shortDescriptor);
add('encrypted', zip([{}, { flags: 1, extra: Buffer.of(1) }]));
add('unknown-extra', zip([{}, { extra: Buffer.alloc(4) }]));
add('truncated-extra-header', zip([{ extra: Buffer.alloc(3) }]));
add('truncated-extra-before-id', zip([{ extra: Buffer.of(0, 0, 1, 0) }]));
add('unknown-local-extra', zip([{ localExtra: Buffer.alloc(4) }]));
add('bad-kind', zip([{ mode: 0o020000 }]));
add('bad-kind-non-unix', zip([{ ...link, host: 0 }]));
add('kind-slash', zip([{ name: 'd/', mode: 0o100000 }]));
add('bad-method', zip([{ ...link, method: 99, raw: 't' }]));
add('bad-inflate-before-encryption', zip([{ ...link, method: 8, payload: Buffer.of(0xff), original: 1 }, { flags: 1 }]));
add('valid-inflate-before-encryption', zip([{ ...link, method: 8, raw: 't' }, { flags: 1 }]));
add('inflate-size-mismatch', zip([{ ...link, method: 8, raw: 'xy', original: 1 }]));
add('stored-size-mismatch', zip([{ ...link, raw: 'xy', original: 1 }]));
for (const n of [0, 1, 1024, 1025]) add('link-target-' + n, zip([{ ...link, raw: 'a'.repeat(n) }]));
for (const n of [2048, 2049]) {
  const payload = Buffer.alloc(n);
  deflateRawSync(Buffer.from('a')).copy(payload);
  add('link-compressed-' + n, zip([{ ...link, method: 8, payload, original: 1 }]));
}
for (const hex of ['80', 'c080', 'e08080', 'eda080', 'f0808080', 'f4908080', 'f5', 'e282', 'e228a1', 'f48fbfbf']) {
  const bytes = Buffer.from(hex, 'hex');
  add('name-' + hex, zip([{ name: bytes, flags: 1 }]));
  add('stored-link-' + hex, zip([{ ...link, raw: bytes }]));
  add('deflated-link-' + hex, zip([{ ...link, raw: bytes, method: 8 }]));
  add('link-check-' + hex, bytes, 'L', bytes.length);
}
add('link-check-empty', empty, 'L');
add('link-check-size', Buffer.of(65), 'L', 2);
for (const n of [1, 65534, 65535]) add('comment-' + n, zip([], [], Buffer.alloc(n)), 'F');
add('before-search-window', Buffer.concat([zip([]), Buffer.alloc(65536)]), 'F');
add('eocd22', zip([]), 'F');
add('eocd-at-search-limit', Buffer.concat([Buffer.alloc(65535), zip([])]), 'F');
add('eocd-after-search-limit', Buffer.concat([Buffer.alloc(65536), zip([])]), 'F');
add('eocd21', Buffer.alloc(21), 'F');
for (const hex of ['', '00', '00000000', '555800005554000075780000', '00000100']) {
  const extra = Buffer.from(hex, 'hex');
  const padded = Buffer.concat([Buffer.of(99), extra, Buffer.of(99)]);
  add('extra-' + hex, padded, 'Q', 1, padded.length - 1);
}
for (const [label, index, value] of [
  ['disk', base.length - 18, 1], ['count', base.length - 14, 2],
  ['central-offset', base.length - 6, 0], ['local-name', 30, 120], ['local-crc', 14, 1],
  ['local-signature', 0, 0], ['central-signature', 34, 0],
]) {
  const changed = Buffer.from(base);
  changed[index] = value;
  add(label, changed);
}
for (const [label, index, width] of [
  ['zip64-count', base.length - 14, 4],
  ['zip64-central-size', base.length - 10, 4],
  ['zip64-central-offset', base.length - 6, 4],
  ['zip64-entry-size', 34 + 20, 4],
  ['entry-disk', 34 + 34, 2],
]) {
  const changed = Buffer.from(base);
  changed.fill(0xff, index, index + width);
  add(label, changed);
}
const linkPastCentral = zip([{ ...link, raw: 'a' }]);
linkPastCentral.writeUInt32LE(2, 18);
linkPastCentral.writeUInt32LE(2, 32 + 20);
add('link-range', linkPastCentral);
// base = one stored entry 'f' / 'abc': local header at 0, central header at 34.
for (const [label, index] of [
  ['local-flags', 6], ['local-method', 8], ['local-compressed', 18], ['local-original', 22],
  ['local-name-length', 26], ['local-extra-length', 28],
]) {
  const changed = Buffer.from(base);
  changed[index] ^= 2;
  add(label, changed);
}
for (const [label, index] of [['zip64-entry-original', 34 + 24], ['zip64-entry-offset', 34 + 42]]) {
  const changed = Buffer.from(base);
  changed.fill(0xff, index, index + 4);
  add(label, changed);
}
// signed descriptor starts at 34: signature, crc, compressed, original.
for (const [label, index] of [['descriptor-compressed', 42], ['descriptor-original', 46]]) {
  const changed = zip([{ raw: 'abc', descriptor: 'signed' }]);
  changed[index] ^= 1;
  add(label, changed);
}
let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state >>> 8;
}
for (let i = 0; i < Number(random); ++i) {
  const data = Buffer.from(i % 2 ? base : mixed);
  const flips = 1 + next() % 5;
  for (let j = 0; j < flips; ++j) data[next() % data.length] ^= 1 + next() % 255;
  add('mutation-' + i, data);
}

const encode = ({ op, a, b, data }) => [op, a, b, data.toString('hex')].join(' ');
const input = cases.map(encode).join('\n') + '\n';
if (!runner) {
  writeFileSync(wire, [
    { op: 'E', data: zip(Array.from({ length: 10000 }, () => ({})), Array.from({ length: 10000 }, (_, i) => 9999 - i)) },
    { op: 'E', data: zip(Array.from({ length: 200 }, () => ({}))) },
    { op: 'F', data: zip([], [], Buffer.alloc(65535)) },
    { op: 'Q', data: Buffer.from('55580000'.repeat(200), 'hex'), a: 0, b: 800 },
  ].map(c => encode({ a: 0, b: 0, ...c })).join('\n') + '\n');
  console.log(`Prepared ${cases.length} pinned Lair cases`);
} else {
  function run(payload) {
    const result = spawnSync(runner, [lane], { input: payload, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
    if (result.status !== 0) throw Error(result.error ?? result.stderr ?? 'runner failed');
    return result.stdout.trimEnd().split('\n').map(line => line.split(' ').map(Number));
  }

  function errorCode(error) {
    const [code] = JSON.parse(error.message);
    if (code < 1) throw error;
    return code;
  }

  async function expected({ data, op, a, b }) {
    archive = data;
    if (op === 'E') {
      rows = [];
      nameRange = [0, 0];
      let code = 0;
      try { await readZipEntries('archive'); } catch (e) { code = errorCode(e); }
      return [code, ...(code >= 3 ? nameRange : [0, 0]), rows];
    }
    if (op === 'Q') {
      try { checkExtra(data.subarray(a, b), 'extra'); return [0]; }
      catch (e) { return [errorCode(e)]; }
    }
    if (op === 'F') {
      try { return [(await findEndRecord(await open(), data.length)).position]; }
      catch (e) { if (errorCode(e) === 1) return [-1]; throw e; }
    }
    if (data.length !== a) return [7];
    try { decode(data); return [0]; } catch { return [7]; }
  }

  const actual = run(input);
  if (actual.length !== cases.length) throw Error('Result count differs');
  const inflated = [];
  for (let i = 0; i < cases.length; ++i) {
    const c = cases[i];
    if (c.op !== 'E') continue;
    const [code, start, end, n] = actual[i];
    if (n < 0 || actual[i].length !== 4 + 9 * n) throw Error('Invalid core result layout');
    const entries = [];
    for (let j = 0; j < n; ++j) {
      const row = Array.from({ length: 9 }, (_, k) => actual[i][4 + k * n + j]);
      const [lo, hi, kind, method, compressed, original, , , dataStart] = row;
      if (lo < 0 || hi < lo || hi > c.data.length || kind < 0 || kind > 2) throw Error('Invalid entry');
      const name = c.data.subarray(lo, hi).toString('utf8');
      const entry = { name, kind: ['file', 'dir', 'link'][kind] };
      if (kind === 2) {
        let raw;
        try {
          const payload = c.data.subarray(dataStart, dataStart + compressed);
          raw = method === 8 ? inflateRawSync(payload, { maxOutputLength: 1024 }) : payload;
        } catch {
          entries.push({ bad: true, row });
          break;
        }
        entry.linkTarget = raw.toString('utf8');
        if (raw.subarray(0, 3).equals(bom)) entry.linkTarget = entry.linkTarget.slice(1);
        if (method === 8) {
          inflated.push({ op: 'L', a: original, b: 0, data: raw, pending: { row, entry } });
          entries.push(inflated.at(-1).pending);
        } else {
          entries.push({ row, entry });
        }
      } else {
        entries.push({ row, entry });
      }
    }
    actual[i] = [code, start, end, entries];
  }
  if (inflated.length) {
    const checks = run(inflated.map(encode).join('\n') + '\n');
    for (let i = 0; i < inflated.length; ++i) inflated[i].pending.bad = checks[i][0] !== 0;
  }
  let mismatches = 0;
  for (let i = 0; i < cases.length; ++i) {
    const c = cases[i];
    const want = await expected(c);
    let got = actual[i];
    if (c.op === 'E') {
      const entries = got[3];
      const bad = entries.findIndex(e => e.bad);
      if (bad >= 0) got = [7, ...entries[bad].row.slice(0, 2), entries.slice(0, bad)];
      got[3] = got[3].map(({ row, entry }) => [row, entry]);
    }
    if (JSON.stringify(got) !== JSON.stringify(want)) {
      if (mismatches++ < 5) console.log(c.label, 'expected', JSON.stringify(want), 'got', JSON.stringify(got));
    }
  }
  console.log(`${cases.length - mismatches}/${cases.length} cases passed, ${mismatches} mismatches`);
  process.exitCode = Number(mismatches !== 0);
}
