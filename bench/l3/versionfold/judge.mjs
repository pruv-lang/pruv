import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join, relative } from 'node:path';

const [copy, seed, rounds] = process.argv.slice(2);
const sourcePath = 'src/backend/file-versions.ts';
const commit = '8bd726318597f67d989e4899e36a423cdec03a51';
const actual = (copy ? readFileSync(join(copy, sourcePath), 'utf8') : execFileSync(
    'git', ['-C', join(homedir(), 'Projects/lair'), 'show', `${commit}:${sourcePath}`],
    { encoding: 'utf8' }
)).split(/\r?\n/);

// LMAP-O: pin each original line before stripping types and injecting host stubs.
const pinned = [
    [15, [
        "const SCAN = 2000;",
        "const MAX_LINES = 100;",
        "const MAX_SOURCES = 20;",
        "const COUNT_LINES = 20;",
        "const PREFETCH_CHUNK = 250;",
        "/** 루프가 캐시에 없는 기록에 닿을 때 후보 목록에서 그 자리부터 한 번에 미리 읽는 개수 */",
        "const PREFETCH_AHEAD = 64;",
    ]],
    [48, [
        "const sha = (bytes: Buffer): string => createHash('sha256').update(bytes).digest('hex');",
    ]],
    [65, [
        "/** 열쇠(작업트리 최상위) 안의 P 의 상대 경로('/' 구분). P 를 품지 않으면 없다. */",
        "function relIn(key: string, P: string): string | undefined {",
        "  const rel = relative(key, P);",
        "  if (!rel || rel === '..' || rel.startsWith(`..${sep}`) || isAbsolute(rel)) return undefined;",
        "  return rel.split(sep).join('/');",
        "}",
        "",
        "function same(a: Content, b: Content): boolean {",
        "  if (a.state === 'absent' && b.state === 'absent') return true;",
        "  return a.state === 'present' && b.state === 'present' && a.sha256 === b.sha256 && (a.fileKind === 'link') === (b.fileKind === 'link');",
        "}",
        "",
        "class Reader {",
        "  private readonly cache = new Map<string, Content>();",
        "  private readonly commits = new Map<string, boolean>();",
        "  constructor(private readonly deps: FileVersionDeps, private readonly rel: Map<string, string>) {}",
        "",
        "  relOf(record: CheckpointRecord): string { return this.rel.get(record.key)!; }",
        "",
        "  keyList(): string[] { return [...this.rel.keys()]; }",
        "",
        "  has(record: CheckpointRecord): boolean { return this.cache.has(record.id); }",
        "",
        "  /** 아직 캐시에 없는 기록들을 열쇠별로 vault.readPathAcross 한 번에 읽어 content() 와 같은 값으로 캐시에 넣는다. 던지면 조용히 넘어가 content() 의 레코드별 읽기가 맡는다. */",
        "  async prefetch(records: CheckpointRecord[], keepBytes = false): Promise<void> {",
        "    const byKey = new Map<string, CheckpointRecord[]>();",
        "    const seen = new Set<string>();",
        "    for (const record of records) {",
        "      const rel = this.rel.get(record.key);",
        "      if (rel === undefined || seen.has(record.id)) continue;",
        "      seen.add(record.id);",
        "      const hit = this.cache.get(record.id);",
        "      if ((hit && (!keepBytes || hit.bytes || hit.state !== 'present')) || excludedAt(record, rel)) continue;",
        "      const list = byKey.get(record.key);",
        "      if (list) list.push(record); else byKey.set(record.key, [record]);",
        "    }",
        "    for (const [key, list] of byKey) {",
        "      const rel = this.rel.get(key)!;",
        "      for (let from = 0; from < list.length; from += PREFETCH_CHUNK) {",
        "        try {",
        "          const chunk = list.slice(from, from + PREFETCH_CHUNK);",
        "          const found = await this.deps.vault.readPathAcross(chunk, rel);",
        "          for (const record of chunk) {",
        "            const item = found.get(record.id);",
        "            if (!item) continue;",
        "            let value: Content;",
        "            if ('gone' in item) value = { state: 'gone' };",
        "            else if ('absent' in item) value = { state: record.excludedTruncated ? 'unknown' : 'absent' };",
        "            else value = { state: 'present', fileKind: item.kind, size: item.bytes.length, sha256: sha(item.bytes), ...(keepBytes ? { bytes: item.bytes } : {}) };",
        "            this.commits.set(record.id, !('gone' in item));",
        "            this.cache.set(record.id, value);",
        "          }",
        "        } catch { /* 레코드별 읽기가 맡는다 */ }",
        "      }",
        "    }",
        "  }",
        "",
        "  /** 그 기록에서 P 의 내용. 제외된 경로는 unknown, 커밋을 못 읽으면 gone. keepBytes 가 아니면 바이트는 버린다. */",
        "  async content(record: CheckpointRecord, keepBytes = false): Promise<Content> {",
        "    const rel = this.relOf(record);",
        "    const hit = this.cache.get(record.id);",
        "    if (hit && (!keepBytes || hit.bytes || hit.state !== 'present')) return hit;",
        "    let value: Content;",
        "    if (excludedAt(record, rel)) value = { state: 'unknown' };",
        "    else {",
        "      let commit = this.commits.get(record.id);",
        "      if (commit === undefined) { commit = await this.deps.vault.hasCommit(record); this.commits.set(record.id, commit); }",
        "      if (!commit) value = { state: 'gone' };",
        "      else {",
        "        try {",
        "          const file = await this.deps.vault.readFile(record.id, rel);",
        "          value = file ? { state: 'present', fileKind: file.kind, size: file.bytes.length, sha256: sha(file.bytes), ...(keepBytes ? { bytes: file.bytes } : {}) }",
        "            : { state: record.excludedTruncated ? 'unknown' : 'absent' };",
        "        } catch { value = { state: 'gone' }; }",
        "      }",
        "    }",
        "    this.cache.set(record.id, keepBytes ? value : { ...value, bytes: undefined });",
        "    return value;",
        "  }",
        "}",
    ]],
    [190, [
        "function keysOf(deps: FileVersionDeps, P: string): Map<string, string> {",
        "  const keys = new Map<string, string>();",
        "  for (const key of deps.store.checkpointKeys()) { const rel = relIn(key, P); if (rel) keys.set(key, rel); }",
        "  return keys;",
        "}",
        "",
        "interface Built { line: FileVersionLine; content: Content }",
        "",
        "function foldSources(a: FileVersionSource[] | undefined, b: FileVersionSource[] | undefined): FileVersionSource[] | undefined {",
        "  const merged = [...(a ?? []), ...(b ?? [])].slice(0, MAX_SOURCES);",
        "  return merged.length ? merged : undefined;",
        "}",
        "",
        "export async function listFileVersions(deps: FileVersionDeps, folder: string, path: string): Promise<FileVersionList> {",
        "  const P = await resolveVersionPath(folder, path);",
        "  const keys = keysOf(deps, P);",
        "  const reader = new Reader(deps, keys);",
        "  let more = false;",
        "  const lines: Built[] = [];",
        "  const firsts: Built[] = [];",
        "  let newest: CheckpointRecord | undefined;",
        "  let counted = 0;",
        "",
        "  for (const key of keys.keys()) {",
        "    const scan = deps.store.recentCheckpoints(key, SCAN);",
        "    if (!scan.length) continue;",
        "    if (scan.length >= SCAN) more = true;",
        "    if (!newest || scan[0].at > newest.at) newest = scan[0];",
        "    // 직전 기록은 루프가 닿을 때 한 번만 찾는다(옛 방식처럼 필요한 만큼만 조회).",
        "    const preds = new Map<number, CheckpointRecord | undefined>();",
        "    const predOf = (index: number): CheckpointRecord | undefined => {",
        "      if (preds.has(index)) return preds.get(index);",
        "      const record = scan[index];",
        "      const pred = !record.prev ? undefined : scan[index + 1]?.id === record.prev ? scan[index + 1] : deps.store.readCheckpoint(record.prev);",
        "      preds.set(index, pred);",
        "      return pred;",
        "    };",
        "    // 루프가 캐시에 없는 기록에 닿으면 그 자리부터 루프와 같은 규칙으로 후보 PREFETCH_AHEAD 개(와 직전·요청 전 기록)를 한꺼번에 읽는다.",
        "    // 읽기 실패는 content 의 기록별 읽기가 맡는다.",
        "    const aheadFrom = (start: number, head: boolean): CheckpointRecord[] => {",
        "      const batch: CheckpointRecord[] = head ? [scan[0]] : [];",
        "      let taken = 0;",
        "      for (let index = start; index < scan.length && taken < PREFETCH_AHEAD; index += 1) {",
        "        const record = scan[index];",
        "        if (!record.prev) continue;",
        "        const pred = predOf(index);",
        "        const complete = !record.changesOverflow && !record.broken && !record.interleaved && pred !== undefined;",
        "        if (complete && !record.changes.some(change => change.path === keys.get(key))) continue;",
        "        taken += 1;",
        "        batch.push(record);",
        "        if (pred) batch.push(pred);",
        "        if (record.owner === 'request') {",
        "          const session = deps.session(record.sessionId);",
        "          const turn = session !== undefined && !deps.store.isTemporary(record.sessionId) ? session.turns.find(item => item.id === record.turnId) : undefined;",
        "          const beforeId = turn?.checkpoint?.before;",
        "          const before = beforeId ? deps.store.readCheckpoint(beforeId) : undefined;",
        "          if (before && before.key === record.key) batch.push(before);",
        "        }",
        "      }",
        "      return batch;",
        "    };",
        "    const pending: { line: FileVersionLine; pred: CheckpointRecord; record: CheckpointRecord; predContent: Content }[] = [];",
        "    const folded = new Set<FileVersionLine>();",
        "    const built: Built[] = [];",
        "    let oldestPred: CheckpointRecord | undefined;",
        "    let capped = false;",
        "    let headDone = false;",
        "    for (let index = 0; index < scan.length; index += 1) {",
        "      const record = scan[index];",
        "      if (!record.prev) continue;",
        "      const pred = predOf(index);",
        "      const complete = !record.changesOverflow && !record.broken && !record.interleaved && pred !== undefined;",
        "      if (complete && !record.changes.some(change => change.path === keys.get(key))) continue;",
        "      if (!reader.has(record)) { await reader.prefetch(aheadFrom(index, !headDone)); headDone = true; }",
        "      const cur = await reader.content(record);",
        "      const predContent = pred ? await reader.content(pred) : undefined;",
        "      // 기록이 불완전하면 바이트를 직접 비교한다. 같으면 변경 없음이다.",
        "      if (!complete && predContent && same(cur, predContent)) continue;",
        "      const flags: FileVersionFlag[] = [];",
        "      if (!complete) flags.push('incomplete');",
        "      if (record.unconfirmed) flags.push('unconfirmed');",
        "      if (record.mixed || record.peers?.length || record.peersOverflow) flags.push('mixed');",
        "      const line: FileVersionLine = { id: record.id, kind: 'outside', at: record.at, state: cur.state, ...(cur.fileKind ? { fileKind: cur.fileKind } : {}),",
        "        ...(cur.size !== undefined ? { size: cur.size } : {}), ...(cur.sha256 ? { sha256: cur.sha256 } : {}), flags };",
        "      if (record.owner === 'op') line.kind = 'op';",
        "      else if (record.owner === 'request') await classifyRequest(deps, reader, record, cur, line);",
        "      else if (cur.state === 'present' && cur.sha256 && deps.appWrites(P).includes(cur.sha256)) line.kind = 'app';",
        "      if (counted < COUNT_LINES && pred && pred.key === record.key && cur.state === 'present' && (predContent?.state === 'present' || predContent?.state === 'absent')) {",
        "        counted += 1;",
        "        pending.push({ line, pred, record, predContent });",
        "      }",
        "      // 바이트가 같은 이웃 줄은 한 줄로 접되 출처 목록은 남긴다.",
        "      const last = built[built.length - 1];",
        "      if (last && same(last.content, cur)) {",
        "        last.line.sources = foldSources(last.line.sources, line.sources);",
        "        for (const flag of flags) if (!last.line.flags.includes(flag)) last.line.flags.push(flag);",
        "        delete last.line.added; delete last.line.removed;",
        "        folded.add(last.line);",
        "        oldestPred = pred;",
        "        continue;",
        "      }",
        "      if (built.length >= MAX_LINES) { capped = true; break; }",
        "      built.push({ line, content: cur });",
        "      oldestPred = pred;",
        "    }",
        "    // 줄 수는 열쇠마다 한 번에 센다. 접힌 줄과 목록에 못 든 줄은 채우지 않는다.",
        "    const kept = new Set(built.map(item => item.line));",
        "    const wanted = pending.filter(item => kept.has(item.line) && !folded.has(item.line));",
        "    if (wanted.length) {",
        "      const fill = (item: (typeof wanted)[number], found: { added: number; removed: number } | undefined): void => {",
        "        if (found && (item.predContent.state === 'present' || found.removed === 0)) { item.line.added = found.added; item.line.removed = found.removed; }",
        "      };",
        "      let counts: ({ added: number; removed: number } | undefined)[] | undefined;",
        "      try { counts = await deps.vault.diffNumstatPaths(wanted.map(item => [item.pred, item.record] as const), keys.get(key)!); } catch { counts = undefined; }",
        "      if (counts) wanted.forEach((item, index) => fill(item, counts![index]));",
        "      else {",
        "        // 묶음이 던지면 쌍마다 하나씩 센다. 그래도 실패한 쌍만 줄 수 없이 둔다.",
        "        for (const item of wanted) {",
        "          try { fill(item, await deps.vault.diffNumstatPath(item.pred, item.record, keys.get(key)!)); } catch { /* 줄 수를 못 세도 판은 보인다 */ }",
        "        }",
        "      }",
        "    }",
        "    if (capped) more = true;",
        "    lines.push(...built);",
        "    // 처음 기록된 내용: 가장 오래된 판 줄의 직전 기록(변경 줄이 없으면 최근 기록)",
        "    if (!capped) {",
        "      const base = built.length ? oldestPred : scan[0];",
        "      if (base) {",
        "        const content = await reader.content(base);",
        "        if (content.state === 'present') firsts.push({ line: { id: base.id, kind: 'first', at: base.at, state: 'present', ...(content.fileKind ? { fileKind: content.fileKind } : {}),",
        "          ...(content.size !== undefined ? { size: content.size } : {}), ...(content.sha256 ? { sha256: content.sha256 } : {}), flags: [] }, content });",
        "      }",
        "    }",
        "  }",
        "",
        "  lines.sort((a, b) => b.line.at.localeCompare(a.line.at));",
        "  const versions = lines.slice(0, MAX_LINES).map(item => item.line);",
        "  if (lines.length > MAX_LINES) more = true;",
        "  else {",
        "    const first = firsts.sort((a, b) => a.line.at.localeCompare(b.line.at))[0];",
        "    if (first) versions.push(first.line);",
        "  }",
        "",
        "  const { now, content: disk, mtime } = await readNow(P, false);",
        "  if (newest) {",
        "    const latest = await reader.content(newest);",
        "    now.unrecorded = (latest.state === 'present' || latest.state === 'absent') && !same(latest, disk) && disk.state !== 'unknown';",
        "  }",
        "  now.app = disk.state === 'present' && disk.fileKind !== 'link' && !!disk.sha256 && deps.appWrites(P).includes(disk.sha256);",
        "  if (now.unrecorded) {",
        "    versions.unshift({ id: 'now', kind: 'now', at: mtime ?? new Date().toISOString(), state: disk.state === 'present' ? 'present' : 'absent',",
        "      ...(disk.fileKind ? { fileKind: disk.fileKind } : {}), ...(disk.size !== undefined ? { size: disk.size } : {}), ...(disk.sha256 ? { sha256: disk.sha256 } : {}),",
        "      flags: now.app ? ['unrecorded', 'app'] : ['unrecorded'] });",
        "  }",
        "  // 가장 최근 기록(이미 읽은 것)의 제외 목록에서 까닭만 꺼낸다. 목록이 잘렸어도 보존된 목록에서 맞은 까닭은 그대로 돌려준다.",
        "  const excluded = newest ? excludedAt(newest, keys.get(newest.key)!) : undefined;",
        "  return { name: basename(P), versions, ...(more ? { more: true as const } : {}), now, ...(excluded ? { excluded } : {}) };",
        "}",
        "",
        "/** 사용자 글(asyncReplyDisplay 기준)의 첫 줄이 없으면 그 요청의 종류 데이터. firstLine 이 '(첨부만)' 을 돌려주는 경우와 같다. */",
        "function untitledOf(turn: Turn): { delegations: number; children: number; attachments: number } | undefined {",
        "  const hasLine = asyncReplyDisplay(turn.prompt ?? '').split('\\n').some(item => item.trim());",
        "  if (hasLine) return undefined;",
        "  const children = turn.delivery?.childIds?.length ?? 0;",
        "  const all = turn.delivery?.delegationIds.length ?? 0;",
        "  return { delegations: Math.max(0, all - children), children, attachments: turn.attachments?.length ?? 0 };",
        "}",
        "",
        "/** 요청 기록 줄: 그 요청의 앞 체크포인트와 바이트를 직접 비교해 달라졌을 때만 AI 로 본다. */",
        "async function classifyRequest(deps: FileVersionDeps, reader: Reader, record: CheckpointRecord, cur: Content, line: FileVersionLine): Promise<void> {",
        "  const session = deps.session(record.sessionId);",
        "  const known = session !== undefined && !deps.store.isTemporary(record.sessionId);",
        "  const turn = known ? session.turns.find(item => item.id === record.turnId) : undefined;",
        "  const untitled = turn ? untitledOf(turn) : undefined;",
        "  const title = untitled ? '' : (turn ? firstLine(turn) : (session?.title ?? ''));",
        "  const source: FileVersionSource = { id: record.id, at: record.at };",
        "  if (known) {",
        "    source.sessionId = record.sessionId;",
        "    source.turnId = record.turnId;",
        "    if (untitled) source.untitled = untitled;",
        "    else source.title = title;",
        "  } else source.deleted = true;",
        "  line.sources = [source];",
        "  if (known) {",
        "    line.sessionId = record.sessionId;",
        "    line.turnId = record.turnId;",
        "    if (untitled) line.untitled = untitled;",
        "    else line.title = title;",
        "  } else line.deleted = true;",
        "  if (turn?.execution) { line.engine = turn.execution.engine; line.model = turn.execution.model; }",
        "  const beforeId = turn?.checkpoint?.before;",
        "  const before = beforeId ? deps.store.readCheckpoint(beforeId) : undefined;",
        "  const beforeContent = before && before.key === record.key ? await reader.content(before) : undefined;",
        "  const sure = (value: Content | undefined): value is Content => value?.state === 'present' || value?.state === 'absent';",
        "  if (sure(beforeContent) && sure(cur)) { line.kind = same(beforeContent, cur) ? 'overlap' : 'ai'; return; }",
        "  line.kind = 'overlap';",
        "  if (!line.flags.includes('incomplete')) line.flags.push('incomplete');",
        "}",
    ]],
];
const chunks = pinned.map(([line, expected]) => expected.map((want, offset) => {
    const index = line + offset - 1;
    assert.equal(actual[index], want, `${sourcePath}:${index + 1}`);
    return actual[index];
}).join('\n'));

