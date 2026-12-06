// @source src/backend/migrate/work-checkup-extras.ts 20-21
const COUNT_LIMIT = 200;
const NAMES_LIMIT = 8;
// @source src/backend/migrate/work-checkup-extras.ts 35-43
export interface CodexExtFacts {
  /** [[skills.config]]·최상위 skills.config =·[skills] 표 안 config = 중 하나가 있다 */
  skillsConfig: boolean;
  /** [agents]·[agents.이름] 표 안이나 최상위 agents.enabled 가 false 다 */
  agentsOff: boolean;
  /** [features] 표 안이나 최상위 features.hooks 가 false 다 */
  hooksOff: boolean;
  hooks: { count: number; events: string[] };
}
// @source src/backend/migrate/work-checkup-extras.ts 45-84
type TomlMulti = '' | "'''" | '"""';

/**
 * 한 줄을 왼쪽부터 훑는다. 문자열(한 줄·여러 줄) 안 글과 주석은 빼고 나머지만 bare 로 모으며,
 * 문자열 하나는 `""` 자리표시로 남긴다. open 은 줄 시작에 열려 있던 여러 줄 구분자, 결과 open 은 줄 끝의 것
 */
function tomlScan(line: string, open: TomlMulti): { bare: string; open: TomlMulti } {
  let mode = open;
  let bare = '';
  let i = 0;
  while (i < line.length) {
    const ch = line[i];
    if (mode === "'''") {
      if (line.startsWith("'''", i)) { mode = ''; i += 3; } else i += 1;
    } else if (mode === '"""') {
      if (ch === '\\') i += 2;
      else if (line.startsWith('"""', i)) { mode = ''; i += 3; }
      else i += 1;
    } else if (ch === '#') {
      break;
    } else if (line.startsWith("'''", i)) {
      mode = "'''"; bare += '""'; i += 3;
    } else if (line.startsWith('"""', i)) {
      mode = '"""'; bare += '""'; i += 3;
    } else if (ch === '"') {
      bare += '""';
      i += 1;
      while (i < line.length && line[i] !== '"') i += line[i] === '\\' ? 2 : 1;
      i += 1;
    } else if (ch === "'") {
      bare += '""';
      const end = line.indexOf("'", i + 1);
      i = end < 0 ? line.length : end + 1;
    } else {
      bare += ch;
      i += 1;
    }
  }
  return { bare, open: mode };
}
// @source src/backend/migrate/work-checkup-extras.ts 86-107
interface TomlHookGroup { nested: number; inline: number }
interface TomlHookState { group?: TomlHookGroup; inline?: { depth: number; brace: number }; total: number }

/** 묶음 하나를 끝낸다: 처리기 표 수와 인라인 원소 수의 합, 0 이면 1 */
function closeHookGroup(state: TomlHookState): void {
  if (state.group) state.total += (state.group.nested + state.group.inline) || 1;
  delete state.group;
}

