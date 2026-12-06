import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';

const [, , directory, seed, count] = process.argv;
// Verbatim Lair source excerpts, verified before evaluating the stripped code.
const firstRun = [
  [
    31,
    [
      "const ENGINE_BADGE_KIND: Record<EngineState, string> = {",
      "  checking: 'pending', ready: 'connected', 'usage-limit': 'expired', 'login-required': 'error',",
      "  missing: 'error', 'unsupported-version': 'error', unknown: 'disconnected',",
      "};",
      "const ENGINE_BADGE_KEY = {",
      "  checking: 'shell.engineLabel.checking', ready: 'shell.engineLabel.ready', 'usage-limit': 'shell.engineLabel.usageLimit',",
      "  'login-required': 'shell.engineLabel.loginRequired', missing: 'shell.engineLabel.missing',",
      "  'unsupported-version': 'shell.engineLabel.unsupportedVersion', unknown: 'shell.engineLabel.unknown',",
      "} as const satisfies Record<EngineState, string>;"
    ]
  ],
  [
    42,
    [
      "function engineBadge(state: EngineState): [string, string] { return [ENGINE_BADGE_KIND[state], shellText(ENGINE_BADGE_KEY[state])]; }"
    ]
  ],
  [
    45,
    [
      "export const ENGINE_WIDE: ReadonlySet<EngineState> = new Set<EngineState>(['checking', 'missing', 'unsupported-version']);"
    ]
  ],
  [
    76,
    [
      "export function installingLabel(engine: EngineInfo): string {",
      "  if (engine.install?.action !== 'update') return shellText('shell.engineLabel.installing');",
      "  return engine.install.phase === 'waiting' ? shellText('shell.engineLabel.updateWaiting') : shellText('shell.engineLabel.updating');",
      "}",
      "",
      "export function engineStateLabel(engine: EngineInfo): string {",
      "  if (engine.install) return installingLabel(engine);",
      "  return engineBadge(engine.state)[1];",
      "}"
    ]
  ],
  [
    89,
    [
      "export function engineStateBadgeFor(engine: EngineInfo): [string, string] {",
      "  if (engine.install) return ['pending', installingLabel(engine)];",
      "  return engineBadge(engine.state);",
      "}",
      "",
      "export function engineDisplayDetail(engine: EngineInfo): string {",
      "  if (engine.install) {",
      "    if (engine.install.action !== 'update') return startText('start.install.official');",
      "    return engine.install.phase === 'waiting' ? startText('start.install.updateWaiting') : startText('start.install.updating');",
      "  }",
      "  return wireLocal(engine.detailI18n, engine.detail);",
      "}"
    ]
  ]
];
const engineChoice = [
  [
    53,
    [
      "export function locateView(choice: EngineChoice | undefined): EngineLocateView | undefined {",
      "  if (!choice) return undefined;",
      "  const wires = lineWires.get(choice.lines);",
      "  return {",
      "    searched: choice.searched,",
      "    ...(choice.searchedI18n ? { searchedI18n: choice.searchedI18n } : {}),",
      "    lines: choice.lines,",
      "    ...(wires && wires.length === choice.lines.length ? { linesI18n: wires } : {}),",
      "    ...(choice.explicitUnusable ? { explicitUnusable: true } : {}),",
      "    ...(choice.hideInstall ? { hideInstall: true } : {}),",
      "    ...(choice.reveal ? { reveal: true } : {}),",
      "  };",
      "}"
    ]
  ],
  [
    82,
    [
      "export const LOCATE_LABEL: Record<LocateResult, string> = { missing: '없음', 'not-exe': '확장자 아님', 'broken-link': '링크 끊김', shim: '셈만', 'no-exec': '실행 권한 없음', found: '찾음' };"
    ]
  ],
  [
    87,
    [
      "function resultWire(path: string, result: LocateResult): WireText {",
      "  switch (result) {",
      "    case 'missing': return wire('wireSetup.locate.line.missing', { path });",
      "    case 'not-exe': return wire('wireSetup.locate.line.notExe', { path });",
      "    case 'broken-link': return wire('wireSetup.locate.line.brokenLink', { path });",
      "    case 'shim': return wire('wireSetup.locate.line.shim', { path });",
      "    case 'no-exec': return wire('wireSetup.locate.line.noExec', { path });",
      "    case 'found': return wire('wireSetup.locate.line.found', { path });",
      "  }",
      "}"
    ]
  ],
  [
    99,
    [
      "export function pushLocateLine(lines: string[], line: string, text: WireText): void {",
      "  let wires = lineWires.get(lines);",
      "  if (!wires) { wires = []; lineWires.set(lines, wires); }",
      "  if (lines.length < 40) { lines.push(line); wires.push(text); }",
      "  else if (lines.length === 40) { lines.push('후보가 더 있어 여기까지만 적었어.'); wires.push(wire('wireSetup.locate.line.more')); }",
      "}"
    ]
  ],
  [
    107,
    [
      "export function pushLocateResult(lines: string[], path: string, result: LocateResult): void {",
      "  pushLocateLine(lines, `${path} — ${LOCATE_LABEL[result]}`, resultWire(path, result));",
      "}"
    ]
  ],
  [
    112,
    [
      "export function interpreterMissing(error: unknown): boolean {",
      "  const text = error instanceof Error ? error.message : String(error);",
      "  return /node: not found|env: node|spawn node ENOENT|No such file or directory:[^\\n]*\\bnode\\b|cannot find node|'node' is not recognized|node 를 찾을 수 없/i.test(text);",
      "}"
    ]
  ]
];

