import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

// Exact source lines at Lair 6e7cbdaa, keyed by their one-based line numbers.
const pins = {
  "src/renderer/work-materials.ts": [
    [
      47,
      [
        "const IMAGE_LIMIT = 20 * 1024 * 1024;"
      ]
    ],
    [
      316,
      [
        "const baseFilter = (): SessionFileFilter => ({ query: '', source: '', kind: '', hideBroken: false });"
      ]
    ],
    [
      434,
      [
        "function kindMatches(item: SessionFileItem): boolean {",
        "  if (state.kind === 'attachment') return item.kind === 'attachment';",
        "  if (state.kind === 'result') return item.kind === 'result';",
        "  if (state.kind === 'image') return fileKind(item.name) === 'image';",
        "  return true;",
        "}",
        "",
        "function filtering(): boolean {",
        "  return Boolean(state.query.trim() || state.kind);",
        "}",
        "",
        "function visibleItems(data: SessionData): SessionFileItem[] {",
        "  if (!filtering()) return data.items;",
        "  // 검색어로 다시 물어 받은 결과가 있으면 그것을 쓴다(서버가 이미 이름·경로로 걸렀다). 없으면 기본 목록에서 거른다.",
        "  if (data.found && data.found.key === searchKey()) return data.found.items.filter(kindMatches);",
        "  return data.items.filter(item => kindMatches(item) && matchesFileName(item.name, state.query));",
        "}"
      ]
    ],
    [
      457,
      [
        "function searchFilter(query: string): SessionFileFilter {",
        "  const kind = state.kind === 'image' ? 'image' : '';",
        "  const source: SessionFileFilter['source'] = state.kind === 'attachment' || state.kind === 'result' ? state.kind : '';",
        "  return { ...baseFilter(), query, kind, source };",
        "}",
        "",
        "const searchKey = () => `${state.query.trim()}\\n${state.kind}`;"
      ]
    ],
    [
      487,
      [
        "function buildGroups(data: SessionData, items: SessionFileItem[]): Group[] {",
        "  const pending: SessionFileItem[] = [];",
        "  const queued: SessionFileItem[] = [];",
        "  const turns = new Map<string, Group>();",
        "  const files = new Map<string, Group>();",
        "  for (const item of items) {",
        "    if (item.via === 'pending') { pending.push(item); continue; }",
        "    if (item.via === 'queue') { queued.push(item); continue; }",
        "    if (state.group === 'file') {",
        "      const path = item.path || itemKey(item);",
        "      let file = files.get(path);",
        "      if (!file) { file = { id: `file:${path}`, kind: 'file', items: [] }; files.set(path, file); }",
        "      file.items.push(item);",
        "      continue;",
        "    }",
        "    const id = item.turnId ?? '';",
        "    let group = turns.get(id);",
        "    if (!group) {",
        "      group = { id: `turn:${id}`, kind: 'turn', turnId: id || undefined, items: [] };",
        "      turns.set(id, group);",
        "    }",
        "    if (group.index === undefined && item.turnIndex !== undefined) group.index = item.turnIndex;",
        "    group.status ??= item.turnStatus;",
        "    group.at ??= item.turnAt ?? item.createdAt;",
        "    group.prompt ??= item.prompt;",
        "    group.items.push(item);",
        "  }",
        "  if (state.group === 'file') {",
        "    const newest = (a: SessionFileItem, b: SessionFileItem) => (b.turnIndex ?? -1) - (a.turnIndex ?? -1) || String(b.createdAt ?? '').localeCompare(String(a.createdAt ?? ''));",
        "    const list = Array.from(files.values());",
        "    for (const file of list) file.items.sort(newest);",
        "    list.sort((a, b) => newest(a.items[0]!, b.items[0]!));",
        "    const out: Group[] = [];",
        "    if (pending.length) out.push({ id: 'pending', kind: 'pending', items: pending });",
        "    if (queued.length) out.push({ id: 'queue', kind: 'queue', items: queued });",
        "    return out.concat(list);",
        "  }",
        "  const last = data.lastTurn;",
        "  if (last && !filtering()) {",
        "    let group = turns.get(last.id);",
        "    // 파일이 없는 최근 요청은 진행 중일 때만 구간을 둔다.",
        "    if (!group && active(last.status)) {",
        "      group = { id: `turn:${last.id}`, kind: 'turn', turnId: last.id, items: [] };",
        "      turns.set(last.id, group);",
        "    }",
        "    if (group) {",
        "      group.index = last.index;",
        "      group.status = last.status;",
        "      group.at = last.createdAt;",
        "      group.prompt = last.prompt;",
        "    }",
        "  }",
        "  const ordered = Array.from(turns.values()).sort((a, b) => {",
        "    if (a.index !== undefined && b.index !== undefined) return b.index - a.index;",
        "    return String(b.at ?? '').localeCompare(String(a.at ?? ''));",
        "  });",
        "  const out: Group[] = [];",
        "  if (pending.length) out.push({ id: 'pending', kind: 'pending', items: pending });",
        "  if (queued.length) out.push({ id: 'queue', kind: 'queue', items: queued });",
        "  // 가장 최근 요청이 아닌 구간은 파일이 없으면 보이지 않는다.",
        "  ordered.forEach((group, index) => { if (index === 0 || group.items.length) out.push(group); });",
        "  return out;",
        "}"
      ]
    ],
    [
      551,
      [
        "function problemOf(item: SessionFileItem): Problem {",
        "  if (item.problem === 'denied') return 'denied';",
        "  // 민감 위치 등 안내가 붙은 사용할 수 없는 항목은 준비 중·없음보다 먼저 '읽을 수 없음'으로 본다.",
        "  // 경로에 없다고 실행부가 갈래를 정한 항목(작업 폴더 밖 꼬리표가 붙은 지워진 파일 등)은 없음으로 둔다.",
        "  if (!item.available && item.note && item.problem !== 'missing') return 'denied';",
        "  if (!item.available || item.problem === 'missing') {",
        "    // 결과 파일이 아직 없는데 그 요청이 진행 중이면 곧 생길 파일이다.",
        "    if (item.kind === 'result' && item.turnStatus !== undefined && active(item.turnStatus)) return 'preparing';",
        "    return 'missing';",
        "  }",
        "  // 크기 상한으로 확실히 미리 볼 수 없는 그림만 알린다.",
        "  if (fileKind(item.name) === 'image' && fileExt(item.name) !== 'svg' && item.size !== null && item.size > IMAGE_LIMIT) return 'unsupported';",
        "  return '';",
        "}"
      ]
    ],
    [
      584,
      [
        "function relativeIn(root: string, path: string): string {",
        "  const base = root.replace(/[\\\\/]+$/, '');",
        "  if (!base) return '';",
        "  return path.startsWith(`${base}/`) || path.startsWith(`${base}\\\\`) ? path.slice(base.length + 1).split(/[\\\\/]/).join('/') : '';",
        "}",
        "",
        "function versionInfo(item: SessionFileItem): { folder: string; rel: string; key: string } | undefined {",
        "  if (item.kind !== 'result' || item.via === 'generated' || !item.turnId || !item.available) return undefined;",
        "  if (item.change !== 'added' && item.change !== 'modified') return undefined;",
        "  const folder = sessionRoot(item.sessionId);",
        "  const rel = relativeIn(folder, item.path);",
        "  if (!rel) return undefined;",
        "  return { folder, rel, key: [folder, rel, item.turnId].join('\\n') };",
        "}"
      ]
    ]
  ],
  "src/shared/file-types.ts": [
    [
      1,
      [
        "// 운영 Lair server/file-index.js KIND_BY_EXT·LairFileTypes 와 같은 확장자→종류 표. 파일함의 백엔드 거름과 화면이 같이 쓴다.",
        "const KIND_BY_EXT: Record<string, string> = {",
        "  png: 'image', jpg: 'image', jpeg: 'image', gif: 'image', webp: 'image',",
        "  svg: 'image', bmp: 'image', ico: 'image', heic: 'image', avif: 'image', tiff: 'image', tif: 'image', jfif: 'image',",
        "  mp4: 'video', mov: 'video', webm: 'video', mkv: 'video', avi: 'video', m4v: 'video', ogv: 'video',",
        "  mp3: 'audio', wav: 'audio', m4a: 'audio', ogg: 'audio', flac: 'audio', aac: 'audio', opus: 'audio', oga: 'audio', weba: 'audio',",
        "  md: 'doc', txt: 'doc', pdf: 'doc', docx: 'doc', doc: 'doc', csv: 'doc', xlsx: 'doc', xls: 'doc', rtf: 'doc', odt: 'doc', ppt: 'doc', pptx: 'doc',",
        "  js: 'code', ts: 'code', jsx: 'code', tsx: 'code', py: 'code', go: 'code',",
        "  rs: 'code', rb: 'code', java: 'code', c: 'code', cpp: 'code', h: 'code', hpp: 'code',",
        "  sh: 'code', zsh: 'code', bash: 'code', json: 'code', yaml: 'code', yml: 'code',",
        "  toml: 'code', html: 'code', css: 'code', scss: 'code', sql: 'code', xml: 'code',",
        "  php: 'code', swift: 'code', kt: 'code', dart: 'code', lua: 'code',",
        "};",
        "",
        "export function fileExt(name: string): string {",
        "  return (name || '').split('.').pop()?.toLowerCase() || '';",
        "}",
        "",
        "export function fileKind(name: string): string {",
        "  return KIND_BY_EXT[fileExt(name)] || 'other';",
        "}",
        "",
        "export function normalizeQuery(value: string): string {",
        "  return value.normalize('NFC').toLowerCase();",
        "}",
        "",
        "export function matchesFileName(name: string, query: string): boolean {",
        "  if (!query) return true;",
        "  return normalizeQuery(name).includes(normalizeQuery(query));",
        "}"
      ]
    ]
  ]
};

