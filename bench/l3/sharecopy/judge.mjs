import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { basename, extname, join } from 'node:path';
import { runInNewContext } from 'node:vm';

// Exact Lair 8bd72631 lines. Validate every line before compiling snippets.
const pinned = {
  "src/shared/share-format.ts": {
    "10": "export const SHARE_LIMITS = {",
    "11": "  turns: 100,",
    "12": "  files: 20,",
    "13": "  textBytes: 512 * 1024,",
    "14": "  imageBytes: 2 * 1024 * 1024,",
    "15": "  /** 압축 전 사본 JSON 전체 */",
    "16": "  totalBytes: 8 * 1024 * 1024,",
    "17": "  live: 200,",
    "18": "  drafts: 20,",
    "19": "  draftBytes: 64 * 1024 * 1024,",
    "20": "  draftMs: 10 * 60_000,",
    "21": "} as const;",
    "32": "export const SHARE_IMAGE_TYPES: Readonly<Record<string, string>> = {",
    "33": "  png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp',",
    "34": "};",
    "43": "export const SHARE_PATH_PREFIX = '/lair/share/';",
    "44": "",
    "45": "export function shareLink(base: string, id: string, key: string): string {",
    "46": "  return `${base.replace(/\\/+$/, '')}${SHARE_PATH_PREFIX}${id}#k=${key}`;",
    "47": "}"
  },
  "src/backend/share-build.ts": {
    "44": "const none = (): ShareFindings => ({ secrets: 0, emails: 0, paths: 0 });",
    "45": "const add = (into: ShareFindings, more: ShareFindings): void => { into.secrets += more.secrets; into.emails += more.emails; into.paths += more.paths; };",
    "47": "type ReportItems = NonNullable<ShareEnvelopeTurn['reportItems']>;",
    "48": "/** 보고 줄 목록의 칸 순서와 미리 보기 머리말 키. */",
    "49": "const REPORT_HEADS = [['verified', 'web.share.reportVerified'], ['unverified', 'web.share.reportUnverified'], ['remaining', 'web.share.reportRemaining']] as const;",
    "50": "",
    "51": "/** 글 한 덩이의 가린 판·그대로 판과 찾은 수. */",
    "52": "function scanText(raw: string): { masked: string; findings: ShareFindings } {",
    "53": "  const result = redact(raw);",
    "54": "  return { masked: result.text, findings: { ...result.redactions } };",
    "55": "}",
    "56": "",
    "57": "/** 작업 결과 보고의 줄마다 한 번씩 가린다. 빈 목록은 칸을 빼고, 세 목록이 다 비면 undefined. */",
    "58": "function scanReport(report: AgentReport | undefined): { raw: ReportItems; masked: ReportItems; findings: ShareFindings } | undefined {",
    "59": "  if (!report) return undefined;",
    "60": "  const raw: ReportItems = {};",
    "61": "  const masked: ReportItems = {};",
    "62": "  const findings = none();",
    "63": "  for (const [field] of REPORT_HEADS) {",
    "64": "    const list = report[field];",
    "65": "    if (!list?.length) continue;",
    "66": "    const scanned = list.map(scanText);",
    "67": "    raw[field] = list;",
    "68": "    masked[field] = scanned.map(item => item.masked);",
    "69": "    for (const item of scanned) add(findings, item.findings);",
    "70": "  }",
    "71": "  return Object.keys(raw).length ? { raw, masked, findings } : undefined;",
    "72": "}",
    "73": "",
    "74": "/** 보고 줄 목록에 화면 언어 머리말을 붙인 미리 보기 글(\"머리말\\n- 줄\" 묶음을 빈 줄로 이은 것). */",
    "75": "function reportText(items: ReportItems, language: UiLanguage): string {",
    "76": "  const parts: string[] = [];",
    "77": "  for (const [field, head] of REPORT_HEADS) {",
    "78": "    const list = items[field];",
    "79": "    if (list?.length) parts.push(`${webText.in(language, head)}\\n${list.map(line => `- ${line}`).join('\\n')}`);",
    "80": "  }",
    "81": "  return parts.join('\\n\\n');",
    "82": "}",
    "83": "",
    "84": "function decodeText(bytes: Buffer): string | undefined {",
    "85": "  if (bytes.includes(0)) return undefined;",
    "86": "  try { return new TextDecoder('utf-8', { fatal: true }).decode(bytes); } catch { return undefined; }",
    "87": "}",
    "88": "",
    "89": "export async function buildShare(input: ShareBuildInput): Promise<ShareBuilt> {",
    "90": "  const { session } = input;",
    "91": "  const sections: ShareDraftSection[] = [];",
    "92": "  const skipped: ShareSkipped[] = [];",
    "93": "  const findings = none();",
    "94": "  const maskedTurns: ShareEnvelopeTurn[] = [];",
    "95": "  const rawTurns: ShareEnvelopeTurn[] = [];",
    "96": "  const included: Turn[] = [];",
    "97": "",
    "98": "  // 공개 제목은 이 컴퓨터 목록용 제목과 따로 두고 같이 검사한다(논쟁 1).",
    "99": "  // 제목이 비면 미리 보기 구역만 화면 언어 대체 글로 채우고, 봉투에는 빈 제목 그대로 싣는다(받는 페이지가 받는 사람 언어로 그린다).",
    "100": "  const title = scanText(session.title);",
    "101": "  const untitled = session.title ? undefined : webText.in(input.language, 'web.share.untitled');",
    "102": "  sections.push({ kind: 'title', findings: title.findings, masked: untitled ?? title.masked, raw: untitled ?? session.title });",
    "103": "  add(findings, title.findings);",
    "104": "",
    "105": "  // 턴: 끝난 것만, 대화 순서대로, 100개까지(L1)",
    "106": "  const wanted = new Set(input.turnIds);",
    "107": "  for (const turn of session.turns) {",
    "108": "    if (!wanted.has(turn.id)) continue;",
    "109": "    if (turn.status !== 'completed') {",
    "110": "      const i18n = wire('wireWork.share.skip.notCompleted');",
    "111": "      skipped.push({ turnId: turn.id, code: 'missing', reason: wireKo(i18n), reasonI18n: i18n });",
    "112": "      continue;",
    "113": "    }",
    "114": "    if (included.length >= SHARE_LIMITS.turns) {",
    "115": "      const i18n = wire('wireWork.share.skip.turnLimit', { count: SHARE_LIMITS.turns });",
    "116": "      skipped.push({ turnId: turn.id, code: 'limit', reason: wireKo(i18n), reasonI18n: i18n });",
    "117": "      continue;",
    "118": "    }",
    "119": "    included.push(turn);",
    "120": "  }",
    "121": "  if (!included.length) throw new WireError(wire('wireWork.share.noTurns'));",
    "122": "",
    "123": "  for (const turn of included) {",
    "124": "    const engine = turn.execution?.engine ?? session.engine;",
    "125": "    const engineName = engine ? originLabel(String(engine), input.language) : undefined;",
    "126": "    const model = turn.execution?.model ?? session.model;",
    "127": "    // 공유 문서에는 Codex 비동기 질문 답을 사람 글로 담는다.",
    "128": "    const promptText = asyncReplyDisplay(turn.prompt, input.language);",
    "129": "    const prompt = scanText(promptText);",
    "130": "    const reply = scanText(splitReply(turn.reply).body);",
    "131": "    const report = scanReport(turn.report ?? splitReply(turn.reply).report);",
    "132": "    const names = (turn.attachments ?? []).map(file => file.name.split(/[\\\\/]/).pop() || file.name);",
    "133": "    const scannedNames = names.map(scanText);",
    "134": "    // 엔진·모델 이름은 따로 보이는 칸이 없어 그 요청의 요청 글 칸에 센다.",
    "135": "    const engineScan = scanText(engineName ?? '');",
    "136": "    const modelScan = scanText(model ?? '');",
    "137": "    const extra = none();",
    "138": "    add(extra, engineScan.findings); add(extra, modelScan.findings);",
    "139": "    const promptFindings = { ...prompt.findings }; add(promptFindings, extra);",
    "140": "    sections.push({ kind: 'prompt', turnId: turn.id, findings: promptFindings, masked: prompt.masked, raw: promptText });",
    "141": "    sections.push({ kind: 'reply', turnId: turn.id, findings: reply.findings, masked: reply.masked, raw: splitReply(turn.reply).body });",
    "142": "    if (report) sections.push({ kind: 'report', turnId: turn.id, findings: report.findings, masked: reportText(report.masked, input.language), raw: reportText(report.raw, input.language) });",
    "143": "    if (names.length) {",
    "144": "      const nameFindings = none();",
    "145": "      for (const item of scannedNames) add(nameFindings, item.findings);",
    "146": "      sections.push({ kind: 'attachments', turnId: turn.id, findings: nameFindings, masked: scannedNames.map(item => item.masked).join('\\n'), raw: names.join('\\n') });",
    "147": "    }",
    "148": "    const at = turn.completedAt ?? turn.createdAt;",
    "149": "    maskedTurns.push({ at, ...(engineName ? { engine: engineScan.masked } : {}), ...(model ? { model: modelScan.masked } : {}), prompt: prompt.masked, reply: reply.masked,",
    "150": "      ...(report ? { reportItems: report.masked } : {}), attachments: scannedNames.map(item => item.masked) });",
    "151": "    rawTurns.push({ at, ...(engineName ? { engine: engineName } : {}), ...(model ? { model } : {}), prompt: promptText, reply: splitReply(turn.reply).body,",
    "152": "      ...(report ? { reportItems: report.raw } : {}), attachments: names });",
    "153": "  }",
    "154": "  for (const section of sections.slice(1)) add(findings, section.findings);",
    "155": "",
    "156": "  const base: ShareEnvelopeDraft = { v: 1, title: title.masked, masked: true, turns: maskedTurns, files: [] };",
    "157": "  const rawBase: ShareEnvelopeDraft = { v: 1, title: session.title, masked: false, turns: rawTurns, files: [] };",
    "158": "  let size = Buffer.byteLength(JSON.stringify(base), 'utf8');",
    "159": "  let rawSize = Buffer.byteLength(JSON.stringify(rawBase), 'utf8');",
    "160": "  if (Math.max(size, rawSize) > SHARE_LIMITS.totalBytes) throw new WireError(wire('wireWork.share.tooLarge'));",
    "161": "",
    "162": "  // 결과 파일: L1 허용 순서(다른 기기 대화 → 그 턴의 resultFiles → 폴더 검사 → 내용 읽기)",
    "163": "  const draftFiles: ShareDraftFile[] = [];",
    "164": "  const maskedFiles: ShareEnvelopeFile[] = [];",
    "165": "  const rawFiles: ShareEnvelopeFile[] = [];",
    "166": "  let images = 0;",
    "167": "  const seen = new Set<string>();",
    "168": "  let counted = 0;",
    "169": "  for (const wantedFile of input.files) {",
    "170": "    const key = `${wantedFile.turnId}\\0${wantedFile.path}`;",
    "171": "    if (seen.has(key)) continue;",
    "172": "    seen.add(key);",
    "173": "    const note = (code: ShareSkipped['code'], i18n: WireText) => {",
    "174": "      skipped.push({ turnId: wantedFile.turnId, path: wantedFile.path, display: scanText(wantedFile.path).masked, code, reason: wireKo(i18n), reasonI18n: i18n });",
    "175": "    };",
    "176": "    if (counted >= SHARE_LIMITS.files) { note('limit', wire('wireWork.share.skip.fileLimit', { count: SHARE_LIMITS.files })); continue; }",
    "177": "    const index = included.findIndex(turn => turn.id === wantedFile.turnId);",
    "178": "    if (index < 0) { note('missing', wire('wireWork.share.skip.otherTurn')); continue; }",
    "179": "    if (input.foreign) { note('foreign', wire('wireWork.share.skip.foreign')); continue; }",
    "180": "    const turn = included[index];",
    "181": "    if (!(turn.resultFiles ?? []).some(file => file.path === wantedFile.path)",
    "182": "      && !(turn.changes ?? []).some(change => change.kind !== 'deleted' && change.path === wantedFile.path)",
    "183": "      && !(turn.checkpoint?.files ?? []).some(file => file.kind !== 'deleted' && file.path === wantedFile.path)) { note('outside', wire('wireWork.share.skip.notResult')); continue; }",
    "184": "    let spot: { folder: string; rel: string } | undefined;",
    "185": "    try { spot = input.locate(turn, wantedFile.path); } catch { spot = undefined; }",
    "186": "    if (!spot) { note('outside', wire('wireWork.share.skip.outside')); continue; }",
    "187": "    const ext = extname(spot.rel).slice(1).toLowerCase();",
    "188": "    const mime = SHARE_IMAGE_TYPES[ext];",
    "189": "    // 그 요청 뒤의 판을 읽는다. 없으면 now 를 따로 켰을 때만 지금 내용을 담는다.",
    "190": "    let found: { bytes: Buffer; at: string } | undefined;",
    "191": "    let label: 'turn' | 'now' = 'turn';",
    "192": "    const after = turn.checkpoint?.after;",
    "193": "    if (after) found = await input.read(spot.folder, spot.rel, after).catch(() => undefined);",
    "194": "    if (!found) {",
    "195": "      if (!wantedFile.now) { note('no-version', wire('wireWork.share.skip.noVersion')); continue; }",
    "196": "      found = await input.read(spot.folder, spot.rel, 'now').catch(() => undefined);",
    "197": "      label = 'now';",
    "198": "      if (!found) { note('missing', wire('wireWork.share.skip.unreadable')); continue; }",
    "199": "    }",
    "200": "    const bytes = found.bytes;",
    "201": "    const pathScan = scanText(spot.rel);",
    "202": "    let kind: 'text' | 'image';",
    "203": "    let entry: { masked: ShareEnvelopeFile; raw: ShareEnvelopeFile; section?: ShareDraftSection };",
    "204": "    if (mime) {",
    "205": "      if (bytes.length > SHARE_LIMITS.imageBytes) { note('size', wire('wireWork.share.skip.imageSize', { mib: SHARE_LIMITS.imageBytes / 1024 / 1024 })); continue; }",
    "206": "      kind = 'image';",
    "207": "      const common = { turn: index, at: found.at, label, kind, mime, data: bytes.toString('base64') } as const;",
    "208": "      entry = { masked: { ...common, path: pathScan.masked }, raw: { ...common, path: spot.rel } };",
    "209": "    } else {",
    "210": "      if (bytes.length > SHARE_LIMITS.textBytes) { note('size', wire('wireWork.share.skip.textSize', { kib: SHARE_LIMITS.textBytes / 1024 })); continue; }",
    "211": "      const text = decodeText(bytes);",
    "212": "      if (text === undefined) { note('kind', wire('wireWork.share.skip.kind')); continue; }",
    "213": "      kind = 'text';",
    "214": "      const content = scanText(text);",
    "215": "      const sectionFindings = { ...content.findings }; add(sectionFindings, pathScan.findings);",
    "216": "      const common = { turn: index, at: found.at, label, kind, mime: 'text/plain' } as const;",
    "217": "      entry = { masked: { ...common, path: pathScan.masked, text: content.masked }, raw: { ...common, path: spot.rel, text },",
    "218": "        // 섹션 path 는 표시용(가린 값). 그대로 판 미리 보기에는 원래 상대 경로 줄을 앞에 둔다.",
    "219": "        section: { kind: 'file', turnId: turn.id, path: pathScan.masked, findings: sectionFindings, masked: content.masked, raw: `경로: ${spot.rel}\\n\\n${text}` } };",
    "220": "    }",
    "221": "    // 전체 한도(압축 전 JSON). 가린 판·그대로 판 중 큰 쪽이 넘으면 이 파일을 뺀다.",
    "222": "    const grow = Buffer.byteLength(JSON.stringify(entry.masked), 'utf8') + 1;",
    "223": "    const rawGrow = Buffer.byteLength(JSON.stringify(entry.raw), 'utf8') + 1;",
    "224": "    if (Math.max(size + grow, rawSize + rawGrow) > SHARE_LIMITS.totalBytes) { note('limit', wire('wireWork.share.skip.totalLimit')); continue; }",
    "225": "    size += grow;",
    "226": "    rawSize += rawGrow;",
    "227": "    counted++;",
    "228": "    maskedFiles.push(entry.masked);",
    "229": "    rawFiles.push(entry.raw);",
    "230": "    draftFiles.push({ turnId: turn.id, path: wantedFile.path, display: pathScan.masked, kind, size: bytes.length, label, at: found.at });",
    "231": "    if (entry.section) { sections.push(entry.section); add(findings, entry.section.findings); }",
    "232": "    else { images++; add(findings, pathScan.findings); }",
    "233": "  }",
    "234": "  return {",
    "235": "    sections, files: draftFiles, skipped, findings, images, size, rawSize,",
    "236": "    masked: { ...base, files: maskedFiles },",
    "237": "    raw: { ...rawBase, files: rawFiles },",
    "238": "  };",
    "239": "}"
  },
  "src/backend/diagnostics.ts": {
    "12": "const REDACTED = '<redacted>';",
    "13": "const EMAIL = '<email>';",
    "14": "const HOME = '<home>';",
    "253": "export function redact(text: string, home = homedir()): { text: string; redactions: Redactions } {",
    "254": "  const redactions: Redactions = { secrets: 0, emails: 0, paths: 0 };",
    "255": "  const secret = (replacement: string) => (...match: string[]) => { redactions.secrets++; return replacement.replace(/\\$(\\d)/g, (_all, index: string) => match[Number(index)] ?? ''); };",
    "256": "  let value = text;",
    "257": "  for (const pattern of [",
    "258": "    /\\b(?:sk|rk|pk)-(?:ant-|proj-|live-|test-)?[A-Za-z0-9_-]{16,}/g,",
    "259": "    /\\bxai-[A-Za-z0-9_-]{16,}/g,",
    "260": "    /\\bgh[pousr]_[A-Za-z0-9]{20,}/g,",
    "261": "    /\\bgithub_pat_[A-Za-z0-9_]{20,}/g,",
    "262": "    /\\bAKIA[0-9A-Z]{16}\\b/g,",
    "263": "    /\\bAIza[0-9A-Za-z_-]{30,}/g,",
    "264": "    /\\beyJ[A-Za-z0-9_-]{8,}\\.[A-Za-z0-9_-]{8,}\\.[A-Za-z0-9_-]{8,}/g,",
    "265": "    /\\b[0-9a-f]{32,}\\b/gi,",
    "266": "  ]) value = value.replace(pattern, secret(REDACTED));",
    "267": "  value = value.replace(/\\b(Bearer|Basic)\\s+[A-Za-z0-9._~+/=-]{8,}/gi, secret(`$1 ${REDACTED}`));",
    "268": "  value = value.replace(/([?&](?:token|access_token|refresh_token|id_token|code|key|api_key|apikey|secret|signature|sig|auth|password)=)[^&\\s\"'<>#]+/gi, secret(`$1${REDACTED}`));",
    "269": "  value = value.replace(/\\b([A-Za-z0-9_.-]*(?:token|secret|password|passwd|api[_-]?key|access[_-]?key|private[_-]?key)[A-Za-z0-9_.-]*)(\\s*[\"']?\\s*[:=]\\s*)(\"[^\"\\n]*\"|'[^'\\n]*'|[^\\s,;&\"']+)/gi,",
    "270": "    secret(`$1$2${REDACTED}`));",
    "271": "  value = value.replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,}/g, () => { redactions.emails++; return EMAIL; });",
    "272": "  // 홈 폴더는 이름이 이어지지 않는 자리에서만 바꾼다(/Users/ab가 /Users/abc 앞부분을 바꾸지 않게).",
    "273": "  const homes = [...new Set([home, home.replace(/\\\\/g, '/')])].filter(item => item.length > 1).sort((a, b) => b.length - a.length);",
    "274": "  for (const item of homes) {",
    "275": "    const escaped = item.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&');",
    "276": "    value = value.replace(new RegExp(`${escaped}(?![A-Za-z0-9._-])`, 'g'), () => { redactions.paths++; return '~'; });",
    "277": "  }",
    "278": "  value = value.replace(/(?:\\/Users|\\/home|\\b[A-Za-z]:\\\\Users)[\\\\/][^\\\\/\\s\"'`)]+/g, () => { redactions.paths++; return HOME; });",
    "279": "  return { text: value, redactions };",
    "280": "}"
  }
};

