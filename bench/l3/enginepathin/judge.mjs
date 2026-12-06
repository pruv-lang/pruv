import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' }, seed: { type: 'string', default: '1' },
  random: { type: 'string', default: '60' },
} });

function pin(file, ranges) {
  const path = 'src/backend/' + file;
  const copy = values['lair-copy'] ?? fileURLToPath(new URL('./_lair', import.meta.url));
  const lines = (!values['lair-copy'] && process.env.LAIR_REPO
    ? execFileSync('git', ['-C', process.env.LAIR_REPO, 'show', 'b7af0679:' + path], { encoding: 'utf8' })
    : readFileSync(join(copy, path), 'utf8')).split(/\r?\n/);
  return ranges.map(([first, expected]) => expected.map((line, i) => {
    assert.equal(lines[first + i - 1], line, path + ':' + (first + i));
    return lines[first + i - 1];
  }).join('\n'));
}

const [semver] = pin("engine-latest.ts", [
  [
    43,
    [
      "function parseSemver(text: string | undefined): SemVer | undefined {",
      "  const match = /^v?(\\d+)\\.(\\d+)\\.(\\d+)(?:-([0-9A-Za-z.-]+))?(?:\\+[0-9A-Za-z.-]+)?$/.exec((text ?? '').trim());",
      "  return match ? { core: [Number(match[1]), Number(match[2]), Number(match[3])], pre: match[4] ? match[4].split('.') : [] } : undefined;",
      "}",
      "",
      "/** semver 비교. 꼬리표가 붙은 판은 같은 숫자의 정식판보다 낮다. 읽지 못하면 undefined. */",
      "export function compareVersions(a: string | undefined, b: string | undefined): number | undefined {",
      "  const left = parseSemver(a);",
      "  const right = parseSemver(b);",
      "  if (!left || !right) return undefined;",
      "  for (let i = 0; i < 3; i++) if (left.core[i] !== right.core[i]) return left.core[i] < right.core[i] ? -1 : 1;",
      "  if (!left.pre.length || !right.pre.length) return left.pre.length === right.pre.length ? 0 : left.pre.length ? -1 : 1;",
      "  for (let i = 0; i < Math.max(left.pre.length, right.pre.length); i++) {",
      "    const x = left.pre[i];",
      "    const y = right.pre[i];",
      "    if (x === undefined) return -1;",
      "    if (y === undefined) return 1;",
      "    if (x === y) continue;",
      "    const xn = /^\\d+$/.test(x);",
      "    const yn = /^\\d+$/.test(y);",
      "    if (xn && yn) return Number(x) < Number(y) ? -1 : 1;",
      "    if (xn !== yn) return xn ? -1 : 1;",
      "    return x < y ? -1 : 1;",
      "  }",
      "  return 0;",
      "}"
    ]
  ]
]);
const [marks, folders, versionLine, beforeMinimum, afterMinimum, pathText] = pin("engine-path-probe.ts", [
  [
    36,
    [
      "const NAME_MARK: Partial<Record<EngineId, RegExp>> = {",
      "  codex: /codex/i,",
      "  claude: /Claude Code/i,",
      "  grok: /grok/i,",
      "  kiro: /kiro/i,",
      "};"
    ]
  ],
  [
    47,
    [
      "const VERSION_FOLDER = [/[\\\\/]versions[\\\\/]v?\\d/i, /[\\\\/]Cellar[\\\\/][^\\\\/]+[\\\\/]v?\\d/, /[\\\\/]releases[\\\\/]v?\\d/i];"
    ]
  ],
  [
    186,
    [
      "    const version = /\\b\\d+\\.\\d+\\.\\d+(?:-[\\w.-]+)?/.exec(output.text)?.[0];"
    ]
  ],
  [
    187,
    [
      "    if (output.code !== 0 || !version) return fail('wrong-program');",
      "    const mark = NAME_MARK[engine];",
      "    if (mark && !mark.test(output.text)) return fail('wrong-program');"
    ]
  ],
  [
    191,
    [
      "    if (minimum && (compareVersions(version, minimum) ?? -1) < 0) return fail('too-old', { version, minimum });",
      "    const warn = VERSION_FOLDER.some(pattern => pattern.test(chosen));",
      "    return { ok: true, binary, version, ...(warn ? { warning: 'version-folder' as const } : {}) };"
    ]
  ],
  [
    200,
    [
      "export function enginePathText(reason: EnginePathReason | 'version-folder', vars: { name: string; path?: string; version?: string; minimum?: string; env?: string; cause?: string }): { text: string; textI18n: WireText } {",
      "  const { name } = vars;",
      "  const cause = vars.cause ?? '';",
      "  const path = vars.path ?? '';",
      "  const version = vars.version ?? '';",
      "  const minimum = vars.minimum ?? '';",
      "  const env = vars.env ?? '';",
      "  // 인자는 문구가 쓰는 자리만 싣는다(전송 글은 자리와 인자가 어긋나면 받은 문장을 그대로 보인다).",
      "  switch (reason) {",
      "    case 'missing': return { text: `이 경로에 파일이 없어(${path}). 경로를 확인한 뒤 다시 시도해 줘.`, textI18n: wire('wireEngine.path.reason.missing', { path }) };",
      "    case 'directory': return { text: `이 경로는 폴더이거나 앱 묶음(.app)이야(${path}). 실행 파일 자체를 골라 줘.`, textI18n: wire('wireEngine.path.reason.directory', { path }) };",
      "    case 'broken-link': return { text: `이 경로는 끊어진 링크야(${path}). 링크가 가리키는 파일이 있는지 확인해 줘.`, textI18n: wire('wireEngine.path.reason.brokenLink', { path }) };",
      "    case 'not-executable': return { text: `이 파일에는 실행 권한이 없어(${path}). 실행할 수 있는 파일을 골라 줘.`, textI18n: wire('wireEngine.path.reason.notExecutable', { path }) };",
      "    case 'windows-exe': return { text: `Windows 에서는 .exe 파일이 필요해(${path}). 명령 셈 옆의 npm 패키지에서 실제 실행 파일을 찾지 못했어.`, textI18n: wire('wireEngine.path.reason.windowsExe', { path }) };",
      "    case 'wrong-program': return { text: `이 파일은 ${name}이 아니거나 버전 출력을 읽지 못했어(${path}).`, textI18n: wire('wireEngine.path.reason.wrongProgram', { name, path }) };",
      "    case 'too-old': return { text: `이 ${name} 버전(${version})이 최소 버전(${minimum})보다 낮아. 업데이트한 파일을 골라 줘.`, textI18n: wire('wireEngine.path.reason.tooOld', { name, version, minimum }) };",
      "    case 'installing': return { text: `${name}을 설치하거나 업데이트하는 중이라 지금은 실행 파일을 바꿀 수 없어. 끝난 뒤 다시 시도해 줘.`, textI18n: wire('wireEngine.path.reason.installing', { name }) };",
      "    case 'env-locked': return { text: `환경 변수 ${env}로 지정돼 있어 여기서 바꿀 수 없어.`, textI18n: wire('wireEngine.path.reason.envLocked', { env }) };",
      "    case 'not-absolute': return { text: `전체 경로를 넣어 줘(${path}). 예: /usr/local/bin/claude 또는 D:\\\\tools\\\\claude.exe`, textI18n: wire('wireEngine.path.reason.notAbsolute', { path }) };",
      "    case 'write-failed': return { text: `설정 파일을 쓰지 못해 저장하지 않았어. ${cause}`, textI18n: wire('wireEngine.path.reason.writeFailed', { cause }) };",
      "    case 'version-folder': return { text: '이 경로는 버전 폴더 안이라 업데이트 뒤에 끊길 수 있어. 가능하면 업데이트해도 바뀌지 않는 경로(예: 링크)를 골라 줘.', textI18n: wire('wireEngine.path.warning.versionFolder') };",
      "  }",
      "}"
    ]
  ]
]);

