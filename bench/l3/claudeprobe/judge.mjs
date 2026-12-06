import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, seed, randomCount] = process.argv.slice(2);
const excerpts = [
  [
    24,
    [
      "export const MINIMUM_VERSION = [2, 1, 280] as const;"
    ]
  ],
  [
    28,
    [
      "type RecordValue = Record<string, unknown>;",
      "function object(value: unknown): RecordValue | undefined {",
      "  return value !== null && typeof value === 'object' && !Array.isArray(value) ? value as RecordValue : undefined;",
      "}",
      "function asError(value: unknown): Error { return value instanceof Error ? value : new Error(String(value)); }"
    ]
  ],
  [
    48,
    [
      "const ACCOUNT_STRIP = /^(ANTHROPIC_.*|CLAUDE_CODE_OAUTH_TOKEN|CLAUDE_CODE_USE_BEDROCK|CLAUDE_CODE_USE_VERTEX|CLAUDE_CONFIG_DIR)$/i;"
    ]
  ],
  [
    54,
    [
      "export function claudeEnvironment(account?: AccountRef, model?: string): NodeJS.ProcessEnv {",
      "  const env = { ...process.env };",
      "  for (const key of Object.keys(env)) {",
      "    if (/^LAIR_(SESSION_ID|PARENT_SESSION_ID|DELEG_.*)$/.test(key) || key === 'CLAUDECODE' || key === 'CLAUDE_CODE_ENTRYPOINT') delete env[key];",
      "    else if (account && ACCOUNT_STRIP.test(key)) delete env[key];",
      "    // 이 컴퓨터 모델은 엔진 기본 압축 기준을 쓴다. 바깥 환경의 비율 덮어쓰기가 넘어오면 작은 문맥에서 압축이 되풀이된다(B-909 감사 5).",
      "    else if (key.toUpperCase() === 'CLAUDE_AUTOCOMPACT_PCT_OVERRIDE' && account?.provider?.config.kind === 'local') delete env[key];",
      "  }",
      "  if (account) env.CLAUDE_CONFIG_DIR = account.home;",
      "  // 연결 계정(docs/notes/provider-accounts-2026-10-03.md D3): 추가 계정 환경 위에 키·주소·배경 작업 모델만 더한다. 요청·압축·요약·모델 목록이 같은 준비를 쓴다.",
      "  if (account?.provider) Object.assign(env, claudeProviderEnv(model ? { ...account.provider, model } : account.provider));",
      "  // Finder로 켠 앱에서도 npm으로 설치한 Claude Code가 node를 찾게 한다(docs/notes/packaging-2026-09-24.md 7번).",
      "  const result = withEngineFolders(env, [join(homedir(), '.claude', 'local')], engineShellPrefix('claude'));",
      "  // PowerShell 도구는 명령마다 powershell.exe 를 띄워 저사양 Windows 에서 요청당 CPU 가 3~4배 든다(B-368, 사용자 결정 10-29). Git Bash 가 있을 때만 끈다.",
      "  // Git Bash 가 없는 PC 에서 0 을 걸면 쓸 셸이 없어 Claude 가 바로 실패하므로 확실할 때만 건다. 사용자가 직접 정한 값은 건드리지 않는다.",
      "  // https://code.claude.com/docs/en/tools-reference#powershell-tool",
      "  // Windows 환경변수 이름은 대소문자를 가리지 않으므로 claude_code_use_powershell_tool 같은 다른 표기의 사용자 값도 본다.",
      "  const userSetPowerShell = Object.keys(result).some(name => name.toLowerCase() === 'claude_code_use_powershell_tool' && result[name]);",
      "  if (process.platform === 'win32' && !userSetPowerShell && hasGitBash(result)) result.CLAUDE_CODE_USE_POWERSHELL_TOOL = '0';",
      "  return result;",
      "}",
      "",
      "/** 마지막 판정 하나만 기억한다. 엔진 실행마다 불려 PATH·CLAUDE_CODE_GIT_BASH_PATH 가 같으면 디스크를 다시 보지 않는다. */",
      "let gitBashMemo: { key: string; found: boolean } | undefined;",
      "function hasGitBash(env: NodeJS.ProcessEnv): boolean {",
      "  const pathKey = Object.keys(env).find(name => name.toLowerCase() === 'path');",
      "  const pathValue = pathKey ? env[pathKey] ?? '' : '';",
      "  const configured = env.CLAUDE_CODE_GIT_BASH_PATH ?? '';",
      "  const key = `${pathValue}\\0${configured}`;",
      "  if (gitBashMemo?.key === key) return gitBashMemo.found;",
      "  let found = false;",
      "  if (configured) found = existsSync(configured);",
      "  else {",
      "    for (const folder of pathValue.split(delimiter)) {",
      "      if (!folder || !existsSync(join(folder, 'git.exe'))) continue;",
      "      found = existsSync(join(folder, '..', 'bin', 'bash.exe')) || existsSync(join(folder, 'bash.exe'));",
      "      break;",
      "    }",
      "  }",
      "  gitBashMemo = { key, found };",
      "  return found;",
      "}"
    ]
  ],
  [
    102,
    [
      "export function silentTurnEnvironment(env: NodeJS.ProcessEnv, languageName: string | undefined, language: InstructionLanguage): NodeJS.ProcessEnv {",
      "  return languageName ? { ...env, CLAUDE_CODE_SILENT_TURN_REMINDER_TEXT: engineText(ENGINE_TEXT.silentTurn, language).silentTurn(languageName) } : env;",
      "}"
    ]
  ],
  [
    106,
    [
      "function parseVersion(text: string): number[] | null {",
      "  const match = /(\\d+)\\.(\\d+)\\.(\\d+)/.exec(text);",
      "  return match ? match.slice(1, 4).map(Number) : null;",
      "}",
      "function older(version: number[], minimum: readonly number[]): boolean {",
      "  for (let index = 0; index < minimum.length; index++) {",
      "    if (version[index] !== minimum[index]) return version[index] < minimum[index];",
      "  }",
      "  return false;",
      "}"
    ]
  ],
  [
    184,
    [
      "function claudeDefaultName(description: string | undefined): string | undefined {",
      "  const first = description?.split(' · ')[0]?.trim() ?? '';",
      "  const current = /^([A-Z][A-Za-z]+) (\\d+(?:\\.\\d+)*)\\b/.exec(first) ?? /\\b([A-Z][A-Za-z]+) (\\d+(?:\\.\\d+)*)\\b/.exec(first);",
      "  return current ? `${current[1]} ${current[2]}` : undefined;",
      "}"
    ]
  ],
  [
    190,
    [
      "export function claudeModelLabel(id: string, displayName: string | undefined, description: string | undefined): string {",
      "  const name = displayName?.trim() || id;",
      "  if (id === 'default') {",
      "    const current = claudeDefaultName(description);",
      "    return current ? `기본 모델(${current})` : name;",
      "  }",
      "  const first = description?.split(' · ')[0]?.trim() ?? '';",
      "  const lead = /^([A-Z][A-Za-z]+) (\\d+(?:\\.\\d+)*)\\b/.exec(first);",
      "  if (!lead || /[A-Za-z] \\d+(?:\\.\\d+)*(?=$|[\\s)])/.test(name)) return name;",
      "  const at = name.toLowerCase().indexOf(lead[1].toLowerCase());",
      "  return at < 0 ? name : `${name.slice(0, at + lead[1].length)} ${lead[2]}${name.slice(at + lead[1].length)}`;",
      "}"
    ]
  ],
  [
    204,
    [
      "function claudeModelLabelI18n(id: string, description: string | undefined): WireText | undefined {",
      "  if (id !== 'default') return undefined;",
      "  const current = claudeDefaultName(description);",
      "  return current ? wire('wireEngine.model.defaultNamed', { name: current }) : undefined;",
      "}"
    ]
  ],
  [
    216,
    [
      "const DEFAULT_MODEL_LIMIT = 16;",
      "const defaultModelValue = new Map<string, string>();",
      "const accountKey = (account?: AccountRef): string => `${account?.id ?? ''}\\0${account?.home ?? ''}`;",
      "",
      "function rememberDefaultModel(account: AccountRef | undefined, models: readonly EngineModel[]): void {",
      "  const name = claudeDefaultName(models.find(model => model.id === 'default')?.note)?.toLowerCase();",
      "  const value = name ? models.find(model => model.id !== 'default' && model.label.trim().toLowerCase() === name)?.id : undefined;",
      "  const key = accountKey(account);",
      "  defaultModelValue.delete(key);",
      "  if (!value) return;",
      "  // 지운 계정의 항목이 남지 않게 가장 오래 확인한 것부터 버려 DEFAULT_MODEL_LIMIT 안에 둔다(B-932 감사 필수 1). 버린 계정은 다음 확인 때 다시 채운다.",
      "  if (defaultModelValue.size >= DEFAULT_MODEL_LIMIT) defaultModelValue.delete(defaultModelValue.keys().next().value as string);",
      "  defaultModelValue.set(key, value);",
      "}"
    ]
  ],
  [
    232,
    [
      "function claudeRunModel(model: string, account?: AccountRef): string {",
      "  return model === 'default' ? defaultModelValue.get(accountKey(account)) ?? model : model;",
      "}"
    ]
  ],
  [
    240,
    [
      "async function handshake(binary: string, signal?: AbortSignal, account?: AccountRef): Promise<Handshake> {",
      "  let found: Handshake | undefined;",
      "  let refused: string | undefined;",
      "  await runChild(binary, ['-p', '--output-format', 'stream-json', '--verbose', '--input-format', 'stream-json', '--permission-prompt-tool', 'stdio',",
      "    '--strict-mcp-config', '--settings', JSON.stringify(channelSettings(undefined, account?.home))], signal,",
      "    (line, end) => {",
      "      let message: RecordValue | undefined;",
      "      try { message = object(JSON.parse(line)); } catch { return; }",
      "      if (message?.type !== 'control_response') return;",
      "      const response = object(message.response);",
      "      if (response?.request_id !== 'lair-inspect') return;",
      "      if (response.subtype === 'error') refused = typeof response.error === 'string' ? response.error : '초기화를 거절했어.';",
      "      else {",
      "        const body = object(response.response) ?? {};",
      "        const rawModels = Array.isArray(body.models) ? body.models : [];",
      "        const models = rawModels.map(item => {",
      "          const model = object(item);",
      "          const id = typeof model?.value === 'string' ? model.value : typeof item === 'string' ? item : '';",
      "          const note = typeof model?.description === 'string' && model.description.trim() ? model.description.trim().slice(0, 200) : undefined;",
      "          const label = claudeModelLabel(id, typeof model?.displayName === 'string' ? model.displayName : undefined, note).slice(0, 80);",
      "          // 생각 강도는 supportsEffort가 참이고 단계 목록이 있을 때만 싣는다(docs/notes/effort-approval-2026-10-01.md 1.1).",
      "          const levels = model?.supportsEffort === true && Array.isArray(model.supportedEffortLevels)",
      "            ? model.supportedEffortLevels.filter((level): level is string => typeof level === 'string' && level.length >= 1 && level.length <= 40).slice(0, 12) : [];",
      "          const labelI18n = claudeModelLabelI18n(id, note);",
      "          // 빠른 모드는 supportsFastMode 가 참인 모델에만 속도 등급 'fast' 로 싣는다(docs/notes/speed-delegation-claude-fast-2026-10-28.md D1).",
      "          const fast = model?.supportsFastMode === true ? [{ id: 'fast', label: 'Fast', descriptionI18n: wire('wireEngine.speed.claudeFast') }] : [];",
      "          return { id, label, ...(labelI18n ? { labelI18n } : {}), ...(note ? { note } : {}), ...(levels.length ? { efforts: levels.map(value => ({ value })) } : {}), ...(fast.length ? { speeds: fast } : {}) };",
      "        }).filter(model => model.id && model.id.length <= 120).slice(0, 40);",
      "        found = { account: object(body.account), models };",
      "      }",
      "      end();",
      "    },",
      "    stdin => { stdin.write(`${JSON.stringify({ type: 'control_request', request_id: 'lair-inspect', request: { subtype: 'initialize' } })}\\n`); },",
      "    claudeEnvironment(account));",
      "  if (refused) throw new WireError(wire('wireEngine.claude.initRefused', { reason: refused }), `Claude Code가 초기화를 거절했어. ${refused}`);",
      "  if (!found) throw new WireError(wire('wireEngine.claude.initNoReply'), 'Claude Code가 초기화에 응답하지 않았어.');",
      "  return found;",
      "}"
    ]
  ],
  [
    297,
    [
      "async function inspectClaude(signal?: AbortSignal, account?: AccountRef): Promise<EngineInfo> {",
      "  const minimumVersion = MINIMUM_VERSION.join('.');",
      "  // 판 출력 원문의 판(꼬리표 포함)과 채널은 읽은 뒤 모든 결과에 남긴다(docs/notes/engine-update-2026-10-03.md U3).",
      "  const raw: Partial<EngineInfo> = {};",
      "  const info = (state: EngineState, detail: string, extra: Partial<EngineInfo> = {}): EngineInfo => ({",
      "    available: state === 'ready' || state === 'usage-limit' || state === 'unknown',",
      "    state, detail, minimumVersion, checkedAt: new Date().toISOString(), ...raw, ...extra,",
      "  });",
      "  let binary: string;",
      "  try { binary = await findClaudeBinary(); }",
      "  catch (error) {",
      "    const choice = engineChoice('claude');",
      "    const locate = locateView(choice);",
      "    const detailI18n = choice?.detailI18n;",
      "    if (choice?.explicitUnusable || choice?.hideInstall) return { ...info('unknown', choice.detail, { locate, detailI18n }), available: false };",
      "    return info('missing', choice?.detail ?? asError(error).message, { locate, detailI18n });",
      "  }",
      "  let output: string;",
      "  try { output = await readVersion(binary, signal); }",
      "  catch (error) {",
      "    if (signal?.aborted) throw error;",
      "    try {",
      "      const retried = await retryInterpreter('claude', error, () => readVersion(binary, signal));",
      "      if (retried === undefined) return info('unknown', `Claude Code 버전을 확인하지 못했어. ${asError(error).message} 고른 경로: ${binary}`, { detailI18n: wire('wireEngine.detail.versionFailed', { name: 'Claude Code', ...wireReason(error), path: binary }) });",
      "      output = retried;",
      "    } catch (again) {",
      "      if (signal?.aborted) throw again;",
      "      return info('unknown', `Claude Code 버전을 확인하지 못했어. ${asError(again).message} 고른 경로: ${binary}`, { detailI18n: wire('wireEngine.detail.versionFailed', { name: 'Claude Code', ...wireReason(again), path: binary }) });",
      "    }",
      "  }",
      "  const parsed = parseVersion(output);",
      "  if (!parsed) {",
      "    const first = output.split('\\n')[0]?.slice(0, 200);",
      "    return info('unknown', `Claude Code 버전 형식을 알 수 없어. ${first || '빈 응답'}`, { detailI18n: first ? wire('wireEngine.detail.versionFormat', { name: 'Claude Code', output: first }) : wire('wireEngine.detail.versionFormatEmpty', { name: 'Claude Code' }) });",
      "  }",
      "  const version = parsed.join('.');",
      "  const full = /\\d+\\.\\d+\\.\\d+(?:-[0-9A-Za-z.-]+)?/.exec(output)?.[0];",
      "  if (full) raw.versionFull = full;",
      "  if (older(parsed, MINIMUM_VERSION)) {",
      "    return info('unsupported-version', `지원하지 않는 Claude Code 버전이야(${version}). ${minimumVersion} 이상으로 업데이트해 줘.`, { version, detailI18n: wire('wireEngine.detail.unsupported', { name: 'Claude Code', version, minimum: minimumVersion }) });",
      "  }",
      "  // 연결 계정은 설치와 판만 본다. 로그인·구독 확인은 하지 않고(상태 글은 실행부가 정한다), API 키 계정만 엔진이 알리는 모델 목록을 받는다.",
      "  if (account?.provider && (account.provider.config.kind !== 'api-key' || account.provider.versionOnly)) return info('ready', `Claude Code ${version}`, { version });",
      "  let found: Handshake;",
      "  try { found = await handshake(binary, signal, account); }",
      "  catch (error) {",
      "    if (signal?.aborted) throw error;",
      "    return info('unknown', `Claude Code ${version} · 계정 상태를 확인하지 못했어. ${asError(error).message}`, { version, detailI18n: wire('wireEngine.detail.accountUnknown', { head: `Claude Code ${version}`, ...wireReason(error) }) });",
      "  }",
      "  rememberDefaultModel(account, found.models);",
      "  const profile = found.account;",
      "  const email = typeof profile?.email === 'string' ? profile.email : undefined;",
      "  const plan = typeof profile?.subscriptionType === 'string' ? profile.subscriptionType : undefined;",
      "  const provider = typeof profile?.apiProvider === 'string' ? profile.apiProvider : 'firstParty';",
      "  const models = found.models.length ? { models: found.models } : {};",
      "  if (account?.provider) return info('ready', `Claude Code ${version}`, { version, account: { kind: 'api-key' }, ...models });",
      "  if (email || plan) {",
      "    if (await claudeSignedOut(binary, signal, account)) {",
      "      const signedOutText = wire('wireEngine.detail.loginSignedOut', { head: `Claude Code ${version}` });",
      "      return info('login-required', wireKo(signedOutText), { version, account: { kind: 'none' }, detailI18n: signedOutText, ...models });",
      "    }",
      "    return info('ready', `Claude Code ${version} · ${plan ?? 'Claude'}${email ? ` · ${email}` : ''}`, { version, account: { kind: 'claude', email, plan }, detailI18n: wire('wireEngine.detail.readyWho', { head: `Claude Code ${version}`, who: `${plan ?? 'Claude'}${email ? ` · ${email}` : ''}` }), ...models });",
      "  }",
      "  if (provider !== 'firstParty') {",
      "    return info('ready', `Claude Code ${version} · ${provider}`, { version, account: { kind: provider === 'bedrock' ? 'bedrock' : 'other' }, detailI18n: wire('wireEngine.detail.readyWho', { head: `Claude Code ${version}`, who: provider }), ...models });",
      "  }",
      "  // 추가 계정은 호스트의 API 키를 물려받지 않는다. 로그인은 설정의 계정 줄에서 한다(같은 문서 5·6번).",
      "  if (account) return info('login-required', `Claude Code ${version} · 이 계정은 로그인이 필요해. 설정의 계정 줄에서 로그인해 줘.`, { version, account: { kind: 'none' }, detailI18n: wire('wireEngine.detail.loginNeededRow', { head: `Claude Code ${version}` }), ...models });",
      "  if (process.env.ANTHROPIC_API_KEY?.trim()) {",
      "    return info('ready', `Claude Code ${version} · API 키`, { version, account: { kind: 'api-key' }, detailI18n: wire('wireEngine.detail.readyApiKey', { head: `Claude Code ${version}` }), ...models });",
      "  }",
      "  return info('login-required', `Claude Code ${version} · 로그인돼 있지 않아. 터미널에서 claude를 실행해 로그인한 뒤 다시 확인해 줘.`,",
      "    { version, account: { kind: 'none' }, detailI18n: wire('wireEngine.detail.loginNeededClaudeTerminal', { head: `Claude Code ${version}` }), ...models });",
      "}",
      ""
    ]
  ],
  [
    376,
    [
      "async function readClaudeLimits(signal?: AbortSignal, account?: AccountRef): Promise<{ windows: LimitWindow[] }> {",
      "  const binary = await findClaudeBinary();",
      "  let text: string | undefined;",
      "  let failure: unknown;",
      "  try {",
      "    await runChild(binary, ['--safe-mode', '-p', '/usage', '--output-format', 'stream-json', '--verbose', '--tools', '',",
      "      '--no-session-persistence', '--permission-mode', 'dontAsk'], signal, line => {",
      "      let message: RecordValue | undefined;",
      "      try { message = object(JSON.parse(line)); } catch { return; }",
      "      if (message?.type === 'result' && typeof message.result === 'string') text = message.result.slice(0, 20_000);",
      "    }, undefined, claudeEnvironment(account));",
      "  } catch (error) { failure = error; }",
      "  const windows = text ? parseClaudeUsage(text) : [];",
      "  if (windows.length) return { windows };",
      "  if (text && /not logged in|run \\/login/i.test(text)) throw new EngineFailure('로그인 필요', 'auth', undefined, wire('wireEngine.claude.usageLoginNeeded'));",
      "  if (failure) throw asError(failure);",
      "  throw new WireError(wire(text === undefined ? 'wireEngine.claude.usageNoReply' : 'wireEngine.claude.usageFormat'), text === undefined ? 'Claude Code가 사용량 조회에 답하지 않았어' : '사용량 글의 형식을 알 수 없어');",
      "}"
    ]
  ]
];

