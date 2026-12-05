import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// Original lines and line numbers at Lair 2572645e.
const pinned = {
  "src/backend/board-media.ts": [
    [1,"// 캡처 보드 영상 묶음(.clip) 해석·검증·파일 쓰기(docs/notes/board-video-capture-2026-10-31.md 6.1·7.5절). 묶음 해석은 이 파일 한 곳이다."],
    [2,"// 모양: [헤더 길이 u32 LE][JSON 헤더 UTF-8][포스터 WebP][사진 JPEG 들(헤더 frames 순서)][영상]. 서비스 객체를 받지 않고 필요한 값만 받는다. 파일 IO 는 fs/promises 만 쓴다."],
    [3,"import { constants } from 'node:fs';"],
    [4,"import { lstat, open, type FileHandle } from 'node:fs/promises';"],
    [5,"import { join } from 'node:path';"],
    [6,"import {"],
    [7,"  BOARD_CLIP_BUNDLE_MAX_BYTES, BOARD_CLIP_FRAME_MAX_BYTES, BOARD_CLIP_FRAMES, BOARD_CLIP_HEADER_MAX_BYTES, BOARD_CLIP_MAX_MS, BOARD_CLIP_VIDEO_MAX_BYTES, BOARD_FILE_VARIANTS,"],
    [8,"  type BoardClipFrame, type BoardClipFrameKind, type BoardClipHeader, type BoardClipInfo, type BoardClipMime, type BoardFileVariant,"],
    [9,"} from '../shared/board-video';"],
    [10,"import { BOARD_IMAGE_MAX_SIDE, BOARD_THUMB_MAX_BYTES } from '../shared/contracts';"],
    [11,"import { wire, WireError } from '../shared/i18n/wire';"],
    [12,"import { SCENE_KINDS } from '../shared/schedule-lists';"],
    [13,""],
    [14,"/** 헤더 durationMs 에 더 얹어 주는 오차(녹화 타이머와 마지막 청크 사이). */"],
    [15,"const DURATION_SLACK_MS = 2000;"],
    [16,"const COPY_CHUNK = 1024 * 1024;"],
    [17,"const FRAME_KINDS: readonly BoardClipFrameKind[] = SCENE_KINDS;"],
    [18,"const SOURCES: readonly BoardClipHeader['source'][] = ['screen', 'window', 'display'];"],
    [19,""],
    [20,"export interface UnpackedClip {"],
    [21,"  info: BoardClipInfo;"],
    [22,"  pxW: number;"],
    [23,"  pxH: number;"],
    [24,"  source: BoardClipHeader['source'];"],
    [25,"  /** 영상 파일 바이트 수(카드의 bytes 칸) */"],
    [26,"  videoBytes: number;"],
    [27,"}"],
    [28,""],
    [29,"/** 카드 폴더 안 파일 이름: '<판>-<접미사>'. 변종 표(BOARD_FILE_VARIANTS)가 접미사를 정한다. */"],
    [30,"export function clipFileName(version: number, variant: BoardFileVariant): string { return `${version}-${BOARD_FILE_VARIANTS[variant].suffix}`; }"],
    [31,""],
    [32,"const invalid = () => new WireError(wire('wireRecords.boards.clipCheck'), '보드에 넣을 영상 파일을 확인하세요.');"],
    [33,"const tooLarge = () => new WireError(wire('wireRecords.boards.clipTooLarge'), '영상이 너무 크거나 깁니다. 10분, 140 MiB 이하만 넣을 수 있습니다.');"],
    [34,""],
    [35,"function isInt(value: unknown, min: number, max: number): value is number { return typeof value === 'number' && Number.isInteger(value) && value >= min && value <= max; }"],
    [36,""],
    [37,"/** 헤더 JSON 의 칸을 하나씩 확인해 새 객체로 돌려준다(모르는 칸은 버린다). 한도 초과는 tooLarge, 모양 오류는 invalid. */"],
    [38,"function parseHeader(text: string): BoardClipHeader {"],
    [39,"  let raw: unknown;"],
    [40,"  try { raw = JSON.parse(text); } catch { throw invalid(); }"],
    [41,"  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) throw invalid();"],
    [42,"  const value = raw as Record<string, unknown>;"],
    [43,"  if (value.v !== 1 || (value.mime !== 'video/webm' && value.mime !== 'video/mp4') || !SOURCES.includes(value.source as BoardClipHeader['source'])) throw invalid();"],
    [44,"  const { durationMs, pxW, pxH, posterBytes, videoBytes } = value;"],
    [45,"  if (typeof durationMs !== 'number' || !Number.isFinite(durationMs) || durationMs <= 0) throw invalid();"],
    [46,"  if (durationMs > BOARD_CLIP_MAX_MS + DURATION_SLACK_MS) throw tooLarge();"],
    [47,"  if (!isInt(pxW, 1, BOARD_IMAGE_MAX_SIDE) || !isInt(pxH, 1, BOARD_IMAGE_MAX_SIDE)) throw invalid();"],
    [48,"  if (!isInt(posterBytes, 12, Number.MAX_SAFE_INTEGER) || !isInt(videoBytes, 12, Number.MAX_SAFE_INTEGER)) throw invalid();"],
    [49,"  if (posterBytes > BOARD_THUMB_MAX_BYTES || videoBytes > BOARD_CLIP_VIDEO_MAX_BYTES) throw tooLarge();"],
    [50,"  if (!Array.isArray(value.frames) || value.frames.length < 1 || value.frames.length > BOARD_CLIP_FRAMES) throw invalid();"],
    [51,"  const frames: BoardClipFrame[] = [];"],
    [52,"  for (const item of value.frames as unknown[]) {"],
    [53,"    if (!item || typeof item !== 'object') throw invalid();"],
    [54,"    const { ms, kind, score, bytes } = item as Record<string, unknown>;"],
    [55,"    if (typeof ms !== 'number' || !Number.isFinite(ms) || ms < 0 || ms > durationMs + DURATION_SLACK_MS || !FRAME_KINDS.includes(kind as BoardClipFrameKind)"],
    [56,"      || typeof score !== 'number' || !Number.isFinite(score) || score < 0 || !isInt(bytes, 3, Number.MAX_SAFE_INTEGER)) throw invalid();"],
    [57,"    if (bytes > BOARD_CLIP_FRAME_MAX_BYTES) throw tooLarge();"],
    [58,"    frames.push({ ms, kind: kind as BoardClipFrameKind, score, bytes });"],
    [59,"  }"],
    [60,"  return { v: 1, mime: value.mime as BoardClipMime, durationMs, pxW, pxH, source: value.source as BoardClipHeader['source'], posterBytes, videoBytes, frames };"],
    [61,"}"],
    [62,""],
    [63,"/** position 부터 length 바이트를 정확히 읽는다. 파일이 모자라면 invalid. */"],
    [64,"async function readExact(handle: FileHandle, position: number, length: number): Promise<Buffer> {"],
    [65,"  const buffer = Buffer.alloc(length);"],
    [66,"  let done = 0;"],
    [67,"  while (done < length) {"],
    [68,"    const { bytesRead } = await handle.read(buffer, done, length - done, position + done);"],
    [69,"    if (!bytesRead) throw invalid();"],
    [70,"    done += bytesRead;"],
    [71,"  }"],
    [72,"  return buffer;"],
    [73,"}"],
    [74,""],
    [75,"const isWebp = (head: Buffer) => head.length >= 12 && head.toString('latin1', 0, 4) === 'RIFF' && head.toString('latin1', 8, 12) === 'WEBP';"],
    [76,"const isJpeg = (head: Buffer) => head.length >= 3 && head[0] === 0xff && head[1] === 0xd8 && head[2] === 0xff;"],
    [77,"const isEbml = (head: Buffer) => head.length >= 4 && head[0] === 0x1a && head[1] === 0x45 && head[2] === 0xdf && head[3] === 0xa3;"],
    [78,"const isMp4 = (head: Buffer) => head.length >= 8 && head.toString('latin1', 4, 8) === 'ftyp';"],
    [79,""],
    [80,"/** 묶음 안 [from, from+length) 를 새 파일(wx, 0o600)로 1 MiB 씩 복사한다. */"],
    [81,"async function copySection(source: FileHandle, from: number, length: number, destination: string): Promise<void> {"],
    [82,"  const target = await open(destination, 'wx', 0o600);"],
    [83,"  try {"],
    [84,"    for (let done = 0; done < length; done += COPY_CHUNK) {"],
    [85,"      const chunk = await readExact(source, from + done, Math.min(COPY_CHUNK, length - done));"],
    [86,"      await target.write(chunk, 0, chunk.length, done);"],
    [87,"    }"],
    [88,"  } finally { await target.close().catch(() => undefined); }"],
    [89,"}"],
    [90,""],
    [91,"/**"],
    [92," * 묶음 파일 하나를 검증하고 directory(이미 만든 카드 폴더) 안에 파일로 푼다: <판>-thumb.webp(포스터), <판>-frame-<n>.jpg, <판>-clip.webm|mp4."],
    [93," * 서명·크기를 모두 맞춘 뒤에야 쓰기 시작하고, 쓰다 실패하면 던진다(부른 쪽이 카드 폴더를 지운다). 부른 쪽이 path 가 .incoming 안의 일반 파일 이름인지 먼저 확인한다."],
    [94," */"],
    [95,"export async function unpackClip(path: string, directory: string, version: number): Promise<UnpackedClip> {"],
    [96,"  const info = await lstat(path).catch(error => { if ((error as NodeJS.ErrnoException).code === 'ENOENT') throw invalid(); throw error; });"],
    [97,"  if (!info.isFile() || info.isSymbolicLink()) throw invalid();"],
    [98,"  if (info.size > BOARD_CLIP_BUNDLE_MAX_BYTES) throw tooLarge();"],
    [99,"  if (info.size < 4 + 2) throw invalid();"],
    [100,"  const handle = await open(path, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));"],
    [101,"  try {"],
    [102,"    const headerLength = (await readExact(handle, 0, 4)).readUInt32LE(0);"],
    [103,"    if (headerLength < 2 || headerLength > BOARD_CLIP_HEADER_MAX_BYTES || 4 + headerLength > info.size) throw invalid();"],
    [104,"    const header = parseHeader((await readExact(handle, 4, headerLength)).toString('utf8'));"],
    [105,"    // 칸 합이 파일 크기와 정확히 같아야 한다(남거나 모자라면 거절)."],
    [106,"    const frameBytes = header.frames.reduce((sum, frame) => sum + frame.bytes, 0);"],
    [107,"    if (frameBytes > BOARD_CLIP_FRAME_MAX_BYTES * BOARD_CLIP_FRAMES) throw tooLarge();"],
    [108,"    if (4 + headerLength + header.posterBytes + frameBytes + header.videoBytes !== info.size) throw invalid();"],
    [109,"    // 서명은 쓰기 전에 모두 본다."],
    [110,"    let offset = 4 + headerLength;"],
    [111,"    const posterAt = offset;"],
    [112,"    if (!isWebp(await readExact(handle, posterAt, 12))) throw invalid();"],
    [113,"    offset += header.posterBytes;"],
    [114,"    const frameAt: number[] = [];"],
    [115,"    for (const frame of header.frames) {"],
    [116,"      if (!isJpeg(await readExact(handle, offset, 3))) throw invalid();"],
    [117,"      frameAt.push(offset);"],
    [118,"      offset += frame.bytes;"],
    [119,"    }"],
    [120,"    const head = await readExact(handle, offset, 8);"],
    [121,"    if (!(header.mime === 'video/webm' ? isEbml(head) : isMp4(head))) throw invalid();"],
    [122,"    const videoAt = offset;"],
    [123,"    // 파일로 풀기. 포스터·사진·영상 순서."],
    [124,"    await copySection(handle, posterAt, header.posterBytes, join(directory, clipFileName(version, 'thumb')));"],
    [125,"    for (const [index, frame] of header.frames.entries()) await copySection(handle, frameAt[index], frame.bytes, join(directory, clipFileName(version, `frame-${index}` as BoardFileVariant)));"],
    [126,"    await copySection(handle, videoAt, header.videoBytes, join(directory, clipFileName(version, header.mime === 'video/webm' ? 'clip-webm' : 'clip-mp4')));"],
    [127,"    return { info: { mime: header.mime, durationMs: header.durationMs, frames: header.frames }, pxW: header.pxW, pxH: header.pxH, source: header.source, videoBytes: header.videoBytes };"],
    [128,"  } finally { await handle.close().catch(() => undefined); }"],
    [129,"}"],
  ],
  "src/shared/board-video.ts": [
    [3,"export const BOARD_CLIP_MAX_MS = 600_000;"],
    [11,"export const BOARD_CLIP_FRAMES = 8;"],
    [14,"export const BOARD_CLIP_FRAME_MAX_BYTES = 1024 * 1024;"],
    [15,"export const BOARD_CLIP_VIDEO_MAX_BYTES = 120 * 1024 * 1024;"],
    [17,"export const BOARD_CLIP_HEADER_MAX_BYTES = 64 * 1024;"],
    [18,"export const BOARD_CLIP_BUNDLE_MAX_BYTES = 140 * 1024 * 1024;"],
    [26,"export const BOARD_FILE_VARIANTS = {"],
    [27,"  thumb: { suffix: 'thumb.webp', type: 'image/webp' },"],
    [28,"  original: { suffix: 'original.png', type: 'image/png' },"],
    [29,"  'clip-webm': { suffix: 'clip.webm', type: 'video/webm', stream: true },"],
    [30,"  'clip-mp4': { suffix: 'clip.mp4', type: 'video/mp4', stream: true },"],
    [31,"  'frame-0': { suffix: 'frame-0.jpg', type: 'image/jpeg' },"],
    [32,"  'frame-1': { suffix: 'frame-1.jpg', type: 'image/jpeg' },"],
    [33,"  'frame-2': { suffix: 'frame-2.jpg', type: 'image/jpeg' },"],
    [34,"  'frame-3': { suffix: 'frame-3.jpg', type: 'image/jpeg' },"],
    [35,"  'frame-4': { suffix: 'frame-4.jpg', type: 'image/jpeg' },"],
    [36,"  'frame-5': { suffix: 'frame-5.jpg', type: 'image/jpeg' },"],
    [37,"  'frame-6': { suffix: 'frame-6.jpg', type: 'image/jpeg' },"],
    [38,"  'frame-7': { suffix: 'frame-7.jpg', type: 'image/jpeg' },"],
    [39,"} as const;"],
  ],
  "src/shared/contracts.ts": [
    [146,"export const BOARD_IMAGE_MAX_SIDE = 16_384;"],
    [149,"export const BOARD_THUMB_MAX_BYTES = 2 * 1024 * 1024;"],
  ],
  "src/shared/schedule-lists.ts": [
    [21,"export const SCENE_KINDS = ['start', 'change', 'interval', 'end'] as const;"],
  ],
};
const [copy, seed = '1', count = '2000'] = process.argv.slice(2);
const extracted = Object.entries(pinned).map(([path, rows]) => {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  if (path === 'src/backend/board-media.ts') {
    assert.equal(actual.at(-1), '', path);
    assert.equal(actual.length, rows.length + 1, path);
  }
  return rows.map(([n, wanted]) => {
    assert.equal(actual[n - 1], wanted, path + ':' + n);
    return actual[n - 1];
  }).join('\n');
});