const [directory, seed, random] = process.argv.slice(2);
for (const [file, expected] of Object.entries(pinned)) {
    const nested = join(directory, file);
    const path = existsSync(nested) ? nested : join(directory, basename(file));
    const lines = readFileSync(path, 'utf8').split(/\r?\n/);
    for (const [line, value] of Object.entries(expected)) {
        assert.equal(lines[Number(line) - 1], value, file + ':' + line);
    }
}
function lines(file, from, to) {
    return Array.from({length: to - from + 1}, (_, i) => {
        assert(Object.hasOwn(pinned[file], from + i));
        return pinned[file][from + i];
    }).join('\n');
}
const format = 'src/shared/share-format.ts';
const build = 'src/backend/share-build.ts';
const diag = 'src/backend/diagnostics.ts';
const sb = (from, to) => lines(build, from, to);
const headKeys = ['web.share.reportVerified', 'web.share.reportUnverified', 'web.share.reportRemaining'];
const fields = ['verified', 'unverified', 'remaining'];
const wire = key => key.split('.').at(-1);
class WireError extends Error {}
const context = {
    wire, WireError, wireKo: String, extname, TextDecoder, Buffer,
    originLabel: String, splitReply: body => ({body}), asyncReplyDisplay: text => text,
    webText: {in: (language, key) => language[headKeys.indexOf(key)] ?? key},
};
const oracle = runInNewContext(stripTypeScriptTypes([
    lines(format, 10, 21), lines(format, 32, 34), lines(format, 43, 47),
    lines(diag, 12, 14), lines(diag, 253, 280), sb(44, 45), sb(47, 239),
    'function turns(input, session, included, skipped) {\n' + sb(106, 121) + '\n}',
    'function first(input, observe) {\n' + sb(167, 172) + '\nobserve(wantedFile);\n}\n}',
    'function find(included, wantedFile) {\n' + sb(177, 177) + '\nreturn index;\n}',
    'function inResult(turn, file) {\nfor (const wantedFile of [file]) {\n' + sb(181, 183)
        + '\nreturn true;\n}\nreturn false;\nfunction note() {}\n}',
    '({SHARE_LIMITS, SHARE_IMAGE_TYPES, SHARE_PATH_PREFIX, shareLink, add, redact, scanText, scanReport,'
        + ' reportText, decodeText, buildShare, turns, first, find, inResult})',
].join('\n').replace(/^export /gm, '')), context);

