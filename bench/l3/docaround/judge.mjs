import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// Exact source lines 101-220. Escapes preserve the original non-ASCII text.
const pinned = [
"const READ_BLOCK = 1024 * 1024;",
"/** \ub05d\uc774 UTF-8 \uae00\uc790 \uac00\uc6b4\ub370\uc5d0\uc11c \uc798\ub838\uc73c\uba74 \uadf8 \uae00\uc790\ub97c \ube80\ub2e4 */",
"function whole(buffer: Buffer): Buffer {",
"  let end = buffer.length;",
"  let back = 0;",
"  while (end - 1 - back >= 0 && back < 4 && (buffer[end - 1 - back] & 0xc0) === 0x80) back += 1;",
"  const leadAt = end - 1 - back;",
"  if (leadAt >= 0 && buffer[leadAt] >= 0xc0) {",
"    const need = buffer[leadAt] >= 0xf0 ? 4 : buffer[leadAt] >= 0xe0 ? 3 : 2;",
"    if (back + 1 < need) end = leadAt;",
"  }",
"  return buffer.subarray(0, end);",
"}",
"",
"const failAround = (reason: string, extra: Partial<TextAround> = {}): TextAround =>",
"  ({ ok: false, reason, totalLines: 0, from: 0, to: 0, target: 0, text: '', truncated: false, bytes: 0, ...extra });",
"",
"/** \ubaa9\ud45c \uc904 \uc55e\ub4a4 200\uc904(\uae30\ubcf8), 256 KiB \uae4c\uc9c0. \ud30c\uc77c\uc744 \ud55c \ubc88 \ud6d1\uc73c\uba70 \ud574\uc2dc\u00b7\uc904 \uc218\u00b7\uc904 \uc2dc\uc791 \uc704\uce58\ub97c \ud568\uaed8 \uad6c\ud55c\ub2e4. */",
"export async function textAround(request: TextAroundRequest): Promise<TextAround> {",
"  const before = Math.max(0, request.before ?? 200);",
"  const after = Math.max(0, request.after ?? 200);",
"  const maxBytes = request.maxBytes ?? 256 * 1024;",
"  let file;",
"  try { file = await open(request.path, 'r'); } catch (error) {",
"    return (error as NodeJS.ErrnoException).code === 'ENOENT'",
"      ? failAround('\ud30c\uc77c\uc774 \uc5c6\uc5b4', { reasonI18n: { key: 'wireWork.documents.preview.fileMissing' satisfies WireKey } })",
"      : failAround('\ud30c\uc77c\uc744 \uc5f4\uc9c0 \ubabb\ud588\uc5b4', { reasonI18n: { key: 'wireWork.documents.preview.openFailed' satisfies WireKey } });",
"  }",
"  try {",
"    const size = (await file.stat()).size;",
"    const target = Math.max(1, Math.floor(request.line));",
"    const from = Math.max(1, target - before);",
"    const to = target + after;",
"    const hash = createHash('sha256');",
"    const block = Buffer.alloc(READ_BLOCK);",
"    let newlines = 0;",
"    let startOffset = from === 1 ? 0 : -1;",
"    let endOffset = -1;",
"    let targetStart = target === 1 ? 0 : -1;",
"    let targetEnd = -1;",
"    let lastStart = 0;",
"    let prevStart = 0;",
"    let offset = 0;",
"    let last = 0;",
"    for (;;) {",
"      const { bytesRead } = await file.read(block, 0, READ_BLOCK, offset);",
"      if (!bytesRead) break;",
"      hash.update(block.subarray(0, bytesRead));",
"      let at = 0;",
"      for (;;) {",
"        const found = block.indexOf(10, at);",
"        if (found < 0 || found >= bytesRead) break;",
"        newlines += 1;",
"        // \uc904 newlines \uac00 \ub05d\ub0ac\uc73c\ub2c8 \ub2e4\uc74c \uc904(newlines + 1)\uc740 found + 1 \uc5d0\uc11c \uc2dc\uc791\ud55c\ub2e4",
"        prevStart = lastStart;",
"        lastStart = offset + found + 1;",
"        if (newlines + 1 === from) startOffset = offset + found + 1;",
"        if (newlines + 1 === target) targetStart = offset + found + 1;",
"        if (newlines === target) targetEnd = offset + found + 1;",
"        if (newlines === to) endOffset = offset + found + 1;",
"        at = found + 1;",
"      }",
"      last = block[bytesRead - 1];",
"      offset += bytesRead;",
"    }",
"    const sourceVersion = hash.digest('hex');",
"    if (request.expectSource && request.expectSource !== sourceVersion) return failAround('changed', { sourceVersion });",
"    const totalLines = size === 0 ? 0 : newlines + (last === 10 ? 0 : 1);",
"    if (!totalLines || from > totalLines || startOffset < 0) return failAround('\uadf8 \uc904\uc774 \ud30c\uc77c \ub05d\uc744 \ub118\uc5c8\uc5b4', { sourceVersion, totalLines, reasonI18n: { key: 'wireWork.documents.preview.linePastEnd' satisfies WireKey } });",
"    // \ubaa9\ud45c \uc904\uc774 \ud30c\uc77c \ub05d\uc744 \ub118\uc73c\uba74 \ub9c8\uc9c0\ub9c9 \uc904\uc744 \ubaa9\ud45c\ub85c \ubcf8\ub2e4",
"    const shown = Math.min(target, totalLines);",
"    if (targetStart < 0 || target > totalLines) targetStart = last === 10 ? prevStart : lastStart;",
"    if (targetEnd < 0 || target > totalLines) targetEnd = size;",
"    const end = endOffset >= 0 ? endOffset : size;",
"    // \ubc14\uc774\ud2b8 \uc0c1\ud55c \uc548\uc5d0 \ubaa9\ud45c \uc904\uc774 \ubc18\ub4dc\uc2dc \ub4e4\uc5b4\uac00\uac8c \uc55e\ub4a4 \uc608\uc0b0\uc744 \ub098\ub208\ub2e4(\ubaa9\ud45c \uc904\uc774 \uc0c1\ud55c\ubcf4\ub2e4 \uae38\uba74 \uadf8 \uc904\uc744 \uc798\ub77c \ub123\ub294\ub2e4)",
"    const targetBytes = targetEnd - targetStart;",
"    const targetCut = targetBytes > maxBytes;",
"    const targetLen = targetCut ? maxBytes : targetBytes;",
"    const beforeNeed = targetStart - startOffset;",
"    const afterNeed = Math.max(0, end - targetEnd);",
"    let beforeBudget = Math.floor((maxBytes - targetLen) / 2);",
"    let afterBudget = maxBytes - targetLen - beforeBudget;",
"    if (beforeNeed < beforeBudget) afterBudget += beforeBudget - beforeNeed;",
"    else if (afterNeed < afterBudget) beforeBudget += afterBudget - afterNeed;",
"    const beforeLen = Math.min(beforeNeed, beforeBudget);",
"    const afterLen = Math.min(afterNeed, afterBudget);",
"    let truncated = targetCut;",
"    const readAt = async (position: number, length: number): Promise<Buffer> => {",
"      const buffer = Buffer.alloc(length);",
"      if (length) await file.read(buffer, 0, length, position);",
"      return buffer;",
"    };",
"    // \uc55e\ucabd\uc740 \uc904 \uc2dc\uc791\uc5d0 \ub9de\ucdb0 \uc55e\uc744 \uc790\ub974\uace0, \ub4a4\ucabd\uc740 \uc904 \ub05d\uc5d0 \ub9de\ucdb0 \ub4a4\ub97c \uc790\ub978\ub2e4",
"    let beforeBuf = await readAt(targetStart - beforeLen, beforeLen);",
"    if (beforeLen < beforeNeed) {",
"      // \ubc14\ub85c \uc55e \ubc14\uc774\ud2b8\uac00 \uc904\ubc14\uafc8\uc774\uba74 \uc774\ubbf8 \uc904 \uc2dc\uc791\uc774\ub2e4",
"      const edge = await readAt(targetStart - beforeLen - 1, 1);",
"      if (edge[0] !== 10) {",
"        const cut = beforeBuf.indexOf(10);",
"        beforeBuf = cut >= 0 ? beforeBuf.subarray(cut + 1) : Buffer.alloc(0);",
"      }",
"      truncated = true;",
"    }",
"    let afterBuf = await readAt(targetEnd, afterLen);",
"    if (afterLen < afterNeed) {",
"      const cut = afterBuf.lastIndexOf(10);",
"      afterBuf = cut >= 0 ? afterBuf.subarray(0, cut + 1) : Buffer.alloc(0);",
"      truncated = true;",
"    }",
"    let targetBuf = await readAt(targetStart, targetLen);",
"    if (targetCut) targetBuf = whole(targetBuf);",
"    const beforeLines = beforeBuf.filter(byte => byte === 10).length;",
"    const used = Buffer.concat([beforeBuf, targetBuf, afterBuf]);",
"    let text = decodeBytes(used).text.replace(/\\r\\n/g, '\\n');",
"    if (text.endsWith('\\n')) text = text.slice(0, -1);",
"    const lines = text === '' && used.length === 0 ? 0 : text.split('\\n').length;",
"    const from0 = shown - beforeLines;",
"    return { ok: true, sourceVersion, totalLines, from: from0, to: Math.min(from0 + lines - 1, totalLines), target: shown, text, truncated, bytes: used.length, targetIncluded: true, ...(targetCut ? { targetTruncated: true } : {}) };",
"  } finally { await file.close(); }",
"}"
];