const stub = `
import { createHash } from 'node:crypto';
import { basename, isAbsolute, relative, sep, join } from 'node:path';
const resolveVersionPath = async (folder, path) => join(folder, path);
let diskFixture;
export const setDisk = value => { diskFixture = value; };
const readNow = async () => ({ ...diskFixture, now: { ...diskFixture.now } });
const excludedAt = record => record.excluded ? 'ignored' : undefined;
const firstLine = turn => turn.prompt.split('\\n')[0];
const asyncReplyDisplay = text => text;
`;
// Node 26 strips types but no longer transforms parameter properties.
const typescript = [stub, ...chunks, 'export { same, foldSources, classifyRequest };'].join('\n')
    .replace(
        'constructor(private readonly deps: FileVersionDeps, private readonly rel: Map<string, string>) {}',
        'constructor(deps: FileVersionDeps, rel: Map<string, string>) { this.deps = deps; this.rel = rel; }',
    );
const js = stripTypeScriptTypes(typescript);
const { listFileVersions, setDisk, same, foldSources, classifyRequest } =
    await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));

const states = ['present', 'absent', 'unknown', 'gone'];
const kinds = ['ai', 'app', 'outside', 'op', 'overlap', 'first', 'now'];
const flags = ['incomplete', 'unconfirmed', 'mixed', 'unrecorded', 'app'];
const kindOwner = [undefined, 'op', 'request'];
const at = offset => new Date(Date.UTC(2026, 0, 1) + offset).toISOString();
const digest = b => createHash('sha256').update(b).digest('hex');
const bytes = hash => Buffer.from(String(hash));
const fixtures = [];
const bool = value => Number(Boolean(value));

