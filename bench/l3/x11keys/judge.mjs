import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' },
  seed: { type: 'string', default: '1' },
  random: { type: 'string', default: '300' },
} });
const path = 'src/desktop/x11-text.ts';
const lines = (values['lair-copy']
  ? readFileSync(join(values['lair-copy'], path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'),
    'show', '8bd72631:' + path], { encoding: 'utf8' })).split(/\r?\n/);

const pins = {
  cookieName: [26, [
    "const COOKIE_NAME = 'MIT-MAGIC-COOKIE-1';",
  ]],
  pad: [28, [
    "const pad = (n: number): number => (n + 3) & ~3;",
  ]],
  keysym: [30, [
    "function toKeysym(cp: number): number | null {",
    "  if (cp === 0x0a || cp === 0x0d) return 0xff0d;",
    "  if (cp === 0x09) return 0xff09;",
    "  if (cp < 0x20 || cp === 0x7f) return null;",
    "  if ((cp >= 0x20 && cp <= 0x7e) || (cp >= 0xa0 && cp <= 0xff)) return cp;",
    "  return (0x01000000 | cp) >>> 0;",
    "}",
  ]],
  cookie: [42, [
    "  const host = hostname();",
    "  let pos = 0;",
    "  const field = (): Buffer | null => {",
    "    if (pos + 2 > file.length) return null;",
    "    const len = file.readUInt16BE(pos);",
    "    if (pos + 2 + len > file.length) return null;",
    "    const value = file.subarray(pos + 2, pos + 2 + len);",
    "    pos += 2 + len;",
    "    return value;",
    "  };",
    "  while (pos + 2 <= file.length) {",
    "    const family = file.readUInt16BE(pos);",
    "    pos += 2;",
    "    const address = field(); const number = field(); const name = field(); const data = field();",
    "    if (!address || !number || !name || !data) break;",
    "    if (name.toString('latin1') !== COOKIE_NAME) continue;",
    "    const num = number.toString('latin1');",
    "    if (num !== '' && num !== display) continue;",
    "    if (family === 65535 || (family === 256 && address.toString('latin1') === host)) return Buffer.from(data);",
    "  }",
    "  return null;",
  ]],
  sequence: [108, [
    "    if (waiter.sequence !== undefined && packet.readUInt16LE(2) !== waiter.sequence) return;",
  ]],
  pump: [115, [
    "    for (;;) {",
    "      if (!this.ready) {",
    "        if (this.buf.length < 8) return;",
    "        const total = 8 + 4 * this.buf.readUInt16LE(6);",
    "        if (this.buf.length < total) return;",
    "        const packet = this.buf.subarray(0, total);",
    "        this.buf = this.buf.subarray(total);",
    "        this.ready = true;",
    "        this.deliver(packet);",
    "        continue;",
    "      }",
    "      if (this.buf.length < 32) return;",
    "      const kind = this.buf[0];",
    "      const total = kind === 1 ? 32 + 4 * this.buf.readUInt32LE(4) : 32;",
    "      if (this.buf.length < total) return;",
    "      const packet = this.buf.subarray(0, total);",
    "      this.buf = this.buf.subarray(total);",
    "      if (kind === 0) this.failRequest(new Error('X11 request failed'));",
    "      else if (kind === 1) this.deliver(packet);",
    "    }",
  ]],
  remap: [149, [
    "const remapRequest = (code: number, keysym: number): Buffer => {",
    "  const request = Buffer.alloc(16);",
    "  request[0] = 100; request[1] = 1;",
    "  request.writeUInt16LE(4, 2);",
    "  request[4] = code; request[5] = 2;",
    "  request.writeUInt32LE(keysym, 8);",
    "  request.writeUInt32LE(keysym, 12);",
    "  return request;",
    "};",
  ]],
  column: [242, [
    "    if (code < link.minKey || code > link.maxKey) return null;",
    "    return link.map.readUInt32LE(32 + 4 * ((code - link.minKey) * link.perKey));",
  ]],
  keysyms: [255, [
    "    const keysyms: number[] = [];",
    "    for (const ch of text) {",
    "      const keysym = toKeysym(ch.codePointAt(0) as number);",
    "      if (keysym !== null) keysyms.push(keysym);",
    "    }",
  ]],
  free: [271, [
    "      const free: number[] = [];",
    "      for (let code = maxKey; code >= minKey; code--) {",
    "        let empty = true;",
    "        for (let i = 0; i < perKey; i++) if (map.readUInt32LE(32 + 4 * ((code - minKey) * perKey + i)) !== 0) { empty = false; break; }",
    "        if (empty) free.push(code);",
    "      }",
  ]],
};
const source = Object.fromEntries(Object.entries(pins).map(([name, [first, expected]]) =>
  [name, expected.map((line, i) => {
    assert.equal(lines[first + i - 1], line, path + ':' + (first + i));
    return lines[first + i - 1];
  }).join('\n')]));

