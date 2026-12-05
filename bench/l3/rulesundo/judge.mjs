import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

// Full line copy from 0441a2dc, checked before stripping imports or injecting probes.
const copy = [
  "// 옮겨 오기 규칙 되돌림: 규칙 옮기기가 쓴 파일과 공통 규칙을 판정하고 되돌린다(docs/notes/tool-migration-2026-11-03.md 'M9 설계' 되돌림 문단).",
  "// 파일 읽기가 필요해 work-undo.ts 의 '판정과 지우기 사이 await 없음' 루프에 넣지 않고 그 앞에 따로 돈다. 파일 읽기는 모두 비동기다.",
  "// 좁은 의존(규칙 포트, 원장)만 받는다. 사람용 문구는 두지 않고 결과는 코드 값으로만 남긴다.",
  "import { createHash } from 'node:crypto';",
  "import { readFile } from 'node:fs/promises';",
  "import { isAbsolute } from 'node:path';",
  "import type { MigrateUndoCode } from '../../shared/requests/migrate';",
  "import type { CommonRulesResult, CommonRulesView } from '../../shared/rules-types';",
  "import { applyBlock, normalizeBody, removeBlock } from '../common-rules';",
  "import type { MigrateItemRow, MigrateLedger } from '../store-migrate';",
  "import type { WorkRulesPort } from './work-rules';",
  "",
  "export interface RulesUndoDeps {",
  "  rules: WorkRulesPort;",
  "  ledger(): MigrateLedger;",
  "}",
  "",
  "export type RulesUndoVerdicts = Map<number, MigrateUndoCode | undefined>;",
  "",
  "/** 규칙 항목 종류인가 */",
  "export const isRuleItem = (item: MigrateItemRow): boolean => item.kind === 'rule-file' || item.kind === 'common-rule';",
  "",
  "const sha256 = (bytes: Uint8Array): string => createHash('sha256').update(bytes).digest('hex');",
  "",
  "function recordOf(item: MigrateItemRow): Record<string, unknown> {",
  "  return typeof item.undo === 'object' && item.undo !== null && !Array.isArray(item.undo) ? item.undo as Record<string, unknown> : {};",
  "}",
  "",
  "const textOf = (value: unknown): string | undefined => (typeof value === 'string' && value ? value : undefined);",
  "",
  "/** 쓴 파일의 실제 경로: 항목의 대상 칸, 없으면(쓰다 중단된 항목) 되돌림 칸에 적어 둔 경로 */",
  "const pathOf = (item: MigrateItemRow): string | undefined => item.targetRef ?? textOf(recordOf(item).path);",
  "",
  "async function readBytes(path: string): Promise<Buffer | undefined> {",
  "  try { return await readFile(path); } catch (error) {",
  "    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return undefined;",
  "    throw error;",
  "  }",
  "}",
  "",
  "/** 공통 규칙 항목의 이전 setting(없으면 null) */",
  "function beforeOf(record: Record<string, unknown>): { text: string; engines: string[]; revision: number } | null {",
  "  const value = record.before;",
  "  if (typeof value !== 'object' || value === null || Array.isArray(value)) return null;",
  "  const entry = value as Record<string, unknown>;",
  "  return {",
  "    text: typeof entry.text === 'string' ? entry.text : '',",
  "    engines: Array.isArray(entry.engines) ? entry.engines.filter((engine): engine is string => typeof engine === 'string') : [],",
  "    revision: typeof entry.revision === 'number' ? entry.revision : 0,",
  "  };",
  "}",
  "",
  "const sourceSeqsOf = (record: Record<string, unknown>): number[] => (Array.isArray(record.sourceSeqs) ? record.sourceSeqs.filter((seq): seq is number => typeof seq === 'number') : []);",
  "/** 같이 되돌릴 짝 항목 번호(move 후보가 쓴 AGENTS.md 사본과 원본 복원) */",
  "const pairSeqsOf = (record: Record<string, unknown>): number[] => (Array.isArray(record.pairSeqs) ? record.pairSeqs.filter((seq): seq is number => typeof seq === 'number') : []);",
  "const BOM = Buffer.from([0xef, 0xbb, 0xbf]);",
  "const hasBom = (bytes: Buffer): boolean => bytes.subarray(0, 3).equals(BOM);",
  "/** BOM 을 뗀 글. UTF-8 이 아니면 던진다 */",
  "const decode = (bytes: Buffer): string => new TextDecoder('utf-8', { fatal: true }).decode(bytes);",
  "const encode = (text: string, bom: boolean): Buffer => (bom ? Buffer.concat([BOM, Buffer.from(text, 'utf8')]) : Buffer.from(text, 'utf8'));",
  "const isReplaceLink = (item: MigrateItemRow): boolean => item.detail.action === 'replace-link';",
  "/** 지금 바이트의 관리 블록 밖 글이 before(base64) 의 블록 밖 글과 같은가. 블록이 깨졌거나 UTF-8 이 아니면 던진다 */",
  "const outsideSame = (now: Buffer, beforeBase64: string): boolean => normalizeBody(removeBlock(decode(now))) === normalizeBody(removeBlock(decode(Buffer.from(beforeBase64, 'base64'))));",
  "",
  "export function createRulesUndo(deps: RulesUndoDeps) {",
  "  /** 규칙 파일 하나의 판정. 통과면 undefined */",
  "  async function judgeFile(item: MigrateItemRow): Promise<MigrateUndoCode | undefined> {",
  "    const record = recordOf(item);",
  "    const path = pathOf(item);",
  "    if (!path) return 'unknown';",
  "    const bytes = await readBytes(path);",
  "    if (!bytes) return record.existed === true ? 'rule-changed' : 'gone';",
  "    const hash = sha256(bytes);",
  "    const afterHash = textOf(record.afterHash);",
  "    const beforeHash = textOf(record.beforeHash);",
  "    if (afterHash && hash === afterHash) return undefined;",
  "    // 되돌리다 끊긴 항목(undoing): s1 을 쓴 뒤라 해시가 어느 쪽도 아닐 수 있다. 블록 밖 글이 before 와 같을 때만 통과(사람이 고쳤으면 rule-changed)",
  "    if (record.undoing === true && typeof record.before === 'string') {",
  "      try { return outsideSame(bytes, record.before) ? undefined : 'rule-changed'; } catch { return 'rule-changed'; }",
  "    }",
  "    // afterHash 가 없는 항목은 공통 규칙은 적용됐지만 원본에서 글을 빼지 못한 중단이다: 원본이 그대로면 되돌릴 것이 없다",
  "    return beforeHash && hash === beforeHash ? 'gone' : 'rule-changed';",
  "  }",
  "",
  "  /** 공통 규칙 항목의 판정. 통과면 undefined */",
  "  async function judgeCommon(item: MigrateItemRow): Promise<MigrateUndoCode | undefined> {",
  "    const record = recordOf(item);",
  "    const revision = (await deps.rules.commonRules({ kind: 'read' })).scopes.user.revision;",
  "    if (typeof record.afterRevision === 'number' && revision === record.afterRevision) return undefined;",
  "    // 되돌리다 끊긴 항목: s2 가 저장까지 됐으면 판이 하나 올라 있다",
  "    if (record.undoing === true) return typeof record.afterRevision === 'number' && revision === record.afterRevision + 1 ? undefined : 'common-changed';",
  "    return revision === (beforeOf(record)?.revision ?? 0) ? 'gone' : 'common-changed';",
  "  }",
  "",
  "  /** 항목마다 지금 상태를 읽어 판정한다(규칙 항목이 아닌 것은 무시). 공통 규칙과 그 원본 파일은 한 쌍으로 묶어 한쪽이 안 되면 둘 다 건너뛴다 */",
  "  async function judge(items: MigrateItemRow[]): Promise<RulesUndoVerdicts> {",
  "    const verdicts: RulesUndoVerdicts = new Map();",
  "    const ruleItems = items.filter(isRuleItem);",
  "    for (const item of ruleItems) {",
  "      try { verdicts.set(item.seq, item.kind === 'rule-file' ? await judgeFile(item) : await judgeCommon(item)); } catch { verdicts.set(item.seq, 'unknown'); }",
  "    }",
  "    const files = new Map(ruleItems.filter(item => item.kind === 'rule-file').map(item => [item.seq, item]));",
  "    const commons = ruleItems.filter(item => item.kind === 'common-rule');",
  "    // 같이 되돌릴 짝(move 의 AGENTS.md 사본과 원본)은 하나라도 통과가 아니면 짝 전부를 같은 까닭으로 건너뛴다",
  "    for (const file of files.values()) {",
  "      const pairs = pairSeqsOf(recordOf(file)).filter(seq => files.has(seq));",
  "      if (!pairs.length) continue;",
  "      const group = [file.seq, ...pairs];",
  "      const bad = group.map(seq => verdicts.get(seq)).find(code => code !== undefined);",
  "      if (bad) for (const seq of group) if (!verdicts.get(seq)) verdicts.set(seq, bad);",
  "    }",
  "    // 글이 어느 쪽에도 안 남는 일을 막는다: 원본에서 글을 뺀 파일(afterHash 있음)이 안 되면 공통 규칙도 그 까닭으로 건너뛴다",
  "    for (const common of commons) {",
  "      for (const seq of sourceSeqsOf(recordOf(common))) {",
  "        const file = files.get(seq);",
  "        const code = verdicts.get(seq);",
  "        if (file && code && textOf(recordOf(file).afterHash) && !verdicts.get(common.seq)) verdicts.set(common.seq, code);",
  "      }",
  "    }",
  "    // 공통 규칙이 안 되면 그 원본 파일도 건너뛴다",
  "    for (const common of commons) {",
  "      const code = verdicts.get(common.seq);",
  "      if (!code) continue;",
  "      for (const seq of sourceSeqsOf(recordOf(common))) if (files.has(seq) && !verdicts.get(seq)) verdicts.set(seq, code);",
  "    }",
  "    return verdicts;",
  "  }",
  "",
  "  /**",
  "   * 판정을 통과한 규칙 항목을 되돌린다. 공통 규칙 항목은 s1 원본 파일에 before 글과 지금 공통 규칙 글을 함께 두고, s2 공통 규칙을 이전 글로 저장·적용하고,",
  "   * s3 파일의 관리 블록 밖 글이 before 와 같을 때만 before 바이트로 되돌린다(어느 단계에서 끊겨도 글이 한쪽에 남는다. 둘 다 끝난 뒤에 undoneAt).",
  "   * 나머지 파일은 afterHash 판으로 before 로 교체(새로 만든 파일은 지움)하되 짝이 있으면 원본 복원이 먼저다. 항목마다 원장에 바로 적는다. halt 가 참이면 남은 항목을 건드리지 않고 멈춘다.",
  "   */",
  "  async function run(runId: string, items: MigrateItemRow[], halt: () => boolean): Promise<{ undone: number; skipped: number }> {",
  "    const ruleItems = items.filter(isRuleItem);",
  "    const files = new Map(ruleItems.filter(item => item.kind === 'rule-file').map(item => [item.seq, item]));",
  "    const commons = ruleItems.filter(item => item.kind === 'common-rule').sort((a, b) => b.seq - a.seq);",
  "    const verdicts = await judge(ruleItems);",
  "    let undone = 0;",
  "    let skipped = 0;",
  "    const handled = new Set<number>();",
  "    const ledger = (): MigrateLedger => deps.ledger();",
  "    const put = (item: MigrateItemRow, next: Record<string, unknown>): void => { try { ledger().setItemUndo(runId, item.seq, next); } catch { /* 원장을 못 쓰면 다음 시도가 다시 판정한다 */ } };",
  "    // 이번 실행에서 undoing 을 적어 둔 항목(메모리의 record 에는 없으므로 건너뛰기 기록에도 이어 적는다)",
  "    const undoingSeqs = new Set<number>();",
  "    const markSkipped = (item: MigrateItemRow, code: MigrateUndoCode): void => { skipped++; put(item, { ...recordOf(item), ...(undoingSeqs.has(item.seq) ? { undoing: true } : {}), skipped: code }); };",
  "    const markUndone = (item: MigrateItemRow, extra: Record<string, unknown> = {}): void => {",
  "      const { skipped: _dropped, undoing: _undoing, ...rest } = recordOf(item);",
  "      undone++;",
  "      put(item, { ...rest, ...extra, undoneAt: new Date().toISOString() });",
  "    };",
  "",
  "    /** 파일 하나를 afterHash 판에서 before 로 되돌린다(임의 판을 덮어쓰지 않는다). 되돌렸으면 undefined, 아니면 까닭 */",
  "    async function restoreFile(item: MigrateItemRow): Promise<MigrateUndoCode | undefined> {",
  "      const record = recordOf(item);",
  "      const path = pathOf(item);",
  "      if (!path) return 'unknown';",
  "      const bytes = await readBytes(path);",
  "      if (!bytes) return record.existed === true ? 'rule-changed' : 'gone';",
  "      const hash = sha256(bytes);",
  "      if (hash !== textOf(record.afterHash)) return 'rule-changed';",
  "      if (record.existed === true) {",
  "        // 빈 파일이었으면 before 가 빈 글이다",
  "        if (typeof record.before !== 'string') return 'unknown';",
  "        const original = Buffer.from(record.before, 'base64');",
  "        const result = await deps.rules.files.replaceRuleFile(path, hash, () => original);",
  "        return result.conflict ? 'rule-changed' : undefined;",
  "      }",
  "      const removed = await deps.rules.files.removeRuleFile(path, hash);",
  "      return removed.conflict ? 'rule-changed' : undefined;",
  "    }",
  "",
  "    /** 파일 항목 하나를 되돌리고 원장에 적는다. 되돌렸으면 undefined, 건너뛰었으면 까닭 */",
  "    async function undoFile(item: MigrateItemRow): Promise<MigrateUndoCode | undefined> {",
  "      handled.add(item.seq);",
  "      const code = verdicts.get(item.seq);",
  "      if (code) { markSkipped(item, code); return code; }",
  "      try {",
  "        const failed = await restoreFile(item);",
  "        if (failed) { markSkipped(item, failed); return failed; }",
  "        markUndone(item);",
  "        return undefined;",
  "      } catch { markSkipped(item, 'unknown'); return 'unknown'; }",
  "    }",
  "",
  "    /** 짝이 있는 파일(move 의 원본 복원과 AGENTS.md 사본): 원본 복원(replace-link)을 먼저 하고 성공한 뒤에만 짝을 되돌린다. 원본 복원이 안 되면 사본을 건드리지 않는다 */",
  "    async function undoWithPairs(item: MigrateItemRow): Promise<void> {",
  "      if (handled.has(item.seq)) return;",
  "      const pairs = pairSeqsOf(recordOf(item)).map(seq => files.get(seq)).filter((entry): entry is MigrateItemRow => entry !== undefined && !handled.has(entry.seq));",
  "      if (!pairs.length) { await undoFile(item); return; }",
  "      const group = [item, ...pairs];",
  "      for (const first of group.filter(isReplaceLink)) {",
  "        const failed = await undoFile(first);",
  "        if (failed) {",
  "          for (const rest of group) if (!handled.has(rest.seq)) { handled.add(rest.seq); markSkipped(rest, failed); }",
  "          return;",
  "        }",
  "      }",
  "      for (const rest of group) if (!handled.has(rest.seq)) await undoFile(rest);",
  "    }",
  "",
  "    /** 공통 규칙 항목 하나와 그 원본 파일들. 순서는 글이 어느 단계에서 끊겨도 파일과 공통 규칙 가운데 한쪽에 남게 한다 */",
  "    async function undoCommon(common: MigrateItemRow, sources: MigrateItemRow[]): Promise<void> {",
  "      const record = recordOf(common);",
  "      const skipAll = (code: MigrateUndoCode, list: MigrateItemRow[]): void => {",
  "        markSkipped(common, code);",
  "        for (const file of list) { handled.add(file.seq); markSkipped(file, code); }",
  "      };",
  "      // 판정이 이미 건너뛰기로 한 파일은 그 까닭으로 닫는다(글을 안 뺀 파일 같은 것)",
  "      const live: MigrateItemRow[] = [];",
  "      for (const file of sources) {",
  "        const code = verdicts.get(file.seq);",
  "        if (code) { handled.add(file.seq); markSkipped(file, code); } else live.push(file);",
  "      }",
  "      let user: CommonRulesView['scopes']['user'];",
  "      try { user = (await deps.rules.commonRules({ kind: 'read' })).scopes.user; } catch { skipAll('unknown', live); return; }",
  "",
  "      // s1 앞 확인: 모든 원본 파일이 afterHash 판 그대로이고 before 가 있어야 하나라도 쓴다. 하나라도 어긋나면 아무것도 쓰지 않는다",
  "      const staged: Array<{ file: MigrateItemRow; path: string; hash: string; original: Buffer; mixed: Buffer; skipS1: boolean }> = [];",
  "      let blocked: MigrateUndoCode | undefined;",
  "      for (const file of live) {",
  "        const fileRecord = recordOf(file);",
  "        const path = pathOf(file);",
  "        try {",
  "          if (!path || typeof fileRecord.before !== 'string') { blocked = 'unknown'; break; }",
  "          const bytes = await readBytes(path);",
  "          if (!bytes) { blocked = 'rule-changed'; break; }",
  "          // afterHash 판이 아니어도 undoing 이고 블록 밖 글이 이미 before 와 같으면 s1 은 이미 쓴 것이다(끊긴 뒤 이어서 하는 경우)",
  "          let skipS1 = false;",
  "          if (sha256(bytes) !== textOf(fileRecord.afterHash)) {",
  "            if (fileRecord.undoing === true && outsideSame(bytes, fileRecord.before)) skipS1 = true; else { blocked = 'rule-changed'; break; }",
  "          }",
  "          const original = Buffer.from(fileRecord.before, 'base64');",
  "          // before 글에 지금 공통 규칙 글의 관리 블록을 씌운 판: 글이 파일과 공통 규칙 양쪽에 있다",
  "          staged.push({ file, path, hash: sha256(bytes), original, mixed: encode(applyBlock(decode(original), user.text), hasBom(original)), skipS1 });",
  "        } catch { blocked = 'rule-changed'; break; }",
  "      }",
  "      if (blocked) { skipAll(blocked === 'unknown' ? 'unknown' : 'rule-changed', live); return; }",
  "",
  "      // 쓰기 전에 짝 항목들(공통 규칙과 그 원본 파일)에 undoing 을 먼저 적는다: s1 뒤 s2 전에 끊겨도 다음 판정이 이 상태를 알아본다. 못 적으면 아무것도 쓰지 않는다",
  "      try {",
  "        for (const entry of [common, ...staged.map(item => item.file)]) {",
  "          ledger().setItemUndo(runId, entry.seq, { ...recordOf(entry), undoing: true });",
  "          undoingSeqs.add(entry.seq);",
  "        }",
  "      } catch { skipAll('unknown', live); return; }",
  "",
  "      // s1: 원본 파일에 글을 되돌려 놓는다(공통 규칙은 아직 안 건드린다). 블록 밖 글이 이미 before 와 같으면 건너뛴다",
  "      for (const item of staged) {",
  "        if (item.skipS1) continue;",
  "        let failed: MigrateUndoCode | undefined;",
  "        try {",
  "          const result = await deps.rules.files.replaceRuleFile(item.path, item.hash, () => item.mixed);",
  "          if (result.conflict) failed = 'rule-changed';",
  "        } catch { failed = 'rule-changed'; }",
  "        if (failed) { skipAll(failed, live); return; }",
  "      }",
  "",
  "      // s2: 공통 규칙을 이전 글(이전 setting 이 없으면 빈 글)로 저장하고 적용한다",
  "      let applied: CommonRulesResult[] | undefined;",
  "      let saved = false;",
  "      if (typeof record.afterRevision === 'number' && user.revision === record.afterRevision + 1) {",
  "        saved = true; // 이전 시도에서 s2 가 이미 저장됐다(applied 는 모른다)",
  "      } else try {",
  "        const before = beforeOf(record);",
  "        const engines = before?.engines ?? user.engines;",
  "        const consent = [...new Set(user.targets.filter(target => (engines as string[]).includes(target.engine) && target.realPath && isAbsolute(target.realPath)).map(target => target.realPath))].slice(0, 8);",
  "        const view = await deps.rules.commonRules({ kind: 'save', scope: 'user', text: before?.text ?? '', engines, consent, expectedRevision: typeof record.afterRevision === 'number' ? record.afterRevision : null });",
  "        applied = view.results;",
  "        saved = true;",
  "      } catch {",
  "        // 저장 뒤에 던졌으면 판이 올랐다: 저장은 됐다(적용 결과는 모른다)",
  "        try { saved = (await deps.rules.commonRules({ kind: 'read' })).scopes.user.revision === (typeof record.afterRevision === 'number' ? record.afterRevision + 1 : -1); } catch { saved = false; }",
  "      }",
  "      // 저장이 안 됐으면 파일은 s1 상태로 둔다(글은 겹쳐 있을 뿐 사라지지 않는다)",
  "      if (!saved) { skipAll('common-changed', live); return; }",
  "",
  "      // s3: 파일의 지금 글이 before 와 관리 블록 밖이 같을 때만 before 바이트로 되돌린다. 다르면 쓰지 않는다(글은 이미 파일에 있다)",
  "      for (const item of staged) {",
  "        handled.add(item.file.seq);",
  "        try {",
  "          const now = await readBytes(item.path);",
  "          if (!now) { markSkipped(item.file, 'rule-changed'); continue; }",
  "          const same = normalizeBody(removeBlock(decode(now))) === normalizeBody(removeBlock(decode(item.original)));",
  "          if (!same) { markSkipped(item.file, 'rule-changed'); continue; }",
  "          const result = await deps.rules.files.replaceRuleFile(item.path, sha256(now), () => item.original);",
  "          if (result.conflict) markSkipped(item.file, 'rule-changed'); else markUndone(item.file);",
  "        } catch { markSkipped(item.file, 'unknown'); }",
  "      }",
  "      // 둘 다 끝난 뒤에 공통 규칙의 되돌림 시각을 적는다",
  "      markUndone(common, { applied: (applied ?? []).map(entry => ({ engine: entry.engine, path: entry.path, action: entry.action })) });",
  "    }",
  "",
  "    for (const common of commons) {",
  "      if (halt()) return { undone, skipped };",
  "      handled.add(common.seq);",
  "      const record = recordOf(common);",
  "      const sources = sourceSeqsOf(record).map(seq => files.get(seq)).filter((item): item is MigrateItemRow => item !== undefined);",
  "      const code = verdicts.get(common.seq);",
  "      if (code) {",
  "        markSkipped(common, code);",
  "        for (const file of sources) await undoFile(file);",
  "        continue;",
  "      }",
  "      await undoCommon(common, sources);",
  "    }",
  "",
  "    // 나머지 파일: 뒤 항목부터(짝이 있으면 원본 복원이 먼저)",
  "    for (const file of [...files.values()].sort((a, b) => b.seq - a.seq)) {",
  "      if (handled.has(file.seq)) continue;",
  "      if (halt()) return { undone, skipped };",
  "      await undoWithPairs(file);",
  "    }",
  "    return { undone, skipped };",
  "  }",
  "",
  "  return { judge, run };",
  "}",
  "",
  "export type RulesUndo = ReturnType<typeof createRulesUndo>;"
];