const pinned = readFileSync(join(lair, 'src/backend/claude-engine.ts'), 'utf8').split(/\r?\n/);
const source = excerpts.flatMap(([start, lines]) => lines.map((line, i) => {
  assert.equal(pinned[start + i - 1], line, 'claude-engine.ts:' + (start + i));
  return line;
})).join('\n');

const host = {};
const glue = `
const process = { env: {}, platform: 'win32' };
const delimiter = ';';
const existsSync = path => host.paths?.has(path) ?? false;
const join = (...segments) => segments.join('/');
const withEngineFolders = env => env;
const homedir = () => '/home';
const engineShellPrefix = () => '';
const claudeProviderEnv = provider => ({ providerSeen: 'yes', providerModel: provider.model });
const engineText = () => ({ silentTurn: name => name });
const ENGINE_TEXT = { silentTurn: 0 };
const channelSettings = () => ({});
const wire = (key, args) => ({ key, args });
const wireKo = () => '';
const wireReason = () => ({});
class WireError extends Error { constructor(detail, text) { super(text); this.detail = detail; } }
class EngineFailure extends Error {}
const findClaudeBinary = async () => 'claude';
const readVersion = async () => host.version;
const claudeSignedOut = async () => host.signedOut;
const parseClaudeUsage = () => host.windows ? [{}] : [];
const runChild = async (binary, args, signal, onLine) => {
  for (const line of host.lines ?? []) onLine(line, () => host.ended++);
  if (host.fail) throw new Error('fake child failure');
};
`;
const oracle = new Function('host', glue + stripTypeScriptTypes(source).replace(/^export /gm, '') +
  '\nreturn { process, parseVersion, older, claudeDefaultName, claudeModelLabel, claudeModelLabelI18n, defaultModelValue, accountKey, rememberDefaultModel, claudeRunModel, claudeEnvironment, hasGitBash, silentTurnEnvironment, handshake, inspectClaude, readClaudeLimits, resetBash: () => { gitBashMemo = undefined; } };')(host);

