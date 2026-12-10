import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/files.ts plus zipHead and OFFICE_THUMBNAIL_EXTENSIONS, assembled and sha256-checked by run.py) with host stubs and prints
// one answer line per case. Stubs: realpath (same path), openRegular (a handle reading the case bytes), fileSize
// (the case size), verifyOpenFile (no-op), wire / WireError, fileKind (per case: 'audio' or 'other').
// Every case is answered by the known-difference (KD) spec, the same lines with two swaps:
//   KD-1: imageType's `toString('ascii', ...)` -> `toString('latin1', ...)` (Node's 'ascii' decoder drops the high
//         bit, so 0xD2 'I' 'F' 'F' reads as 'RIFF'; the port compares the bytes);
//   KD-2: memoryHead's `.slice(0, 200)` also drops a lone high surrogate left by the cut (the port cuts before the
//         whole 4-byte character; JS keeps half of the pair, which UTF-8 output turns into U+FFFD).
// `--count` reports the cases where JS and the spec disagree.
const [source, data, mode] = process.argv.slice(2);
const hex = bytes => Buffer.from(bytes).toString('hex') || '-';
const textHex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

let current = { bytes: Buffer.alloc(0), size: 0, kind: 'other' };
globalThis.realpath = async path => path;
globalThis.openRegular = async path => ({
  path,
  initial: current.size,
  handle: {
    read: async (buffer, offset, length, position) => {
      const part = current.bytes.subarray(position, position + length);
      part.copy(buffer, offset);
      return { bytesRead: part.length };
    },
    close: async () => {},
  },
});
globalThis.fileSize = info => info;
globalThis.verifyOpenFile = async () => {};
globalThis.wire = key => ({ key });
globalThis.WireError = class WireError extends Error { constructor(text) { super(text.key); this.key = text.key; } };
globalThis.fileKind = () => current.kind;

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
let asciiSwaps = 0;
let sliceSwaps = 0;
const specJavascript = javascript.split('\n').map(line => {
  if (line.includes("bytes.toString('ascii'")) {
    asciiSwaps++;
    return line.replaceAll("bytes.toString('ascii'", "bytes.toString('latin1'");
  }
  if (line.includes('.slice(0, 200)')) {
    sliceSwaps++;
    return line.replace('.slice(0, 200)', ".slice(0, 200).replace(/[\\uD800-\\uDBFF]$/, '')");
  }
  return line;
}).join('\n');
if (asciiSwaps !== 2 || sliceSwaps !== 1) throw new Error(`KD swaps matched ${asciiSwaps} / ${sliceSwaps} lines, expected 2 / 1`);
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const number = value => typeof value === 'string' ? Number(value) : value;
const bytesOf = c => Buffer.from(c.bytes, 'hex');

async function run(c, a) {
  switch (c.op) {
    case 'I': return a.imageType(bytesOf(c)) ?? '-';
    case 'F': return String(a.mpegFrame(bytesOf(c), c.at));
    case 'A': return String(Number(a.audioHeader(bytesOf(c))));
    case 'H': {
      current = { bytes: Buffer.alloc(0), size: 0, kind: c.audio ? 'audio' : 'other' };
      return String(a.thumbnailMedia(bytesOf(c), c.total, c.name));
    }
    case 'N': return textHex(a.safeName(c.name));
    case 'C': return String(Number(a.copyName(c.name)));
    case 'M': return String(Number(a.memoryFileName(c.name)));
    case 'D': {
      const head = a.memoryHead(c.text);
      return `${head.type === undefined ? '~' : textHex(head.type)}|${head.description === undefined ? '~' : textHex(head.description)}`;
    }
    case 'U': return String(a.completeUtf8End(bytesOf(c), c.to));
    case 'R': {
      const bytes = bytesOf(c);
      current = { bytes, size: c.size, kind: 'other' };
      const out = await a.readRuleChunkAt('/rules.md', number(c.offset), number(c.max));
      if (out.problem) return out.problem;
      return `${textHex(out.text)}|${out.nextOffset}|${Number(out.more)}`;
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const c of cases) {
  const answer = await run(c, specApi);
  if (await run(c, api) !== answer) differ += 1;
  lines.push(answer);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