const oracle = new URL('./lair/work-rules-undo.ts', import.meta.url);
const originalText = readFileSync(oracle, 'utf8');
assert.equal(copy.join('\n') + '\n', originalText);
const original = originalText.slice(0, -1).split('\n');
assert.equal(copy.length, original.length);
copy.forEach((line, i) => assert.equal(line, original[i], `Lair line ${i + 1}`));

const codes = { undefined: 0, unknown: 1, gone: 2, 'rule-changed': 3, 'common-changed': 4 };
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
const now = Buffer.from('now');
const before = Buffer.from('before').toString('base64');
const absent = () => { throw Object.assign(new Error('absent'), { code: 'ENOENT' }); };
const fail = () => { throw new Error('fake failure'); };

let source = copy.filter(line => !line.startsWith('import ')).join('\n').replace(/^export /gm, '');
function inject(line, probe) {
  assert.equal(source.split(line).length, 2, line);
  source = source.replace(line, probe + '\n' + line);
}
inject('    for (const common of commons) {\n      if (halt())', '    if (fake.hook) return fake.hook({ restoreFile, undoFile, undoCommon });');
inject('      handled.add(item.seq);\n      const code = verdicts.get(item.seq);', '      fake.event?.("file", item.seq);');
inject('      if (!pairs.length) { await undoFile(item); return; }', '      fake.event?.(pairs.length ? "pair" : "single", item.seq);');
inject('      const code = verdicts.get(common.seq);\n      if (code)', '      fake.event?.("common", common.seq, ...sources.map(file => file.seq));');
inject('  return { judge, run };', '  if (fake.expose) return { judge, run, judgeFile, judgeCommon };');

