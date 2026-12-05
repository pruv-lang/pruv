import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

// Exact Lair 0441a2dc source lines. The loader asserts each line before running it.
const fragments = {
  "paste": [
    "export function pasteItemsOf(app: MemoryPasteApp, text: string): Array<{ key: string; text: string; section?: string; noise?: true }> {",
    "  if (text.length > MIGRATE_RUN_LIMITS.memoryPaste) return [];",
    "  return splitMemoryText(text).items.slice(0, MIGRATE_RUN_LIMITS.memoryCandidates).map(item => ({ key: keyOf(app, PASTE_DISPLAY, item.text), ...item }));",
    "}"
  ],
  "link": [
    "const hasLink = (text: string): boolean => /https?:\\/\\/[^\\s]/i.test(text);"
  ],
  "notes": [
    "function notesOf(text: string): MemoryCandidateNote[] {",
    "  const notes: MemoryCandidateNote[] = [];",
    "  if (sensitiveReason(text) !== undefined) notes.push('sensitive');",
    "  if ((text.match(HIDDEN) ?? []).length > 0) notes.push('hidden-chars');",
    "  if (hasLink(text)) notes.push('has-link');",
    "  return notes;",
    "}"
  ],
  "usage": [
    "function usageOf(tool: MemoryToolId, engines: readonly EngineImportEngine[], facts: MemoryFacts, engineReads: boolean): { usedBy?: EngineImportEngine[]; usedUnknown?: EngineImportEngine[] } {",
    "  if (tool === 'claude' && engines.includes('claude')) {",
    "    // 사용자 지정 기억 폴더가 있으면 엔진이 읽지 않는 기본 위치 파일은 일반 후보다",
    "    if (!engineReads) return {};",
    "    return facts.claude === 'on' ? { usedBy: ['claude'] } : facts.claude === 'unknown' ? { usedUnknown: ['claude'] } : {};",
    "  }",
    "  if (tool === 'codex' && engines.includes('codex')) {",
    "    return facts.codex === 'on' ? { usedBy: ['codex'] } : facts.codex === 'unknown' ? { usedUnknown: ['codex'] } : {};",
    "  }",
    "  // Qwen 은 요청에 전역·프로젝트 기억 파일이 실린다(실측). 설정으로 끈 경우는 안 본다(한계)",
    "  if (tool === 'qwen' && engines.includes('qwen')) return { usedBy: ['qwen'] };",
    "  // Grok 는 공식 자료 둘이 달라 모름이다. Gemini 는 줄에 나오는 엔진이 아니라 '이미 쓰임'을 말하지 않는다",
    "  // Kiro 는 자동 Memory 위치가 공식 자료에 없고 agy 는 자동 기억이 없어(/learn 은 규칙 제안) MemoryToolId 를 늘리지 않는다",
    "  if (tool === 'grok' && engines.includes('grok')) return { usedUnknown: ['grok'] };",
    "  return {};",
    "}"
  ],
  "candidate": [
    "  function candidateOf(snap: Snapshot, input: {",
    "    id: string; origin: MigrateMemoryOrigin; text: string; noise: boolean; hint: string | undefined; usage: ReturnType<typeof usageOf>;",
    "  }): MigrateMemoryCandidate {",
    "    const { text } = input;",
    "    const chars = memoryChars(text);",
    "    const already = snap.sets.get(GLOBAL)?.has(text) === true || (input.hint !== undefined && snap.sets.get(input.hint)?.has(text) === true);",
    "    const inUse = (input.usage.usedBy?.length ?? 0) > 0;",
    "    return {",
    "      key: keyOf(input.id, input.origin.display ?? PASTE_DISPLAY, text), text, chars, origin: input.origin,",
    "      state: already ? 'already' : chars > COMMON_MEMORY_LIMITS.item ? 'too-long' : 'ready',",
    "      group: input.noise ? 'noise' : inUse ? 'in-use' : 'candidate',",
    "      ...(input.usage.usedBy?.length ? { usedBy: input.usage.usedBy } : {}),",
    "      ...(input.usage.usedUnknown?.length ? { usedUnknown: input.usage.usedUnknown } : {}),",
    "      notes: notesOf(text),",
    "      scopeHint: input.hint !== undefined ? 'project' : 'global',",
    "    };",
    "  }"
  ],
  "already": [
    "    const already = snap.sets.get(GLOBAL)?.has(text) === true || (input.hint !== undefined && snap.sets.get(input.hint)?.has(text) === true);"
  ],
  "row": [
    "  async function readRow(line: WorkScanRow, snap: Snapshot): Promise<{ candidates: MigrateMemoryCandidate[]; guides: MemoryGuide[]; problems: number; truncated: boolean; projectId?: string }> {",
    "    const empty = { candidates: [], guides: [], problems: 0, truncated: false };",
    "    let realFolder: string;",
    "    try { realFolder = await realpath(line.folder); } catch { return empty; }",
    "    if (deps.sensitive(realFolder)) return empty;",
    "    const input: MemoryCollectInput = { folder: line.folder, home, env: deps.env, platform: process.platform, claudeHome: claudeHome(), codexHome: codexHome(), sensitive: real => deps.sensitive(real) };",
    "    const facts = await readMemoryFacts(input);",
    "    const found = await collectToolMemories(input, facts);",
    "    const engines = line.engines.map(entry => entry.engine);",
    "    const projectId = deps.projectIdOfPath(line.folder);",
    "    const candidates: MigrateMemoryCandidate[] = [];",
    "    const seen = new Set<string>();",
    "    let truncated = found.more;",
    "    // 엔진이 읽는 위치를 먼저 본다: 같은 글이 기본 위치에도 있으면 아래 중복 빼기에서 읽는 쪽 후보(이미 쓰임)가 남는다",
    "    for (const source of [...found.sources].sort((a, b) => Number(b.engineReads) - Number(a.engineReads))) {",
    "      if (source.more) truncated = true;",
    "      const usage = usageOf(source.tool, engines, facts, source.engineReads);",
    "      const hint = source.scope === 'repo' ? projectId : undefined;",
    "      for (const item of source.items) {",
    "        // 같은 도구의 같은 글(폴더와 Git 뿌리가 같은 기억을 가진 경우)은 한 번만",
    "        const once = `${source.tool}\\0${item.text}`;",
    "        if (seen.has(once)) continue;",
    "        seen.add(once);",
    "        if (candidates.length >= MIGRATE_RUN_LIMITS.memoryCandidates) { truncated = true; continue; }",
    "        candidates.push(candidateOf(snap, {",
    "          id: source.tool, text: item.text, noise: item.noise === true, hint, usage,",
    "          origin: { tool: source.tool, display: source.display, ...(item.section ? { section: item.section } : {}) },",
    "        }));",
    "      }",
    "    }",
    "    return { candidates, guides: found.guides, problems: found.problems.length, truncated, ...(projectId ? { projectId } : {}) };",
    "  }"
  ],
  "readPaste": [
    "  function readPaste(app: MemoryPasteApp, text: string, snap: Snapshot): { candidates: MigrateMemoryCandidate[]; dropped: number; truncated: boolean } {",
    "    if (text.length > MIGRATE_RUN_LIMITS.memoryPaste) return { candidates: [], dropped: 0, truncated: true };",
    "    const split = splitMemoryText(text);",
    "    const candidates = split.items.map(item => candidateOf(snap, {",
    "      id: app, text: item.text, noise: item.noise === true, hint: undefined, usage: {},",
    "      origin: { app, ...(item.section ? { section: item.section } : {}) },",
    "    }));",
    "    return { candidates, dropped: split.dropped, truncated: split.more };",
    "  }"
  ],
  "page": [
    "  function pageOf(all: MigrateMemoryCandidate[], offset: number): Pick<MigrateMemoryScanView, 'candidates' | 'total' | 'offset' | 'nextOffset' | 'more'> {",
    "    const at = Math.min(Math.max(0, Math.floor(Number.isFinite(offset) ? offset : 0)), all.length);",
    "    const page = all.slice(at, at + MIGRATE_RUN_LIMITS.memoryCandidates);",
    "    return { candidates: page, total: all.length, offset: at, nextOffset: at + page.length, more: at + page.length < all.length };",
    "  }"
  ],
  "summary": [
    "  async function summary(line: WorkScanRow): Promise<CheckupMemoryMove | undefined> {",
    "    const snap = snapshot();",
    "    const found = await readRow(line, snap);",
    "    const tools = new Map<MemoryToolId, { count: number; ready: number; inUse: number }>();",
    "    let pending = 0;",
    "    let inUse = 0;",
    "    for (const item of found.candidates) {",
    "      const tool = item.origin.tool;",
    "      if (!tool || item.state === 'already' || item.group === 'noise') continue;",
    "      const entry = tools.get(tool) ?? { count: 0, ready: 0, inUse: 0 };",
    "      entry.count += 1;",
    "      if (item.group === 'in-use') { entry.inUse += 1; inUse += 1; } else { entry.ready += 1; pending += 1; }",
    "      tools.set(tool, entry);",
    "    }",
    "    // 후보가 없어도 읽을 수 없는 형식 안내(Windsurf)나 못 읽은 파일이 있으면 점검 줄을 보이도록 낸다",
    "    if (pending === 0 && inUse === 0 && found.guides.length === 0 && found.problems === 0) return undefined;",
    "    return { pending, inUse, tools: [...tools].map(([tool, entry]) => ({ tool, ...entry })), guides: found.guides, problems: found.problems };",
    "  }"
  ],
  "apply": [
    "  function applyItems(request: MigrateMemoryApplyRequest, candidates: MigrateMemoryCandidate[]): MigrateMemoryApplyResult {",
    "    const byKey = new Map(candidates.map(candidate => [candidate.key, candidate]));",
    "    const registered = new Set([...deps.projects()].map(project => project.id));",
    "    const results: MemoryApplyOutcome[] = [];",
    "    const doneKeys = new Set<string>();",
    "    const ledger = (): MigrateLedger => deps.ledger();",
    "    let runId: string | undefined;",
    "    let seqNo = 0;",
    "    let items = 0;",
    "    let wrote = false;",
    "    const begin = (): boolean => {",
    "      if (runId) return true;",
    "      try {",
    "        const id = randomUUID();",
    "        ledger().insertRun({ id, kind: 'memory', startedAt: new Date().toISOString(), folders: request.source.kind === 'row' ? 1 : 0 });",
    "        runId = id;",
    "        return true;",
    "      } catch { return false; }",
    "    };",
    "    const fail = (key: string, code: MemoryApplyCode, result: 'failed' | 'needs_action' = 'failed'): void => { results.push({ key, result, code }); };",
    "",
    "    for (const item of request.items) {",
    "      // 같은 키를 두 번 보내면 뒤엣것은 이미 처리한 것으로 본다",
    "      if (doneKeys.has(item.key)) { results.push({ key: item.key, result: 'already' }); continue; }",
    "      doneKeys.add(item.key);",
    "      const candidate = byKey.get(item.key);",
    "      if (!candidate) { fail(item.key, 'memory-stale'); continue; }",
    "      const text = item.text === undefined ? candidate.text : normalizeMemoryText(item.text);",
    "      if (text === undefined) { fail(item.key, 'empty'); continue; }",
    "      if (memoryChars(text) > COMMON_MEMORY_LIMITS.item) { fail(item.key, 'too-long'); continue; }",
    "      const projectId = item.scope === 'project' ? item.projectId : undefined;",
    "      if (item.scope === 'project' && (!projectId || !registered.has(projectId))) { fail(item.key, 'project-unregistered'); continue; }",
    "      if (sensitiveReason(text) !== undefined && item.confirmSensitive !== true) { fail(item.key, 'sensitive', 'needs_action'); continue; }",
    "      try {",
    "        if (deps.tables.findSame(item.scope, projectId, text)) { results.push({ key: item.key, result: 'already' }); continue; }",
    "      } catch { fail(item.key, 'write-failed'); continue; }",
    "",
    "      // 쓰기 앞에 planned 로 적고(거래 밖) 기억 더하기와 원장 완료를 한 거래로 한다: 완료를 못 쓰면 기억도 남지 않는다(중단되면 planned 가 interrupted 로 닫히고 기억은 없다)",
    "      if (!begin()) { fail(item.key, 'write-failed'); continue; }",
    "      const id = runId as string;",
    "      const seq = ++seqNo;",
    "      const detail: Record<string, unknown> = {",
    "        origin: candidate.origin, scope: item.scope, ...(projectId ? { projectId } : {}), ...(text !== candidate.text ? { edited: true } : {}),",
    "      };",
    "      try {",
    "        ledger().insertItem(id, { seq, kind: 'memory', sourceRef: `${candidate.origin.tool ?? candidate.origin.app ?? ''}:${candidate.origin.display ?? PASTE_DISPLAY}`, detail });",
    "      } catch { fail(item.key, 'write-failed'); continue; }",
    "      items += 1;",
    "      try {",
    "        const written = deps.tables.addThen({ scope: item.scope, ...(projectId ? { projectId } : {}), text, how: 'imported' },",
    "          memory => ledger().completeItem(id, seq, { outcome: 'imported', targetRef: memory.id, undo: { created: true, rev: memory.rev } }));",
    "        if (written.ok) {",
    "          wrote = true;",
    "          results.push({ key: item.key, result: 'written', memoryId: written.memory.id });",
    "        } else {",
    "          const code: MemoryApplyCode = written.code === 'limit' ? 'limit' : 'write-failed';",
    "          quiet(() => ledger().completeItem(id, seq, { outcome: 'failed', code }));",
    "          fail(item.key, code);",
    "        }",
    "      } catch {",
    "        quiet(() => ledger().completeItem(id, seq, { outcome: 'failed', code: 'write-failed' }));",
    "        fail(item.key, 'write-failed');",
    "      }",
    "    }",
    "",
    "    if (wrote) quiet(() => deps.memoryChanged());",
    "    if (runId) quiet(() => ledger().finishRun(runId as string, 'done', new Date().toISOString()));",
    "    if (!runId || items === 0) return { refused: 'none', results };",
    "    return { run: deps.read(runId, 0), results };",
    "  }"
  ],
  "gate": [
    "      if (deps.undoRunning() || applying) return { refused: 'busy' };",
    "      const source = request.source;",
    "      let line: WorkScanRow | undefined;",
    "      if (source.kind === 'row') {",
    "        line = deps.lineOf(source.id, source.rowId);",
    "        if (!line) return { refused: 'scan-gone' };",
    "      }"
  ],
  "finish": [
    "    if (wrote) quiet(() => deps.memoryChanged());",
    "    if (runId) quiet(() => ledger().finishRun(runId as string, 'done', new Date().toISOString()));",
    "    if (!runId || items === 0) return { refused: 'none', results };",
    "    return { run: deps.read(runId, 0), results };"
  ]
};
const ranges = {"paste":[70,73],"link":[76,76],"notes":[78,84],"usage":[88,103],"candidate":[139,155],"already":[144,144],"row":[158,189],"readPaste":[192,200],"page":[202,206],"summary":[209,226],"apply":[234,303],"gate":[333,339],"finish":[299,302]};
const constants = ["  memoryItems: 60, memoryPaste: 256 * 1024, memoryCandidates: 200,","export type MemoryToolId = 'claude' | 'codex' | 'qwen' | 'gemini' | 'grok' | 'windsurf';","export const COMMON_MEMORY_LIMITS = { item: 500, scope: 2000 } as const;"];
const [copy, casesFile] = process.argv.slice(2);
const load = path => readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
const source = load('src/backend/migrate/work-memory.ts');
const requests = load('src/shared/requests/migrate.ts');
const common = load('src/shared/common-memory.ts');
for (const [name, fragment] of Object.entries(fragments)) {
  fragment.forEach((line, i) => assert.equal(source[ranges[name][0] + i - 1], line, name));
}
for (const [lines, line] of [[requests, constants[0]], [requests, constants[1]], [common, constants[2]]]) {
  assert.equal(lines.filter(entry => entry === line).length, 1, line);
}