const cases = [];
const hex = text => Buffer.from(text ?? '').toString('hex') || '-';
const add = (label, args, ...values) => cases.push({
  label, input: [label, ...args.map(v => typeof v === 'boolean' ? +v : v)].join(' '),
  expected: values.map(v => String(typeof v === 'boolean' ? +v : v)),
});
function version(text) {
  const v = oracle.parseVersion(text);
  const full = /\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?/.exec(text);
  const start = full ? Buffer.byteLength(text.slice(0, full.index)) : 0;
  add('parse_version', [hex(text)], ...(v ? [1, ...v, start, start + Buffer.byteLength(full[0])] : [0, 0, 0, 0, 0, 0]));
}
function name(desc, id, display) {
  const found = oracle.claudeDefaultName(desc);
  // Find the exact matched substring in the first field, including word boundaries.
  const field = desc.split(' · ')[0];
  const clean = field.trim();
  const match = found && /\b([A-Z][A-Za-z]+) (\d+(?:\.\d+)*)\b/.exec(clean);
  const from = match ? Buffer.byteLength(field.slice(0, field.length - field.trimStart().length + match.index)) : 0;
  add('default_name', [hex(desc)], from, match ? from + Buffer.byteLength(found) : 0);
  const wire = oracle.claudeModelLabelI18n(id, desc);
  const label = oracle.claudeModelLabel(id, display, desc);
  if (wire) assert.equal(label, '기본 모델(' + wire.args.name + ')');
  add('label_code', [hex(id), hex(desc)], !!wire);
  add('model_label', [hex(id), hex(display), hex(desc)], hex(wire ? oracle.claudeModelLabel(id, display) : label));
}

