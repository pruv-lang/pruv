import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import vm from 'node:vm';

const blob = readFileSync(process.argv[2], 'utf8');
const chunk = blob.match(/^  const all = historyEntries\(version\);\n[\s\S]*?^  groups\.append\(older\);$/m)?.[0];
const limit = blob.match(/^const HISTORY_FIRST = \d+;$/m)?.[0];
assert.ok(chunk && limit, 'missing pinned pagination declarations');
const encode = text => `x${Buffer.from(text).toString('hex')}`;

function oracle(body = chunk, declaration = limit) {
  const draw = vm.runInNewContext(stripTypeScriptTypes(`
    (function(groups, version, historyEntries, makeGroup, node, spText) {
      ${declaration}
      ${body}
    })
  `));
  return ({version, entries, click}) => {
    const events = [];
    const children = [];
    let current = version;
    let history = entries;
    let button;
    const ids = rows => rows.map(row => row.identity).join(',');
    function makeGroup(entry, isCurrent) {
      events.push(`G,${entry.identity},${encode(entry.version)},${encode(entry.text)},${Number(isCurrent)}`);
      return {identity: entry.identity};
    }
    function spText(key, {n}) {
      events.push(`T,${key},${n}`);
      return String(n);
    }
    function node(tag, className, label) {
      return {
        identity: 'B', tag, className, label,
        addEventListener(event, handler) {
          assert.equal(event, 'click');
          this.activate = handler;
        },
        replaceWith(...rest) {
          events.push(`O,${ids(rest)}`);
          const index = children.indexOf(this);
          assert.ok(index >= 0, 'replaced a detached button');
          children.splice(index, 1, ...rest);
        },
      };
    }
    const groups = {
      replaceChildren(...rows) {
        events.push(`R,${ids(rows)}`);
        children.splice(0, children.length, ...rows);
      },
      append(element) {
        events.push(`A,${element.tag},${element.className},${element.type},${element.label}`);
        children.push(element);
        button = element;
      },
    };
    draw(groups, current, value => {
      assert.equal(value, current);
      return history;
    }, makeGroup, node, spText);
    events.push(`C,${ids(children)}`);
    if (click) {
      // Replace the producer's ordered list and current version before dispatch.
      history = [{identity: 999999, version: 'changed', text: 'after capture'}];
      current = 'changed';
      button?.activate();
    }
    events.push(`C,${ids(children)}`);
    return events.join(';');
  };
}

function fixture(n, version, click = true) {
  return {version, click, entries: Array.from({length: n}, (_, i) => ({
    identity: i + 1, version: i % 2 ? 'other' : 'current', text: String(i),
  }))};
}

const fixed = [
  fixture(0, undefined), fixture(1, 'current'), fixture(4, undefined),
  fixture(5, 'current'), fixture(6, 'current'), fixture(12, 'current'),
  fixture(12, 'current', false), fixture(6, undefined),
  {version: '', click: true, entries: Array.from({length: 7}, (_, i) => ({
    identity: 16 - i, version: i % 2 ? 'é😀' : '', text: '\x00e\u0301\n',
  }))},
];
const evaluate = oracle();
function group(id, current) {
  return `G,${id},${encode(id % 2 ? 'current' : 'other')},${encode(String(id - 1))},${current}`;
}
assert.equal(evaluate(fixed[0]), 'R,;C,;C,');
assert.equal(evaluate(fixed[1]), `${group(1, 1)};R,1;C,1;C,1`);
assert.equal(evaluate(fixed[4]), [
  group(1, 1), group(2, 0), group(3, 1), group(4, 0), group(5, 1),
  'R,1,2,3,4,5', 'T,settingsPanels.rn.olderVersions,1',
  'A,button,sv2-link rn-more rn-older,button,1', 'C,1,2,3,4,5,B',
  group(6, 0), 'O,6', 'C,1,2,3,4,5,6',
].join(';'));
assert.match(evaluate(fixed[5]), /;C,1,2,3,4,5,B;G,6,[^;]+;G,7,x63757272656e74,x36,1;/);
assert.equal(evaluate(fixed[6]).split(';').filter(event => event.startsWith('G,')).length, 5);
assert.ok(evaluate(fixed[7]).split(';').filter(event => event.startsWith('G,')).every(event => event.endsWith(',0')));

const mutants = {
  boundary: oracle(chunk, 'const HISTORY_FIRST = 6;'),
  eager: oracle(chunk.replace('const older =', 'const eager = rest.map(entry => makeGroup(entry, entry.version === version));\nconst older =')
    .replace('older.replaceWith(...rest.map(entry => makeGroup(entry, entry.version === version)))', 'older.replaceWith(...eager)')),
  omitRemainder: oracle(chunk.replace('rest.map(', 'rest.slice(1).map(')),
  wrongCurrent: oracle(chunk.replaceAll('entry.version === version', 'entry.version !== version')),
};
for (const [name, mutant] of Object.entries(mutants)) {
  const witness = fixed.findIndex(input => mutant(input) !== evaluate(input));
  assert.ok(witness >= 0, `surviving mutant: ${name}`);
  console.error(`KILL ${name} fixed[${witness}]`);
}

function emit(input) {
  const packet = [input.version === undefined ? '-' : encode(input.version), Number(input.click), input.entries.length];
  for (const {identity, version, text} of input.entries) packet.push(identity, encode(version), encode(text));
  console.log(`${packet.join(' ')}\t${evaluate(input)}`);
}
let seed = 0x41494201;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const words = ['', 'v1', 'v2', 'é', 'e\u0301', '😀', '\0a\n', '판'];
for (const input of fixed) emit(input);
for (let i = 0; i < 20000; i++) {
  const version = words[next() % (words.length + 1)];
  const click = next() % 4 !== 0;
  const length = next() % 43;
  const base = next() % 100000;
  const entries = Array.from({length}, (_, i) => ({
    identity: base + 3 * i, version: words[next() % words.length],
    text: words[next() % words.length] + words[next() % words.length],
  }));
  emit({version, entries, click});
}
console.error(`seed=0x41494201 fixed=${fixed.length} seeded=20000 mutants=4`);