// Assert the source first, then strip types and apply the inherited enginever KD rules.
const compareVersions = new Function(semver
  .replaceAll('export ', '').replaceAll(': string | undefined', '')
  .replace(/: (?:SemVer|number) \| undefined/g, '')
  .replace("(text ?? '').trim()", "(text ?? '').replace(/^[\\x09-\\x0d ]+|[\\x09-\\x0d ]+$/g, '')")
  .replaceAll('(\\d+)', '(\\d{1,15})')
  .replace('Number(x) < Number(y)', 'BigInt(x) < BigInt(y)')
  + '\nreturn compareVersions;')();

const oracle = new Function('wire', 'compareVersions', [
  marks.replace(': Partial<Record<EngineId, RegExp>>', ''),
  folders,
  pathText.replace(/^export function [^\n]+/, 'function enginePathText(reason, vars) {'),
  'function verdict(output, engine, chosen, minimum) {',
  '  const binary = chosen;',
  '  const fail = reason => ({ ok: false, reason });',
  versionLine, beforeMinimum, afterMinimum.replace(' as const', ''),
  '}',
  'return { NAME_MARK, VERSION_FOLDER, enginePathText, verdict };',
].join('\n'))(() => ({}), compareVersions);

const pattern = new Function('return ' + versionLine.split(' = ')[1].split('.exec')[0])();
const ids = [undefined, 'codex', 'claude', 'grok', 'kiro'];
const reasons = ['missing', 'directory', 'broken-link', 'not-executable', 'windows-exe',
  'wrong-program', 'too-old', 'installing', 'env-locked', 'not-absolute', 'write-failed', 'version-folder'];