const home = '/fixture/account';
const hex = value => Buffer.from(value).toString('hex') || '-';
const texts = items => [items.length, ...items.map(hex)].join(' ');
const numbers = values => Array.from(values, Number).join(',') || '-';
const counts = ({secrets, emails, paths}) => numbers([secrets, emails, paths]);
const zero = {secrets: 0, emails: 0, paths: 0};
const cases = [];
function add(input, expected, normalized = expected, known = 'KD-1') {
    const row = {input: input.join(' '), expected: String(expected)};
    if (normalized !== expected) Object.assign(row, {normalized: String(normalized), known});
    cases.push(row);
}
function addCounts(a, b) {
    const names = Object.keys(zero);
    const left = Object.fromEntries(names.map((key, i) => [key, BigInt(a[i])]));
    const right = Object.fromEntries(names.map((key, i) => [key, BigInt(b[i])]));
    oracle.add(left, right);
    const cap = 2n ** 62n;
    add(['add_counts', ...a, ...b], names.map(key => left[key]).join(','),
        names.map(key => left[key] < cap ? left[key] : cap).join(','), 'KD-2');
}
function turns(wanted, ids, flags) {
    const rows = [];
    let index;
    const observe = (code) => rows.push(index, code);
    const session = {turns: {
        *[Symbol.iterator]() {
            for (index = 0; index < ids.length; index++) {
                yield {id: ids[index], status: flags[index] ? 'completed' : 'running'};
            }
        },
    }};
    const included = [];
    const push = included.push.bind(included);
    included.push = turn => { observe(0); return push(turn); };
    try {
        oracle.turns({turnIds: wanted}, session, included, {
            push: row => observe({notCompleted: 1, turnLimit: 2}[row.reasonI18n]),
        });
    } catch (error) {
        assert(error instanceof WireError && error.message === 'noTurns');
        assert(!rows.some((value, i) => i % 2 === 1 && value === 0));
    }
    add(['pick_turns', texts(wanted), texts(ids), numbers(flags)], numbers(rows));
}
function files(ids, paths) {
    const files = ids.map((id, index) => ({turnId: id, path: paths[index], index}));
    const first = [];
    oracle.first({files}, file => first.push(file.index));
    add(['first_files', texts(ids), texts(paths)], numbers(first));
}
function result(path, paths, changes, deleted, ck, ckDeleted) {
    const map = (items, flags) => items.map((path, i) => ({path, kind: flags?.[i] ? 'deleted' : 'modified'}));
    const turn = {resultFiles: map(paths), changes: map(changes, deleted), checkpoint: {files: map(ck, ckDeleted)}};
    add(['in_result', hex(path), texts(paths), texts(changes), numbers(deleted), texts(ck), numbers(ckDeleted)],
        Number(oracle.inResult(turn, {path})));
}
async function draft(turns, files = [], options = {}) {
    const sizes = options.sizes?.slice();
    context.Buffer = sizes ? {byteLength: () => {
        assert(sizes.length > 0);
        return sizes.shift();
    }} : Buffer;
    try {
        return await oracle.buildShare({
            session: {title: '', turns},
            turnIds: turns.map(turn => turn.id), files,
            language: options.heads ?? headKeys, foreign: options.foreign ?? false,
            locate: options.locate ?? (() => ({folder: 'fixture', rel: 'out.txt'})),
            read: options.read ?? (async () => ({bytes: Buffer.from('ok'), at: 'fixture'})),
        });
    } finally {
        context.Buffer = Buffer;
    }
}
const turn = (properties = {}) => ({id: 'turn', status: 'completed', prompt: '', reply: '', ...properties});
const code = {fileLimit: 1, otherTurn: 2, foreign: 3, notResult: 4, outside: 5,
    imageSize: 6, textSize: 7, kind: 8, totalLimit: 9};
