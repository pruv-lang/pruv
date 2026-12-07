import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { basename, join } from 'node:path';
import { runInNewContext } from 'node:vm';

const read = path => JSON.parse(readFileSync(path, 'utf8'));
const hex = text => 's' + Buffer.from(text, 'utf8').toString('hex');
const optional = text => text == null ? '-' : hex(text);
const bit = value => Number(Boolean(value));
const list = values => values.length ? values.join(';') : '-';

function loadOracle(pinPath, copy) {
  const pins = read(pinPath);
  function checked(path, flat = basename(path)) {
    const pin = pins[path];
    const canonical = join(copy, path);
    const actual = readFileSync(existsSync(canonical) ? canonical : join(copy, flat), 'utf8')
      .split(/\r?\n/);
    for (const [range, lines] of Object.entries(pin)) {
      const [first, last] = range.split(':').map(Number);
      assert.deepEqual(actual.slice(first - 1, last), lines, path + ':' + range);
    }
    return range => pin[range].join('\n').replace(/^export /gm, '');
  }
  const view = checked('src/renderer/migrate-memory-list.ts');
  const memory = checked('src/shared/common-memory.ts');
  const types = checked('src/shared/requests/migrate.ts', 'migrate-types.ts');
  const source = [
    memory('13:23'), memory('25:66'), types('320:324'), view('18:18'), view('25:43'), view('51:55'),
    'function planner(input, rowByKey, picked, busy) {',
    view('115:115'), view('116:116'),
    'const failure = "";',
    view('123:129'),
    // Give each translated label an identity so its order and snapshot scope can be recovered.
    'options.forEach((option, index) => { option.name = String(index); });',
    'const barUsage = { replaceChildren(...lines) { this.lines = lines; } };',
    'const barCount = {}, barWhy = {}, runButton = {};',
    view('137:149'), view('195:220'),
    'function applyPlan() {',
    view('423:439'),
    'return {items, snapshot}; }',
    'return { options, effective, sensitiveNow, applyPlan, bar() {',
    'updateBar(); return { lines: barUsage.lines, why: barWhy.textContent, disabled: runButton.disabled };',
    '} }; }',
    '({ memoryToolName, memoryAppName, originText, memoryCodeText, snippet, planner,',
    '   normalizeMemoryText, sensitiveReason, applyMax: APPLY_MAX })',
  ].join('\n');
  return runInNewContext(stripTypeScriptTypes(source), {
    t: (key, args) => args ? { key, args } : key,
    fmt: n => n,
    node: (_tag, cls, text) => ({ cls, text }),
  });
}

function benchRow(row) {
  return {
    ...row,
    c: { text: row.text, chars: row.chars, state: row.state, notes: row.sensitive ? ['sensitive'] : [] },
  };
}

function evaluate(api, [entry, value]) {
  const rowPacket = row => [
    hex(row.key), hex(row.scopeKey), hex(row.c.text), hex(row.draft), row.c.chars,
    bit(row.c.state === 'ready'), bit(row.editing), bit(row.c.notes.includes('sensitive')),
    bit(api.sensitiveReason(api.normalizeMemoryText(row.draft) ?? '') !== undefined),
  ];
  const scopePacket = option => [option.scope, hex(option.key), hex(option.projectId ?? ''), option.used];
  const planner = (scopes, item, scope, rows = [], picked = [], busy = false) =>
    api.planner({ scopes, limits: { item, scope } }, new Map(rows.map(row => [row.key, row])), new Set(picked), busy);

  let fields, expected;
  switch (entry) {
    case 'memory_tool_name':
    case 'memory_app_name': {
      const name = entry === 'memory_tool_name' ? api.memoryToolName(value) : api.memoryAppName(value);
      fields = [hex(value)];
      expected = hex(String(name));
      break;
    }
    case 'origin_text':
      fields = ['tool', 'app', 'display', 'section'].map(key => optional(value[key]));
      expected = hex(api.originText(value));
      break;
    case 'memory_code':
      fields = [hex(value ?? '')];
      expected = api.memoryCodeText(value)?.slice('migrate.mem.code.'.length) ?? '-';
      break;
    case 'snippet':
      fields = [hex(value.text), value.max];
      expected = hex(api.snippet(value.text, value.max));
      break;
    case 'scope_options': {
      fields = [value.length, ...value.flatMap(item => [item.scope, hex(item.projectId ?? ''), item.used])];
      expected = list(planner(value, 0, 0).options.map(option => scopePacket(option).join(',')));
      break;
    }
    case 'effective':
    case 'sensitive_now': {
      const row = benchRow(value.row);
      const plan = planner([], value.itemMax, 0);
      fields = rowPacket(row);
      if (entry === 'effective') {
        fields.push(value.itemMax);
        const out = plan.effective(row);
        expected = [out.chars, bit(out.edited), bit(out.ok), out.why || '-'].join(',');
      } else {
        expected = String(bit(plan.sensitiveNow(row)));
      }
      break;
    }
    case 'bar':
    case 'apply_items': {
      const rows = value.rows.map(benchRow);
      const picked = [...new Set(value.picked)];
      const plan = planner(value.scopes, value.itemMax, value.scopeMax, rows, picked, value.busy);
      fields = [rows.length, ...rows.flatMap(rowPacket), picked.length, ...picked.map(hex),
        plan.options.length, ...plan.options.flatMap(scopePacket)];
      const optionKey = index => plan.options[Number(index)].key;
      if (entry === 'bar') {
        fields.push(value.itemMax, value.scopeMax, api.applyMax, bit(value.busy));
        const out = plan.bar();
        const lines = out.lines.map(({ cls, text: { args } }) =>
          [hex(optionKey(args.name)), args.used, args.add, bit(cls.includes(' is-over'))].join(','));
        const why = out.why ? out.why.key.slice('migrate.mem.bar.'.length) : '-';
        const over = why === 'over' ? out.why.args.name.split(', ').map(index => hex(optionKey(index))) : [];
        expected = [list(lines), list(over), why, bit(out.disabled)].join('|');
      } else {
        const { items, snapshot } = plan.applyPlan();
        expected = list(items.map(item => {
          const { title, scope } = snapshot.get(item.key);
          return [hex(item.key), item.scope, hex(optionKey(scope)), optional(item.projectId), optional(item.text),
            bit(item.confirmSensitive), hex(title)].join(',');
        }));
      }
      break;
    }
    default: throw new Error('unknown entry ' + entry);
  }
  return { packet: [entry, ...fields].join('\t'), expected };
}

function oracle(api, [entry, value, difference]) {
  const result = evaluate(api, [entry, value]);
  if (difference === 'unicode-trim') {
    assert.equal(result.expected, '0,1,0,empty');
    return { ...result, expected: '1,1,1,-' };
  }
  if (difference === 'prototype-name') {
    assert.equal(result.expected, hex('[object Object]'));
    return { ...result, expected: hex('__proto__') };
  }
  assert.equal(difference, undefined);
  return result;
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
  case 'oracle':
  case 'pack': {
    const [pin, copy, cases] = args;
    const api = loadOracle(pin, copy);
    const rows = read(cases).map(row => oracle(api, row));
    console.log(mode === 'pack' ? rows.map(row => row.packet).join('\n') : JSON.stringify(rows));
    break;
  }
  case 'compare':
    compare(read(args[0]), args[1]);
    break;
  default:
    throw new Error('expected oracle, pack or compare');
}
