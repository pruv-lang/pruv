import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const read = path => JSON.parse(readFileSync(path, 'utf8'));
const hex = value => 's' + Buffer.from(value ?? '', 'utf8').toString('hex');
const bit = value => Number(Boolean(value));
const packItems = items => [items.length, ...items.flatMap(item => [
  item.seq, item.kind, item.state, item.outcome ?? '-', bit(item.omittedBefore),
  item.undo ?? '-', bit(item.copyLeft),
])];

function packet([name, value, items]) {
  let fields;
  switch (name) {
    case 'base_name':
    case 'undo_reason':
    case 'refused_reason':
      fields = [hex(value)];
      break;
    case 'target_of':
      fields = [value.kind, hex(value.folder), hex(value.title), hex(value.display), hex(value.origin)];
      break;
    case 'card_of':
      fields = [value.state, value.outcome ?? '-'];
      break;
    case 'need_reason':
    case 'fail_reason':
      fields = [value.kind, hex(value.code), bit(value.knownRule), bit(value.knownMemory)];
      break;
    case 'done_folders':
      fields = packItems(value);
      break;
    case 'result_plan':
      fields = [
        value.state, value.kind, value.counts?.undone ?? 0, value.counts?.undoable ?? 0,
        value.folders, ...packItems(items),
      ];
      break;
    default:
      throw new Error('unknown case ' + name);
  }
  return [name, ...fields].join('\t');
}

function node(tag, cls = '', text = '') {
  return {
    tag, cls, text, dataset: {}, children: [],
    append(...children) { this.children.push(...children); },
    replaceChildren(...children) { this.children = children; },
  };
}

function loadOracle(pinPath, copy) {
  const path = 'src/renderer/migrate-run-view.ts';
  const pin = read(pinPath)[path];
  const canonical = join(copy, path);
  const actual = readFileSync(existsSync(canonical) ? canonical : join(copy, 'migrate-run-view.ts'), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(pin)) {
    const [first, last] = range.split(':').map(Number);
    assert.deepEqual(actual.slice(first - 1, last), lines, path + ':' + range);
  }
  const chunk = range => pin[range].join('\n');
  const snippets = [
    ...['56:56', '59:77', '88:113', '116:121', '124:137', '140:163']
      .map(chunk).map(code => code.replace(/^export /gm, '')),
    'function planner(list: MigrateItemView[], summary: MigrateRunView) {',
    "  const CARDS = ['imported', 'already', 'need', 'fail'];",
    '  const items = new Map(list.map(item => [item.seq, item]));',
    "  const result = node('div');",
    '  const cardEls = new Map();',
    "  const deps = { showNote: false, backLabel: () => '' };",
    '  const undoing = false;',
    '  let cardGroups, cardOmitted, undoneItems, skippedItems;',
    chunk('358:362'),
    chunk('451:503'),
    '  return { doneFolders, plan() {',
    '    buildResult(summary.state, summary.folders);',
    '    return { cardGroups, cardOmitted, undoneItems, skippedItems, result };',
    '  } };',
    '}',
    '({ baseName, targetOf, cardOf, undoText, refusedText, needText, failText, planner })',
  ];
  let current;
  const keyArgs = new Map();
  const api = runInNewContext(stripTypeScriptTypes(snippets.join('\n')), {
    t(key, args) { keyArgs.set(key, args); return key; },
    originText: origin => origin,
    ruleCodeText: () => current.knownRule ? 'host.rule' : '',
    memoryCodeText: () => current.knownMemory ? 'host.memory' : '',
    engineText: () => '',
    fmt: n => n,
    node,
    button: text => node('button', '', text),
    card: id => node('section', id),
    closeContextMenuIfDetached: () => {},
    MIGRATE_ROW_SELECTOR: '',
  });

  return function expected([name, value, items]) {
    current = value;
    keyArgs.clear();
    switch (name) {
      case 'base_name': return hex(api.baseName(value));
      case 'target_of': {
        // Text may itself equal a translation key.
        const rendered = api.targetOf(value);
        if (keyArgs.has('migrate.run.commonName')) return 'common';
        if (keyArgs.has('migrate.run.memoryFallback')) return 'memory';
        return hex(rendered);
      }
      case 'card_of': return api.cardOf(value) ?? '-';
      case 'undo_reason': return api.undoText(value);
      case 'refused_reason': {
        const key = api.refusedText(value);
        return ['gone', 'running', 'busy', 'nothing'].includes(value) ? key : key + '@unknown';
      }
      case 'need_reason': return api.needText(value);
      case 'fail_reason': return api.failText(value);
      case 'done_folders': return String(api.planner(value, {}).doneFolders());
      case 'result_plan': {
        const { cardGroups, cardOmitted, undoneItems, skippedItems, result } =
          api.planner(items, value).plan();
        // Translate oracle row identities into the positions returned by ResultPlan.
        const rank = new Map([...items].sort((a, b) => a.seq - b.seq)
          .map((item, index) => [item.seq, index]));
        const cards = Object.entries(cardGroups)
          .filter(([id]) => id !== 'undo')
          .flatMap(([id, rows]) => rows.map(({ seq }) => ({ id, index: rank.get(seq) })))
          .sort((a, b) => a.index - b.index)
          .map(({ id, index }) => id + ':' + index).join(',');
        const undoList = cardGroups.undo.map(({ seq }) => 'undo:' + rank.get(seq)).join(',');
        const head = result.children[0];
        const key = head.children[0].text;
        const args = keyArgs.get(key);
        const a = args?.a ?? args?.n ?? 0;
        const b = args?.b ?? args?.folders ?? 0;
        return [
          cards, undoList, cardOmitted, bit(result.children.some(child => child.cls === 'undo')),
          undoneItems, skippedItems, [key, a, b].join(':'),
          bit(head.children.some(child => 'mgUndo' in child.dataset)),
        ].join('|');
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