const [board, ...shared] = extracted;
const cut = (start, end) => board.slice(board.indexOf(start), end ? board.indexOf(end) : undefined);
const source = shared.join('\n') + '\n' +
  cut('const DURATION_SLACK_MS', '/** 묶음 안 [from,') +
  cut('export async function unpackClip');
const js = stripTypeScriptTypes(source.replace(/^export /gm, ''));
class WireError extends Error {
  constructor(key, message) { super(message); this.verdict = key.endsWith('TooLarge') ? 2 : 1; }
}
const constants = Object.freeze({ O_RDONLY: 0, O_NOFOLLOW: 0 });
let fixture;
const lstat = async () => ({ size: fixture.size, isFile: () => true, isSymbolicLink: () => false });
const open = async () => ({
  async read(buffer, _, length, position) {
    fixture.reads.push(position + ':' + length);
    const data = fixture.segments.get(position);
    const bytesRead = data?.copy(buffer, 0, 0, length) ?? 0;
    // Every fixture segment is either complete or unreadable.
    assert.ok(bytesRead === length || bytesRead === 0);
    return { bytesRead };
  },
  async close() {},
});
async function copySection(_, from, length, destination) {
  fixture.writes.push(from + ':' + length + ':' + destination);
}
const oracle = new Function('lstat', 'open', 'constants', 'join', 'WireError', 'wire', 'copySection', js +
  '\nreturn {parseHeader, clipFileName, isWebp, isJpeg, isEbml, isMp4, unpackClip, BOARD_FILE_VARIANTS, SOURCES, FRAME_KINDS, BOARD_CLIP_MAX_MS, DURATION_SLACK_MS, BOARD_IMAGE_MAX_SIDE, BOARD_THUMB_MAX_BYTES, BOARD_CLIP_VIDEO_MAX_BYTES, BOARD_CLIP_FRAME_MAX_BYTES, BOARD_CLIP_FRAMES, BOARD_CLIP_HEADER_MAX_BYTES, BOARD_CLIP_BUNDLE_MAX_BYTES};')
  (lstat, open, constants, (...parts) => parts.join('/'), WireError, key => key, copySection);