const [copy, fixture, ...outputs] = process.argv.slice(2);
const renderer = "src/renderer/work-materials.ts";
const fileTypes = "src/shared/file-types.ts";

function pinnedSource(file) {
  const lines = fs.readFileSync(path.join(copy, file), "utf8").split(/\r?\n/);
  return pins[file].map(([start, expected]) => expected.map((line, offset) => {
    assert.equal(lines[start + offset - 1], line, `${file}:${start + offset}`);
    return line;
  }).join("\n")).join("\n");
}

const types = pinnedSource(fileTypes)
  .replace(": Record<string, string>", "")
  .replaceAll("export function", "function")
  .replaceAll(": string", "")
  .replaceAll(": boolean", "");
const materials = pinnedSource(renderer)
  .replace(": { folder: string; rel: string; key: string } | undefined", "")
  .replaceAll(/: (?:SessionFileItem\[\]|SessionFileItem|SessionData|SessionFileFilter\['source'\]|SessionFileFilter|Group\[\]|Problem|string|boolean)/g, "")
  .replaceAll("new Map<string, Group>", "new Map")
  .replaceAll("items[0]!", "items[0]");

const keyExpression = materials.match(/key: (\[folder, rel, item\.turnId\]\.join\('\s*\\n'\))/)[1];
const exports = `return {state, fileKind, fileExt, baseFilter, searchFilter, kindMatches, filtering, searchKey, visibleItems,
  buildGroups, problemOf, relativeIn, versionInfo, versionKey: (folder, rel, item) => ${keyExpression}};`;