const load = new Function('createHash', 'isAbsolute', 'readFile', 'applyBlock', 'normalizeBody',
  'removeBlock', 'fake', stripTypeScriptTypes(source) +
  '\nreturn { createRulesUndo, pathOf, beforeOf, hasBom, isReplaceLink };');

function env(fake = {}) {
  const readFile = fake.read ?? (() => now);
  const api = load(createHash, fake.absolute ?? posix.isAbsolute, readFile,
    fake.apply ?? (text => text), fake.normalize ?? (text => text),
    fake.remove ?? (text => text), fake);
  const rules = {
    commonRules: fake.common ?? (() => ({ scopes: { user: { text: '', engines: [], targets: [], revision: 0 } } })),
    files: {
      replaceRuleFile: fake.replace ?? ((_path, _hash, bytes) => { bytes(); return {}; }),
      removeRuleFile: fake.delete ?? (() => ({})),
    },
  };
  return { ...api, ...api.createRulesUndo({ rules, ledger: () => ({ setItemUndo: fake.put ?? (() => {}) }) }) };
}

const file = (seq, undo = {}, link = false) => ({
  seq, kind: 'rule-file', targetRef: '/' + seq, undo, detail: { action: link ? 'replace-link' : '' },
});
const common = (seq, undo = {}) => ({ seq, kind: 'common-rule', undo });