function gateResult(built, path) {
    const skipped = built.skipped.find(row => row.path === path);
    const value = skipped ? code[skipped.reasonI18n] : 0;
    assert.notEqual(value, undefined);
    if (!skipped) assert(built.files.some(file => file.path === path));
    return value;
}
async function pre(counted, index, foreign, inResult, spot) {
    // Seed the ladder's counter with previously accepted fixtures. A Proxy supplies
    // foreign only at the probe so earlier files can seed even conflicting gates.
    const paths = Array.from({length: counted}, (_, i) => 'seed-' + i);
    const probe = 'probe';
    const files = paths.map(path => ({turnId: 'turn', path, now: true}));
    let probing = false;
    const item = {get turnId() { probing = true; return index < 0 ? 'unknown' : 'turn'; }, path: probe, now: true};
    const options = {
        get foreign() { return foreign && probing; },
        locate: (_turn, path) => path !== probe || spot ? {folder: 'fixture', rel: 'out.txt'} : undefined,
    };
    // Forward a dynamic foreign property to the exact body.
    const built = await oracle.buildShare({
        session: {title: '', turns: [turn({resultFiles: [...paths, ...(inResult ? [probe] : [])].map(path => ({path}))})]},
        turnIds: ['turn'], files: [...files, item], language: headKeys,
        get foreign() { return options.foreign; },
        locate: options.locate, read: async () => ({bytes: Buffer.from('ok'), at: 'fixture'}),
    });
    assert.equal(built.files.filter(file => file.path !== probe).length, counted);
    add(['pre_gate', counted, index, +foreign, +inResult, +spot], gateResult(built, probe));
}
async function body(image, length, nul, valid) {
    const payload = Buffer.alloc(length, 65);
    if (nul) payload[0] = 0;
    if (!valid) payload[length - 1] = 255;
    const built = await draft([turn({resultFiles: [{path: 'probe'}]})], [{turnId: 'turn', path: 'probe', now: true}], {
        locate: () => ({folder: 'fixture', rel: image ? 'out.png' : 'out.txt'}),
        read: async () => ({bytes: payload, at: 'fixture'}),
    });
    add(['body_gate', +image, length, +nul, +valid], gateResult(built, 'probe'));
}
async function total(size, rawSize, grow, rawGrow) {
    const built = await draft([turn({resultFiles: [{path: 'probe'}]})], [{turnId: 'turn', path: 'probe', now: true}],
        {sizes: [size, rawSize, grow - 1, rawGrow - 1]});
    add(['total_gate', size, rawSize, grow, rawGrow], gateResult(built, 'probe'));
}
async function report(groups, heads) {
    const items = Object.fromEntries(fields.map((field, i) => [field, groups[i]]));
    const scanned = oracle.scanReport(items);
    add(['has_report', ...groups.map(texts)], Number(Boolean(scanned)));
    add(['report_counts', ...groups.map(texts), hex(home)], counts(scanned?.findings ?? zero));
    const built = await draft([turn({report: items})], [], {heads});
    const section = built.sections.find(s => s.kind === 'report');
    add(['report_text', ...groups.map(texts), ...heads.map(hex)],
        hex(section?.raw ?? oracle.reportText(items, heads)));
    if (scanned) {
        assert.equal(section.masked, oracle.reportText(scanned.masked, heads));
        assert.equal(counts(built.findings), counts(scanned.findings));
        add(['report_text', ...fields.map(field => texts(scanned.masked[field] ?? [])), ...heads.map(hex)], hex(section.masked));
    }
    for (const field of fields) {
        add(['mask_lines', texts(items[field]), hex(home)], texts(scanned?.masked[field] ?? []));
        add(['list_counts', texts(items[field]), hex(home)],
            counts(oracle.scanReport({[field]: items[field]})?.findings ?? zero));
    }
}
async function names(paths, prompt, engine, model) {
    const built = await draft([turn({prompt, execution: {engine, model}, attachments: paths.map(name => ({name}))})]);
    const actual = built.raw.turns[0].attachments;
    add(['base_names', texts(paths)], texts(actual));
    for (let i = 0; i < paths.length; i++) add(['base_name', hex(paths[i])], hex(actual[i]));
    add(['prompt_counts', ...[prompt, engine, model, home].map(hex)],
        counts(built.sections.find(section => section.kind === 'prompt').findings));
}
context.homedir = () => home;

