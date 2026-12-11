import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [tabsFile, redactFile, noticesFile, limitsFile, ...lanes] = process.argv.slice(2);
const [tabs, redact, notices, limits] = [tabsFile, redactFile, noticesFile, limitsFile]
  .map(file => readFileSync(file, 'utf8'));
const [limitDecl] = /^export const READ_OUTPUT_BYTES = \d+;/m.exec(limits);
const [cutDecl] = /^const cut = [\s\S]*?;$/m.exec(tabs);
const [readDecl] = /^function readText\([\s\S]*?^\}/m.exec(tabs);
const [dispatch] = /\bcut\(readText\(call, read\)\)/.exec(tabs);
const cap = Number(/\d+/.exec(limitDecl)[0]);
assert.equal(cap, 8192);
const seed = 0x414b5601;

function js(source) {
  return stripTypeScriptTypes(source.replace(/^import .*;$/gm, '').replace(/^export /gm, ''));
}

const RT = new Function(js(notices) + '\nreturn BROWSER_RESULT_TEXT;')();
const { redactAgentText, redactAgentTitle, redactAgentUrl } = new Function(
  'redact', 'redactProviderKeys',
  js(redact) + '\nreturn { redactAgentText, redactAgentTitle, redactAgentUrl };',
)(
  text => ({ text: text.replaceAll('synthetic@example.invalid', '[email]') }),
  text => text.replaceAll('SYNTHETIC_REGISTERED_KEY', '***'),
);

function replace(source, before, after) {
  assert.equal(source.split(before).length, 2, before);
  return source.replace(before, after);
}

function compile(read) {
  return new Function('engineText', 'RT', 'redactAgentText', 'redactAgentTitle', 'redactAgentUrl',
    'charge', 'capture', js(`${limitDecl}\n${cutDecl}\n${read}`)
    + '\nconst render = readText; readText = (call, read) => capture(render(call, read));'
    + `\nreturn (call, read) => ${dispatch};`);
}

const original = compile(readDecl);
const adapted = compile(replace(readDecl, 'bytes += Buffer.byteLength(row) + 1;',
  'bytes = charge(bytes, Buffer.byteLength(row));'));
const mutants = {
  noSeparator: compile(replace(readDecl, 'Buffer.byteLength(row) + 1', 'Buffer.byteLength(row)')),
  utf16: compile(replace(readDecl, 'Buffer.byteLength(row) + 1', 'row.length + 1')),
  rejectEquality: compile(replace(readDecl, 'bytes > READ_OUTPUT_BYTES', 'bytes >= READ_OUTPUT_BYTES')),
};

function replay(factory, test, charge) {
  const replies = [];
  let offset = test.offset;
  for (let request = 0; request < (test.pages ?? 1); request++) {
    const notes = [];
    let next = null;
    let raw;
    const engineText = (entry, language) => {
      const value = entry[language] ?? entry.ko ?? entry.keep;
      if (entry === RT.treeMore) return (shown, total) => {
        next = shown;
        notes.push(value(shown, total));
        return notes.at(-1);
      };
      if (entry === RT.treeNoMore) return total => {
        notes.push(value(total));
        return notes.at(-1);
      };
      if (entry === RT.truncated) {
        notes.push(test.longNotice ? '🟢'.repeat(3000) : value);
        return notes.at(-1);
      }
      return value;
    };
    const response = factory(engineText, RT, redactAgentText, redactAgentTitle, redactAgentUrl,
      charge, value => { raw = value; return value; });
    const text = response({ action: { op: 'read', offset }, language: test.language ?? 'en' }, test.read);
    const rows = raw.split('\n').slice(2);
    assert.deepEqual(rows.splice(rows.length - notes.length, notes.length), notes);
    assert.ok(Buffer.byteLength(text) <= cap);
    replies.push({ offset, text, raw, rows, next, notes });
    if (next === null) break;
    offset = next;
  }
  return replies;
}

function fixture(name, text, { offset, pages, language, longNotice, ...read } = {}) {
  return { name, offset, pages, language, longNotice, read: {
    text, url: 'u', title: 't', elements: [], truncated: false, ...read,
  } };
}

const fixed = [
  fixture('one-byte-over', 'a'.repeat(7925) + '\ntail', { pages: 2 }),
  fixture('exact', 'a'.repeat(7924) + '\ntail', { pages: 2 }),
  fixture('utf8-length', '😀'.repeat(2001), { pages: 2 }),
  fixture('empty-rows', '\n\nx\n'),
  fixture('repeated', 'x\nx\nx'),
  fixture('split-1000', '😀'.repeat(1000) + 'á'),
  fixture('at-end', 'a', { offset: 2 }),
  fixture('beyond-end', 'a', { offset: 20 }),
  fixture('floor-offset', 'a\nb', { offset: 1.9 }),
  fixture('negative-offset', 'a', { offset: -0.2 }),
  fixture('truncated-ko', '한글', { truncated: true, language: 'ko' }),
  fixture('final-cut', 'a', { truncated: true, longNotice: true }),
  fixture('redacted', 'prefix SYNTHETIC_REGISTERED_KEY', {
    url: 'https://example.invalid/?access_token=SYNTHETIC_REGISTERED_KEY',
    title: 'synthetic@example.invalid',
    elements: [{ ref: 'a', role: 'textbox', name: 'SYNTHETIC_REGISTERED_KEY',
      value: 'SYNTHETIC_REGISTERED_KEY', type: 'file', hidden: true, multiple: true }],
  }),
  fixture('headers-at-limit', 'b'.repeat(10000), {
    url: 'y'.repeat(520), title: '界'.repeat(280), pages: 2,
  }),
];

