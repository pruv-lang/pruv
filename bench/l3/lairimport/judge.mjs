// LMAP-HM oracle. Only these pinned source bytes are evaluated.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join, posix } from 'node:path';

const [dir, casesPath, ...args] = process.argv.slice(2);
const read = (path, digest) => {
  const bytes = readFileSync(join(dir, path));
  assert.equal(createHash('sha256').update(bytes).digest('hex'), digest, path);
  return bytes.toString('utf8').split('\n');
};
const source = read('src/backend/lair-import.ts', '9062632cbab2a99fe1f119589d2f775dfc1b7b6aba356e18a147703bfd2e0f93');
const blocks = read('src/logic/reply-blocks.ts', 'd28ac19ade26d5a4f2cb2454c150d2ef265fa305f040c8d1824a25524ae5dc77');
const shared = read('src/shared/reply-blocks.ts', 'f5c4a973e301a50d12503c1570f0fbfb150c1b49bc54c35e96a7b9d94cd40b01');
const memory = read('src/shared/common-memory.ts', '873d49f9070b7b0327fc10b359d2cfe6940eb00491e3c5c06378ac5c10f0bffc');
const limits = read('src/shared/input-limits.ts', '30c30c8e3a7a1fc78aa0dd4d58b737905eca39b6c9411375460acf67d24154e4');
const lines = (s, lo, hi) => s.slice(lo - 1, hi).join('\n');
const blocksText = [
  lines(shared, 5, 6), lines(shared, 9, 9), lines(shared, 12, 15),
  lines(memory, 72, 72), lines(memory, 75, 77), lines(blocks, 7, blocks.length),
].join('\n');
assert.equal(limits[2], 'export const PATH_MAX = 8192;');

// Tap the original branches and intermediate indexes. Each edited line is pinned above.
const edits = new Map([
  [88, s => s.replace('item => typeof item', '(item, i) => typeof item').replace("=== 'string')", "=== 'string' && observe('name', i + 1))")],
  [90, s => s + " observe('attachment', 1);"],
  [95, s => s.replace('return', "return observe('attachment', 2) &&")],
  [97, s => s.replace('return only ?', "return only && observe('attachment', name !== undefined ? 3 : 4) ?")],
  [106, s => s.replace('return direct', "return observe('path', 1) && direct")],
  [108, s => s.replace('? new URLSearchParams', "? (observe('path', 2), new URLSearchParams").replace("?? undefined : undefined;", "?? undefined) : undefined;")],
  [164, s => s.replace('const item of messages', 'const [index, item] of messages.entries()')],
  [169, s => s.replace('lastConversation = at;', "{ lastConversation = at; observe('last', index); }")],
  [193, s => s + "\n  observe('append', append);"],
  [200, s => s + " observe('usageKind', 1);"],
  [210, s => s.replace('return {', "return observe('usageKind', 2) && {")],
  [211, s => s.replace('return claudeUsage(inner);', "const claude = claudeUsage(inner); if (claude) observe('usageKind', 3); return claude;")],
  [212, s => s + "\n  observe('usage', usageOf);"],
  [219, s => s.replace('counts.hiddenInputs++', "walk(index, 1, -1); counts.hiddenInputs++")],
  [232, s => s + "\n      walk(index, steer ? 3 : 2, turns.length - 1);"],
  [238, s => "    const opening = !current;\n" + s + "\n    walk(index, opening ? 5 : 4, turns.length - 1);"],
  [248, s => s.replace('own.length ? own : parsed.suggestions', "own.length ? (observe('suggestionSource', 1) && own) : parsed.suggestions")],
  [249, s => s.replace('(suggestion):', '(suggestion, i):').replace('<= 200)', "<= 200 && accepted(i))")],
  [292, s => s + "\n    observe('owner', key);"],
  [294, s => s + "\n      observe('attached', index);"],
  [295, s => s.replace('if (ref.steer) owner.copied.push(`- ${ref.name}`);', "if (ref.steer) { owner.copied.push(`- ${ref.name}`); observe('copied', index); }")],
  [296, s => s.replace('else owner.notes.push(', "else { observe('noted', index); owner.notes.push(noteTap(")
    .replace(/\);$/, ')); }')],
]);
// Use the original strings for title selection, with the trace recording only the chosen source.
edits.set(274, s => s.replace('firstLine(options.title, 80)', "pick(firstLine(options.title, 80), 1)")
  .replace('firstLine(text(source.title), 80)', "pick(firstLine(text(source.title), 80), 2)"));