function oracle(blockSize) {
  const source = pinned.map((line, index) => {
    if (index === 0) return 'const READ_BLOCK = blockSize;';
    if (index === 14 || index === 15) return ''; // Inject failAround.
    return line.replace(/^export async function/, 'async function');
  }).join('\n');
  const load = new Function('blockSize', 'open', 'createHash', 'decodeBytes', 'failAround',
    'Buffer', stripTypeScriptTypes(source) + '\nreturn { whole, textAround };');
  let data, used;
  const fakeBuffer = {
    alloc: Buffer.alloc,
    concat(parts) {
      used = Buffer.concat(parts);
      return used;
    },
  };
  const fakeOpen = async () => ({
    stat: async () => ({ size: data.length }),
    read: async (buffer, offset, length, position) => ({
      bytesRead: data.copy(buffer, offset, position, Math.min(position + length, data.length)),
    }),
    close: async () => {},
  });
  const fakeHash = () => ({ update() {}, digest: () => 'test-version' });
  const decode = bytes => ({ text: new TextDecoder('utf-8').decode(bytes) });
  const fail = (reason, extra) => ({
    ok: false, reason, totalLines: 0, from: 0, to: 0, target: 0,
    text: '', truncated: false, bytes: 0, ...extra,
  });
  const { whole, textAround } = load(blockSize, fakeOpen, fakeHash, decode, fail, fakeBuffer);
  return {
    whole,
    async around(bytes, options) {
      data = bytes;
      used = Buffer.alloc(0);
      const { ok, totalLines, from, to, target, truncated, bytes: length, targetTruncated } =
        await textAround({ path: 'in-memory', ...options });
      return { ok, totalLines, from, to, target, truncated, bytes: length,
        hex: used.toString('hex'), targetTruncated: targetTruncated === true };
    },
  };
}

