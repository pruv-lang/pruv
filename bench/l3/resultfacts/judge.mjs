import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

// Exact decision fragments from src/renderer/result-card.ts at 50cca85c.
const pinned = [
  [
    41,
    [
      "function failureText(kind: FailureKind, engine: EngineId): string {",
      "  const name = engineDisplayName(engine);",
      "  switch (kind) {",
      "    case 'usage-limit': return resultText('result.fail.usageLimit', { name });",
      "    case 'context-window': return resultText('result.fail.contextWindow');",
      "    case 'retry-later': return resultText('result.fail.retryLater', { name });",
      "    case 'auth': return resultText('result.fail.auth', { name });",
      "    case 'policy': return resultText('result.fail.policy', { name });",
      "    case 'sandbox': return resultText('result.fail.sandbox');",
      "    default: return resultText('result.fail.other');",
      "  }",
      "}"
    ]
  ],
  [
    57,
    [
      "function authSettingsPlace(turn: Turn, engine: EngineId): SettingsPlace {",
      "  if (!app.snapshot?.engines?.[engine]?.capabilities?.accounts) return { page: 'engines', row: `row-${engine}` };",
      "  return { page: 'engines', detail: engine, row: engineAccountRowId(engine, turn.execution?.account?.id ?? 'default') };",
      "}"
    ]
  ],
  [
    78,
    [
      "function unfinishedPlan(turn: Turn): string[] {",
      "  const plan = turn.activity?.find(entry => entry.kind === 'plan');",
      "  return (plan?.detail ?? '').split('\\n').filter(line => /^\\[( |>)\\]\\s/.test(line)).map(line => line.slice(4).trim()).filter(Boolean);",
      "}",
      "",
      "function commandFacts(turn: Turn) {",
      "  const commands = (turn.activity ?? []).filter(entry => entry.kind === 'command');",
      "  // 거절한 명령은 실행되지 않았다. 실행한 명령 수에 넣지 않고 따로 센다(docs/notes/result-card-2026-09-24.md 정한 것 7번).",
      "  const declined = commands.filter(entry => entry.status === 'declined');",
      "  // 읽기·검색·목록(action 이 있는 항목)은 실행한 명령 수에서 빼고 따로 센다(docs/BUGS.md B-21).",
      "  const ran = commands.filter(entry => entry.status !== 'declined' && !entry.action);",
      "  const looked = commands.filter(entry => entry.status !== 'declined' && entry.action);",
      "  // 실패는 칩·도구 행과 같은 판정이다. 검색 결과 없음(종료 코드 1)은 넣지 않는다(docs/notes/pc-fixes-2026-10-01.md S).",
      "  return { total: commands.length, ran, looked, failed: failedCommands(turn), declined };",
      "}"
    ]
  ],
  [
    101,
    [
      "export function changedFiles(turn: Turn): CardFile[] {",
      "  const fromResult = (): CardFile[] => (turn.resultFiles ?? []).filter(file => file.source === 'changed')",
      "    .map(file => ({ path: file.path, kind: 'modified' as const, added: 0, removed: 0, counted: false }));",
      "  // 작업 폴더 밖에서 바뀐 파일은 체크포인트·엔진 요약에 없으므로 'changed' 결과 파일 중 목록에 없는 것을 뒤에 덧붙인다.",
      "  const withOutside = (base: CardFile[]): CardFile[] => {",
      "    const have = new Set(base.map(file => file.path));",
      "    return [...base, ...fromResult().filter(file => !have.has(file.path))];",
      "  };",
      "  const listed = turn.checkpoint?.files;",
      "  if (listed) return withOutside(listed.map(file => ({ path: file.path, kind: file.kind, added: file.added ?? 0, removed: file.removed ?? 0, counted: file.added !== undefined && file.removed !== undefined, source: file.source, ...(file.uncertain ? { uncertain: true as const } : {}) })));",
      "  if (turn.changes?.length) return withOutside(turn.changes.map(change => ({ ...change, counted: true })));",
      "  return fromResult();",
      "}"
    ]
  ],
  [
    118,
    [
      "function relative(session: Session, path: string): string {",
      "  const root = session.projectPath.replace(/[\\\\/]+$/, '');",
      "  return path.startsWith(`${root}/`) || path.startsWith(`${root}\\\\`) ? path.slice(root.length + 1) : path;",
      "}"
    ]
  ],
  [
    145,
    [
      "function exitLabel(code: number | undefined): string {",
      "  switch (code) {",
      "    case undefined: return resultText('result.section.exitFailed');",
      "    case 2: return resultText('result.exit.usage');",
      "    case 126: return resultText('result.exit.cannotRun');",
      "    case 127: return resultText('result.exit.notFound');",
      "    case 130: return resultText('result.exit.interrupted');",
      "    case 137: return resultText('result.exit.killed');",
      "    case 143: return resultText('result.exit.terminated');",
      "    default: return resultText('result.exit.error');",
      "  }",
      "}"
    ]
  ],
  [
    167,
    [
      "function planIsLong(text: string): boolean { return text.length > 700 || text.split('\\n').length > 14; }"
    ]
  ]
];
const lines = fs.readFileSync(path.join(process.argv[2], 'src/renderer/result-card.ts'), 'utf8').split('\n');
for (const [start, fragment] of pinned) {
  fragment.forEach((line, i) => assert.equal(lines[start + i - 1], line, `result-card.ts:${start+i}`));
}
const code = pinned.flatMap(([, fragment]) => fragment).join('\n')
  .replace(/^export /gm, '')
  .replace(/: (?:FailureKind|EngineId|Turn|Session|number \| undefined|string\[\]|string|boolean|SettingsPlace|CardFile\[\])(?=[,) {=])/g, '')
  .replaceAll(' as const', '');