const importText = source.slice(10).map((line, i) => edits.get(i + 11)?.(line) ?? line).join('\n');
const ascii = String.raw`[\t\n\v\f\r ]`;
const trim = String.raw`.replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')`;
const trimEnd = String.raw`.replace(/[\t\n\v\f\r ]+$/, '')`;
function replace(s, before, after, count) {
  const matches = typeof before === 'string' ? s.split(before).length - 1 : [...s.matchAll(before)].length;
  assert.equal(matches, count, String(before));
  return typeof before === 'string' ? s.replaceAll(before, () => after) : s.replace(before, () => after);
}
let specBlocks = replace(blocksText, String.raw`[^\\w\\s<` + String.fromCharCode(96) + ']', String.raw`[^\\w\\t\\n\\v\\f\\r <` + String.fromCharCode(96) + ']', 1);
specBlocks = replace(specBlocks, String.raw`\\s`, ascii.replaceAll('\\', '\\\\'), 9);
specBlocks = replace(specBlocks, /(?<!\\)\\s/g, ascii, 21);
specBlocks = replace(specBlocks, '.trim()', trim, 9);
specBlocks = replace(specBlocks, '.trimEnd()', trimEnd, 3);
specBlocks = replace(specBlocks, 'content.slice(0, 200)', String.raw`content.slice(0, /[\uD800-\uDBFF]/.test(content[199]) ? 199 : 200)`, 1);
const asciiImport = replace(importText, '.trim()', trim, 7);
const sliceImport = replace(asciiImport, '.slice(0, maximum)', String.raw`.slice(0, maximum).replace(/[\uD800-\uDBFF]$/, '')`, 1);
const specImport = replace(sliceImport, 'Number.isFinite(value)', 'Number.isInteger(value)', 1);

let trace;
const observe = (key, value) => {
  (trace[key] ??= []).push(value);
  return true;
};
const walk = (index, ...row) => { trace.walk[index] = row; };
const accepted = i => observe('suggestionIndex', i);
const pick = (s, code) => { if (s) observe('title', code); return s; };
const noteTap = s => { observe('noteLine', s); return s; };
let uuid = 0;
const randomUUID = () => `id-${uuid++}`;
const wire = key => key;
const wireLocal = (_, fallback) => fallback;
const load = (block, importer) => new Function(
  'observe', 'walk', 'accepted', 'pick', 'noteTap', 'randomUUID', 'isAbsolute', 'wire', 'wireLocal',
  stripTypeScriptTypes([block, limits[2], importer].join('\n').replace(/^export /gm, '')) +
  '\nreturn { firstLine, bodyOf, attachmentRef, resultPath, resultFilesOf, totalsOf, addUsage, convertLairSession, finishLairAttachments, attachmentHeader, missingHeader, steerCopied, STEER_LIMIT, PATH_MAX };'
)(observe, walk, accepted, pick, noteTap, randomUUID, posix.isAbsolute, wire, wireLocal);
const ts = load(blocksText, importText);
const variants = [
  ['KD-1', load(blocksText, asciiImport)],
  ['KD-2', load(blocksText, sliceImport)],
  ['KD-3', load(blocksText, specImport)],
];
const spec = load(specBlocks, specImport);
variants.push(['KD-4', spec]);
const options = { projectPath: '/', now: '2026-01-01T00:00:00.000Z', language: 'en' };
const convert = (m, messages, fields = {}, opts = {}) =>
  m.convertLairSession({ id: 'session', ...fields, messages }, { ...options, ...opts });