async function prepare(tree, work) {
  const source = readFileSync(join(tree, 'src/documents/preview.ts'), 'utf8').split('\n');
  for (const [i, line] of pinned.entries()) {
    assert.equal(source[100 + i], line, 'Pinned preview.ts line ' + (101 + i));
  }
  const blocks = [1, 2, 3, 7, 16, 1048576];
  const oracles = new Map(blocks.map(n => [n, oracle(n)]));
  const inputs = [];
  const expected = [];
  const hex = data => data.toString('hex') || '-';
  async function around(data, line, before, after, maxBytes, block = 3) {
    const bytes = Buffer.from(data);
    const encode = x => x === undefined ? '-' : x;
    inputs.push(['around', hex(bytes), block, line, encode(before), encode(after), encode(maxBytes)].join(' '));
    expected.push(await oracles.get(block).around(bytes, { line, before, after, maxBytes }));
  }
  function cuts(bytes, edge) {
    inputs.push(['cut', hex(bytes), edge].join(' '));
    const before = bytes.indexOf(10);
    expected.push([oracles.get(3).whole(bytes).length,
      edge === 10 ? 0 : before < 0 ? bytes.length : before + 1,
      bytes.lastIndexOf(10) + 1]);
  }
  const fixtures = [
    '', '\n', '\n\n', 'a', 'a\n', 'a\nb', 'a\r\nb\r\n', '\ufeff',
    '\ufeffa\nb', '\u00a2\nb', '\u20ac\nb', '\u{1f600}\nb', 'first\nmiddle\nlast',
    ['a'.charCodeAt(0), 10, 240, 128, 255, 10, 128, 10],
    [192, 128, 128, 128, 128], [254, 128, 10],
  ];
  for (const data of fixtures) {
    for (const line of [-2, 0, 1, 2, 4, 202]) {
      for (const budget of [undefined, 0, 1, 2, 3, 5, 10]) {
        await around(data, line, undefined, undefined, budget);
      }
    }
    for (const n of blocks) {
      await around(data, 2, 0, 0, 5, n);
      await around(data, 3, -2, -3, undefined, n);
    }
    for (const edge of [10, 97]) {
      const bytes = Buffer.from(data);
      for (let i = 0; i <= bytes.length; i++) cuts(bytes.subarray(0, i), edge);
    }
  }
  await around('a\nb\nc\nlast', 2 ** 40, 2 ** 40, 2 ** 40, 2 ** 40);
  await around('a\nb\nc\nlast', -(2 ** 40), -(2 ** 40), -(2 ** 40));
  await around('first\nmiddle\nlast', 2, 1, 1, 14);
  await around('a\nmiddle\nvery long last line\n', 2, 1, 1, 20);
  await around('very long first line\nmiddle\nz', 2, 1, 1, 20);
  await around(Buffer.from('a\n'.repeat(101) + 'last'), 201);
  await around(Buffer.from('\n'.repeat(1048575) + 'x\ny'), 1048577, 1, 1, 12, 1048576);

  let seed = 0x5671abc3;
  function rand(n) {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return (seed >>> 0) % n;
  }
  const alphabet = [0, 10, 10, 10, 13, 32, 65, 127, 128, 188, 191, 192, 225, 240, 255];
  function optional(n, shift = 0) {
    return rand(4) === 0 ? undefined : rand(n) - shift;
  }
  for (let i = 0; i < 3500; i++) {
    const data = Buffer.from(Array.from({ length: rand(180) }, () =>
      rand(4) === 0 ? rand(256) : alphabet[rand(alphabet.length)]));
    const line = rand(65) - 3;
    await around(data, line, optional(20, 4), optional(20, 4), optional(120),
      blocks[rand(blocks.length)]);
    cuts(data, rand(3) === 0 ? 10 : rand(256));
  }
  writeFileSync(join(work, 'cases.txt'), inputs.join('\n') + '\n');
  writeFileSync(join(work, 'expected.json'), JSON.stringify(expected));
  console.log('Pinned Lair lines 101-220 matched; prepared ' + expected.length + ' fixtures');
}

function check(work, answers) {
  const expected = JSON.parse(readFileSync(join(work, 'expected.json'), 'utf8'));
  const actual = readFileSync(answers, 'utf8').trim().split('\n').map(JSON.parse);
  assert.equal(actual.length, expected.length, 'Answer count');
  let mismatches = 0;
  for (const [i, value] of actual.entries()) {
    try { assert.deepEqual(value, expected[i]); }
    catch {
      if (mismatches++ < 3) {
        console.log('fixture %d: expected %j, got %j', i + 1, expected[i], value);
      }
    }
  }
  console.log((expected.length - mismatches) + '/' + expected.length + ' matched; ' + mismatches + ' differences');
  process.exitCode = mismatches > 0 ? 1 : 0;
}

const [mode, work, path] = process.argv.slice(2);
if (mode === 'prepare') await prepare(path, work);
else if (mode === 'check') check(work, path);
else throw new Error('Expected prepare or check');