function extract(path, parts) {
  const lines = readFileSync(join(directory, path), 'utf8').split(/\r?\n/);
  return parts.map(([first, copy]) => {
    copy.forEach((line, i) => assert.equal(lines[first + i - 1], line, path + ':' + (first + i)));
    return copy.join('\n');
  }).join('\n');
}

const code = (
  extract('src/renderer/first-run.ts', firstRun) + '\n' +
  extract('src/backend/engine-choice.ts', engineChoice)
)
  .replace(/^export /gm, '')
  .replace(/: Record<\w+, string>/g, '')
  .replace(/ as const satisfies Record<EngineState, string>/g, '')
  .replace(/: ReadonlySet<EngineState>/g, '')
  .replace(/new Set<EngineState>/g, 'new Set')
  .replace(/: (?:\[string, string\]|EngineLocateView \| undefined|EngineChoice \| undefined|string\[\]|EngineState|EngineInfo|LocateResult|WireText|string|void|unknown|boolean)(?=[,){ ])/g, '');

const key = value => value;
const lineWires = new WeakMap();
const oracle = new Function('shellText', 'startText', 'wireLocal', 'wire', 'lineWires',
  code + '\nreturn {engineBadge, ENGINE_WIDE, installingLabel, engineStateLabel, engineStateBadgeFor,' +
  'engineDisplayDetail, locateView, resultWire, pushLocateLine, pushLocateResult, interpreterMissing};'
)(key, key, () => 'wireLocal', key, lineWires);

const states = ['checking', 'ready', 'usage-limit', 'login-required', 'missing', 'unsupported-version', 'unknown'];
const kinds = ['pending', 'connected', 'expired', 'error', 'disconnected'];
const labels = ['checking', 'ready', 'usageLimit', 'loginRequired', 'missing', 'unsupportedVersion', 'unknown',
  'installing', 'updateWaiting', 'updating'].map(suffix => 'shell.engineLabel.' + suffix);
const details = ['start.install.official', 'start.install.updateWaiting', 'start.install.updating', 'wireLocal'];
const phases = ['receiving', 'installing', 'checking', 'waiting'];
const results = ['missing', 'not-exe', 'broken-link', 'shim', 'no-exec', 'found'];
const wireKeys = ['missing', 'notExe', 'brokenLink', 'shim', 'noExec', 'found', 'more']
  .map(suffix => 'wireSetup.locate.line.' + suffix);

function index(values, value) {
  const code = values.indexOf(value);
  assert.ok(code >= 0, 'Unknown oracle key: ' + value);
  return code;
}
const packed = ([kind, label]) => index(kinds, kind) * 16 + index(labels, label);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
function emit(op, expected, ...args) {
  const wire = [op, ...args.map(value => typeof value === 'string' ? hex(value) : value)].join(' ');
  console.log(['TS', typeof expected === 'string' ? hex(expected) : expected, wire].join('\t'));
}
function smoke(label, op, ...args) {
  console.log(['smoke', label, [op, ...args.map(value => typeof value === 'string' ? hex(value) : value)]
    .join(' ')].join('\t'));
}

for (const [state, name] of states.entries()) {
  const badge = oracle.engineBadge(name);
  emit('badge_kind', index(kinds, badge[0]), state);
  emit('badge_code', packed(badge), state);
  emit('engine_wide', oracle.ENGINE_WIDE.has(name), state);
  for (const present of [false, true]) {
    for (const update of [false, true]) {
      for (const [phase, phaseName] of phases.entries()) {
        const engine = {state: name};
        if (present) engine.install = {action: update ? 'update' : 'install', phase: phaseName};
        const args = [present, update, phase];
        emit('installing_label', index(labels, oracle.installingLabel({
          install: {action: update ? 'update' : 'install', phase: phaseName},
        })), update, phase);
        emit('engine_state_label', index(labels, oracle.engineStateLabel(engine)), state, ...args);
        emit('engine_badge', packed(oracle.engineStateBadgeFor(engine)), state, ...args);
        emit('detail_code', index(details, oracle.engineDisplayDetail(engine)), ...args);
      }
    }
  }
}