function add(label, words, expected) {
    fixtures.push({ label, input: words.join(' '), expected: expected.join(',') });
}

function content(state, hash = 0, link = false) {
    return state === 0
        ? { state: states[state], fileKind: link ? 'link' : 'file', sha256: digest(bytes(hash)) }
        : state < 0 ? undefined : { state: states[state] };
}

function encodeLine(line) {
    const sourceIds = (line.sources ?? []).map(source => Number(source.id));
    const mask = [...new Set(line.flags)].reduce((bits, flag) => {
        assert(flags.includes(flag));
        return bits | (1 << flags.indexOf(flag));
    }, 0);
    return [
        line.id === 'now' ? 0 : Number(line.id), kinds.indexOf(line.kind), mask, states.indexOf(line.state),
        bool('added' in line), bool('removed' in line), sourceIds.length, ...sourceIds,
    ];
}

async function listing(label, keys, disk = [1], { app = [0], batchFails = false } = {}) {
    const folder = '/outer/inner';
    const path = 'file';
    const file = join(folder, path);
    const records = new Map(), sessions = new Map(), scans = new Map();
    const appDigests = app.map(hash => digest(bytes(hash)));
    const hashes = new Map();
    const intern = sha => {
        if (sha === undefined) return -1;
        if (!hashes.has(sha)) hashes.set(sha, hashes.size);
        return hashes.get(sha);
    };
    const encodeContent = value => [
        value ? states.indexOf(value.state) : -1, bool(value?.fileKind === 'link'), intern(value?.sha256),
    ];
    let id = 1;
    const create = (key, value, stamp) => {
        const record = { id: String(id++), key, at: at(stamp), value, excluded: value[0] === 2 };
        records.set(record.id, record);
        return record;
    };
    const counts = record => record.removed === undefined ? undefined : { added: 7, removed: record.removed };
    const vaultFile = record => record.value[0] === 0
        ? { kind: record.value[2] ? 'link' : 'file', bytes: bytes(record.value[1] ?? 0) } : undefined;
    for (const [keyIndex, specs] of keys.entries()) {
        // Both keys contain the requested path.
        const key = keyIndex === 0 ? '/outer' : folder;
        const scan = [];
        scans.set(key, scan);
        for (const [i, spec] of specs.entries()) {
            const {
                cur = [0, i + 1], pred = [1], before = [1], owner = 0, stamp = 3000 - i,
                prev = true, touched = true, overflow = false, broken = false, interleaved = false,
                unconfirmed = false, mixed = false, peers = [], peersOverflow = false,
                crossPred = false, crossBefore = false, unknownSession = false, temporary = false,
                removed, excludedTruncated = false,
            } = spec;
            const otherKey = keyIndex === 0 ? folder : '/outer';
            const p = prev && pred ? create(crossPred ? otherKey : key, pred, spec.predStamp ?? stamp - 1) : undefined;
            const b = before ? create(crossBefore ? otherKey : key, before, stamp - 2) : undefined;
            const record = create(key, cur, stamp);
            Object.assign(record, {
                prev: prev ? p?.id ?? 'missing' : undefined, owner: kindOwner[owner], removed,
                changesOverflow: overflow, broken, interleaved, unconfirmed, mixed, peers, peersOverflow,
                changes: touched ? [{ path: relative(key, file) }] : [],
                sessionId: record.id, turnId: 'turn', temporary, excludedTruncated,
            });
            if (excludedTruncated && cur[0] === 2) record.excluded = false;
            if (!unknownSession) {
                sessions.set(record.sessionId, { turns: [{ id: 'turn', prompt: 'Turn', checkpoint: { before: b?.id } }] });
            }
            scan.push(record);
        }
    }
    const deps = {
        store: {
            checkpointKeys: () => [...scans.keys()],
            recentCheckpoints: (key, limit) => scans.get(key).slice(0, limit),
            readCheckpoint: recordId => records.get(recordId),
            isTemporary: sessionId => records.get(sessionId).temporary,
        },
        vault: {
            hasCommit: async record => record.value[0] !== 3,
            readFile: async recordId => vaultFile(records.get(recordId)),
            readPathAcross: async batch => new Map(batch.map(record => [
                record.id, record.value[0] === 3 ? { gone: true } : vaultFile(record) ?? { absent: true },
            ])),
            diffNumstatPaths: async pairs => {
                if (batchFails) throw Error('batch unavailable');
                return pairs.map(([, record]) => counts(record));
            },
            diffNumstatPath: async (_, record) => counts(record),
        },
        session: sessionId => sessions.get(sessionId),
        appWrites: () => appDigests,
    };
    const diskContent = content(...disk);
    setDisk({ content: diskContent, now: { unrecorded: false, app: false }, mtime: at(4000) });
    const result = await listFileVersions(deps, folder, path);

    let newest;
    for (const scan of scans.values()) {
        if (scan.length && (!newest || scan[0].at > newest.at)) newest = scan[0];
    }
    const of = record => {
        if (!record) return undefined;
        return record.value[0] === 1 && record.excludedTruncated ? content(2) : content(...record.value);
    };
    const appHit = value => bool(appDigests.includes(value?.sha256));
    const words = ['list', bool(newest), ...encodeContent(of(newest)), ...encodeContent(diskContent), appHit(diskContent), scans.size];
    for (const scan of scans.values()) {
        const taken = scan.slice(0, 2000);
        words.push(taken.length);
        for (const record of taken) {
            const pred = records.get(record.prev);
            const session = record.temporary ? undefined : sessions.get(record.sessionId);
            const before = records.get(session?.turns[0].checkpoint.before);
            const cur = of(record);
            words.push(
                record.id, record.at, pred?.id ?? -1, pred?.at ?? '-', bool(counts(record)), record.removed ?? 0,
                bool(record.prev), bool(pred), bool(record.changesOverflow), bool(record.broken), bool(record.interleaved),
                bool(record.changes.length), bool(record.unconfirmed), bool(record.mixed || record.peers.length || record.peersOverflow),
                kindOwner.indexOf(record.owner), bool(pred?.key === record.key), appHit(cur),
                ...encodeContent(cur), ...encodeContent(of(pred)), ...encodeContent(before?.key === record.key ? of(before) : undefined),
            );
        }
    }
    add(label, words, [bool(result.more), bool(result.now.unrecorded), bool(result.now.app), ...result.versions.flatMap(encodeLine)]);
}

