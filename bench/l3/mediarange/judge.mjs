import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [copy, seed, count] = process.argv.slice(2);
const lines = (await readFile(join(copy, 'src/desktop/media.ts'), 'utf8')).split(/\r?\n/);
function exact(first, expected) {
  const actual = lines.slice(first - 1, first - 1 + expected.length);
  assert.deepEqual(actual, expected, `Lair source starting at line ${first}`);
  return actual.join('\n');
}

const rangeSource = exact(44, [
  "export function byteRange(range: string | null, size: number): { start: number; end: number; partial: boolean } | null {",
  "  let start = 0;",
  "  let end = size - 1;",
  "  const match = range ? /^bytes=(\\d*)-(\\d*)$/.exec(range.trim()) : null;",
  "  if (!match || (!match[1] && !match[2])) return { start, end, partial: false };",
  "  if (!match[1]) start = Math.max(0, size - Number(match[2]));",
  "  else {",
  "    start = Number(match[1]);",
  "    if (match[2]) end = Math.min(Number(match[2]), size - 1);",
  "  }",
  "  return start > end || start >= size ? null : { start, end, partial: true };",
  "}"
]);
const containerSource = exact(58, [
  "function containerType(bytes: Buffer, media: MediaEntry['media']): string {",
  "  // 실행부가 머리로 PDF라고 확인한 파일이다. 이 형식이어야 Chromium이 내장 PDF 보기로 연다.",
  "  if (media === 'pdf') return 'application/pdf';",
  "  const box = bytes.toString('latin1', 4, 8);",
  "  if (media === 'audio') {",
  "    const tag = bytes.toString('latin1', 0, 4);",
  "    // MPEG 소리 프레임은 층 칸이 0이 아니고, ADTS AAC는 0이다.",
  "    if (tag.startsWith('ID3') || (bytes[0] === 0xff && (bytes[1] & 0xe0) === 0xe0 && (bytes[1] & 0x06) !== 0)) return 'audio/mpeg';",
  "    if (bytes[0] === 0xff && (bytes[1] & 0xf6) === 0xf0) return 'audio/aac';",
  "    if (tag === 'RIFF') return 'audio/wav';",
  "    if (tag === 'fLaC') return 'audio/flac';",
  "    if (tag === 'OggS') return 'audio/ogg';",
  "    if (box === 'ftyp') return 'audio/mp4';",
  "    if (bytes.length >= 4 && bytes.readUInt32BE(0) === 0x1a45dfa3) return 'audio/webm';",
  "    return 'application/octet-stream';",
  "  }",
  "  if (box === 'ftyp') return bytes.toString('latin1', 8, 12) === 'qt  ' ? 'video/quicktime' : 'video/mp4';",
  "  if (['moov', 'mdat', 'wide', 'free', 'skip', 'pnot'].includes(box)) return 'video/quicktime';",
  "  if (bytes.length >= 4 && bytes.readUInt32BE(0) === 0x1a45dfa3) return bytes.includes('webm') ? 'video/webm' : 'video/x-matroska';",
  "  if (bytes.toString('latin1', 0, 4) === 'RIFF' && bytes.toString('latin1', 8, 12) === 'AVI ') return 'video/x-msvideo';",
  "  return 'application/octet-stream';",
  "}"
]);

const cases = [];
const hex = bytes => bytes.toString('hex') || '-';
const encodeRange = range => range
  ? `1 ${range.start} ${range.end} ${Number(range.partial)}`
  : '0 0 0 0';

// Use exact integer arithmetic and the port's ASCII whitespace rule.
function specRange(header, size) {
  const trimmed = header?.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '') ?? '';
  const match = /^bytes=([0-9]*)-([0-9]*)(?![\s\S])/.exec(trimmed);
  const bound = BigInt(size);
  const full = { start: 0n, end: bound - 1n, partial: false };
  if (!match || (!match[1] && !match[2])) return { range: full, huge: false };
  const first = BigInt(match[1]);
  const last = BigInt(match[2]);
  const start = match[1] ? first : last > bound ? 0n : bound - last;
  const end = match[1] && match[2] && last < full.end ? last : full.end;
  return {
    range: start > end || start >= bound ? null : { start, end, partial: true },
    huge: first > 2n ** 53n || last > 2n ** 53n,
  };
}

