import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const read = path => JSON.parse(readFileSync(path, 'utf8'));
const hex = value => 's' + Buffer.from(value ?? '', 'utf8').toString('hex');
const bit = value => Number(Boolean(value));
const engineToken = engine => ['claude', 'codex'].includes(engine) ? engine : '-';

function packet([name, row]) {
  const candidates = row.candidates ?? [];
  const picked = row.picked ?? [];
  const targets = row.targets ?? [];
  const rows = () => [candidates.length, ...candidates.flatMap(c => [
    hex(c.key), c.kind, hex(c.group), engineToken(c.sourceEngine), c.tool ?? '-', hex(c.display),
  ])];
  const selection = () => [...rows(), picked.length, ...picked.map(hex), bit(row.busy)];
  switch (name) {
    case 'section_of': return [name, row.kind, bit(row.condition === 'always')].join('\t');
    case 'is_user': return [name, row.kind].join('\t');
    case 'action_text': return [name, row.action ?? '-', bit(row.lines !== undefined)].join('\t');
    case 'applied_line': return [name, row.action === 'none' ? '-' : row.action].join('\t');
    case 'rule_code': return [name, hex(row.code)].join('\t');
    case 'title_of': return [name, row.tool ?? '-', hex(row.display)].join('\t');
    case 'name_of': return [name, hex(row.key), ...rows()].join('\t');
    case 'toggle': return [name, ...selection(), hex(row.key), bit(row.on)].join('\t');
    case 'choice': return [name, ...selection(), bit(row.extraClaude), bit(row.extraCodex),
      targets.length, ...targets.flatMap(t => [engineToken(t.engine), hex(t.path), bit(t.consented)]),
    ].join('\t');
    default: throw new Error('unknown case ' + name);
  }
}

function node(tag, cls, text) {
  return { tag, cls, text, children: [], replaceChildren(...children) { this.children = children; } };
}

function loadOracle(pinPath, copy) {
  const path = 'src/renderer/migrate-rules.ts';
  const pin = read(pinPath)[path];
  const canonical = join(copy, path);
  const actual = readFileSync(existsSync(canonical) ? canonical : join(copy, 'migrate-rules.ts'), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(pin)) {
    const [first, last] = range.split(':').map(Number);
    assert.deepEqual(actual.slice(first - 1, last), lines, path + ':' + range);
  }
  const chunk = range => pin[range].join('\n');
  const script = [
    chunk('31:59').replace(/^export /gm, ''),
    chunk('82:117').replace(/^export /gm, ''),
    'function state(row) {',
    '  const scan = { candidates: row.candidates, common: { targets: row.targets } };',
    '  const picked = new Set(row.picked);',
    '  const extraEngines = new Set();',
    '  if (row.extraClaude) extraEngines.add("claude");',
    '  if (row.extraCodex) extraEngines.add("codex");',
    '  const busy = Boolean(row.busy);',
    '  const checks = new Map([["sentinel", {}]]);',
    '  const engineChecks = new Map(ENGINES.map(engine => [engine, { removeAttribute(name) { delete this[name]; } }]));',
    '  const runButton = {};',
    '  const firstWrite = node();',
    chunk('192:244'),
    chunk('397:403'),
    '  return { candidates, picked, checks, engineChecks, runButton, firstWrite, syncChoice, toggle, nameOf };',
    '}',
    '({ sectionOf, isUser, titleOf, ruleActionText, ruleCodeText, appliedLine, state })',
  ].join('\n');
  let reasonCalled = false;
  let appliedKey;
  const api = runInNewContext(stripTypeScriptTypes(script), {
    t(key) {
      if (key.startsWith('migrate.rules.applied.') && key !== 'migrate.rules.applied.line') appliedKey = key;
      return key;
    },
    ENGINE_LABELS: {},
    wireLocal() { reasonCalled = true; return 'reason'; },
    node,
  });
  const tail = key => key.split('.').at(-1);

  return function expected([name, row]) {
    switch (name) {
      case 'section_of': return api.sectionOf(row);
      case 'is_user': return String(bit(api.isUser(row)));
      case 'title_of': return hex(api.titleOf(row));
      case 'action_text': {
        const key = api.ruleActionText(row.action, row.lines);
        return key ? tail(key) : '-';
      }
      case 'rule_code': return tail(api.ruleCodeText(row.code) ?? '-');
      case 'applied_line': {
        reasonCalled = false;
        appliedKey = undefined;
        api.appliedLine({ ...row, engine: 'claude', path: 'x' });
        return [tail(appliedKey), bit(reasonCalled)].join('|');
      }
      case 'name_of': return hex(api.state(row).nameOf(row.key));
      case 'toggle': {
        const s = api.state(row);
        const candidate = s.candidates().find(c => c.key === row.key);
        if (candidate) s.toggle(candidate, row.on);
        return 'v' + Array.from(s.picked, hex).join(',');
      }
      case 'choice': {
        const s = api.state(row);
        s.syncChoice();
        const button = { running: 'running', runN: 'count', run: 'ready' }[tail(s.runButton.textContent)];
        const boxes = Array.from(s.engineChecks.values()).flatMap(input =>
          [bit(input.checked), bit(input.disabled), bit(input.title)]);
        return [button, s.picked.size, bit(s.runButton.disabled), bit(s.checks.get('sentinel').disabled),
          ...boxes, s.firstWrite.children.slice(1).map(child => hex(child.text)).join(',')].join('|');
      }
      default: throw new Error('unknown case ' + name);
    }
  };
}

function compare(data, runner) {
  const result = spawnSync(runner, ['cases'], {
    input: data.map(row => row.packet).join('\n') + '\n',
    encoding: 'utf8',
    maxBuffer: 32 * 1024 * 1024,
  });
  if (result.error || result.status !== 0) {
    throw new Error('runner failed: ' + (result.error ?? result.stderr ?? result.signal));
  }
  const lines = result.stdout.trimEnd().split('\n');
  assert.equal(lines.length, data.length);
  const report = { hand: 0, pruv: 0, examples: [] };
  for (let i = 0; i < data.length; i++) {
    const [hand, pruv, ...rest] = lines[i].split('\t');
    assert(pruv !== undefined && rest.length === 0, 'malformed runner row ' + (i + 1));
    for (const [lane, actual] of Object.entries({ hand, pruv })) {
      if (actual === data[i].expected) continue;
      report[lane]++;
      if (report.examples.length < 4) {
        report.examples.push({
          lane, row: i + 1, packet: data[i].packet.slice(0, 240),
          expected: data[i].expected.slice(0, 240), actual: actual.slice(0, 240),
        });
      }
    }
  }
  console.log(JSON.stringify(report));
}

const [mode, ...args] = process.argv.slice(2);
switch (mode) {
  case 'oracle': {
    const [pin, copy, cases] = args;
    const expected = loadOracle(pin, copy);
    console.log(JSON.stringify(read(cases).map(row => ({ packet: packet(row), expected: expected(row) }))));
    break;
  }
  case 'pack':
    console.log(read(args[0]).map(packet).join('\n'));
    break;
  case 'compare':
    compare(read(args[0]), args[1]);
    break;
  default:
    throw new Error('expected oracle, pack or compare');
}