const asciiTrim = value => value.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, "");
const asciiLower = value => value.replace(/[A-Z]/g, ch => String.fromCharCode(ch.charCodeAt(0) + 32));
const active = status => status === "active";
const identity = value => value;

function instantiate(spec) {
  const source = spec ? types
    .replace("(name || '').split('.').pop()?.toLowerCase() || ''",
      "asciiLower((name || '').split('.').pop() || '')")
    .replace("KIND_BY_EXT[fileExt(name)] || 'other'",
      "Object.hasOwn(KIND_BY_EXT, fileExt(name)) ? KIND_BY_EXT[fileExt(name)] : 'other'")
    .replace("value.normalize('NFC').toLowerCase()", "asciiLower(value.normalize('NFC'))") : types;
  const body = spec ? materials.replaceAll("state.query.trim()", "asciiTrim(state.query)") : materials;
  return new Function("asciiTrim", "asciiLower", "active", "sessionRoot", "itemKey",
    `const state = {};\n${source}\n${body}\n${exports}`)
    (asciiTrim, asciiLower, active, identity, item => item.name);
}

const original = instantiate(false);
const spec = instantiate(true);
const kinds = ["", "attachment", "result", "image"];
const problems = ["", "preparing", "denied", "missing", "unsupported"];
const buckets = ["pending", "queue", "turn", "file"];
const vias = [undefined, "pending", "queue"];
const encode = value => Buffer.from(value, "utf8").toString("hex");
const item = ([name, kind]) => ({name, kind: kinds[kind + 1], path: name});
const bool = value => Number(value);
const codes = filter => [kinds.indexOf(filter.source), kinds.indexOf(filter.kind), filter.hideBroken];

function queryState(core, query, kind) {
  Object.assign(core.state, {query, kind: kinds[kind]});
}