// Direct entry checks use the original helpers, including request classification.
const values = [[-1], [0, 0], [0, 0, true], [0, 1], [0, 1, true], [1], [2], [3]];
const wire = ([state, hash = 0, link = false]) => [state, bool(link), state === 0 ? hash : -1];
for (const a of values) {
    for (const b of values) {
        if (a[0] >= 0 && b[0] >= 0) {
            add('same content', ['same', ...wire(a), ...wire(b)], [bool(same(content(...a), content(...b)))]);
        }
        if (b[0] >= 0) {
            const record = { id: 'request', key: 'key', at: at(0), sessionId: 's', turnId: 't' };
            const before = { id: 'before', key: record.key };
            const deps = {
                session: () => ({ turns: [{ id: 't', prompt: 'Turn', checkpoint: { before: 'before' } }] }),
                store: { isTemporary: () => false, readCheckpoint: () => a[0] < 0 ? undefined : before },
            };
            const line = { flags: [] };
            await classifyRequest(deps, { content: async () => content(...a) }, record, content(...b), line);
            const request = line.kind === 'ai' ? 0 : line.flags.includes('incomplete') ? 2 : 1;
            add('request classification', ['request', ...wire(a), ...wire(b)], [request]);
        }
    }
}
for (const a of [0, 1, 19, 20, 21, 50]) {
    for (const b of [0, 1, 19, 20, 21]) {
        const sources = n => n ? Array.from({ length: n }, (_, i) => ({ id: String(i) })) : undefined;
        add('source take', ['source', a, b], [foldSources(sources(a), sources(b))?.length ?? 0]);
    }
}

