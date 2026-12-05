import assert from 'node:assert/strict';
import { closeSync, openSync, readFileSync, writeSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

// Exact source excerpts from Lair 0441a2dc.
const cuts = {
    constants: [
        "export const SOURCES_PAGE = 50;",
        "export const CONVERSATIONS_PAGE = 100;",
        "export const READ_BYTE_BUDGET = 256 * 1024;",
    ].join("\n"),
    converters: [
        "const num = (v: unknown): number => (typeof v === 'bigint' ? Number(v) : typeof v === 'number' ? v : 0);",
        "const str = (v: unknown): string => (typeof v === 'string' ? v : '');",
    ].join("\n"),
    counts: [
        "const ZERO_COUNTS: ArchiveCounts = { added: 0, updated: 0, same: 0, older: 0, skipped: 0, unreadable: 0, replacedChars: 0 };",
        "",
        "export function parseCounts(json: unknown): ArchiveCounts {",
        "  try {",
        "    const raw = JSON.parse(str(json)) as Partial<Record<keyof ArchiveCounts, unknown>>;",
        "    const out = { ...ZERO_COUNTS };",
        "    for (const key of Object.keys(out) as (keyof ArchiveCounts)[]) if (typeof raw[key] === 'number') out[key] = raw[key] as number;",
        "    return out;",
        "  } catch { return { ...ZERO_COUNTS }; }",
        "}",
    ].join("\n"),
    sourcesTail: [
        "  const nextOffset = offset + sources.length;",
        "  return { sources, total, offset, nextOffset, more: nextOffset < total };",
    ].join("\n"),
    conversationsTail: [
        "  const nextOffset = offset + conversations.length;",
        "  return { conversations, total, offset, nextOffset, more: nextOffset < total };",
    ].join("\n"),
    sourceState: "    state: r.state === 'done' ? 'done' : 'importing', conversations: num(r.convs), counts: parseCounts(r.counts_json),",
    sourceEnd: "    ...(r.ended_at === null ? {} : { endedAt: num(r.ended_at) }),",
    sourceError: "    ...(r.error_code ? { errorCode: str(r.error_code) as ArchiveErrorCode } : {}),",
    origin: [
        "  let origin: string[] = [];",
        "  try {",
        "    const parsed: unknown = JSON.parse(str(r.origin_json));",
        "    if (Array.isArray(parsed)) origin = parsed.filter((p): p is string => typeof p === 'string');",
        "  } catch { /* 깨진 줄은 빈 목록 */ }",
        "  return { state: r.state === 'done' ? 'done' : 'importing', origin };",
    ].join("\n"),
    row: [
        "function conversationRow(r: Row): ArchiveConversationRow {",
        "  return {",
        "    id: num(r.id), app: str(r.app), title: str(r.title),",
        "    ...(r.created_at === null ? {} : { createdAt: num(r.created_at) }),",
        "    ...(r.updated_at === null ? {} : { updatedAt: num(r.updated_at) }),",
        "    messageCount: num(r.message_count), byteSize: num(r.byte_size),",
        "  };",
        "}",
    ].join("\n"),
    model: "    ...conversationRow(head), externalId: str(head.external_id), ...(head.model ? { model: str(head.model) } : {}),",
    read: [
        "  const decoder = new TextDecoder('utf-8', { ignoreBOM: true });",
        "  const messages: ArchiveMessage[] = [];",
        "  let seq = offset;",
        "  let pos = Math.max(0, from);",
        "  let used = 0;",
        "  let more = false;",
        "  let nextOffset = offset;",
        "  let nextFrom = pos;",
        "  for (;;) {",
        "    const remaining = READ_BYTE_BUDGET - used;",
        "    const r = next.get(Math.max(remaining, 0), conversationId, seq) as Row | undefined;",
        "    if (!r) break;",
        "    if (remaining <= 0) { more = true; nextOffset = num(r.seq); nextFrom = 0; break; }",
        "    const rest = Math.max(0, num(r.len) - pos);",
        "    let text = '';",
        "    let taken = 0;",
        "    let cut = false;",
        "    if (pos === 0 && r.whole !== null && r.whole !== undefined) {",
        "      text = str(r.whole);",
        "      taken = rest;",
        "    } else if (rest > 0) {",
        "      const bytes = (blob.get(pos + 1, rest <= remaining ? rest : remaining + 1, conversationId, num(r.seq)) as { piece: Uint8Array | null }).piece ?? new Uint8Array(0);",
        "      let end = Math.min(rest <= remaining ? rest : remaining, bytes.length);",
        "      if (rest > remaining) {",
        "        // 마지막 줄바꿈 바로 뒤에서, 줄바꿈이 없으면 UTF-8 글자 경계까지 물러나 자른다",
        "        const nl = end > 0 ? bytes.lastIndexOf(0x0a, end - 1) : -1;",
        "        if (nl >= 0) end = nl + 1;",
        "        else {",
        "          const limit = end;",
        "          while (end > 0 && end < bytes.length && (bytes[end]! & 0xc0) === 0x80) end--;",
        "          if (end === 0) {",
        "            if (used > 0) { more = true; nextOffset = num(r.seq); nextFrom = pos; break; } // 이 조각은 다음 쪽에서",
        "            end = limit; // 글자 경계가 없는 깨진 바이트는 그대로 자른다",
        "          }",
        "        }",
        "        cut = true;",
        "      }",
        "      text = decoder.decode(bytes.subarray(0, end));",
        "      taken = end;",
        "    }",
        "    messages.push({ seq: num(r.seq), role: str(r.role), ...(r.created_at === null ? {} : { createdAt: num(r.created_at) }), text, from: pos, cut });",
        "    used += taken;",
        "    if (cut) { more = true; nextOffset = num(r.seq); nextFrom = pos + taken; break; }",
        "    seq = num(r.seq) + 1;",
        "    pos = 0;",
        "    nextOffset = seq;",
        "    nextFrom = 0;",
        "  }",
        "  return { conversation, messages, offset, nextOffset, nextFrom, more };",
    ].join("\n"),
};
const [sourcePath, work, seed] = process.argv.slice(2);
const source = readFileSync(sourcePath, 'utf8').replaceAll('\r\n', '\n');
const lines = source.split('\n');
const excerpts = Object.values(cuts).flatMap((part, i) => i === 0 ? part.split('\n') : [part]);
for (const excerpt of excerpts) {
    const first = excerpt.split('\n')[0];
    const hits = lines.filter((line, i) => line === first &&
        lines.slice(i, i + excerpt.split('\n').length).join('\n') === excerpt);
    assert.equal(hits.length, 1, first);
}

const read = cuts.read.replace('    used += taken;', '    messages[messages.length - 1].taken = taken;\n    used += taken;');
const piece = cuts.read.slice(cuts.read.indexOf("      const bytes ="),
    cuts.read.indexOf("\n    }\n    messages.push"));
assert.equal(cuts.read.split(piece).length, 2);
const moduleSource = `
${cuts.constants}
${cuts.converters}
${cuts.counts}
${cuts.row}
export function sourcesTail(offset, got, total) {
  const sources = { length: got };
${cuts.sourcesTail}
}
export function conversationsTail(offset, got, total) {
  const conversations = { length: got };
${cuts.conversationsTail}
}
export function source(r) {
  return {
${cuts.sourceEnd}
${cuts.sourceState}
${cuts.sourceError}
  };
}
export function sourceOrigin(r) {
${cuts.origin}
}
export function conversation(head) {
  return {
${cuts.model}
  };
}
export function queryRead(next, blob, offset, from) {
  const conversationId = 1;
  const conversation = {};
${read}
}
export function cutPiece(bytes, rest, remaining, used) {
  const blob = {get: () => ({piece: bytes})};
  const decoder = new TextDecoder('utf-8', {ignoreBOM: true});
  const pos = 0, conversationId = 1, r = {seq: 0};
  let more = false, nextOffset = 0, nextFrom = 0;
  let text = '', taken = 0, cut = false;
  do {
${piece}
  } while (false);
  return [taken, +cut, +more];
}
`;
const oraclePath = join(work, 'oracle.mjs');
const dest = openSync(oraclePath, 'w');
writeSync(dest, stripTypeScriptTypes(moduleSource));
closeSync(dest);
const oracle = await import(pathToFileURL(oraclePath));
const budget = oracle.READ_BYTE_BUDGET;
const decoder = new TextDecoder('utf-8', {ignoreBOM: true});
const input = openSync(join(work, 'cases.txt'), 'w');
const output = openSync(join(work, 'expected.txt'), 'w');
let cases = 0;
function emit(args, values, texts = undefined) {
    writeSync(input, args.join(' ') + '\n');
    writeSync(output, values.join(',') + (texts ? ':' + texts.join(',') : '') + '\n');
    cases++;
}
function recipe(parts) {
    return parts.length ? parts.map(([hex, count = 1]) => hex + '*' + count).join(',') : '_';
}
function bytes(parts) {
    return Buffer.concat(parts.map(([hex, count = 1]) => Buffer.from(hex.repeat(count), 'hex')));
}
function wireText(text) {
    return Buffer.from(text).toString('hex') || '_';
}
function plan(rows, offset, from) {
    const data = rows.map(([seq, parts]) => ({seq, bytes: bytes(parts)}));
    const next = {get: (remaining, _id, seq) => {
        const row = data.find(row => row.seq >= seq);
        if (!row) return undefined;
        const len = row.bytes.length;
        return {seq: row.seq, len, role: '', created_at: null, whole: len <= remaining ? decoder.decode(row.bytes) : null};
    }};
    const blob = {get: (start, count, _id, seq) => ({
        piece: data.find(row => row.seq === seq).bytes.subarray(start - 1, start - 1 + count),
    })};
    const result = oracle.queryRead(next, blob, offset, from);
    emit(['R', offset, from, ...rows.flatMap(([seq, parts]) => [seq, recipe(parts)])],
        [...result.messages.flatMap(m => [m.seq, m.from, m.taken, +m.cut]),
            result.nextOffset, result.nextFrom, +result.more],
        result.messages.map(m => wireText(m.text)));
}
function cutCase(parts, rest, remaining, used) {
    const full = bytes(parts);
    const piece = full.subarray(0, Math.min(rest, remaining + 1));
    const prefix = piece.length === full.length ? parts : [[piece.toString("hex")]];
    emit(['C', rest, remaining, used, recipe(prefix)], oracle.cutPiece(piece, rest, remaining, used));
}
function page(offset, got, total) {
    const result = oracle.conversationsTail(offset, got, total);
    if (got <= oracle.SOURCES_PAGE) {
        const sources = oracle.sourcesTail(offset, got, total);
        assert.deepEqual([sources.nextOffset, sources.more], [result.nextOffset, result.more]);
    }
    emit(['P', offset, got, total], [result.nextOffset, +result.more]);
}
function counts(json) {
    const wanted = oracle.parseCounts(json);
    let raw;
    try { raw = JSON.parse(json); } catch {}
    const fields = Object.keys(wanted).map(key => raw?.[key]);
    emit(['N', ...fields.map(v => +(typeof v === 'number')), ...fields.map(v => typeof v === 'number' ? v : 0)],
        Object.values(wanted));
}
function origin(json) {
    let parsed;
    try { parsed = JSON.parse(json); } catch {}
    const flags = Array.isArray(parsed) ? parsed.map(v => +(typeof v === 'string')) : [];
    // Distinguish repeated strings by tagging each string with its original index.
    const tagged = Array.isArray(parsed) ? JSON.stringify(parsed.map((v, i) => typeof v === 'string' ? String(i) : v)) : json;
    const kept = oracle.sourceOrigin({state: '', origin_json: tagged}).origin.map(Number);
    emit(['O', ...flags], kept);
}
function flags(state, created, updated, ended, error, model) {
    const row = {created_at: created, updated_at: updated, model};
    const source = oracle.source({state, ended_at: ended, error_code: error});
    const wanted = oracle.conversation(row);
    const originState = oracle.sourceOrigin({state, origin_json: "[]"}).state;
    assert.equal(source.state, originState);
    emit(['F', wireText(state), +(created !== null), +(updated !== null), +(ended !== null),
        wireText(error ?? ''), wireText(model ?? '')], [
        +(originState === 'done'),
        +Object.hasOwn(wanted, 'createdAt') + 2 * +Object.hasOwn(wanted, 'updatedAt'),
        +Object.hasOwn(source, 'endedAt') + 2 * +Object.hasOwn(source, 'errorCode'),
        +Object.hasOwn(wanted, 'model'),
    ]);
}

emit(['K'], [oracle.SOURCES_PAGE, oracle.CONVERSATIONS_PAGE, budget]);
for (const offset of [-(2 ** 53), -100, -1, 0, 50, 2 ** 53 - 101, 2 ** 53 - 100]) {
    for (const got of [0, 1, 2, 3, 50, 100]) {
        for (const delta of [-1, 0, 1, 2]) page(offset, got, offset + got + delta);
    }
}
for (const json of ['{', 'null', '[]', 'false', '{"added":2,"same":"4","replacedChars":-7}']) counts(json);
for (const json of ['{', 'null', '{}', '[]', '["","",null,2,[],"가"]']) origin(json);
for (const state of ['', 'done', 'Done', 'done\0']) {
    for (let mask = 0; mask < 32; mask++) {
        flags(state, mask & 1 ? 0 : null, mask & 2 ? 0 : null, mask & 4 ? 0 : null,
            mask & 8 ? ' ' : '', mask & 16 ? '가' : null);
    }
}
const fill = n => ['61', n];
const cont = n => ['80', n];
const newline = ['0a'];
const emoji = ['f09f9880'];
const mixed = [['efbbbf'], ['e282'], ['00'], emoji, ['edafa0']];
plan([], -5, -8);
plan([], 40, 7);
plan([[0, []], [3, mixed], [8, []]], -1, -15);
plan([[0, []], [3, mixed], [8, []]], 1, 9999);
plan([[0, []], [3, mixed], [8, []]], 1, 1);
plan([[0, []], [3, mixed], [8, []]], 9, 8);
for (const from of [0, 1, 2, budget, budget + 9]) plan([[1, mixed], [4, [emoji]]], 1, from);
for (const parts of [
    [fill(budget - 1)], [fill(budget)], [fill(budget + 1)],
    [fill(budget - 1), newline, fill(1)], [fill(budget), newline],
    [fill(budget - 4), newline, fill(1), newline, fill(3)],
    [fill(budget - 2), emoji], [fill(budget - 3), emoji],
    [cont(budget + 1)], [fill(budget - 1), ['c2'], cont(2)],
]) {
    plan([[3, parts], [5, []]], 2, 0);
    cutCase(parts, Math.max(1, bytes(parts).length), budget, 0);
}
plan([[2, [fill(budget - 3)]], [4, [cont(7)]], [8, []]], 0, 0);
plan([[2, [fill(budget - 3)]], [4, [emoji]], [8, []]], 0, 0);
plan([[2, [fill(budget)]], [4, [emoji]]], 0, 0);
plan([[2, [fill(budget + 30)]], [4, [emoji]]], 0, 23);
plan([[2, [fill(budget + 30)]], [4, [emoji]]], 0, budget + 23);
plan([[-(2 ** 53), []], [2 ** 53 - 1, mixed]], -(2 ** 53), 0);
plan([[2, [fill(budget)]], [4, [fill(budget)]], [6, []]], 4, 0);
flags("done", null, null, null, null, " ");
for (const used of [0, 1, budget - 3]) {
    cutCase([], 7, 3, used);
    cutCase([cont(4)], 7, 3, used);
    cutCase([fill(2)], 3, 3, used);
    cutCase([fill(2)], 7, 3, used);
}

let state = Number(seed) >>> 0;
function rand(limit) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor(state / 2 ** 32 * limit);
}
const atoms = ['61', '0a', '80', 'c2', 'e282', 'f09f9880', '00', 'ff', 'efbbbf'];
function randomParts(max) {
    return Array.from({length: rand(max + 1)}, () => [atoms[rand(atoms.length)], 1 + rand(8)]);
}
const keys = ['added', 'updated', 'same', 'older', 'skipped', 'unreadable', 'replacedChars'];
for (let i = 0; i < 3500; i++) {
    switch (i % 5) {
    case 0: {
        let seq = -8;
        const rows = Array.from({length: rand(12)}, () => [seq += 1 + rand(7), randomParts(8)]);
        plan(rows, rand(42) - 12, rand(58) - 9);
        break;
    }
    case 1: {
        const parts = randomParts(15);
        const rest = 1 + rand(100);
        const remaining = 1 + rand(100);
        const prefix = bytes(parts).subarray(0, Math.min(rest, remaining + 1));
        cutCase(prefix.length ? [[prefix.toString('hex')]] : [], rest, remaining, rand(2));
        break;
    }
    case 2:
        page(rand(401) - 200, rand(101), rand(401) - 200);
        break;
    case 3:
        counts(JSON.stringify(Object.fromEntries(keys.map(k => [k, rand(2) ? rand(201) - 100 : '0']))));
        break;
    case 4:
        origin(JSON.stringify(Array.from({length: rand(20)}, () => rand(2) ? '' : null)));
        break;
    }
}
closeSync(input);
closeSync(output);
console.log(`${cases} cases, ${excerpts.length} source excerpts asserted exactly once`);
