import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { promisify } from 'node:util';
import { inflateRaw } from 'node:zlib';

// Runs the exact Lair module src/backend/office-thumbnail.ts (lines 1-99, sha256-checked by run.py) over a fake file
// handle reading the case bytes. One swap: line 8 (the promisified inflate) becomes a stub that calls the real
// inflateRaw with the same options and records the call. Prints one line per case:
//   result hex or '-'  TAB  trace (r:position:length per readAt, i:position:length per inflate)  TAB  inflate log
const [source, data] = process.argv.slice(2);
const lines = readFileSync(source, 'utf8').split('\n');
const digest = createHash('sha256').update(lines[7]).digest('hex');
if (!digest.startsWith('08c8f8e2b566a4b2')) throw new Error('line 8 differs from the pinned inflate line');
lines[7] = 'const inflate = (data, options) => globalThis.recordInflate(data, options);';
const javascript = stripTypeScriptTypes(lines.join('\n'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const hex = bytes => Buffer.from(bytes).toString('hex') || '-';
const realInflate = promisify(inflateRaw);
let file = Buffer.alloc(0);
let trace = [];
let inflated = [];
let last = 0;
globalThis.recordInflate = async (bytes, options) => {
  const key = `${last},${bytes.length}`;
  trace.push(`i:${last}:${bytes.length}`);
  try {
    const out = await realInflate(bytes, options);
    inflated.push(`${key},${hex(out)}`);
    return out;
  } catch (error) {
    inflated.push(`${key},E`);
    throw error;
  }
};
const handle = {
  read: async (buffer, offset, length, position) => {
    if (offset === 0) {
      last = position;
      trace.push(`r:${position}:${length}`);
    }
    const part = file.subarray(position, position + length);
    part.copy(buffer, offset);
    return { bytesRead: part.length };
  },
};

for (const c of JSON.parse(readFileSync(data, 'utf8'))) {
  file = Buffer.from(c.file, 'hex');
  trace = [];
  inflated = [];
  const out = await api.officeThumbnail(handle, c.size);
  process.stdout.write(`${out === null ? '-' : hex(out)}\t${trace.join(';') || '-'}\t${inflated.join(';') || '-'}\n`);
}
