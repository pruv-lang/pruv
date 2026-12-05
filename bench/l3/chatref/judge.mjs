import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const [copy, seedArg, countArg] = process.argv.slice(2);
const requireCopy = createRequire(resolve(copy, 'package.json'));
const ts = requireCopy('typescript');
const marked = requireCopy('marked');
assert.equal(ts.version, '5.7.3');
assert.equal(requireCopy('marked/package.json').version, '15.0.6');
const pins = JSON.parse(readFileSync(new URL('./source-lines.json', import.meta.url), 'utf8'));

function pinned(path) {
  const source = readFileSync(resolve(copy, path), 'utf8');
  const lines = source.split('\n');
  assert.equal(lines.length, pins[path].length, path);
  lines.forEach((line, i) => {
    assert.equal(createHash('sha256').update(line).digest('hex'), pins[path][i], path + ':' + (i + 1));
  });
  return source;
}

function load(source, imports) {
  const code = ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const exports = {};
  new Function('require', 'exports', code)(name => {
    assert.ok(Object.hasOwn(imports, name), name);
    return imports[name];
  }, exports);
  return exports;
}

const mcp = load(pinned('src/shared/mcp-mention.ts'), {});
const source = pinned('src/shared/chat-ref.ts');
const imports = { marked, './mcp-mention': mcp };
const oracle = load(source, imports);
const point = '  const pieces: ChatRefPiece[] = [];';
assert.equal(source.split(point).length, 2);
// Observe the real lexer result at the point where the pinned source starts making pieces.
const traced = load(source.replace(point, '  trace(found, real);\n' + point) + '\nexport { REF_ANY, unescapeTitle };', imports);
let observed;
globalThis.trace = (found, real) => { observed = { found, real }; };

const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const ints = values => values.join(',') || '-';
const id = '01234567-89ab-cdef-0123-456789abcdef';
const ref = title => '@[' + title + '](chat:' + id + ')';
const mention = (name, key) => '@[' + name + '](mcp:' + key + ')';
const cases = [];
function emit(op, args, expected) {
  cases.push({ input: [op, ...args].join(' '), expected: String(expected) });
}

function check(text, title = text, key = id) {
  const input = hex(text);
  const byteOffsets = new Map([[0, 0]]);
  let totalBytes = 0;
  let totalUnits = 0;
  for (const char of text) {
    totalBytes += Buffer.byteLength(char);
    totalUnits += char.length;
    byteOffsets.set(totalUnits, totalBytes);
  }
  const utf8 = offset => {
    assert.ok(byteOffsets.has(offset), 'UTF-16 offset splits a scalar: ' + offset);
    return byteOffsets.get(offset);
  };
  const matches = [...text.matchAll(traced.REF_ANY)].filter(match => {
    let start = match.index;
    while (start > 0 && text[start - 1] === '\\') start--;
    return (match.index - start) % 2 === 0;
  });
  observed = undefined;
  const original = oracle.splitChatRefs(text);
  assert.deepEqual(traced.splitChatRefs(text), original);
  assert.equal(observed?.found.length ?? 0, matches.length);
  const cands = [];
  const flags = [];
  const pieces = [];
  const reconstructed = [];
  let cursor = 0;
  for (const [i, match] of matches.entries()) {
    const start = match.index;
    const end = start + match[0].length;
    const candidate = observed.found[i];
    assert.equal(candidate.at, start);
    assert.equal(candidate.raw, match[0]);
    cands.push(utf8(start), utf8(end - 44), utf8(end));
    const accepted = observed.real.has(i);
    flags.push(Number(accepted));
    if (accepted) {
      if (start > cursor) {
        pieces.push(0, utf8(cursor), utf8(start));
        reconstructed.push({ text: text.slice(cursor, start) });
      }
      pieces.push(1, utf8(start), utf8(end));
      reconstructed.push({ title: traced.unescapeTitle(match[1]), id: match[2] });
      cursor = end;
    }
  }
  if (cursor < text.length) {
    pieces.push(0, utf8(cursor), utf8(text.length));
    reconstructed.push({ text: text.slice(cursor) });
  }
  assert.deepEqual(reconstructed, original);
  emit('ref_candidates', [input], ints(cands));
  emit('split_pieces', [input, ints(cands), ints(flags)], ints(pieces));
  emit('chat_ref_plain', [input, ints(flags)], hex(oracle.chatRefPlain(text)));
  emit('chat_ref_text', [hex(title), hex(key)], hex(oracle.chatRefText(title, key)));
  emit('unescape_title', [hex(title)], hex(traced.unescapeTitle(title)));
  emit('has_open', [input], Number(text.includes('@[')));

  const offsets = new Set([0, Buffer.byteLength(text), Buffer.byteLength(text) + 1]);
  // Byte walks can start within a multibyte character. Only ASCII positions can match.
  const positions = new Map();
  let utf16 = 0;
  let byte = 0;
  for (const char of text) {
    for (let offset = 0; offset < Buffer.byteLength(char); offset++) {
      positions.set(byte + offset, { at: utf16, boundary: offset === 0 });
    }
    if ((char === '@' && offsets.size < 24) || char.length === 2) offsets.add(byte);
    if (char.length === 2) offsets.add(byte + 1);
    byte += Buffer.byteLength(char);
    utf16 += char.length;
  }
  const extension = oracle.chatRefExtension;
  for (const offset of offsets) {
    const position = positions.get(offset);
    const suffix = position ? text.slice(position.at + (position.boundary ? 0 : String.fromCodePoint(text.codePointAt(position.at)).length)) : '';
    const token = position?.boundary ? extension.tokenizer(suffix) : undefined;
    const relative = extension.start(suffix);
    const start = relative === undefined ? -1 : utf8(text.length - suffix.length + relative);
    emit('ref_at', [input, offset], token ? offset + Buffer.byteLength(token.raw) : -1);
    emit('ref_open', [input, offset], start);
  }
}