const test = pinned.find(([start]) => start === 78)[1][2].match(/filter\(line => (.*?)\)\.map/)[1];
const app = { snapshot: { engines: { test: { capabilities: {} } } } };
const { failureText, authSettingsPlace, unfinishedPlan, commandFacts, changedFiles, relative,
  exitLabel, planIsLong, lineOpen } = new Function('app', 'engineDisplayName', 'resultText',
  'engineAccountRowId', 'failedCommands',
  code + '\nreturn { failureText, authSettingsPlace, unfinishedPlan, commandFacts, changedFiles, relative, exitLabel, planIsLong, lineOpen: line => ' + test + ' };'
)(app, engine => engine, key => key, (engine, account) => `row-${engine}-${account}`, () => []);

const fail = ['usageLimit', 'contextWindow', 'retryLater', 'auth', 'policy', 'sandbox', 'other'];
const exits = ['section.exitFailed', 'exit.usage', 'exit.cannotRun', 'exit.notFound',
  'exit.interrupted', 'exit.killed', 'exit.terminated', 'exit.error'];
const hex = value => Buffer.from(value).toString('hex') || '-';
const flags = rows => rows.map(Number);
const fixtures = JSON.parse(fs.readFileSync(process.argv[3], 'utf8'));

function evaluate([op, ...args]) {
  const [a,b,c] = args;
  switch (op) {
    case 'failure': return [[hex(a)], fail.indexOf(failureText(a, 'test').split('.').at(-1)) + 1];
    case 'auth': {
      app.snapshot.engines.test.capabilities.accounts = a;
      return [[Number(a)], Number(authSettingsPlace({}, 'test').detail === 'test')];
    }
    case 'open': return [[hex(a)], lineOpen(a)];
    case 'unfinished': {
      const activity = [{kind:'command', detail:'[ ] ignored'}, {kind:'plan', detail:a},
        {kind:'plan', detail:'[ ] ignored'}];
      return [[hex(a)], unfinishedPlan({activity}).map(hex)];
    }
    case 'long': return [[hex(a)], planIsLong(a)];
    case 'relative': return [[hex(a), hex(b)], hex(relative({projectPath:b}, a))];
    case 'exit': return [[Number(a), b], exits.indexOf(exitLabel(a ? b : undefined).slice(7))];
    case 'class':
    case 'counts': {
      const rows = op === 'class' ? [[true,a,b]] : a;
      const activity = rows.map(([command, declined, action]) => ({
        kind: command ? 'command' : 'plan', status: declined ? 'declined' : 'completed',
        action: action ? 'read' : undefined,
      }));
      const facts = commandFacts({activity});
      return op === 'class'
        ? [flags([a,b]), facts.declined.length ? 0 : facts.ran.length ? 1 : 2]
        : [[rows.length, ...rows.flatMap(flags)],
            [facts.total, facts.ran.length, facts.looked.length, facts.declined.length]];
    }
    case 'files': {
      const checkpoint = a === null ? undefined : {files: a.map(([path, added, removed]) => ({
        path, added: added ? 0 : undefined, removed: removed ? 0 : undefined,
      }))};
      const changes = b.map(path => ({path}));
      const resultFiles = c.map(([path, changed]) => ({path, source: changed ? 'changed' : 'other'}));
      const turn = {checkpoint, changes, resultFiles};
      const facts = changedFiles(turn);
      // A marked engine change detects fallthrough even for an empty checkpoint list.
      const probe = changedFiles({...turn, changes: [{path: Symbol()}], resultFiles: []});
      const engine = probe.some(file => typeof file.path === 'symbol');
      const source = engine ? (changes.length ? 1 : 2) : 0;
      const baseCount = changedFiles({...turn, resultFiles: []}).length;
      const outside = [];
      let length = baseCount;
      resultFiles.forEach((_, i) => {
        const next = changedFiles({...turn, resultFiles: resultFiles.slice(0, i + 1)}).length;
        if (next > length) outside.push(i);
        length = next;
      });
      return [[Number(a !== null), a?.length ?? 0, ...((a ?? []).flatMap(([path, x, y]) =>
        [hex(path), ...flags([x,y])])), b.length, ...b.map(hex), c.length,
        ...c.flatMap(([path, changed]) => [hex(path), Number(changed)])],
        [source, facts.map(file => file.counted), outside]];
    }
    default: throw new Error(`Unknown case ${op}`);
  }
}

const evaluated = fixtures.map(evaluate);
const outputs = process.argv.slice(4);
if (outputs[0] === '--wire') {
  fs.writeFileSync(outputs[1], evaluated.map(([wire], i) => [fixtures[i][0], ...wire].join(' ')).join('\n') + '\n');
} else {
  console.log(JSON.stringify(outputs.map(file => {
    const got = fs.readFileSync(file, 'utf8').trimEnd().split('\n').map(JSON.parse);
    assert.equal(got.length, fixtures.length);
    let differences = 0;
    const examples = [];
    evaluated.forEach(([, expected], i) => {
      if (JSON.stringify(expected) !== JSON.stringify(got[i])) {
        differences++;
        if (examples.length < 5) examples.push({case: fixtures[i], expected, got: got[i]});
      }
    });
    return {differences, examples};
  })));
}