const toolNames = [...constants[1].matchAll(/'([^']+)'/g)].map(m => m[1]);
const limits = new Function(`return ({${constants[0]}});`)();
const memoryLimits = new Function(stripTypeScriptTypes(constants[2].replace('export ', '')) + 'return COMMON_MEMORY_LIMITS;')();
const piece = name => fragments[name].join('\n').replace(/^export /, '');
const linkSpec = String.raw`const hasLink = (text: string): boolean => /https?:\/\/[^\x09-\x0d\x20]/i.test(text);`;
const build = spec => new Function('return (' + stripTypeScriptTypes(`function create(fake) {
  const {
    deps, splitMemoryText, memoryChars, sensitiveReason, HIDDEN, normalizeMemoryText,
    MIGRATE_RUN_LIMITS, COMMON_MEMORY_LIMITS, realpath, readMemoryFacts, collectToolMemories,
    rowCandidate, summaryFound, applying,
  } = fake;
  const GLOBAL = 'global', PASTE_DISPLAY = 'paste';
  const keyOf = () => 'key', randomUUID = () => 'run';
  const snapshot = () => ({});
  const quiet = work => { try { work(); } catch {} };
  const claudeHome = () => '', codexHome = () => '', home = '';
  ${piece('paste')}
  ${spec ? linkSpec : piece('link')}
  ${piece('notes')}
  ${piece('usage')}
  ${piece('candidate')}
  function already(snap, input) {
    const { text } = input;
    ${piece('already')}
    return already;
  }
  function row() {
    const candidateOf = rowCandidate;
    ${piece('row')}
    return readRow({ folder: '', engines: [] }, {});
  }
  ${piece('readPaste')}
  ${piece('page')}
  function count() {
    const readRow = () => summaryFound;
    ${piece('summary')}
    return summary({});
  }
  ${piece('apply')}
  function gate(request) {
    ${piece('gate')}
    return {};
  }
  function finish(wrote, runId, items) {
    const ledger = () => deps.ledger();
    const results = [];
    ${piece('finish')}
  }
  return { pasteItemsOf, hasLink, notesOf, usageOf, candidateOf, already, row, readPaste,
    pageOf, count, applyItems, gate, finish };
}`) + ')')();
const lair = build(false), spec = build(true);
const asInt = value => Number(Boolean(value));
const boolMap = (text, present) => new Set(present ? [text] : []);
const stateNames = ['ready', 'already', 'too-long'];
const groupNames = ['candidate', 'noise', 'in-use'];
const resultNames = ['proceed', 'already', 'memory-stale', 'empty', 'too-long',
  'project-unregistered', 'sensitive', 'write-failed', 'written', 'limit'];

