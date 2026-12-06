// @source src/shared/requests/migrate.ts 697
export const MEMORY_PASTE_APPS = ['chatgpt', 'claude', 'gemini', 'copilot', 'perplexity', 'other'] as const;

// @source src/backend/migrate/work-run.ts 75-140
const CODE_BY_ERROR_CODE: Record<string, MigrateItemCode> = {
  'no-workspace': 'no-workspace', 'broad-scope-consent': 'folder-broad', 'broad-scope-ai': 'folder-broad', 'folder-missing': 'folder-missing',
};
const CODE_BY_KEY: Record<string, MigrateItemCode> = {
  'wireWork.folder.trustRequired': 'folder-outside',
  'wireWork.folder.broadConsent': 'folder-broad',
  'wireWork.folder.broadAi': 'folder-broad',
  'wireWork.workspace.noneChosen': 'no-workspace',
  'wireRequests.service.projectLimit': 'project-limit',
  'wireWork.engineImport.notFound': 'not-found',
  'wireWork.engineImport.sourceUnknown': 'not-found',
  'wireWork.engineImport.codexUnsupported': 'codex-unsupported',
  'wireWork.engineImport.grokExists': 'grok-exists',
  'wireWork.engineImport.grokLoadFailed': 'grok-load-failed',
  'wireWork.engineImport.timeout': 'timeout',
  'wireWork.engineImport.engineMissing': 'engine-missing',
  'wireWork.engineImport.readFailed': 'read-failed',
  'wireWork.engineImport.busy': 'busy',
  'wireWork.engineImport.folder': 'folder-refused',
};
const ENGINE_IMPORT_CODES: Record<string, MigrateItemCode> = {
  'not-found': 'not-found', 'codex-unsupported': 'codex-unsupported', 'grok-exists': 'grok-exists', 'grok-load-failed': 'grok-load-failed',
  'timeout': 'timeout', 'engine-missing': 'engine-missing', 'read-failed': 'read-failed',
};
/** 사람의 손이 있으면 이어 갈 수 있는 까닭 */
const NEEDS_ACTION: ReadonlySet<MigrateItemCode> = new Set(['engine-missing', 'codex-unsupported', 'folder-outside', 'folder-broad', 'project-limit', 'no-workspace']);

function codeOf(error: unknown, fallback: MigrateItemCode): MigrateItemCode {
  if ((error as Error | undefined)?.name === 'AbortError') return 'timeout';
  if (error instanceof EngineImportError) return ENGINE_IMPORT_CODES[error.code] ?? fallback;
  const code = (error as { code?: unknown } | null)?.code;
  if (typeof code === 'string' && CODE_BY_ERROR_CODE[code]) return CODE_BY_ERROR_CODE[code];
  const key = wireOf(error)?.key;
  if (key && CODE_BY_KEY[key]) return CODE_BY_KEY[key];
  // 폴더 검사 오류는 문제 종류 칸(problem)을 싣는다
  const problem = (error as { problem?: unknown } | null)?.problem;
  if (problem === 'missing') return 'folder-missing';
  return fallback;
}

const outcomeOf = (code: MigrateItemCode): MigrateOutcome => (NEEDS_ACTION.has(code) ? 'needs_action' : 'failed');

/** 원장 항목 종류 -> 화면 종류(모르는 종류는 프로젝트로 본다) */
const itemKindOf = (kind: string): MigrateItemView['kind'] => (kind === 'thread' || kind === 'mcp' || kind === 'rule-file' || kind === 'common-rule' || kind === 'memory' ? kind : 'project');

const MEMORY_TOOLS: ReadonlySet<string> = new Set<MemoryToolId>(['claude', 'codex', 'qwen', 'gemini', 'grok', 'windsurf']);
const MEMORY_APPS: ReadonlySet<string> = new Set<string>(MEMORY_PASTE_APPS);

/** 원장 detail 의 origin 칸을 화면 모양으로(모르는 값은 버린다. 글은 원장에 없다) */
function memoryOriginOf(value: unknown): MigrateMemoryOrigin | undefined {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return undefined;
  const source = value as Record<string, unknown>;
  const text = (entry: unknown): string | undefined => (typeof entry === 'string' && entry ? entry : undefined);
  const tool = text(source.tool);
  const app = text(source.app);
  const display = text(source.display);
  const section = text(source.section);
  const origin: MigrateMemoryOrigin = {
    ...(tool && MEMORY_TOOLS.has(tool) ? { tool: tool as MemoryToolId } : {}), ...(app && MEMORY_APPS.has(app) ? { app: app as MemoryPasteApp } : {}),
    ...(display ? { display } : {}), ...(section ? { section } : {}),
  };
  return Object.keys(origin).length ? origin : undefined;
}

const RULE_ACTIONS: ReadonlySet<string> = new Set<RuleWriteAction>(['create', 'append', 'link-create', 'link-append', 'replace-link', 'strip']);
const RULE_TOOLS: ReadonlySet<string> = new Set<RuleToolId>(['cursor', 'windsurf', 'devin', 'gemini', 'copilot', 'aider', 'cline', 'roo']);