const rows = (n, f) => Array.from({ length: n }, (_, i) => f(i));
const distinct = n => rows(n, i => ({ cur: [0, i + 1] }));
await listing('no keys', [], [0, 0]);
await listing('empty scan', [[]]);
await listing('first from scan head, despite scan truncation', [rows(2001, () => ({ prev: false, cur: [0, 0] }))], [0, 0]);
await listing('101 distinct plus cap tail', [[...distinct(101), { cur: [0, 100], owner: 2 }]]);
await listing('fold at cap before a distinct capping record', [[
    ...distinct(100), { cur: [0, 100], owner: 2, before: null, mixed: true }, { cur: [0, 101] },
], [{ prev: false, cur: [0, 8] }]]);
await listing('101 lines across keys', [distinct(60), distinct(41)]);
await listing('stable ties at merge cut', [rows(80, () => ({ cur: [3], stamp: 1 })), rows(80, () => ({ cur: [3], stamp: 1 }))]);
await listing('first ties preserve key order', [
    [{ pred: [0, 4], predStamp: 2 }], [{ pred: [0, 5], predStamp: 2 }],
]);
await listing('capped key still permits first from another key', [distinct(101), [{ prev: false }]]);
await listing('source cap and flag union', [rows(24, i => ({
    owner: 2, cur: [0, 0], before: i === 2 ? null : [0, 0], unconfirmed: i === 3, peers: i === 4 ? ['peer'] : [],
}))], [0, 0, true]);
await listing('count budget across keys; folded records consume slots', [
    rows(18, () => ({ cur: [0, 0], removed: 0 })),
    [{ removed: 1 }, { removed: 0 }, { removed: 0 }],
], [0, 0], { batchFails: true });
await listing('capping record consumes count budget', [
    [...rows(100, () => ({ cur: [3] })), { removed: 0 }],
    rows(20, i => ({ cur: [0, i + 200], stamp: 3500 - i, removed: 0 })),
]);
await listing('cross-key pred does not count; absent pred removed rule', [[
    { removed: 0, crossPred: true }, { removed: 3 }, { removed: 0 }, { pred: [0, 8], removed: 3 },
]]);
await listing('skip and incomplete cases', [[
    { prev: false }, { touched: false }, { overflow: true, cur: [0, 8], pred: [0, 8] },
    { broken: true, cur: [1], pred: [1] }, { interleaved: true, cur: [0, 8], pred: [0, 8, true] },
    { pred: null, owner: 2, unknownSession: true }, { owner: 2, temporary: true }, { owner: 2, crossBefore: true },
]], [2]);
await listing('last folded record determines base', [[
    { cur: [0, 0], pred: [0, 8] }, { cur: [0, 0], pred: [0, 9] },
]]);
await listing('last record without pred clears base', [[
    { cur: [0, 0], pred: [0, 8] }, { cur: [0, 0], pred: null },
]]);
await listing('newest across keys sets now, ties preserve earlier key', [
    [{ prev: false, cur: [0, 0], stamp: 8 }], [{ prev: false, cur: [0, 1], stamp: 8 }],
], [0, 0]);
await listing('later key can be newest', [
    [{ prev: false, cur: [0, 0], stamp: 8 }], [{ prev: false, cur: [0, 1], stamp: 9 }],
], [0, 0]);

let rng = Number(seed) >>> 0;
const random = n => {
    rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
    return Math.floor(rng / 4294967296 * n);
};
const chance = n => random(n) === 0;
const randomContent = () => [random(7) % 4, random(6), chance(4)];
for (let trial = 0; trial < Number(rounds); trial++) {
    const keys = rows(1 + random(2), () => rows(random(1 + (trial % 11 === 0 ? 130 : 25)), i => ({
        cur: randomContent(), pred: chance(7) ? null : randomContent(), before: chance(7) ? null : randomContent(),
        owner: random(3), stamp: 2000 - i + random(3), prev: !chance(8), touched: !chance(4),
        overflow: chance(7), broken: chance(11), interleaved: chance(9),
        mixed: chance(5), unconfirmed: chance(5), peersOverflow: chance(8), crossPred: chance(8),
        crossBefore: chance(8), unknownSession: chance(8), temporary: chance(8), excludedTruncated: chance(8),
        removed: chance(4) ? undefined : random(3),
    })));
    await listing(`random ${trial}`, keys, randomContent(), { app: [random(6)], batchFails: chance(3) });
}
console.log(JSON.stringify(fixtures));