const body = `
${source.cookieName}
${source.pad}
${source.keysym}
${source.remap}
function keysyms(text) {
${source.keysyms}
  return keysyms;
}
function cookie(file, display, hostname) {
  // Capture the selected slice before the source's copy discards its offset.
  const Buffer = { from: data => {
    const start = data.byteOffset - file.byteOffset;
    return [1, start, start + data.length];
  }};
${source.cookie}
}
function packet(buf, ready, want) {
  let total = 0;
  let action = 4;
  const waiter = { sequence: want === -1 ? undefined : want };
  const pump = {
    ready,
    get buf() { return buf; },
    set buf(rest) {
      total = buf.length - rest.length;
      buf = Buffer.alloc(0);
    },
    deliver(packet) {
${source.sequence}
      action = ready ? 3 : 1;
    },
    failRequest() { action = 2; },
    pump() {
${source.pump}
    },
  };
  pump.pump();
  return total === 0 ? [1, 0, 0] : [0, total, action];
}
function firstColumn(link, code) {
${source.column}
}
function freeRows(map, minKey, maxKey, perKey) {
${source.free}
  return free;
}
return { pad, toKeysym, keysyms, cookie, packet, remapRequest, firstColumn, freeRows };
`;
// Remove type syntax from the pinned snippets before evaluating the wrapper.
const js = body.replaceAll(': number | null', '').replaceAll(': number[]', '').replaceAll(': number', '')
  .replaceAll(': Buffer | null', '').replaceAll(': Buffer', '')
  .replaceAll(' as number', '');
const oracle = new Function('Buffer', js)(Buffer);

const cases = [];
const hex = b => b.toString('hex') || '-';
const bytes = s => hex(Buffer.from(s));
const csv = a => a.join(',') || '-';
function add(op, args, expected, extra = {}) {
  cases.push({ input: [op, ...args].join(' '), expected: String(expected), ...extra });
}
function pad(n) { add('pad', [n], oracle.pad(n)); }
function keysym(cp) { add('to_keysym', [cp], oracle.toKeysym(cp) ?? -1); }
function keys(text, extra) { add('keysyms', [bytes(text)], csv(oracle.keysyms(text)), extra); }
function field(value) {
  const len = Buffer.alloc(2);
  len.writeUInt16BE(value.length);
  return Buffer.concat([len, value]);
}
const name = Buffer.from('MIT-MAGIC-COOKIE-1');
function entry(family, address, number, data, label = name) {
  const tag = Buffer.alloc(2);
  tag.writeUInt16BE(family);
  return Buffer.concat([tag, ...[address, number, label, data].map(x => field(Buffer.from(x)))]);
}
function cookie(file, display = '0', host = 'desk', extra = {}) {
  const ts = csv(oracle.cookie(file, display, () => host) ?? [0, 0, 0]);
  const expected = extra.spec ?? ts;
  if (extra.spec !== undefined) assert.notEqual(expected, ts);
  add('find_cookie', [hex(file), bytes(display), bytes(host)], expected,
    extra.spec === undefined ? extra : { kd: 'latin1 vs UTF-8', ts });
}
function packet(ready, kind, words, len, seq, want) {
  const head = Buffer.alloc(Math.max(len, 8));
  head[0] = kind;
  head.writeUInt16LE(seq, 2);
  if (ready) head.writeUInt32LE(words, 4);
  else head.writeUInt16LE(words, 6);
  const buf = head.subarray(0, len);
  add('next_packet', [hex(buf), +ready, want], csv(oracle.packet(buf, ready, want)));
}
function remap(code, key) {
  add('remap_request', [code, key], hex(oracle.remapRequest(code, key)));
}
function column(map, minKey, maxKey, perKey, code) {
  const value = oracle.firstColumn({ map, minKey, maxKey, perKey }, code);
  add('first_column', [hex(map), minKey, maxKey, perKey, code], value ?? -1);
}
function rows(map, minKey, maxKey, perKey, extra) {
  add('free_rows', [hex(map), minKey, maxKey, perKey],
    csv(oracle.freeRows(map, minKey, maxKey, perKey)), extra);
}

for (const n of [0, 1, 2, 3, 4, 5, 65532, 65534, 65535]) pad(n);
for (const cp of [0, 8, 9, 10, 11, 12, 13, 14, 31, 32, 126, 127, 128, 159, 160,
  255, 256, 0xd7ff, 0xd800, 0xdfff, 0xe000, 65535, 65536, 0x10ffff]) keysym(cp);
for (const text of ['', '\x00\x7f\x1f', '\t\n\r', 'A\u0080ÿ한🙂', '\u{10ffff}', 'e\u0301']) keys(text);
keys('A\t\x00ÿ 한🙂\n'.repeat(2048), { smoke: 'keysyms L' });