const cases = [];
const add = (op, args, expected) => cases.push({
  input: [op, ...args.map(x => {
    if (typeof x === 'boolean') return Number(x);
    return Object.is(x, -0) ? '-0' : String(x);
  })].join(' '),
  expected: String(expected),
});
const verdict = f => {
  try { f(); return 0; } catch (err) {
    if (err instanceof WireError) return err.verdict;
    throw err;
  }
};
const kinds = oracle.FRAME_KINDS;
const mimes = ['video/webm', 'video/mp4'];
const variants = Object.keys(oracle.BOARD_FILE_VARIANTS);
const limits = [
  oracle.BOARD_CLIP_MAX_MS, oracle.DURATION_SLACK_MS, oracle.BOARD_IMAGE_MAX_SIDE,
  oracle.BOARD_THUMB_MAX_BYTES, oracle.BOARD_CLIP_VIDEO_MAX_BYTES, oracle.BOARD_CLIP_FRAME_MAX_BYTES,
  oracle.BOARD_CLIP_FRAMES, oracle.BOARD_CLIP_HEADER_MAX_BYTES, oracle.BOARD_CLIP_BUNDLE_MAX_BYTES,
  Number.MAX_SAFE_INTEGER, ...kinds.map((_, i) => i),
];
limits.forEach((value, i) => add('C', [i], value));
const [maxMs, slack, maxSide, maxPoster, maxVideo, maxFrame, maxFrames, maxHeader, maxBundle] = limits;
const frame = { ms: 0, kind: kinds[0], score: 0, bytes: 3 };
const header = { v: 1, mime: mimes[0], source: oracle.SOURCES[0], durationMs: 1000,
  pxW: 1, pxH: 1, posterBytes: 12, videoBytes: 12, frames: [frame] };