async function one(c) {
  const a = c.a;
  switch (c.p) {
    case 'has_path_of': {
      const [target, empty, path] = a;
      return !!env().pathOf({ targetRef: target ? (empty ? '' : '/target') : c.nullRef ? null : undefined,
        undo: { path: path ? '/record' : '' } });
    }
    case 'before_revision': {
      const [obj, rev, revision] = a;
      return env().beforeOf({ before: obj ? { revision: rev ? revision : 'invalid' } : [] })?.revision ?? 0;
    }
    case 'has_bom': return env().hasBom(Buffer.from(a[0]));
    case 'is_replace_link': return env().isReplaceLink({ detail: { action: a[0] } });
    case 'judge_file': {
      const [path, bytes, existed, after, hasAfter, isBefore, undoing, hasBefore, same, bad] = a;
      const item = file(1, {
        existed, afterHash: hasAfter ? (after ? hash(now) : 'mismatch') : '',
        beforeHash: isBefore ? hash(now) : '', before: hasBefore ? '' : null, undoing,
      });
      if (!path) item.targetRef = '';
      const e = env({ expose: true, read: () => bytes ? now : absent(),
        remove: bad ? fail : same ? () => '' : text => text });
      return codes[await e.judgeFile(item)];
    }
    case 'judge_common': {
      const [hasAfter, revision, afterRevision, undoing, beforeRevision] = a;
      const e = env({ expose: true, common: () => ({ scopes: { user: { revision } } }) });
      return codes[await e.judgeCommon(common(1, {
        afterRevision: hasAfter ? afterRevision : null, undoing, before: { revision: beforeRevision },
      }))];
    }
    case 'restore_action':
    case 'write_code': {
      const isAction = c.p === 'restore_action';
      const [path, bytes, existed, after, hasBefore] = isAction ? a : [true, true, true, true, true];
      const item = file(1, { existed, afterHash: after ? hash(now) : '', before: hasBefore ? '' : null });
      if (!path) item.targetRef = '';
      let action = 0;
      let verdict;
      const fake = { read: () => bytes ? now : absent(), put: (_r, _s, v) => { verdict = codes[v.skipped]; },
        replace: (_p, _h, get) => {
          assert.equal(get().length, 0);
          action = 5;
          if (!isAction && a[1]) fail();
          return { conflict: !isAction && a[0] };
        },
        delete: () => { action = 6; return {}; },
        hook: async probes => {
          if (isAction) verdict = codes[await probes.restoreFile(item)];
          else await probes.undoFile(item);
        },
      };
      await env(fake).run('probe', [], () => false);
      return verdict || action * Number(isAction);
    }
    case 'staged_check':
    case 's1_write_code':
    case 's3_check':
    case 'already_saved':
    case 'saved_after_throw':
    case 'consent_targets':
      return commonStage(c);
    case 'propagate': return propagate(c);
    case 'undo_order': return order(c);
    default: throw Error(c.p);
  }
}