const keys = ['name', 'path', 'version', 'minimum', 'env', 'cause'];
const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

function add(op, label, args, expected) {
  const fields = args.map(arg => typeof arg === 'string' ? hex(arg) : Number(arg));
  cases.push({ label: op + '/' + label, input: [op, ...fields].join(' '), expected: String(expected) });
}
function span(label, text) {
  const m = pattern.exec(text);
  const s = m ? Buffer.byteLength(text.slice(0, m.index)) : 0;
  add('version_span', label, [text], [Number(Boolean(m)), s, s + Buffer.byteLength(m?.[0] ?? '')].join(' '));
}
function cmp(label, version, minimum) {
  add('version_cmp', label, [version, minimum], compareVersions(version, minimum) ?? 2);
  add('version_too_old', label, [version, minimum],
    Number(Boolean(minimum && (compareVersions(version, minimum) ?? -1) < 0)));
}
function mark(label, engine, text) {
  add('name_mark_ok', label, [engine, text], Number(oracle.NAME_MARK[ids[engine]]?.test(text) ?? true));
}
function folder(label, path) {
  add('folder_warn', label, [path], Number(oracle.VERSION_FOLDER.some(pattern => pattern.test(path))));
}
function verdict(label, ok, engine, text, chosen, minimum) {
  const result = oracle.verdict({ code: ok ? 0 : 1, text }, ids[engine], chosen, minimum);
  add('probe_verdict', label, [ok, engine, text, chosen, minimum],
    result.ok ? Number(Boolean(result.warning)) : { 'too-old': 3, 'wrong-program': 2 }[result.reason]);
}
function message(label, reason, args) {
  const vars = Object.fromEntries(keys.map((name, i) => [name, args[i]]));
  add('path_text', label, [reason, ...args], hex(oracle.enginePathText(reasons[reason], vars).text));
}

const big = length => '9'.repeat(length);
const paths = ['/a/versions/1.2.3/bin', '\\versions\\v1', '/VERSIONS/V1',
  '/x/Cellar/claude/1.0/bin', '/x/Cellar//1', '/x/Cellar/claude/V1', '/x/Cellar/claude/v1/',
  '/x/cellar/claude/v1', '/a/releases/x', '/a/versions/', 'C:\\a\\RELEASES\\V3\\', 'versions/1'];