const float = x => typeof x === 'number' ? x : 0;
const safe = x => Number.isSafeInteger(x) ? x : 0;
// A valid JSON number can become Infinity in JSON.parse. Encode it as an exponent literal.
function json(value) {
  return JSON.stringify(value, (_, v) => typeof v === 'number' && !Number.isFinite(v)
    ? (Number.isNaN(v) ? null : v < 0 ? '__NEG_INF__' : '__POS_INF__') : v)
    .replaceAll('"__NEG_INF__"', '-1e999').replaceAll('"__POS_INF__"', '1e999');
}
const parseVerdict = v => verdict(() => oracle.parseHeader(json(v)));
function duration(value) {
  add('D', [typeof value === 'number', float(value)], parseVerdict({ ...header, durationMs: value }));
}
function checkHeader(value) {
  add('H', [value.v === 1, mimes.indexOf(value.mime), oracle.SOURCES.indexOf(value.source),
    parseVerdict({ ...header, durationMs: value.durationMs }),
    safe(value.pxW), Number.isSafeInteger(value.pxW), safe(value.pxH), Number.isSafeInteger(value.pxH),
    safe(value.posterBytes), Number.isSafeInteger(value.posterBytes), safe(value.videoBytes),
    Number.isSafeInteger(value.videoBytes), Array.isArray(value.frames), value.frames?.length ?? 0],
  parseVerdict(value));
}
function checkFrame(value, durationMs = header.durationMs) {
  add('F', [value !== null && typeof value === 'object', typeof value?.ms === 'number',
    float(value?.ms), durationMs, kinds.indexOf(value?.kind), typeof value?.score === 'number',
    float(value?.score), safe(value?.bytes), Number.isSafeInteger(value?.bytes)],
  parseVerdict({ ...header, durationMs, frames: [value] }));
}

