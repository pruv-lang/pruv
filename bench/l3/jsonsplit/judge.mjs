import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// Lair 7ef7449c, src/backend/migrate/json-array-stream.ts, lines 1–89.
const PINNED = [
  "// 큰 JSON 최상위 배열을 원소 하나씩 잘라 낸다(docs/notes/tool-migration-2026-11-03.md 8절 '큰 JSON'). M13 에는 쓰는 곳이 없고 M14 가 쓴다.",
  "// 바이트 단위로 깊이·문자열·이스케이프 상태만 따라가 원소 경계를 찾고, 원소마다 JSON.parse 한다.",
  "",
  "/** 원소 하나의 상한(바이트) */",
  "export const JSON_ELEMENT_LIMIT = 32 * 1024 * 1024;",
  "",
  "export type JsonArrayItem = { value: unknown } | { bad: true } | { tooLarge: true };",
  "",
  "const isSpace = (b: number): boolean => b === 0x20 || b === 0x09 || b === 0x0a || b === 0x0d;",
  "",
  "/**",
  " * 최상위 배열 원소를 차례로 낸다. 원소가 maxBytes 를 넘으면 모으기를 멈추고 그 원소 끝까지 건너뛴 뒤 {tooLarge:true},",
  " * 파싱이 안 되면 {bad:true}. 최상위가 배열이 아니거나 배열이 닫히기 전에 끝나면 오류를 던진다.",
  " */",
  "export async function* jsonArrayElements(input: AsyncIterable<Uint8Array>, maxBytes = JSON_ELEMENT_LIMIT): AsyncGenerator<JsonArrayItem> {",
  "  let opened = false; // '[' 를 봤는지",
  "  let started = false; // 원소가 시작됐는지",
  "  let afterComma = false;",
  "  let depth = 0;",
  "  let inString = false;",
  "  let escape = false;",
  "  let overflow = false;",
  "  let size = 0;",
  "  let parts: Buffer[] = [];",
  "  let first = true; // 입력 맨 앞(BOM 건너뛰기)",
  "",
  "  const finish = (): JsonArrayItem => {",
  "    if (overflow) return { tooLarge: true };",
  "    try { return { value: JSON.parse(Buffer.concat(parts).toString('utf8')) as unknown }; } catch { return { bad: true }; }",
  "  };",
  "  const reset = (): void => { started = false; depth = 0; inString = false; escape = false; overflow = false; size = 0; parts = []; };",
  "",
  "  for await (const piece of input) {",
  "    const chunk = Buffer.isBuffer(piece) ? piece : Buffer.from(piece.buffer, piece.byteOffset, piece.byteLength);",
  "    let i = 0;",
  "    if (first && chunk.length > 0) {",
  "      first = false;",
  "      if (chunk.length >= 3 && chunk[0] === 0xef && chunk[1] === 0xbb && chunk[2] === 0xbf) i = 3;",
  "    }",
  "    let seg = 0; // 지금 원소가 이 조각에서 시작한 자리",
  "    for (; i < chunk.length; i++) {",
  "      const b = chunk[i]!;",
  "      if (!opened) {",
  "        if (isSpace(b)) continue;",
  "        if (b !== 0x5b) throw new Error('top-level JSON is not an array');",
  "        opened = true;",
  "        continue;",
  "      }",
  "      if (!started) {",
  "        if (isSpace(b)) continue;",
  "        if (b === 0x5d) { // ']' 로 배열 끝",
  "          if (afterComma) yield { bad: true };",
  "          return;",
  "        }",
  "        if (b === 0x2c) { yield { bad: true }; afterComma = true; continue; } // 빈 원소",
  "        started = true;",
  "        seg = i;",
  "        afterComma = false;",
  "      }",
  "      // 원소 안",
  "      if (inString) {",
  "        if (escape) escape = false;",
  "        else if (b === 0x5c) escape = true;",
  "        else if (b === 0x22) inString = false;",
  "        continue;",
  "      }",
  "      if (b === 0x22) { inString = true; continue; }",
  "      if (b === 0x5b || b === 0x7b) { depth++; continue; }",
  "      if ((b === 0x5d || b === 0x7d) && depth > 0) { depth--; continue; }",
  "      if (depth === 0 && (b === 0x2c || b === 0x5d)) {",
  "        size += i - seg;",
  "        if (!overflow && size > maxBytes) { overflow = true; parts = []; }",
  "        if (!overflow) parts.push(chunk.subarray(seg, i));",
  "        const item = finish();",
  "        reset();",
  "        yield item;",
  "        if (b === 0x5d) return;",
  "        afterComma = true;",
  "      }",
  "    }",
  "    if (started) { // 원소가 다음 조각으로 이어진다",
  "      size += chunk.length - seg;",
  "      if (!overflow) {",
  "        if (size > maxBytes) { overflow = true; parts = []; } else parts.push(Buffer.from(chunk.subarray(seg))); // 조각 버퍼가 재사용될 수 있어 복사한다",
  "      }",
  "    }",
  "  }",
  "  throw new Error('JSON array ended before closing');",
  "}"
];

const [lair, fixturePath, ...outputPaths] = process.argv.slice(2);
const sourcePath = join(lair, 'src/backend/migrate/json-array-stream.ts');
const source = readFileSync(sourcePath, 'utf8').replace(/\r\n/g, '\n').replace(/\n$/, '').split('\n');
assert.equal(source.length, PINNED.length, sourcePath);
for (const [i, line] of source.entries()) {
  assert.equal(line, PINNED[i], `${sourcePath}:${i + 1}`);
}