for (const text of ['', 'v', '0.0.0', '2.1.280', '0002.00001.0280-rc.1', 'é１.2.3',
  '5.5', '.1.2.3', '1.2..3.4.5', '9.3.1 then 1.2.3', 'x999999999999999.0.5',
  '00000000000000000009.1.0', '0.0.999999999999999']) version(text);
for (const desc of ['', 'Opus 5', 'Aa 0', ' Aa 0 ', 'Fable 5.5.1 · Opus 6', 'ABC 5.5word',
  '(currently Opus 5.5)', 'A 5', 'x_Opus 5', 'éOpus 5', 'Opus5', 'Opus  5', 'Opus 5.', 'Opus 5_a · Fable 2',
  'Opus 5.5.1 (reason)', 'Opus 123', 'Other · Opus 5']) {
  for (const id of ['default', 'opus']) {
    for (const display of ['', ' OpUS (1M context) ', 'Opus 5.5', 'Opus 5.5x', 'Opus 1.2.3) Opus', 'ABC/Fable', '🐈Opus']) {
      name(desc, id, display);
    }
  }
}

for (const key of ['LAIR_SESSION_ID', 'LAIR_PARENT_SESSION_ID', 'LAIR_DELEG_', 'CLAUDECODE',
  'CLAUDE_CODE_ENTRYPOINT', 'aNTHROPIC_KEY', 'claude_code_oauth_token', 'CLAUDE_CONFIG_DIR',
  'claude_autocompact_pct_override', 'lair_SESSION_ID', 'HOME']) {
  for (const account of [false, true]) for (const local of [false, true]) {
    oracle.process.env = { [key]: 'fixture' };
    const result = oracle.claudeEnvironment(account ? { home: '/fixture', provider: local ? { config: { kind: 'local' } } : undefined } : undefined);
    const kind = ['LAIR_SESSION_ID', 'LAIR_PARENT_SESSION_ID', 'LAIR_DELEG_', 'CLAUDECODE', 'CLAUDE_CODE_ENTRYPOINT'].includes(key)
      ? 1 : ['aNTHROPIC_KEY', 'claude_code_oauth_token', 'CLAUDE_CONFIG_DIR'].includes(key) ? 2 : key === 'claude_autocompact_pct_override' ? 3 : 0;
    add('env_drop', [kind, account, local], result[key] !== 'fixture');
  }
}
for (const account of [false, true]) for (const provider of [false, true]) for (const model of [false, true]) {
  oracle.process.env = {};
  const result = oracle.claudeEnvironment(account ? { home: '/isolated', provider: provider ? { config: { kind: 'api-key' } } : undefined } : undefined, model ? 'opus' : '');
  add('env_configure', [account], result.CLAUDE_CONFIG_DIR === '/isolated');
  add('env_provider', [account, provider], result.providerSeen === 'yes');
  add('env_provider_model', [account, provider, model], result.providerModel === 'opus');
}
for (const windows of [false, true]) for (const set of [false, true]) for (const bash of [false, true]) {
  oracle.resetBash();
  oracle.process.platform = windows ? 'win32' : 'linux';
  oracle.process.env = { Path: 'a', ...(set ? { claude_code_use_powershell_tool: '1' } : {}) };
  host.paths = new Set(bash ? ['a/git.exe', 'a/../bin/bash.exe'] : []);
  add('powershell_override', [windows, set, bash], oracle.claudeEnvironment().CLAUDE_CODE_USE_POWERSHELL_TOOL === '0');
}
for (const folders of [[], [0], [2], [1, 2], [0, 2], [0, 1], [2, 0]]) {
  for (const configured of [false, true]) for (const exists of [false, true]) {
    oracle.resetBash();
    const path = folders.map((_, i) => 'p' + i).join(';');
    host.paths = new Set(folders.flatMap((f, i) => f === 2 ? ['p' + i + '/git.exe', 'p' + i + '/bash.exe'] : f === 1 ? ['p' + i + '/git.exe'] : []));
    if (exists) host.paths.add('explicit');
    const env = { PaTh: path, PATH: 'ignored', CLAUDE_CODE_GIT_BASH_PATH: configured ? 'explicit' : '' };
    const expected = oracle.hasGitBash(env);
    add('git_bash', [-1, configured, exists, folders.length, ...folders], expected);
    host.paths.clear();
    add('git_bash', [+expected, configured, false, folders.length, ...folders], oracle.hasGitBash(env));
  }
}
for (const lang of [undefined, '', '한국어', ' ']) {
  const env = {};
  add('silent_turn_use', [!lang], oracle.silentTurnEnvironment(env, lang) !== env);
}