for (const version of [1, 9, 10, 999, Number.MAX_SAFE_INTEGER])
  variants.forEach((variant, i) => add('N', [version, i], oracle.clipFileName(version, variant)));
for (const value of [null, '4', -Infinity, Infinity, -1, -0, Number.MIN_VALUE, 1, maxMs, maxMs + slack, maxMs + slack + 0.125])
  duration(value);
for (const [key, values] of Object.entries({
  v: ['1', 0, 1], mime: [null, 'video/x', ...mimes], source: [null, 'x', ...oracle.SOURCES],
  durationMs: [null, 0, maxMs + slack + 1], pxW: [0, 1, 1.5, maxSide, maxSide + 1],
  pxH: [0, 1, 1.5, maxSide, maxSide + 1],
  posterBytes: [11, 12, maxPoster, maxPoster + 1, Number.MAX_SAFE_INTEGER, 2 ** 53],
  videoBytes: [11, 12, maxVideo, maxVideo + 1, Number.MAX_SAFE_INTEGER, 2 ** 53],
  frames: [null, 'a', [], Array(maxFrames).fill(frame), Array(maxFrames + 1).fill(frame)],
})) for (const value of values) checkHeader({ ...header, [key]: value });
for (const patch of [
  { v: 0, durationMs: maxMs + slack + 1 }, { pxW: 0, durationMs: maxMs + slack + 1 },
  { pxH: 0, posterBytes: maxPoster + 1 }, { posterBytes: maxPoster + 1, videoBytes: 11 },
  { posterBytes: maxPoster + 1, frames: [] },
]) checkHeader({ ...header, ...patch });
for (const value of [frame, null, 'frame', [], {}]) checkFrame(value);
for (const [key, values] of Object.entries({
  ms: [null, '0', -Infinity, Infinity, -0.001, -0, 0.125, 3000, 3000.001],
  score: [null, '0', -Infinity, Infinity, -0.001, -0, 0.125, Number.MAX_VALUE],
  kind: [null, 'x', ...kinds], bytes: [2, 3, 3.5, maxFrame, maxFrame + 1, Number.MAX_SAFE_INTEGER, 2 ** 53],
})) for (const value of values) checkFrame({ ...frame, [key]: value });
checkFrame({ ...frame, ms: -1, bytes: maxFrame + 1 });
checkFrame({ ...frame, ms: maxMs + 2 * slack }, maxMs + slack);
checkFrame({ ...frame, ms: maxMs + 2 * slack + 0.125 }, maxMs + slack);