/** 인라인 hooks = [ ... ] 의 한 조각을 훑어 최상위 원소(`{`) 수를 묶음에 더한다. 대괄호가 닫히면 끝 */
function feedInlineHooks(state: TomlHookState, bare: string): void {
  const group = state.group;
  const inline = state.inline;
  if (!group || !inline) { delete state.inline; return; }
  for (const ch of bare) {
    if (ch === '[') inline.depth += 1;
    else if (ch === ']') inline.depth -= 1;
    else if (ch === '{') { if (inline.brace === 0) group.inline += 1; inline.brace += 1; }
    else if (ch === '}') inline.brace -= 1;
  }
  if (inline.depth <= 0) delete state.inline;
}
// @source src/backend/migrate/work-checkup-extras.ts 109-167
/** Codex config.toml 글에서 스킬 설정·에이전트 끔·훅 끔·훅 이벤트 이름과 수만 뽑는다(값은 보지 않는다) */
export function codexExtFacts(text: string): CodexExtFacts {
  let skillsConfig = false;
  let agentsOff = false;
  let hooksOff = false;
  const hookState: TomlHookState = { total: 0 };
  const events = new Set<string>();
  // 지금 표 머리. 빈 값이면 최상위
  let table = '';
  let multi: TomlMulti = '';
  for (const raw of text.split(/\r?\n/)) {
    // 여러 줄 문자열 안의 줄은 표 머리·키로 보지 않는다
    const scan = tomlScan(raw, multi);
    const opened = multi;
    multi = scan.open;
    const bare = scan.bare;
    // 인라인 훅 안이면 닫는 줄의 `}]` 도 여기서 센다
    if (hookState.inline) { feedInlineHooks(hookState, bare); continue; }
    // 여러 줄 문자열이 닫히는 줄의 나머지는 표 머리로 보지 않는다
    if (opened !== '') continue;
    if (/^\s*\[\[\s*skills\.config\s*\]\]/.test(bare)) { closeHookGroup(hookState); skillsConfig = true; table = 'skills.config'; continue; }
    const hook = /^\s*\[\[\s*hooks\.([A-Za-z]+)(\.hooks)?\s*\]\]/.exec(bare);
    if (hook) {
      const event = hook[1];
      if (event) events.add(event);
      if (hook[2]) {
        hookState.group ??= { nested: 0, inline: 0 };
        hookState.group.nested += 1;
        table = 'hooks.handler';
      } else {
        closeHookGroup(hookState);
        hookState.group = { nested: 0, inline: 0 };
        table = 'hooks.group';
      }
      continue;
    }
    if (/^\s*\[/.test(bare)) {
      closeHookGroup(hookState);
      const head = /^\s*\[\s*([^[\]]*?)\s*\]\s*$/.exec(bare);
      table = head?.[1] ?? 'other';
      continue;
    }
    if (table === 'hooks.group' && hookState.group) {
      const inlineHooks = /^\s*hooks\s*=(.*)$/.exec(bare);
      if (inlineHooks) {
        hookState.inline = { depth: 0, brace: 0 };
        feedInlineHooks(hookState, inlineHooks[1] ?? '');
      }
    }
    if (table === 'features' && /^\s*hooks\s*=\s*false\s*$/.test(bare)) hooksOff = true;
    if (table === '' && /^\s*features\.hooks\s*=\s*false\s*$/.test(bare)) hooksOff = true;
    if (table === 'skills' && /^\s*config\s*=/.test(bare)) skillsConfig = true;
    if (table === '' && /^\s*skills\.config\s*=/.test(bare)) skillsConfig = true;
    if (/^agents(?:\..+)?$/.test(table) && /^\s*enabled\s*=\s*false\s*$/.test(bare)) agentsOff = true;
    if (table === '' && /^\s*agents\.enabled\s*=\s*false\s*$/.test(bare)) agentsOff = true;
  }
  closeHookGroup(hookState);
  return { skillsConfig, agentsOff, hooksOff, hooks: { count: hookState.total, events: [...events].sort() } };
}
// @source src/backend/migrate/work-checkup-extras.ts 193-199
interface Scan {
  link: boolean;
  problem?: 'unreadable' | 'sensitive';
  count: number;
  more: boolean;
  names: string[];
}
// @source src/backend/migrate/work-checkup-extras.ts 283-287
function packNames(found: string[]): Omit<Scan, 'link'> | undefined {
  if (found.length === 0) return undefined;
  const sorted = [...found].sort();
  return { count: Math.min(sorted.length, COUNT_LIMIT), more: sorted.length > COUNT_LIMIT, names: sorted.slice(0, NAMES_LIMIT) };
}
// @source src/backend/migrate/work-checkup-extras.ts 304-307
function packHooks(hooks: { count: number; events: string[] }): Omit<Scan, 'link'> | undefined {
  if (hooks.count <= 0) return undefined;
  return { count: Math.min(hooks.count, COUNT_LIMIT), more: hooks.count > COUNT_LIMIT, names: [...new Set(hooks.events)].sort().slice(0, NAMES_LIMIT) };
}
// @source src/backend/migrate/work-checkup-extras.ts 311-317
function verdictOf(engines: Array<{ state: CheckupExtState }>): CheckupExtVerdict {
  const reads = engines.filter(item => item.state === 'reads').length;
  if (reads > 0) return reads === engines.length ? 'used' : 'only';
  if (engines.some(item => item.state === 'off')) return 'off';
  if (engines.some(item => item.state === 'unknown')) return 'unknown';
  return 'unread';
}