const models = [
  { id: 'default', label: 'default', note: 'Currently (Opus 5.5)' },
  { id: 'opus', label: ' OpUS 5.5 ' }, { id: 'alias', label: 'Opus 5.5' },
];
const old = oracle.defaultModelValue;
let accounts = [];
function table(account, modelList, model) {
  const key = oracle.accountKey(account);
  const args = [hex(account.id), hex(account.home), accounts.length, ...accounts.flatMap(a => [hex(a.id), hex(a.home)])];
  const knownValue = accounts.map(a => old.get(oracle.accountKey(a)));
  const run = oracle.claudeRunModel(model, account);
  add('run_model', [hex(model), ...args], model === 'default' && run !== model ? accounts.findIndex(a => oracle.accountKey(a) === key) : -1);
  oracle.rememberDefaultModel(account, modelList);
  const has = old.has(key);
  const order = [...old.keys()].map(k => k === key ? -1 : accounts.findIndex(a => oracle.accountKey(a) === k));
  add('remember_default', [...args, has], ...order);
  for (const [i, row] of [...old.values()].entries()) {
    if (order[i] >= 0) assert.equal(row, knownValue[order[i]]);
  }
  const target = oracle.claudeDefaultName(modelList.find(m => m.id === 'default')?.note)?.toLowerCase();
  const matches = modelList.map(m => +(!!target && m.id !== 'default' && m.label.trim().toLowerCase() === target));
  add('default_value', [matches.length, ...matches], has ? modelList.findIndex(m => m.id === old.get(key)) : -1);
  accounts = order.map(i => i < 0 ? account : accounts[i]);
}
for (let i = 0; i < 18; i++) table({ id: String(i % 3), home: String(i) }, models, 'default');
table({ id: '2', home: '2' }, models, 'default');
table({ id: '2', home: '2' }, [], 'default');
table({ id: '', home: '' }, models, 'sonnet');