const hex = bytes => bytes.toString('hex') || '_';
const webp = Buffer.from('RIFF....WEBP');
const jpeg = Buffer.from([255, 216, 255]);
const ebml = Buffer.from([26, 69, 223, 163]);
const mp4 = Buffer.from('....ftyp');
const signatures = [webp, jpeg, ebml, mp4];
const predicates = [oracle.isWebp, oracle.isJpeg, oracle.isEbml, oracle.isMp4];
function checkSignatures(bytes) {
  add('S', [hex(bytes)], predicates.map(f => Number(f(bytes))).join(','));
  predicates.slice(2).forEach((f, mime) => add('V', [mime, hex(bytes)], Number(f(bytes)) + ',' + variants.indexOf(mime === 0 ? 'clip-webm' : 'clip-mp4')));
}
for (const bytes of signatures) {
  for (let n = 0; n <= bytes.length; n++) checkSignatures(bytes.subarray(0, n));
  for (let i = 0; i < bytes.length; i++) {
    const changed = Buffer.from(bytes);
    changed[i] ^= 1;
    checkSignatures(changed);
  }
}
add('V', [-1, hex(ebml)], '0,-1');
const le = value => { const bytes = Buffer.alloc(4); bytes.writeUInt32LE(value); return bytes; };
async function unpack(head, size, segments) {
  fixture = { size, reads: [], writes: [], segments: new Map([[0, head], ...segments]) };
  let code = 0;
  try { await oracle.unpackClip('clip', 'card', 1); } catch (err) {
    if (!(err instanceof WireError)) throw err;
    code = err.verdict;
  }
  return [code, fixture.reads.join(','), fixture.writes.join(',')].join(';');
}
async function checkLength(length, size, available = 4) {
  const head = le(length).subarray(0, available);
  const result = await unpack(head, size, []);
  const [code, reads] = result.split(';');
  const expected = Number(code) === 2 ? -2 : reads.includes('4:' + length) ? length : -1;
  add('L', [hex(head), size], expected);
}
for (const length of [0, 1, 2, maxHeader - 1, maxHeader, maxHeader + 1, 2 ** 32 - 1])
  for (const size of [0, 5, 6, length + 3, length + 4, maxBundle, maxBundle + 1])
    await checkLength(length, size);