const witnesses = { noSeparator: 'one-byte-over', utf16: 'utf8-length', rejectEquality: 'exact' };
const kills = {};
for (const test of fixed) {
  const replies = replay(original, test);
  const [first, second] = replies;
  switch (test.name) {
    case 'one-byte-over': assert.equal(first.next, 8); assert.equal(second.rows[0].length, 925); break;
    case 'exact': assert.equal(first.next, 9); assert.deepEqual(second.rows, ['tail']); break;
    case 'utf8-length': assert.equal(first.next, 2); assert.equal(second.offset, 2); break;
    case 'empty-rows': assert.deepEqual(first.rows, ['', '', '', 'x', '']); break;
    case 'split-1000': assert.deepEqual(first.rows, ['', '😀'.repeat(1000), 'á']); break;
    case 'at-end':
    case 'beyond-end': assert.deepEqual(first.rows, []); assert.equal(first.notes.length, 1); break;
    case 'truncated-ko': assert.deepEqual(first.notes, [RT.truncated.ko]); break;
    case 'final-cut':
      assert.ok(Buffer.byteLength(first.raw) > cap);
      assert.equal(first.text, 'u\nt\n\na\n' + '🟢'.repeat(2046));
      break;
    case 'redacted':
      assert.match(first.text, /access_token=\*\*\*\n\[email\]/);
      assert.match(first.text, /textbox "\*\*\*" value="\*\*\*" \(type=file, multiple, hidden\)/);
      assert.ok(!first.text.includes('SYNTHETIC_REGISTERED_KEY'));
      break;
  }
  for (const [name, factory] of Object.entries(mutants)) {
    if (witnesses[name] === test.name && JSON.stringify(replay(factory, test)) !== JSON.stringify(replies)) {
      kills[name] = test.name;
    }
  }
}
assert.equal(Object.keys(kills).length, Object.keys(mutants).length);
console.log('Mutants killed:', JSON.stringify(kills));

let random = seed;
function draw(modulus) {
  random ^= random << 13;
  random ^= random >>> 17;
  random ^= random << 5;
  return (random >>> 0) % modulus;
}

const glyphs = ['z', 'é', '界', '🟢', 'e\u0301', '\u0000'];
const seeded = 20_000;
const cases = fixed.concat(Array.from({ length: seeded }, (_, index) => {
  const text = Array.from({ length: draw(24) },
    () => glyphs[draw(glyphs.length)].repeat(draw(7) ? draw(120) : draw(1300))).join('\n');
  return fixture(`seed-${index}`, text, {
    url: 'u'.repeat(draw(530)), title: glyphs[draw(glyphs.length)].repeat(draw(270)),
    truncated: draw(4) === 0, language: index % 2 ? 'en' : 'ko',
    offset: draw(4) ? draw(21) - 1 + draw(4) / 4 : undefined, pages: 2,
  });
}));

function native(lane, lines) {
  const input = lines.join('\n') + '\n';
  const { status, stdout, stderr, error } = spawnSync(lane, { input, encoding: 'utf8' });
  assert.equal(status, 0, error ?? stderr);
  const output = stdout.trim().split('\n');
  assert.equal(output.length, lines.length, lane);
  return output;
}

const max = (1n << 64n) - 1n;
for (const lane of lanes) {
  assert.deepEqual(native(lane, ['0 0', `${max - 1n} 0`, `0 ${max - 1n}`]), ['1', String(max), String(max)]);
}

let calls = 0;
for (let start = 0; start < cases.length; start += 100) {
  const batch = cases.slice(start, start + 100);
  const inputs = [];
  const expected = batch.map(test => {
    const answer = replay(original, test);
    const counted = replay(adapted, test, (used, bytes) => {
      inputs.push(`${used} ${bytes}`);
      return used + bytes + 1;
    });
    assert.deepEqual(counted, answer, test.name);
    return answer;
  });
  calls += inputs.length;
  for (const lane of lanes) {
    const values = native(lane, inputs);
    let index = 0;
    for (const [i, test] of batch.entries()) {
      const answer = replay(adapted, test, (used, bytes) => {
        assert.equal(inputs[index], `${used} ${bytes}`, test.name);
        const value = Number(values[index++]);
        assert.equal(value, used + bytes + 1, test.name);
        return value;
      });
      assert.deepEqual(answer, expected[i], `${lane}: ${test.name}`);
    }
    assert.equal(index, inputs.length);
  }
}
console.log(`0x${seed.toString(16)}: ${fixed.length} fixed + ${seeded} seeded full traces, ${calls} calls and 3 scalar boundaries per lane`);