async function commonStage(c) {
  const a = c.a;
  const staged = c.p === 'staged_check';
  const s1 = c.p === 's1_write_code';
  const s3 = c.p === 's3_check';
  const saved = c.p === 'already_saved' || c.p === 'saved_after_throw';
  const throwing = c.p === 'saved_after_throw';
  const consentCase = c.p === 'consent_targets';
  const [path, hasBefore, bytes, after, undoing, outside, bad] =
    staged ? a : [true, true, true, true, false, true, false];
  const [hasAfter, revision, afterRevision] = saved ? a : [true, 0, 0];
  const item = file(1, { before: hasBefore ? before : null, undoing, afterHash: after ? hash(now) : 'other' });
  if (!path) item.targetRef = '';
  const [engines, targetEngines, real, absolute, paths] = consentCase ? a : [[], [], [], [], []];
  const targets = targetEngines.map((engine, i) => ({ engine, realPath: real[i] ? paths[i] : '' }));
  const setting = common(2, { afterRevision: hasAfter ? afterRevision : null,
    before: { text: '', revision: 0, engines } });
  let reads = 0, writes = 0, saves = 0, commonReads = 0, consent = [];
  const marks = new Map();
  const fake = {
    // For the re-read-after-throw probe, force entry into save using the previous user revision.
    common(request) {
      if (request.kind === 'save') {
        saves++;
        consent = request.consent;
        if (throwing) fail();
        return { results: [] };
      }
      const rev = throwing && commonReads++ === 0 ? afterRevision : revision;
      return { scopes: { user: { text: 'saved', targets, engines, revision: rev } } };
    },
    absolute(p) {
      // isAbsolute is a host boundary flag. A real path has the same flag at every occurrence.
      return !!absolute[paths.indexOf(p)];
    },
    read() {
      const stage3 = reads++ > 0;
      if (stage3 && s3 && !a[0] || !stage3 && !bytes) absent();
      return stage3 && s3 && a[1] ? Buffer.from([255]) : stage3 && (!s3 || a[2]) ? Buffer.from('before') : now;
    },
    remove(text) {
      if (c.badAtOutside) fail();
      return staged && outside ? '' : text;
    },
    apply(text) { if (bad) fail(); return text; },
    replace(_path, _hash, get) {
      get();
      if (++writes === 1 && s1) {
        if (a[1]) fail();
        return { conflict: a[0] };
      }
      return {};
    },
    put(_run, seq, record) { marks.set(seq, record); },
    hook: ({ undoCommon }) => undoCommon(setting, saved || consentCase ? [] : [item]),
  };
  await env(fake).run('probe', [], () => false);
  const commonCode = codes[marks.get(2)?.skipped];
  if (saved) return throwing ? commonCode === 0 : saves === 0;
  if (consentCase) return consent.map(path => paths.findIndex((p, i) =>
    p === path && real[i] && absolute[i] && engines.includes(targetEngines[i])));
  if (staged) return commonCode || (writes === 1 ? 7 : 0);
  if (s1) return commonCode;
  return codes[marks.get(1)?.skipped] || 5;
}