await checkLength(2, 6, 0);

async function bundle(value, broken, delta, headerLength = 0) {
  const raw = Buffer.from(json(value).padEnd(headerLength, ' '));
  const blobs = [webp, ...value.frames.map(() => jpeg),
    value.mime === mimes[0] ? Buffer.concat([ebml, Buffer.alloc(4)]) : mp4];
  const lengths = [value.posterBytes, ...value.frames.map(f => f.bytes), value.videoBytes];
  const segments = [[4, raw]];
  let at = 4 + raw.length;
  for (let i = 0; i < blobs.length; i++) {
    if (broken[i] !== 2) segments.push([at, broken[i] === 1 ? Buffer.alloc(blobs[i].length) : blobs[i]]);
    at += lengths[i];
  }
  const size = at + delta;
  const expected = await unpack(le(raw.length), size, segments);
  add('U', [mimes.indexOf(value.mime), raw.length, size, value.posterBytes, value.videoBytes,
    lengths.slice(1, -1).join(','), blobs.map((b, i) => hex(broken[i] === 2 ? Buffer.alloc(0) : broken[i] === 1 ? Buffer.alloc(b.length) : b)).join(',')], expected);
}
for (const mime of mimes) {
  const value = { ...header, mime, frames: [frame, frame, frame] };
  for (const faults of [[], [1], [2, 1], [0, 1, 1], [0, 0, 2, 1], [0, 0, 0, 0, 1], [0, 0, 0, 0, 2]])
    await bundle(value, faults, 0);
  for (const delta of [-1, 1]) await bundle(value, [1, 1, 1, 1, 1], delta);
  await bundle({ ...value, frames: Array(maxFrames).fill({ ...frame, bytes: maxFrame }),
    videoBytes: maxVideo, posterBytes: maxPoster }, [], 0, maxHeader);
}

let state = Number(BigInt(seed) & 0xffffffffn);
function roll(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 4294967296 * n);
}
const randomByte = () => roll(256);
for (let i = 0; i < Number(count); i++) {
  switch (i % 6) {
    case 0: {
      const bytes = roll(2) ? Buffer.from(signatures[roll(signatures.length)]) :
        Buffer.from(Array.from({ length: roll(17) }, randomByte));
      if (bytes.length && roll(2)) bytes[roll(bytes.length)] = randomByte();
      checkSignatures(bytes);
      break;
    }
    case 1:
      checkHeader({ ...header, mime: [...mimes, 'x'][roll(3)], pxW: roll(maxSide + 2),
        posterBytes: roll(maxPoster + 10), durationMs: roll(maxMs + slack + 10) - 2 });
      break;
    case 2:
      checkFrame({ ...frame, ms: roll(30001) / 10, kind: [...kinds, 'x'][roll(5)],
        score: (roll(21) - 1) / 10, bytes: roll(maxFrame + 10) });
      break;
    case 3: {
      const length = roll(maxHeader + 50);
      await checkLength(length, length + roll(9));
      break;
    }
    case 4: {
      const frames = Array.from({ length: 1 + roll(maxFrames) }, () => ({ ...frame, bytes: 3 + roll(maxFrame - 2) }));
      await bundle({ ...header, frames, mime: mimes[roll(2)], posterBytes: 12 + roll(maxPoster - 11),
        videoBytes: 12 + roll(maxVideo - 11) }, Array.from({ length: frames.length + 2 }, () => roll(5) < 4 ? 0 : 1 + roll(2)), roll(4) === 0 ? 1 : 0);
      break;
    }
    case 5:
      duration((roll(6020004) - 2) / 10);
      {
        const version = 1 + roll(1_000_000);
        const code = roll(variants.length);
        add('N', [version, code], oracle.clipFileName(version, variants[code]));
      }
      break;
  }
}
process.stdout.write(JSON.stringify(cases));