const flagFields = ['searchedI18n', 'linesI18n', 'explicitUnusable', 'hideInstall', 'reveal'];
function locate(searched, wireCount, lineCount, explicitUnusable, hideInstall, reveal) {
  const lines = Array(lineCount).fill('line');
  if (wireCount >= 0) lineWires.set(lines, Array(wireCount).fill('wire'));
  const view = oracle.locateView({
    lines, searched: [], searchedI18n: searched ? 'search key' : undefined, explicitUnusable, hideInstall, reveal,
  });
  const flags = flagFields.reduce((code, field, i) => code + (Object.hasOwn(view, field) ? 2 ** i : 0), 0);
  emit('locate_flags', flags, searched, wireCount, lineCount, explicitUnusable, hideInstall, reveal);
}
for (const lineCount of [0, 1, 40, 41]) {
  for (const wireCount of [-1, 0, 1, 40, 41]) {
    for (let mask = 0; mask < 16; mask++) {
      const [searched, explicit, hide, reveal] = [1, 2, 4, 8].map(bit => Boolean(mask & bit));
      locate(searched, wireCount, lineCount, explicit, hide, reveal);
    }
  }
}

function plan(len) {
  const lines = Array(len).fill('old');
  oracle.pushLocateLine(lines, 'new', 'ordinary');
  const wires = lineWires.get(lines);
  if (wires.length === 0) {
    assert.equal(lines.length, len);
    emit('line_plan', 2, len);
  } else if (wires[0] === 'ordinary') {
    assert.equal(lines.at(-1), 'new');
    emit('line_plan', 0, len);
  } else {
    assert.equal(index(wireKeys, wires[0]), 6);
    emit('line_plan', 1, len);
    emit('more_line', lines.at(-1));
  }
}
for (const len of [0, 1, 38, 39, 40, 41, 42, 100]) plan(len);

function resultLine(path, outcome) {
  const lines = [];
  oracle.pushLocateResult(lines, path, results[outcome]);
  emit('result_line', lines[0], path, outcome);
}
for (const [outcome, name] of results.entries()) {
  emit('result_wire_key', index(wireKeys, oracle.resultWire('', name)), outcome);
  for (const path of ['', '/usr/local/bin/node', '/한글/노드', 'C:\\Program Files\\node.exe', '—\0💡']) {
    resultLine(path, outcome);
  }
}

const prefix = 'No such file or directory:';
const hits = ['node: not found', 'env: node', 'spawn node ENOENT', prefix + ' /usr/bin/node',
  'cannot find node', "'node' is not recognized", 'node 를 찾을 수 없'];
const misses = ['node: not  found', 'env: /node', 'spawn node ENOEN', prefix + '\nnode',
  'cannot find  node', "'node' is not recogniseD", 'node 를 찾을수 없'];
function interpreter(input, expected) {
  const value = oracle.interpreterMissing(new Error(input));
  if (expected !== undefined) assert.equal(value, expected, JSON.stringify(input));
  emit('interpreter_missing', value, input);
}
for (const hit of hits) {
  interpreter(hit, true);
  interpreter(hit.toUpperCase(), true);
  interpreter('로그💡' + hit + '한글', true);
}
for (const miss of misses) interpreter(miss, false);
for (const input of ['', 'ENOENT', 'ſpawn node ENOENT', prefix + ' anode', prefix + ' nodea',
  prefix + ' _node', prefix + ' node_', prefix + ' 1node', prefix + ' node9',
  prefix + '\r\nnode', prefix + '\n\rnode', prefix + ' no\n de']) interpreter(input, false);
for (const neighbor of ['é', '한', '💡', 'ſ', 'K', '\r', '\u2028', '\u2029', '\0']) {
  interpreter(prefix + neighbor + 'NoDe', true);
  interpreter(prefix + ' NODE' + neighbor, true);
  interpreter(prefix + neighbor + 'node' + neighbor, true);
}
interpreter(prefix + '\n' + prefix + ' /node', true);

let rng = Number(seed) >>> 0;
function random(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return Math.floor(rng / 2 ** 32 * n);
}
const fragments = [...hits, ...misses, prefix, 'node', 'NODE', '\n', '\r', 'Kſ', '한글💡', '_', '5', 'x', ' ', ':'];
const fragmentText = () => Array.from({length: random(12)}, () => fragments[random(fragments.length)]).join('');
for (let i = 0; i < Number(count); i++) {
  switch (i % 4) {
    case 0: interpreter(fragmentText()); break;
    case 1: resultLine(fragmentText(), random(results.length)); break;
    case 2: plan(random(81)); break;
    case 3: locate(random(2) === 1, random(7) - 1, random(6), random(2) === 1,
      random(2) === 1, random(2) === 1); break;
  }
}

const midHit = 'x'.repeat(2048) + 'spawn node ENOENT';
const longMiss = 'No such file or directory:' + 'x'.repeat(8192 - prefix.length);
const mediumPath = '/한글/node'.repeat(180);
interpreter(midHit, true);
interpreter(longMiss, false);
resultLine(mediumPath, 5);
smoke('interpreter_missing M', 'interpreter_missing', midHit);
smoke('interpreter_missing L', 'interpreter_missing', longMiss);
smoke('result_line M', 'result_line', mediumPath, 5);