async function judge(factory, [name, ...a]) {
  const fake = {
    deps: { env: {}, projectIdOfPath: () => undefined, sensitive: () => false },
    MIGRATE_RUN_LIMITS: { ...limits },
    COMMON_MEMORY_LIMITS: { ...memoryLimits },
    splitMemoryText: () => ({ items: [{text: ''}] }),
    memoryChars: () => 0,
    sensitiveReason: () => undefined,
    HIDDEN: /(?!)/,
    realpath: async () => '',
    readMemoryFacts: async () => ({}),
  };
  const [x, y, z, u, v, w, q, r] = a;
  switch (name) {
    case 'paste_limit': return [limits.memoryPaste];
    case 'candidate_limit': return [limits.memoryCandidates];
    case 'item_limit': return [memoryLimits.item];
    case 'paste_over': {
      const f = factory(fake);
      const over = f.pasteItemsOf('claude', x).length === 0;
      assert.equal(f.readPaste('claude', x, { sets: new Map() }).truncated === true, over);
      return [asInt(over)];
    }
    case 'paste_keep':
      fake.splitMemoryText = () => ({ items: Array.from({ length: x }, () => ({})) });
      return [factory(fake).pasteItemsOf('claude', '').length];
    case 'has_link': return [asInt(factory(fake).hasLink(x))];
    case 'notes_code': {
      fake.sensitiveReason = () => y ? 'fact' : undefined;
      fake.HIDDEN = z ? /(?:)/ : /(?!)/;
      const notes = factory(fake).notesOf(x);
      return [notes.reduce((bits, note) => bits | ({sensitive: 1, 'hidden-chars': 2, 'has-link': 4})[note], 0)];
    }
    case 'usage_code': {
      const facts = ['off', 'on', 'unknown'];
      const engines = ['claude', 'codex', 'qwen', 'grok'].filter((_, i) => a[i+1]);
      const usage = factory(fake).usageOf(toolNames[x], engines, {claude: facts[w], codex: facts[q]}, r);
      return [usage.usedBy ? 1 : usage.usedUnknown ? 2 : 0];
    }
    case 'candidate_already': {
      const sets = new Map([['global', boolMap('text', x)], ['project', boolMap('text', z)]]);
      return [asInt(factory(fake).already({ sets }, {text: 'text', hint: y ? 'project' : undefined}))];
    }
    case 'candidate_state':
    case 'candidate_group': {
      fake.memoryChars = () => name === 'candidate_state' ? y : 0;
      if (name === 'candidate_state') fake.COMMON_MEMORY_LIMITS.item = z;
      const input = {text: 'text', origin: {}, noise: name === 'candidate_group' && x, usage: {}};
      if (name === 'candidate_group' && y > 0) input.usage.usedBy = Array(y).fill('claude');
      const sets = new Map([['global', boolMap('text', name === 'candidate_state' && x)]]);
      const obj = factory(fake).candidateOf({sets}, input);
      return [name === 'candidate_state' ? stateNames.indexOf(obj.state) : groupNames.indexOf(obj.group)];
    }
    case 'dedup_pick': {
      // Invalid host encoding has no Lair row. Valid rows execute readRow, with
      // candidate construction replaced by a projection of the source index.
      if (x.length !== z.length || x.length !== u.length || v < 0 ||
          x.some(tool => !toolNames[tool]) || u.some((end, i) => end < (u[i-1] ?? 0) || end > y.length) ||
          (u.at(-1) ?? 0) !== y.length) return [-1];
      fake.MIGRATE_RUN_LIMITS.memoryCandidates = v;
      const sources = x.map((tool, i) => ({
        tool: toolNames[tool], engineReads: z[i], display: String(u[i-1] ?? 0),
        items: y.slice(u[i-1] ?? 0, u[i]).map((text, j) => ({text, section: String(j)})),
      }));
      fake.collectToolMemories = async () => ({sources, guides: [], problems: [], more: false});
      fake.rowCandidate = (_, item) => Number(item.origin.display) + Number(item.origin.section);
      const out = await factory(fake).row();
      return [asInt(out.truncated), ...out.candidates];
    }
    case 'page': {
      const total = Number(x), offset = Number(y);
      // The host already supplies a floored i64. Beyond the JS safe integer range
      // the clamp is still exact for these totals. The fake slice reports length only.
      const all = { length: total, slice: (start, end) => ({length: Math.min(end, total) - start}) };
      const out = factory(fake).pageOf(all, offset);
      return [out.offset, out.nextOffset, asInt(out.more)];
    }
    case 'summary_counts': {
      fake.summaryFound = {
        candidates: x.map((tool, i) => ({origin: {tool: toolNames[tool]}, state: stateNames[y[i]], group: groupNames[z[i]]})),
        guides: {length: u}, problems: v,
      };
      const out = await factory(fake).count();
      return out ? [1, out.pending, out.inUse,
        ...out.tools.flatMap(t => [toolNames.indexOf(t.tool), t.count, t.ready, t.inUse])] : [0];
    }
    case 'apply_gate': {
      fake.deps.undoRunning = () => x;
      fake.applying = y;
      fake.deps.lineOf = () => u ? {} : undefined;
      const out = factory(fake).gate({source: {kind: z ? 'row' : 'paste'}});
      return [[undefined, 'busy', 'scan-gone'].indexOf(out.refused)];
    }
    case 'pre_verdict':
    case 'store_verdict': {
      const pre = name === 'pre_verdict';
      let findReached = false;
      fake.memoryChars = () => pre ? u : 0;
      fake.normalizeMemoryText = () => z ? 'edited' : undefined;
      fake.sensitiveReason = () => pre && q ? 'fact' : undefined;
      const candidate = {key: 'key', text: 'original', origin: {}};
      const item = {key: 'key', ...(pre ? {text: 'edit'} : {}),
        scope: pre && v ? 'project' : 'global', projectId: 'project', confirmSensitive: Boolean(r)};
      fake.deps.projects = () => pre && w ? [{id: 'project'}] : [];
      fake.deps.ledger = () => ({
        insertRun() { if (!pre && !z) throw Error('begin'); },
        insertItem() { if (!pre && !u) throw Error('insert'); },
        completeItem() {}, finishRun() {},
      });
      fake.deps.read = () => ({});
      fake.deps.memoryChanged = () => {};
      fake.deps.tables = {
        findSame() {
          findReached = true;
          if (pre || x) throw Error('find');
          return y;
        },
        addThen(record, commit) {
          if (v === 3) throw Error('write');
          if (v === 0) {
            const memory = {id: 'memory', rev: 1};
            commit(memory);
            return {ok: true, memory};
          }
          return {ok: false, code: v === 1 ? 'limit' : 'other'};
        },
      };
      const out = factory(fake).applyItems({source: {kind: 'paste'}, items: pre && x ? [item, item] : [item]},
        pre && !y ? [] : [candidate]);
      if (!pre) assert.equal(Boolean(out.run), !x && !y && Boolean(z) && Boolean(u));
      const verdict = out.results.at(-1);
      const label = pre && !x && findReached ? 'proceed' : (verdict.code ?? verdict.result);
      if (label === 'sensitive') assert.equal(verdict.result, 'needs_action');
      return [resultNames.indexOf(label)];
    }
    case 'apply_finish': {
      let flags = 0;
      fake.deps.memoryChanged = () => { flags |= 1; };
      fake.deps.ledger = () => ({finishRun() { flags |= 2; }});
      fake.deps.read = () => ({});
      const out = factory(fake).finish(x, y ? 'run' : undefined, z);
      return [flags | (out.refused === 'none' ? 4 : 0)];
    }
    default: throw Error(name);
  }
}

for (const entry of JSON.parse(readFileSync(casesFile, 'utf8'))) {
  const actual = await judge(lair, entry);
  const expected = ['has_link', 'notes_code'].includes(entry[0]) ? await judge(spec, entry) : actual;
  assert.ok([...actual, ...expected].every(value => Number.isInteger(value)));
  console.log(JSON.stringify([actual, expected]));
}