const ticks = String.fromCharCode(96);
// Specification checks for the boundary between the byte matcher and the host.
const loneSurrogate = String.fromCharCode(0xd800);
assert.equal(oracle.chatRefText(loneSurrogate, id), ref(loneSurrogate));
assert.notEqual(Buffer.from(loneSurrogate, 'utf8').toString('utf8'), loneSurrogate);
for (const wrap of [text => ticks + text + ticks, text => '    ' + text,
  text => ticks.repeat(3) + '\n' + text + '\n' + ticks.repeat(3)]) {
  const reference = ref('한😀');
  assert.equal(oracle.chatRefExtension.tokenizer(reference).raw, reference);
  assert.deepEqual(oracle.splitChatRefs(wrap(reference)), [{ text: wrap(reference) }]);
}
const r = ref('한😀\\[제목\\]\\\\');
const backslashes = '\\';
const ws = '\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff';
for (const text of [
  '', '@', '@[', '@[]', ref(''), ref('x'), r, '😀한' + r + '뒤',
  r + r, 'x ' + r + ' y ' + r + ' z', backslashes + r, backslashes.repeat(2) + r,
  backslashes.repeat(3) + r + r, ref('bad\nname'), ref('a\rb'), ref('bad\\q'),
  ref('bad[name'), ref('bad]name'), ref('a').slice(0, -1), ref('').replace('abcdef', 'ABCDEF'),
  ref('').replace('89ab-', '89ab:'), '@[bad ' + r, r.replace('chat:', 'CHAT:'),
  ticks + r + ticks, ticks.repeat(2) + ticks + r + ticks.repeat(2),
  ticks.repeat(3) + '\n' + r + '\n' + ticks.repeat(3) + '\n\n' + r,
  '~~~\n' + r + '\n~~~', '    ' + r, '\t' + r, '> - **' + r + '**',
  '| heading |\n| --- |\n| ' + r + ' |', '\ue000\ue000' + r, ref('a').repeat(6401),
  backslashes + mention('서버\\[😀\\]', 'Abc-1234'), mention('', '01234567'),
  mention('name', 'a'.repeat(7)), mention('name', 'a'.repeat(64)), mention('name', 'a'.repeat(65)),
  mention('name', 'a_bcdefg'), ticks + mention('name', 'Abc-1234') + ticks,
  ref('\\[server\\](mcp:Abc-1234)'), ws + r, '\0' + ref('\0'),
]) {
  // Keep per-offset probes on compact inputs while covering marker radix rollover.
  check(text);
}
for (const char of ws) {
  check('', '한' + char + '\r\n' + char + '😀\\[]');
  check('', '한' + char + '😀');
}
check('', 'a\u0085 \n \u180eb', 'arbitrary id');

let state = Number(seedArg) >>> 0;
function choose(items) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return items[Math.floor(state / 2**32 * items.length)];
}
const fragments = ['', 'a', '한', '😀', '𝄞', '[', ']', '\\', '\\[', '\\]', '\\\\', '\r', '\r\n', '\n', '\u3000', '\u00a0'];
for (let i = 0; i < Number(countArg); i++) {
  const title = Array.from({ length: choose([0, 1, 2, 8, 20]) }, () => choose(fragments)).join('');
  const body = choose([ref(title), oracle.chatRefText(title, id), mention(title, 'Abc-1234'), title, r + title + r]);
  const wrapped = choose([body, ticks + body + ticks, '    ' + body, '\\' + body, '\\\\' + body,
    ticks.repeat(3) + '\n' + body + '\n' + ticks.repeat(3), '> ' + body, '😀한 ' + body]);
  check(wrapped, title, choose([id, '', 'custom', '😀)']));
}

process.stdout.write(JSON.stringify(cases));