// Remove the TypeScript annotations and exports from the asserted source.
const js = source.filter(line => !line.startsWith('export type ')).join('\n')
  .replaceAll('export ', '')
  .replace('(b: number): boolean', '(b)')
  .replace('input: AsyncIterable<Uint8Array>', 'input')
  .replace(': AsyncGenerator<JsonArrayItem>', '')
  .replace('parts: Buffer[]', 'parts')
  .replace('(): JsonArrayItem', '()')
  .replace('(): void', '()')
  .replace(' as unknown', '')
  .replace('chunk[i]!', 'chunk[i]');
const { jsonArrayElements, JSON_ELEMENT_LIMIT } = new Function(
  js + '\nreturn { jsonArrayElements, JSON_ELEMENT_LIMIT };'
)();

const INVALID = 'top-level JSON is not an array';
const TRUNCATED = 'JSON array ended before closing';
const BAD = { bad: true };
const LARGE = { tooLarge: true };
const INITIAL = [0, 1, 0, 0, 0, 0, 0, 0, 0, 0];

async function oracle(chunks, max) {
  async function* chunksOfInput() {
    for (const chunk of chunks) {
      // Exercise the Buffer and Uint8Array paths, with nonzero byte offsets.
      if (chunk.length % 2 === 0) yield chunk;
      else yield new Uint8Array(chunk.buffer, chunk.byteOffset, chunk.byteLength);
    }
  }
  const items = [];
  let error = null;
  try {
    for await (const item of jsonArrayElements(chunksOfInput(), max)) items.push(item);
  } catch (e) {
    error = e.message;
  }
  return { items, error };
}

function reconstruct(chunks, max, [limit, eof, initial, steps]) {
  assert.equal(limit, JSON_ELEMENT_LIMIT);
  assert.deepEqual(initial, INITIAL);
  assert.equal(steps.length, chunks.length);
  let previous = initial;
  let parts = [];
  const items = [];
  let error = null;
  for (const [i, [state, events]] of steps.entries()) {
    const chunk = chunks[i];
    assert.equal(state.length, INITIAL.length);
    const [phase, , , started, , depth, , , overflow, size] = state;
    assert([0, 1, 2].includes(phase));
    for (const j of [1, 2, 3, 4, 6, 7, 8]) assert([0, 1].includes(state[j]));
    assert(Number.isInteger(depth) && depth >= 0);
    assert(Number.isInteger(size) && size >= 0 && size <= max);
    if (previous[0] !== 0) {
      assert.deepEqual(state, previous, 'terminal state changed');
      assert.equal(events.length, 0, 'event after terminal state');
    }
    assert.equal(events.length % 3, 0);
    let terminal = previous[0];
    for (let j = 0; j < events.length; j += 3) {
      const [kind, start, end] = events.slice(j, j + 3);
      assert.equal(terminal, 0, 'event after done or error');
      assert(Number.isInteger(start) && Number.isInteger(end));
      assert(0 <= start && start <= end && end <= chunk.length);
      if ([2, 4, 5].includes(kind)) {
        assert.equal(start, end);
        assert(start < chunk.length);
      }
      switch (kind) {
        case 1: {
          assert([44, 93].includes(chunk[end]), 'element delimiter');
          parts.push(chunk.subarray(start, end));
          const text = Buffer.concat(parts).toString('utf8');
          try { items.push({ value: JSON.parse(text) }); }
          catch (e) {
            if (!(e instanceof SyntaxError)) throw e;
            items.push(BAD);
          }
          parts = [];
          break;
        }
        case 2:
          assert([44, 93].includes(chunk[start]), 'empty element delimiter');
          items.push(BAD);
          break;
        case 3:
          assert([44, 93].includes(chunk[end]), 'oversized element delimiter');
          items.push(LARGE);
          parts = [];
          break;
        case 4:
          assert.equal(chunk[start], 93);
          terminal = 1;
          break;
        case 5:
          terminal = 2;
          error = INVALID;
          break;
        case 6:
          assert.equal(end, chunk.length);
          assert.equal(j + 3, events.length);
          assert(started && !overflow);
          parts.push(Buffer.from(chunk.subarray(start, end)));
          break;
        default:
          assert.fail(`unknown event kind ${kind}`);
      }
    }
    assert.equal(phase, terminal);
    if (overflow) parts = [];
    previous = state;
  }
  assert.equal(eof, [1, 0, 2][previous[0]]);
  if (eof === 1) error = TRUNCATED;
  return { items, error };
}

const fixtures = JSON.parse(readFileSync(fixturePath, 'utf8'));
const lanes = outputPaths.map(path => readFileSync(path, 'utf8').trimEnd().split('\n').map(JSON.parse));
for (const lane of lanes) assert.equal(lane.length, fixtures.length);
const reports = lanes.map(() => ({ differences: 0, examples: [] }));
for (const [i, fixture] of fixtures.entries()) {
  const chunks = fixture.chunks.map(hex => Buffer.from(hex, 'hex'));
  const want = await oracle(chunks, fixture.max);
  for (const [j, lane] of lanes.entries()) {
    try {
      assert.deepEqual(reconstruct(chunks, fixture.max, lane[i]), want);
      if (j > 0) assert.deepEqual(lane[i], lanes[0][i], 'hand/Pruv event or state trace');
    } catch (e) {
      if (!(e instanceof assert.AssertionError)) throw e;
      reports[j].differences++;
      if (reports[j].examples.length < 3) {
        reports[j].examples.push(`${fixture.label}: ${e.message.slice(0, 450)}`);
      }
    }
  }
}
console.log(JSON.stringify(reports));