const reply = (body, response = {}) => ({ type: 'control_response', response: { request_id: 'lair-inspect', response: body, ...response } });
for (const control of [false, true]) for (const request of [false, true])
  for (const error of [false, true]) for (const errorText of [false, true]) {
    const message = reply({}, { ...(request ? {} : { request_id: 'other' }), subtype: error ? 'error' : 'success', error: errorText ? 'refused' : 2 });
    if (!control) message.type = 'other';
    host.lines = [JSON.stringify(message)];
    host.ended = 0;
    let code;
    try { await oracle.handshake('fake'); code = 1; }
    catch (e) { code = !host.ended ? 0 : e.detail.args.reason === 'refused' ? 2 : 3; }
    add('handshake_reply', [control, request, error, errorText], code);
  }
for (const note of [undefined, 42, '', ' ', '  Opus 5  ']) {
  for (const supports of [undefined, false, true, 'true']) {
    for (const levels of [undefined, 'high', ['high']]) {
      const model = { value: 'opus', description: note, supportsEffort: supports, supportedEffortLevels: levels, supportsFastMode: supports };
      host.lines = [JSON.stringify(reply({ models: [model] }))];
      const [got] = (await oracle.handshake('fake')).models;
      add('handshake_note', [typeof note === 'string', !!String(note ?? '').trim()], !!got.note);
      add('handshake_levels', [supports === true, Array.isArray(levels)], !!got.efforts);
      add('handshake_fast', [supports === true], !!got.speeds);
    }
  }
}
for (const units of [0, 1, 39, 40, 41, 119, 120, 121]) {
  host.lines = [JSON.stringify(reply({ models: ['x'.repeat(units), { value: 'effort', supportsEffort: true, supportedEffortLevels: ['x'.repeat(units)] }] }))];
  const got = await oracle.handshake('fake');
  add('handshake_keep', [units], got.models.length === 2);
  add('handshake_effort', [units], !!got.models.find(m => m.id === 'effort').efforts);
}