function itemsOf(c) {
  const [seqs, kinds, , pairs, pe, sources, se, links] = c.graph;
  const span = (flat, ends, i) => flat.slice(i ? ends[i - 1] : 0, ends[i]);
  return seqs.map((seq, i) => {
    if (kinds[i] === 0) return file(seq, { pairSeqs: span(pairs, pe, i), afterHash: hash(now) }, links[i]);
    if (kinds[i] === 1) return common(seq, { sourceSeqs: span(sources, se, i) });
    return { seq, kind: 'other' };
  });
}

async function propagate(c) {
  const items = itemsOf(c);
  const [, , initial, , , , , , after] = c.graph;
  const commonCodes = [];
  const reads = new Map();
  items.forEach((item, i) => {
    const code = initial[i];
    if (item.kind === 'rule-file') {
      item.undo.afterHash = after[i] ? (code === 0 ? hash(now) : 'different') : '';
      item.undo.beforeHash = code === 2 ? hash(now) : '';
      if (code === 0 && !after[i]) Object.assign(item.undo, { undoing: true, before: now.toString('base64') });
      reads.set(item.targetRef, code);
    }
    if (item.kind === 'common-rule') {
      item.undo.afterRevision = 10;
      commonCodes.push(code);
    }
  });
  const e = env({
    read: p => { if (reads.get(p) === 1) fail(); return now; },
    common: () => {
      const code = commonCodes.shift();
      if (code === 1) fail();
      return { scopes: { user: { revision: code === 0 ? 10 : code === 2 ? 0 : 99 } } };
    },
  });
  const verdicts = await e.judge(items);
  return items.map(item => codes[verdicts.get(item.seq)]);
}

async function order(c) {
  const items = itemsOf(c);
  const trace = [];
  let checks = 0;
  const { undone, skipped } = await env({
    common: fail,
    replace: path => ({ conflict: +path.slice(1) === c.fail }),
    delete: path => ({ conflict: +path.slice(1) === c.fail }),
    event: (...event) => trace.push(event),
    put: (_run, seq, record) => {
      if (record.skipped) trace.push(['skip', seq, codes[record.skipped]]);
      if (record.undoneAt) trace.push(['undone', seq]);
    },
  }).run('order', items, () => {
    trace.push(['halt']);
    return checks++ === c.halt;
  });
  return { trace, undone, skipped };
}

const cases = JSON.parse(readFileSync(0, 'utf8'));
for (const c of cases) console.log(JSON.stringify(await one(c)));