for (const [fn, key] of Object.entries({share_turn_limit: 'turns', share_file_limit: 'files',
    share_text_bytes: 'textBytes', share_image_bytes: 'imageBytes', share_total_bytes: 'totalBytes'})) {
    add([fn], oracle.SHARE_LIMITS[key]);
}
add(['share_path_prefix'], hex(oracle.SHARE_PATH_PREFIX));
for (const value of ['', '/', '////', 'https://예/😀///', '한', '/a/b', '//\n', '///\r\n']) {
    add(['share_link', hex(value), hex('아이디'), hex('🔑')], hex(oracle.shareLink(value, '아이디', '🔑')));
}
const mimeCodes = new Map([['image/png', 1], ['image/jpeg', 2], ['image/gif', 3], ['image/webp', 4]]);
for (const ext of ['png', 'jpg', 'jpeg', 'gif', 'webp', 'PNG', 'svg', '', 'constructor', '__proto__', 'toString']) {
    const actual = oracle.SHARE_IMAGE_TYPES[ext];
    const spec = Object.hasOwn(oracle.SHARE_IMAGE_TYPES, ext) ? mimeCodes.get(actual) : 0;
    add(['image_mime', hex(ext)], mimeCodes.get(actual) ?? (actual ? 'truthy inherited value' : 0), spec);
}
const ids = Array.from({length: 104}, (_, i) => '턴' + i);
turns([...ids, ids[0], 'unknown'], [...ids, ids[0]], ids.map((_, i) => i !== 101).concat(true));
turns(['unknown'], ids, ids.map(() => true));
turns([], [], []);
files(['a', 'a', 'a\0b', 'a'], ['b\0c', 'b\0c', 'c', '다른']);
result('x', [], ['x'], [true], ['x'], [false]);
result('x', [], ['x'], [true], ['x'], [true]);
addCounts([0, 2, 3], [1, 5, 8]);
addCounts([2n ** 62n - 1n, 2n ** 63n - 1n, 0], [1, 4, 2n ** 63n - 1n]);
for (const bytes of [[], [0], [255], [65, 0, 255], [255, 65], [65, 0]]) {
    // A fatal decoder probe distinguishes the early NUL return from bad UTF-8.
    let decoded = false;
    context.TextDecoder = class { decode() { decoded = true; } };
    oracle.decodeText(Buffer.from(bytes));
    context.TextDecoder = TextDecoder;
    add(['has_nul', hex(bytes)], Number(!decoded));
}
for (const n of [0, 19, 20]) for (let flags = 0; flags < 16; flags++) {
    await pre(n, flags & 1 ? 0 : -1, Boolean(flags & 2), Boolean(flags & 4), Boolean(flags & 8));
}
for (const [image, limit] of [[false, oracle.SHARE_LIMITS.textBytes], [true, oracle.SHARE_LIMITS.imageBytes]]) {
    for (const length of [2, limit - 1, limit, limit + 1]) for (let flags = 0; flags < 4; flags++) {
        await body(image, length, Boolean(flags & 1), Boolean(flags & 2));
    }
}
const limit = oracle.SHARE_LIMITS.totalBytes;
for (const size of [0, limit - 1, limit]) for (const grow of [1, 2, limit]) {
    await total(size, 0, grow, 1);
    await total(0, size, 1, grow);
}
const words = ['', '한😀', 'a/b/c', 'a\\b', 'a/', '/a//', '末\\', 'a@b.example',
    'token=fixture-only', '/fixture/account/한', '/Users/example/work', 'Bearer fixture00'];