const fields = x => x == null ? [false, 0, 0, false, 0] :
  [true, x.inputTokens, x.outputTokens, x.cachedInputTokens != null, x.cachedInputTokens ?? 0];
const valid = x => Number.isSafeInteger(x) && x >= 0;
const num = x => valid(x) ? x : 0;
const object = x => x && typeof x === 'object' && !Array.isArray(x) ? x : undefined;
const totalPresence = x => [Boolean(object(x)), valid(x?.inputTokens), valid(x?.outputTokens)];
const totalFields = x => [num(x?.inputTokens), valid(x?.cachedInputTokens), num(x?.cachedInputTokens), num(x?.outputTokens)];
const text = x => typeof x === 'string';
const firstString = (...xs) => xs.find(text);
const hx = x => Buffer.from(x, 'utf8').toString('hex');
const get = (key, fallback = 0) => trace[key]?.at(-1) ?? fallback;
const assistant = fields => ({ role: 'assistant', ...fields });
const roles = ['invalid', 'user', 'assistant', 'other'];
const message = (role, fields) => role ? { role: roles[role], ...fields } : null;
const flags = (list, fn) => list.map(fn);
const pathCandidate = path => typeof path === 'string' && posix.isAbsolute(path) &&
  !path.includes('\0') && path.length <= ts.PATH_MAX;
const indexes = (list, values) => values.map(x => list.indexOf(x));