const wild = entry(65535, 'ignored', '', [0, 255]);
const local = entry(256, 'desk', '0', [17]);
const skipped = [
  entry(0, 'desk', '0', [1]),
  entry(256, 'desk', '0', [2], 'MIT-MAGIC-COOKIE-1X'),
  entry(256, 'desk', '1', [3]),
  entry(256, 'elsewhere', '0', [4]),
];
for (const record of [wild, local, ...skipped, entry(65535, '', '', [])]) {
  for (let n = 0; n <= record.length; n++) cookie(record.subarray(0, n));
}
cookie(Buffer.concat([wild, local, Buffer.from([0])]));
cookie(Buffer.concat([...skipped, local]), '0', 'desk', { smoke: 'find_cookie M' });
cookie(entry(65535, '', '', Buffer.alloc(65535, 1)));
for (const slot of ['host', 'display']) {
  for (const raw of [Buffer.from([233]), Buffer.from('é')]) {
    const file = entry(256, slot === 'host' ? raw : '', slot === 'display' ? raw : '0', [7]);
    const hit = raw.length === 2;
    cookie(file, slot === 'display' ? 'é' : '0', slot === 'host' ? 'é' : '',
      { spec: hit ? [1, file.length - 1, file.length].join(',') : '0,0,0' });
  }
}
for (const ready of [false, true]) {
  const header = ready ? 32 : 8;
  for (const kind of [0, 1, 2, 129, 255]) {
    for (const len of [0, header - 1, header, header + 3, header + 4, header + 8]) {
      for (const want of [-1, 0x1234, 0x3412]) packet(ready, kind, 1, len, 0x1234, want);
    }
  }
}
packet(false, 1, 65535, 8, 65535, 65535);
packet(true, 1, 0xffffffff, 32, 0, -1);
packet(true, 1, 0, 32, 65535, 65535);
for (const code of [0, 8, 255]) {
  for (const key of [0, 255, 256, 65535, 65536, 0x01020304, 0x80000000, 0xffffffff]) remap(code, key);
}
const map = Buffer.alloc(32 + 248 * 4 * 4);
map.writeUInt32LE(0x80000000, 32 + 4 * 3);
map.writeUInt32LE(0xffffffff, 32 + 4 * (247 * 4));
rows(map, 8, 255, 4, { smoke: 'free_rows M' });
for (const code of [0, 7, 8, 9, 254, 255]) column(map, 8, 255, 4, code);
rows(Buffer.alloc(32), 0, 255, 0);
rows(Buffer.alloc(0), 255, 0, 255);
column(Buffer.alloc(0), 255, 0, 1, 0);
const wide = Buffer.alloc(32 + 2 * 4 * 255);
wide.writeUInt32LE(0x12345678, 32 + 4 * 255);
wide.writeUInt32LE(1, wide.length - 4);
rows(wide, 254, 255, 255);
column(wide, 254, 255, 255, 255);
assert.throws(() => oracle.firstColumn({
  map: Buffer.alloc(32), minKey: 8, maxKey: 9, perKey: 0,
}, 9), RangeError);
// A zero-width map with trailing data reads the same foreign word for both rows.
const foreign = Buffer.alloc(36);
foreign.writeUInt32LE(0x12345678, 32);
for (const code of [8, 9]) {
  assert.equal(oracle.firstColumn({ map: foreign, minKey: 8, maxKey: 9, perKey: 0 }, code), 0x12345678);
}

let state = Number(values.seed) >>> 0;
const count = Number(values.random);
assert(Number.isSafeInteger(count) && count >= 0);
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 0x100000000 * n);
}
function scalar() {
  const cp = random(0x110000 - 0x800);
  return cp < 0xd800 ? cp : cp + 0x800;
}
for (let j = 0; j < count; j++) {
  pad(random(65536));
  keysym(random(0x110000));
  keys(Array.from({ length: random(24) }, () =>
    String.fromCodePoint(random(2) ? scalar() : random(256))).join(''));
  const chunk = entry(random(2) ? 256 : 65535, 'desk', random(2) ? '0' : '',
    Buffer.from(Array.from({ length: random(24) }, () => random(256))));
  cookie(Buffer.concat([skipped[random(skipped.length)], chunk.subarray(0, random(chunk.length + 1))]));
  const ready = random(2) !== 0;
  const seq = random(65536);
  packet(ready, random(4), random(9), random(72), seq, [-1, seq, random(65536)][random(3)]);
  remap(random(256), random(0x100000000));
  const lo = random(240), hi = lo + random(17), per = 1 + random(8);
  const data = Buffer.alloc(32 + 4 * (hi - lo + 1) * per);
  for (let i = 32; i < data.length; i += 4) {
    if (random(4) === 0) data.writeUInt32LE(random(0x100000000), i);
  }
  column(data, lo, hi, per, lo + random(hi - lo + 1));
  rows(data, lo, hi, per);
}

console.error(`Pinned Lair oracle: ${cases.length} cases, ${cases.filter(c => c.kd).length} spec cases`);
console.log(JSON.stringify(cases));