const types = [
  'application/octet-stream', 'application/pdf', 'audio/mpeg', 'audio/aac',
  'audio/wav', 'audio/flac', 'audio/ogg', 'audio/mp4', 'audio/webm',
  'video/quicktime', 'video/mp4', 'video/webm', 'video/x-matroska', 'video/x-msvideo',
];
const temp = await mkdtemp(join(resolve(process.env.TMPDIR || copy), 'media-oracle-'));
try {
  const file = join(temp, 'media.ts');
  await writeFile(file, rangeSource + '\n' + containerSource + '\nexport { containerType };\n');
  const { byteRange, containerType } = await import(pathToFileURL(file));

  function range(header, size, hasHeader = header !== null) {
    const effective = hasHeader ? header : null;
    const ts = encodeRange(byteRange(effective, size));
    const { range: spec, huge } = specRange(effective, size);
    const expected = encodeRange(spec);
    // Only a change to the two trim rules can qualify for KD-1.
    const asciiTrim = effective?.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');
    const unicodeTrim = effective?.trim() !== asciiTrim;
    const kd = unicodeTrim && expected !== ts ? 'KD-1' : huge ? 'KD-2' : '';
    if (kd !== 'KD-1') assert.equal(ts, expected, JSON.stringify({ header, size }));
    cases.push({
      input: `range ${Number(hasHeader)} ${size} ${hex(Buffer.from(header ?? ''))}`,
      expected, kd,
    });
  }

  function container(bytes) {
    for (const [code, media] of ['video', 'audio', 'pdf'].entries()) {
      const result = types.indexOf(containerType(bytes, media));
      assert(result >= 0);
      cases.push({ input: `container ${code} ${hex(bytes)}`, expected: String(result), kd: '' });
    }
  }

  const max = Number.MAX_SAFE_INTEGER;
  const enormous = '9'.repeat(400);
  for (const size of [0, 1, 3, 8, max - 1, max]) {
    for (const header of [
      null, '', ' ', 'bytes=-', 'bytes=0-', 'bytes=0-0', 'bytes=0-1', 'bytes=2-1',
      `bytes=${size}-`, 'bytes=-0', 'bytes=-1', 'bytes=-9', 'bytes=0-99',
      'bytes=0-1,2-3', 'Bytes=0-1', 'bytes =0-1', 'bytes= 0-1', 'bytes=0- 1',
      ' \t\n\v\f\rbytes=0-1\r\f\v\n\t ', 'bytes=０-١', 'bytes=0-1\u0085',
      '\u00a0bytes=0-1', 'bytes=0-1\ufeff', '\u2028bytes=0-1\u2029',
      'bytes=9007199254740991-', 'bytes=9007199254740992-', 'bytes=9007199254740993-',
      'bytes=-9007199254740993', `bytes=${enormous}-`, `bytes=-${enormous}`,
      `bytes=0-${enormous}`, `bytes=${'0'.repeat(400)}1-`,
    ]) range(header, size);
    range('bytes=0-0', size, false);
  }

  const box = name => Buffer.from('0000' + name);
  const ebml = Buffer.from('1a45dfa3', 'hex');
  const webm = Buffer.from('webm');
  const joinBytes = (...parts) => Buffer.concat(parts);
  const signatures = [
    Buffer.from('ID3'), Buffer.from([255, 0xfb]), Buffer.from([255, 0xf0]),
    Buffer.from([255, 0xf9]), Buffer.from([255, 0xf8]), Buffer.from([255, 0]),
    Buffer.from('RIFF0000AVI '), Buffer.from('fLaC'), Buffer.from('OggS'),
    box('ftypqt  '), box('ftypisom'), box('ftypqt !'),
    ...['moov', 'mdat', 'wide', 'free', 'skip', 'pnot'].map(box),
    ebml, joinBytes(webm, ebml), joinBytes(ebml, webm, Buffer.alloc(9)),
    joinBytes(ebml, Buffer.alloc(7), webm, Buffer.alloc(3)),
    joinBytes(ebml, Buffer.alloc(5), webm),
    joinBytes(ebml, Buffer.from('we\0bm')),
    joinBytes(ebml, Buffer.alloc(4096 - 8), webm),
    joinBytes(ebml, Buffer.from('ftypqt  webm')),
    Buffer.from('RIFFftypqt  '), Buffer.from('ID30ftypqt  '),
  ];
  for (const bytes of signatures) {
    container(bytes);
    const head = joinBytes(bytes, Buffer.alloc(13));
    for (let length = 0; length <= 13; length++) container(head.subarray(0, length));
  }
  for (let second = 0; second < 256; second++) container(Buffer.from([255, second]));

  let state = Number(seed) >>> 0;
  function next() {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state;
  }
  for (let i = 0; i < Number(count); i++) {
    const size = i % 5 === 0 ? max - (next() >>> 24) : next() >>> 16;
    const digits = () => Array.from({ length: next() >>> 27 }, () => String(next() % 10)).join('');
    range(`bytes=${digits()}-${digits()}`, size);
    const bytes = Buffer.from(Array.from({ length: next() >>> 25 }, () => next() >>> 24));
    if (bytes.length >= 4 && i % 3 === 0) ebml.copy(bytes);
    if (bytes.length >= 8 && i % 2 === 0) webm.copy(bytes, 4 + next() % (bytes.length - 7));
    if (bytes.length >= 8 && i % 7 === 0) signatures[next() % signatures.length].copy(bytes);
    container(bytes);
  }
} finally {
  await rm(temp, { recursive: true });
}
console.log(JSON.stringify(cases));