for (const version of ['bad', '2.1.279', '2.1.280']) {
  for (const kind of [undefined, 'api-key', 'local']) for (const versionOnly of [false, true]) {
    const account = kind && { home: '/test', provider: { config: { kind }, versionOnly } };
    host.version = version;
    host.lines = [JSON.stringify(reply({}))];
    host.ended = 0;
    const info = await oracle.inspectClaude(undefined, account);
    const code = info.state === 'unknown' ? 0 : info.state === 'unsupported-version' ? 1 : host.ended ? 3 : 2;
    add('inspect_version', [version !== 'bad', version === '2.1.279', !!kind, kind === 'api-key', versionOnly], code);
  }
}
host.version = '2.1.280';
for (const connected of [false, true]) for (const profile of [false, true]) for (const signed of [false, true])
  for (const provider of [0, 1, 2]) for (const extra of [false, true]) for (const key of [false, true]) {
    const account = connected ? { home: '/test', provider: { config: { kind: 'api-key' } } } : extra ? { home: '/test' } : undefined;
    host.lines = [JSON.stringify(reply({ account: { email: profile ? 'fixture' : '', apiProvider: ['firstParty', 'bedrock', 'other'][provider] } }))];
    host.signedOut = signed;
    oracle.process.env = key ? { ANTHROPIC_API_KEY: 'fixture' } : {};
    const info = await oracle.inspectClaude(undefined, account);
    const code = info.account.kind === 'none'
      ? ({ 'wireEngine.detail.loginSignedOut': 5, 'wireEngine.detail.loginNeededRow': 6, 'wireEngine.detail.loginNeededClaudeTerminal': 7 })[info.detailI18n.key]
      : ['none', 'api-key', 'claude', 'bedrock', 'other'].indexOf(info.account.kind);
    add('inspect_account', [connected, profile, signed, provider, extra, key], code);
  }