function fixture(m, [op, ...a]) {
  trace = { walk: [] };
  switch (op) {
    case 'first': return [[a[0] ?? '', a[1]], hx(m.firstLine(...a))];
    case 'body': {
      const [items] = a;
      return [[items.map(x => text(x) ? 0 : !x || typeof x !== 'object' || Array.isArray(x) ? 1 :
        text(x.text) ? 2 : text(x.type) ? 3 : 4),
      items.map(x => firstString(x, x?.text, x?.type) ?? '')], hx(m.bodyOf(items))];
    }
    case 'attachment': {
      const [o] = a;
      const name = firstString(o.name, o.filename, o.originalName, o.fileName);
      const path = firstString(o.path, o.filePath, o.url);
      const result = m.attachmentRef(o, 'en');
      return [[text(o.name), text(o.filename), text(o.originalName), text(o.fileName),
        text(name), Boolean(name), text(path), Boolean(path), o.url ?? ''],
      [get('name'), result && 'stored' in result ? 9 : 0, get('attachment')]];
    }
    case 'path': {
      const [o] = a;
      const direct = firstString(o.path, o.filePath);
      const path = m.resultPath(o);
      return [[text(direct), Boolean(direct), o.url ?? '', path ?? '', text(path) && posix.isAbsolute(path)],
        [get('path'), m.resultFilesOf([o]).length > 0]];
    }
    case 'usage': {
      const [o, previous] = a;
      convert(m, []);
      const usage = get('usage');
      if (previous) usage({ total: previous });
      trace.usageKind = [];
      const r = usage(o);
      const primary = o.total;
      const fallback = object(o.original)?.total;
      const inner = object(o.usage) ?? o;
      return [[...totalPresence(primary), ...totalFields(primary), ...totalPresence(fallback), ...totalFields(fallback),
        previous != null, ...totalFields(previous),
        valid(inner.inputTokens), valid(inner.outputTokens), num(inner.inputTokens), valid(inner.cachedInputTokens),
        num(inner.cachedInputTokens), num(inner.outputTokens),
        valid(inner.input_tokens), num(inner.input_tokens), valid(inner.output_tokens), num(inner.output_tokens),
        valid(inner.cache_creation_input_tokens), num(inner.cache_creation_input_tokens),
        valid(inner.cache_read_input_tokens), num(inner.cache_read_input_tokens)],
      [Boolean(m.totalsOf(primary)), Boolean(m.totalsOf(fallback)), get('usageKind'), ...fields(r)]];
    }
    case 'add': return [[a[0] != null, ...fields(a[0]).slice(1), ...fields(a[1]).slice(1)], fields(m.addUsage(...a)).slice(1)];
    case 'last': {
      const [rows] = a;
      convert(m, rows.map(([role, time]) => message(role, { timestamp: time == null ? 'invalid' : new Date(time).toISOString() })));
      return [[rows.map(r => r[0]), rows.map(r => r[1] != null), rows.map(r => r[1] ?? 0)], get('last', -1)];
    }
    case 'walk': {
      const [rows] = a;
      const refs = rows.flatMap(r => r[7]);
      let end = 0;
      const ends = rows.map(r => end += r[7].length);
      const messages = rows.map(([role, cancelled, cancelledStub, notify, id, parent, content, attachments]) =>
        message(role, { cancelled, cancelledStub, agent: notify ? 'deleg-notify' : undefined, id,
          progressParentQuestionId: parent, content, attachments }));
      const result = convert(m, messages);
      const walked = rows.map((_, i) => trace.walk[i] ?? [0, -1]);
      return [[rows.map(r => r[0]), rows.map(r => r[1]), rows.map(r => r[2]), rows.map(r => r[3]),
        rows.map(r => r[4] != null), rows.map(r => r[4] ?? ''), rows.map(r => r[5] != null), rows.map(r => r[5] ?? ''),
        rows.map(r => r[6]), refs, refs, ends],
      [result.session.turns.length, walked.map(r => r[0]), walked.map(r => r[1])]];
    }
    case 'fits': {
      const [current, parent, length] = a;
      const messages = [];
      for (let i = 0; i <= current; i++) messages.push(message(1, { id: String(i) }));
      messages.push(message(1, { content: 'x'.repeat(length), progressParentQuestionId: String(parent) }));
      return [a, convert(m, messages).steers === 1];
    }
    case 'suggestion-source': {
      const [body, own] = a;
      convert(m, [assistant({ content: body, suggestions: own })]);
      return [[own.length], get('suggestionSource')];
    }
    case 'suggestions': {
      const [body, own] = a;
      convert(m, [assistant({ content: body, suggestions: own })]);
      return [[body, own.length, flags(own, text), own.map(x => text(x) ? x : '')],
        [get('suggestionSource'), (trace.suggestionIndex ?? []).slice(0, 3)]];
    }
    case 'reply': {
      const [body, prior, stub, error, prev] = a;
      const statuses = ['completed', 'failed', 'interrupted'];
      const prefix = [];
      if (prior) prefix.push(assistant({ content: prior }));
      if (prev) prefix.push(assistant({ cancelledStub: true, stubReason: prev === 1 ? 'error' : undefined }));
      convert(m, []);
      const append = get('append');
      const turn = { reply: prior };
      append(turn, body);
      const one = convert(m, [assistant({ content: body })]).session.turns[0].reply;
      const actual = convert(m, [...prefix, assistant({ content: body, cancelledStub: stub, stubReason: error ? 'error' : undefined })]);
      return [[body, prior, stub, error, prev], [hx(one), hx(turn.reply), statuses.indexOf(actual.session.turns[0].status)]];
    }
    case 'files': {
      const [known, paths] = a;
      const result = convert(m, [assistant({ files: known }), assistant({ files: paths })]);
      const added = (result.session.turns[0].resultFiles ?? []).slice(known.length).map(x => x.path);
      const ok = flags(paths, pathCandidate);
      return [[known, paths, ok], added.map(path => paths.findIndex((p, i) => p === path && ok[i]))];
    }
    case 'models': {
      const [known, models] = a;
      const result = convert(m, [assistant({ modelSegments: known.map(model => ({ model })) }),
        assistant({ modelSegments: models.map(model => ({ model })) })]);
      return [[known, models], indexes(models, (result.session.turns[0].engineModels ?? []).slice(known.length))];
    }
    case 'title': {
      convert(m, [], { title: a[1] }, { title: a[0] });
      return [[a[0] ?? '', a[1] ?? ''], get('title')];
    }
    case 'finish': {
      const [base, chosen, rows] = a;
      const turn = { prompt: base };
      const steer = { text: base };
      const refs = rows.map(([onSteer, name, note]) => ({ name, note, turn, steer: onSteer ? steer : undefined }));
      const outcomes = rows.map(([, , , outcome], i) => outcome === true ? { id: i } : outcome ?? undefined);
      m.finishLairAttachments(refs, outcomes, chosen, 'en');
      const headers = [m.steerCopied('en'), chosen ? m.missingHeader('en') : m.attachmentHeader('en')];
      return [[base, ...headers, rows.map(r => r[0] ? 1 : -1), rows.map(r => r[1]), rows.map(r => r[2]),
        outcomes.map(x => x && typeof x === 'object' ? 1 : x ? 2 : 0), outcomes.map(x => text(x) ? x : '')],
      [rows.map((_, i) => trace.owner[i] === steer ? 1 : 0),
        ...['attached', 'copied', 'noted'].map(k => rows.map((_, i) => (trace[k] ?? []).includes(i))),
        hx(turn.prompt), hx(steer.text)]];
    }
    case "placement": {
      const [rows] = a;
      const turns = new Map();
      const steers = new Map();
      const owner = (map, index, value) => {
        if (!map.has(index)) map.set(index, { ...value, index });
        return map.get(index);
      };
      const refs = rows.map(([turn, steer]) => ({
        turn: owner(turns, turn, { prompt: '' }),
        steer: steer < 0 ? undefined : owner(steers, steer, { text: '' }),
        name: 'file', note: 'file',
      }));
      const outcomes = rows.map(([, , code]) => [undefined, { id: 'copy' }, 'missing'][code]);
      m.finishLairAttachments(refs, outcomes, true, 'en');
      return [rows[0].map((_, k) => rows.map(row => row[k])),
        [trace.owner.map(x => x.index), ...['attached', 'copied', 'noted'].map(k => rows.map((_, i) => (trace[k] ?? []).includes(i)))]];
    }
    case "note": {
      fixture(m, ["finish", "", true, [[false, "", a[0], a[1]]]]);
      return [[a[0], a[1] ?? ""], hx(get('noteLine'))];
    }
    case 'constants': {
      // The caps are taken from the immutable source lines that implement them.
      const cap = (line, re) => Number(source[line - 1].match(re)[1]);
      return [[], [m.STEER_LIMIT, m.PATH_MAX, cap(249, /slice\(0, (\d+)\)/), cap(271, /slice\(0, (\d+)\)/),
        cap(116, /slice\(0, (\d+)\)/), cap(144, /length <= (\d+)/)]];
    }
    default: throw new Error(op);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const word = x => typeof x === 'string' ? hx(x) || '-' : typeof x === 'boolean' ? Number(x) : x;
const encode = x => Array.isArray(x) ? [x.length, ...x.map(word)] : [word(x)];
if (args[0] === '--wire') {
  writeFileSync(args[1], cases.map(c => [c[0], ...fixture(spec, c)[0].flatMap(encode)].join(' ')).join('\n') + '\n');
} else {
  const expected = cases.map(c => [fixture(ts, c)[1], fixture(spec, c)[1]]);
  const reports = args.map(path => {
    const got = readFileSync(path, 'utf8').trimEnd().split('\n').map(x => JSON.parse(x));
    assert.equal(got.length, cases.length, path);
    const known = {};
    const byRule = {};
    const examples = [];
    let differences = 0;
    for (const [i, actual] of got.entries()) {
      const [original, want] = expected[i];
      const same = (x, y) => JSON.stringify(x) === JSON.stringify(y);
      const op = cases[i][0];
      if (!same(actual, want)) {
        differences++;
        if (examples.length < 8) examples.push({ index: i, op, original, want, actual });
      } else if (!same(want, original)) {
        known[op] = (known[op] ?? 0) + 1;
        let previous = original;
        for (const [rule, variant] of variants) {
          const next = fixture(variant, cases[i])[1];
          if (!same(previous, next)) byRule[rule] = (byRule[rule] ?? 0) + 1;
          previous = next;
        }
      }
    }
    return { differences, known, byRule, examples };
  });
  console.log(JSON.stringify(reports));
}