for (const value of words) {
    const scanned = oracle.scanText(value);
    add(['redact_text', hex(value), hex(home)], hex(scanned.masked));
    add(['redact_counts', hex(value), hex(home)], counts(scanned.findings));
}
await names(words, words[8], words[7], words[9]);
for (let mask = 0; mask < 8; mask++) {
    await report(fields.map((_, i) => mask & (1 << i) ? words.slice(7 + i, 10 + i) : []), ['확인', '未', '😀']);
}
let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const sample = () => words[pick(words.length)];
const list = () => Array.from({length: pick(8)}, sample);
const flags = xs => xs.map(() => Boolean(pick(2)));
for (let i = 0; i < Number(random); i++) {
    const input = list(), wanted = list(), path = sample(), ck = list();
    switch (i % 6) {
        case 0: turns(wanted, input, flags(input)); break;
        case 1: files(input, input.map(sample)); break;
        case 2: result(path, list(), input, flags(input), ck, flags(ck)); break;
        case 3:
            add(['find_turn', texts(input), hex(path)], oracle.find(input.map(id => ({id})), {turnId: path}));
            break;
        case 4: await names(input, sample(), sample(), sample()); break;
        case 5: await report([input, wanted, ck], [sample(), sample(), sample()]); break;
    }
}
process.stdout.write(JSON.stringify(cases));