for (const message of [undefined, '', 'not logged in', 'RUN /LOGIN', 'unreadable'])
  for (const failed of [false, true]) for (const windows of [false, true]) {
    host.lines = message === undefined ? ['{'] : [JSON.stringify({ type: 'result', result: message })];
    host.fail = failed;
    host.windows = windows;
    let code;
    try { await oracle.readClaudeLimits(); code = 0; }
    catch (e) { code = e instanceof Error && e.message === 'fake child failure' ? 2 : e.detail?.key === 'wireEngine.claude.usageNoReply' ? 3 : e.detail ? 4 : 1; }
    add('usage_reply', [!!message && windows, !!message && /not logged in|run \/login/i.test(message), failed, message !== undefined], code);
  }

accounts = accounts.filter(a => old.has(oracle.accountKey(a)));
let state = Number(seed) >>> 0;
function roll(n) { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return Math.floor(state * n / 2 ** 32); }
const pick = values => values[roll(values.length)];
const pieces = ['Opus', 'Fable', 'abc', '_', '·', ' · ', ' ', '\r', ')', '🐈', 'é', '0', '12', '.', '-rc'];
const randomText = () => Array.from({ length: roll(16) }, () => pick(pieces)).join('');
for (let i = 0; i < Number(randomCount); i++) {
  const a = [roll(4), roll(5), roll(500)];
  const b = [roll(4), roll(5), roll(500)];
  add('older', [...a, ...b], oracle.older(a, b));
  version(randomText() + a.join('.') + randomText());
  name(randomText(), pick(['default', 'opus', '']), randomText());
  table({ id: String(roll(4)), home: String(roll(24)) }, roll(3) ? models : [], pick(['default', 'opus']));
}
add('older', [2, 1, 280, 2, 1, 280], oracle.older([2, 1, 280], [2, 1, 280]));
add('older', [2, 1, 279, 2, 1, 280], oracle.older([2, 1, 279], [2, 1, 280]));
// Spec cases for the documented byte and integer policies.
const nbsp = '\u00a0Opus\u00a0';
assert.equal(oracle.claudeModelLabel('opus', nbsp), 'Opus');
add('model_label', [hex('opus'), hex(nbsp), '-'], hex(nbsp));
const kelvin = '\u212aite';
assert.equal(oracle.claudeModelLabel('kite', kelvin, 'Kite 5'), kelvin + ' 5');
add('model_label', [hex('kite'), hex(kelvin), hex('Kite 5')], hex(kelvin));
const huge = '1000000000000000.0.0 followed by 1.2.3';
assert.deepEqual(oracle.parseVersion(huge), [1000000000000000, 0, 0]);
add('parse_version', [hex(huge)], 0, 0, 0, 0, 0, 0);
assert(cases.every(c => !c.expected.includes('undefined')));
process.stdout.write(JSON.stringify(cases));