function result(core, [op, ...args]) {
  switch (op) {
    case "filter": {
      const [query, kind] = args;
      queryState(core, query, kind);
      return [codes(core.baseFilter()), codes(core.searchFilter(query)),
        core.filtering(), encode(core.searchKey())];
    }
    case "types": {
      const [name] = args;
      const kind = core.fileKind(name);
      return [encode(core.fileExt(name)), encode(typeof kind === "string" ? kind : "<inherited>")];
    }
    case "kind": {
      const [kind, itemKind, name] = args;
      queryState(core, "", kind);
      return core.kindMatches(item([name, itemKind]));
    }
    case "visible": {
      const [query, kind, mode, base, found] = args;
      queryState(core, query, kind);
      const items = base.map(item);
      const foundItems = found.map(item);
      const data = {items};
      if (mode) data.found = {key: mode === 1 ? core.searchKey() : "stale", items: foundItems};
      const selected = core.filtering() && mode === 1 ? foundItems : items;
      return core.visibleItems(data).map(value => selected.indexOf(value));
    }
    case "bucket": {
      const [via, byFile] = args;
      queryState(core, "", 0);
      core.state.group = byFile ? "file" : "turn";
      return buckets.indexOf(core.buildGroups({}, [{name: "a", path: "a", via: vias[via]}])[0].kind);
    }
    case "last": {
      const [hasLast, filtering, hasGroup, lastActive] = args;
      queryState(core, filtering ? "x" : "", 0);
      core.state.group = "turn";
      const lastTurn = hasLast ? {id: "last", status: lastActive ? "active" : "done", prompt: "last fields"} : undefined;
      const items = hasGroup ? [{turnId: "last"}] : [];
      const group = core.buildGroups({lastTurn}, items)[0];
      return [Boolean(group && group.items.length === 0), group?.prompt === "last fields"];
    }
    case "shown": {
      // Isolate the exact ordered-turn predicate. buildGroups can synthesize only one empty turn.
      const [index, count] = args;
      const predicate = materials.match(/if \((index === 0 \|\| group\.items\.length)\) out\.push\(group\)/)[1];
      return Boolean(new Function("index", "group", `return ${predicate}`)(index, {items: {length: count}}));
    }
    case "problem": {
      const [code, available, note, kind, hasStatus, turnActive, name, size] = args;
      return problems.indexOf(core.problemOf({problem: [undefined, "denied", "missing"][code],
        available, note, kind: kinds[kind + 1], name, size,
        turnStatus: hasStatus ? (turnActive ? "active" : "done") : undefined}));
    }
    case "relative":
      return encode(core.relativeIn(...args));
    case "version": {
      const [kind, generated, turnId, available, change] = args;
      return Boolean(core.versionInfo({kind: kinds[kind + 1], via: generated ? "generated" : undefined,
        turnId, available, change: [undefined, "added", "modified"][change], sessionId: "/r", path: "/r/a"}));
    }
    case "version_key":
      return encode(core.versionKey(args[0], args[1], {turnId: args[2]}));
    default:
      throw new Error(`Unknown operation ${op}`);
  }
}

function wire([op, ...args]) {
  switch (op) {
    case "visible": {
      const [query, kind, mode, base, found] = args;
      const current = (asciiTrim(query) !== "" || kind !== 0) && mode === 1;
      const items = current ? found : base;
      return [op, query.normalize("NFC"), kind, current, items.length,
        ...items.map(([name]) => name.normalize("NFC")), ...items.map(([, code]) => code)];
    }
    case "problem": {
      const [code, available, note, kind, hasStatus, turnActive, name, size] = args;
      return [op, code, available, Boolean(note), kind, hasStatus, turnActive, name, size !== null, size ?? 0];
    }
    case "version":
      return [op, args[0], args[1], Boolean(args[2]), args[3], args[4]];
    default:
      return [op, ...args];
  }
}

const fixtures = JSON.parse(fs.readFileSync(fixture, "utf8"));
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);
if (outputs[0] === "--wire") {
  const lines = fixtures.map(row => wire(row).map((value, index) => {
    if (index === 0) return value;
    if (typeof value === "string") return encode(value) || "-";
    return typeof value === "boolean" ? bool(value) : value;
  }).join(" "));
  fs.writeFileSync(outputs[1], lines.join("\n") + "\n");
} else {
  const expected = fixtures.map(row => result(spec, row));
  const observed = fixtures.map(row => result(original, row));
  const known = expected.filter((value, index) => !equal(value, observed[index])).length;
  console.log(JSON.stringify(outputs.map(file => {
    const values = fs.readFileSync(file, "utf8").trimEnd().split("\n").map(JSON.parse);
    assert.equal(values.length, fixtures.length);
    const misses = values.flatMap((value, index) => equal(value, expected[index]) ? [] :
      [{fixture: fixtures[index], expected: expected[index], original: observed[index], got: value}]);
    return {differences: misses.length, known, examples: misses.slice(0, 8)};
  })));
}