paths.forEach((path, i) => folder(i, path));
[
  '', 'before 1.2.3 after', 'v1.2.3', 'x1.2.3', '_1.2.3', '1.2.3.4', '1.2', '1.2.', '1..2.3',
  '1.2.3-', '1.2.3-beta.1+x', '1.2.3-é', 'é1.2.3', '한1.2.3', '😀1.2.3😀',
  'bad 1.2 then 2.3.4 or 5.6.7', 'out\r\n1.2.3\r\n', ...[15, 16, 40].map(n => big(n) + '.2.3'),
].forEach((text, i) => span(i, text));
[
  ['1.2.3', ''], ['bad', '1.2.0'], ['1.2.3', 'bad'], ['1.2.3', '1.2.4'],
  [' \tv01.2.3+abc\r\n', '1.2.3'], ['1.2.3-beta.2', '1.2.3-beta.10'],
  ['1.2.3-beta', '1.2.3'], ['\u00a01.2.3', '1.2.3'],
  ['1.2.3-9007199254740992', '1.2.3-9007199254740993'],
  ...[15, 16, 40].map(n => [big(n) + '.2.3', '1.2.3']),
  ['1.' + big(16) + '.3', '1.2.3'], ['1.2.3', '1.2.' + big(16)],
].forEach(([a, b], i) => cmp(i, a, b));
[
  [0, ''], [1, '한 CoDeX'], [2, 'cLaUdE cOdE'], [2, 'Claude  Code'], [3, 'GrOk'],
  [3, 'groK'], [4, 'Kiro'], [4, 'kıro'], [4, '😀 KIRO'], [99, 'other'],
].forEach(([engine, text], i) => mark(i, engine, text));
[
  [true, 1, '😀 CoDeX 1.2.3', '/bin/codex', '1.2.3'],
  [true, 1, 'CoDeX 1.2.3', paths[0], ''],
  [false, 1, 'CoDeX 1.2.3', paths[0], '2.0.0'],
  [true, 1, 'CoDeX v1.2.3', paths[0], ''],
  [true, 2, 'Claude  Code 1.2.3', paths[0], '2.0.0'],
  [true, 2, 'Claude Code 1.2.3-beta.1+x', paths[0], '1.2.3'],
  [true, 0, '1.2.3-x_y', '', '1.0.0'],
  [true, 0, big(40) + '.1.2', paths[0], '1.0.0'],
  [true, 0, big(40) + '.1.2', paths[0], ''],
].forEach((args, i) => verdict(i, ...args));
for (const reason of reasons.keys()) {
  message('empty/' + reason, reason, keys.map(() => ''));
  message('long/' + reason, reason, keys.map(name => name + '한😀é\r\n\0'.repeat(96)));
}

const count = Number(values.random);
const seed = Number(values.seed);
assert.ok(Number.isSafeInteger(count) && count >= 0 && Number.isSafeInteger(seed));
let state = seed >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const choose = list => list[pick(list.length)];
const randomVersion = () => [pick(4), pick(10), pick(20)].join('.') + choose(['', '-a', '-b.2', '-a_1', '+build']);
for (let i = 0; i < count; i++) {
  const label = 'random/' + i;
  const version = randomVersion();
  const engine = pick(5);
  const text = choose(['é', '한', '😀 ', 'v', 'x', '_', '\r\n']) + version +
    ' ' + choose(['1.2.3', ids[engine]?.toUpperCase() ?? '', 'Claude Code']);
  const minimum = choose(['', randomVersion(), '1.2.3']);
  switch (i % 6) {
    case 0: span(label, text); break;
    case 1: cmp(label, version, minimum); break;
    case 2: mark(label, engine, text); break;
    case 3: folder(label, choose(paths) + choose(['', '5', '/5', '한'])); break;
    case 4: verdict(label, pick(4) !== 0, engine, text, choose(paths), minimum); break;
    case 5: message(label, pick(reasons.length), [text, choose(paths), version, minimum, '환경', '😀']); break;
  }
}
process.stdout.write(JSON.stringify(cases) + '\n');
