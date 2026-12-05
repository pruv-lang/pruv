import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// Exact snippets from 16373fdf. Every line is checked against the supplied copy
// before these isolated declarations are evaluated.
const snapshots = {
  'src/shared/theme-catalog.ts': [
    [161, "export const THEME_LIMITS = {\n  maxThemes: 20,\n  nameMax: 40,\n  historyKeep: 10,\n  patchKeys: 80,\n  imageSourceBytes: 20 * MiB,\n  /** 연결 창이 호스트에서 자산을 받을 때 조각 하나의 최대 바이트(호스트·연결 창이 같이 쓴다). */\n  assetChunkBytes: MiB,\n  imageSide: 16384,\n  imagePixels: 40_000_000,\n  imageOutBytes: 4 * MiB,\n  imageLongSideTheme: 3840,\n  imageLongSideTarget: 1600,\n  jpegQuality: 88,\n  themeImagesBytes: 100 * MiB,\n  targetImagesBytes: 200 * MiB,\n  targetItems: 200,\n  themesTotalBytes: 1024 * MiB,\n  trashDays: 7,\n  fontLocalNameMax: 64,\n  fontListMax: 4,\n  /** 가져온 아이콘(11.1): 올리는 파일 하나, 아이콘 하나의 SVG 원문, 아이콘 하나의 요소 수, 저장한 묶음 파일, 고지 글. */\n  iconFileBytes: 2 * MiB,\n  iconSourceBytes: 16 * 1024,\n  iconElements: 64,\n  iconPackBytes: 2 * MiB,\n  iconNoticeBytes: 64 * 1024,\n  iconSourceMax: 300,\n  /** 글꼴 파일(12.2): 파일 하나, 테마 하나의 글꼴 합계. 테마 전체(100MiB)·모든 테마(1GiB) 상한은 위 값이 함께 막는다. */\n  fontFileBytes: 32 * MiB,\n  themeFontsBytes: 64 * MiB,\n  fontSourceMax: 512,\n} as const;"],
    [203, "export const THEME_ICON_LICENSES = ['MIT', 'ISC', 'Apache-2.0', 'OFL-1.1', 'CC0-1.0', 'user', 'own'] as const;"],
    [206, "export const THEME_ICON_ELEMENTS = ['g', 'path', 'circle', 'ellipse', 'rect', 'line', 'polyline', 'polygon'] as const;\nexport const THEME_ICON_ATTRS = {\n  /** 숫자 하나(유한한 수). */\n  number: ['cx', 'cy', 'r', 'rx', 'ry', 'x', 'y', 'width', 'height', 'x1', 'y1', 'x2', 'y2', 'stroke-width', 'opacity', 'stroke-miterlimit', 'fill-opacity', 'stroke-opacity', 'stroke-dashoffset'],\n  /** 낱말 하나(정해진 값). */\n  word: { fill: ['none', 'currentColor'], stroke: ['none', 'currentColor'], 'stroke-linecap': ['butt', 'round', 'square'], 'stroke-linejoin': ['miter', 'round', 'bevel'], 'fill-rule': ['nonzero', 'evenodd'], 'clip-rule': ['nonzero', 'evenodd'], 'shape-rendering': ['auto', 'optimizeSpeed', 'crispEdges', 'geometricPrecision'], 'vector-effect': ['none', 'non-scaling-stroke'] },\n  /** 모양 글: d 는 경로 명령, points 는 숫자 목록, transform 은 숫자만 든 matrix·translate·scale·rotate. */\n  shape: ['d', 'points', 'transform'],\n} as const;"],
  ],
  'src/logic/icon-pack.ts': [
    [14, "const ELEMENTS: ReadonlySet<string> = new Set(THEME_ICON_ELEMENTS);\nconst NUMBER_ATTRS: ReadonlySet<string> = new Set(THEME_ICON_ATTRS.number);\nconst WORDS: Readonly<Record<string, readonly string[]>> = THEME_ICON_ATTRS.word;\n/** 최상위 svg 에 둘 수 있는 표현 속성(모양 좌표는 안 됨). 화면이 아이콘을 바꿀 때 이 이름들을 먼저 지운다. */\nexport const ICON_ROOT_ATTRS: readonly string[] = [...Object.keys(THEME_ICON_ATTRS.word), 'stroke-width', 'stroke-miterlimit', 'opacity', 'fill-opacity', 'stroke-opacity', 'stroke-dashoffset', 'stroke-dasharray'];\nconst ROOT_ATTRS: ReadonlySet<string> = new Set(ICON_ROOT_ATTRS);\n/** 내려받은 아이콘 세트가 흔히 쓰는 고정 색(#rgb·#rrggbb·#rrggbbaa). 이름 색·url()·함수는 받지 않는다. */\nconst HEX_COLOR = /^#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/;\nconst MAX_DEPTH = 8;\nconst MAX_COORD = 1e6;\nconst NUMBER = /^[+-]?(?:\\d+\\.?\\d*|\\.\\d+)(?:[eE][+-]?\\d+)?$/;\nconst NUMBER_AT = /[+-]?(?:\\d+\\.?\\d*|\\.\\d+)(?:[eE][+-]?\\d+)?/y;\nconst PATH_ARGS: Readonly<Record<string, number>> = { m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0 };"],
    [28, "export const isIconPackName = (name: unknown): name is string => typeof name === 'string' && /^[0-9a-f]{16}\\.json$/.test(name);\nexport const isIconNoticeName = (name: unknown): name is string => typeof name === 'string' && /^[0-9a-f]{16}\\.txt$/.test(name);"],
    [31, "export const isIconLicense = (value: unknown): value is ThemeIconSource['license'] => typeof value === 'string' && (THEME_ICON_LICENSES as readonly string[]).includes(value);\nconst isObject = (value: unknown): value is Record<string, unknown> => value !== null && typeof value === 'object' && !Array.isArray(value);"],
    [34, "const finite = (text: string): boolean => { if (!NUMBER.test(text)) return false; const value = Number(text); return Number.isFinite(value) && Math.abs(value) <= MAX_COORD; };"],
    [37, "function numberList(text: string): number[] | null {\n  const parts = text.trim().split(/[\\s,]+/).filter(Boolean);\n  if (!parts.every(finite)) return null;\n  return parts.map(Number);\n}"],
    [44, "export function isPathData(text: string): boolean {\n  if (text.length > THEME_LIMITS.iconSourceBytes) return false;\n  let at = 0;\n  let first = true;\n  const skip = (): void => { while (at < text.length && /[\\s,]/.test(text[at])) at++; };\n  const number = (): boolean => {\n    skip();\n    NUMBER_AT.lastIndex = at;\n    const found = NUMBER_AT.exec(text);\n    if (!found || !finite(found[0])) return false;\n    at = NUMBER_AT.lastIndex;\n    return true;\n  };\n  const flag = (): boolean => { skip(); if (text[at] !== '0' && text[at] !== '1') return false; at++; return true; };\n  skip();\n  while (at < text.length) {\n    const command = text[at];\n    const count = PATH_ARGS[command.toLowerCase()];\n    if (count === undefined || (first && command.toLowerCase() !== 'm')) return false;\n    first = false;\n    at++;\n    if (count === 0) { skip(); continue; }\n    // 인자 묶음이 하나 이상, 다음 명령 글자가 나올 때까지 되풀이된다.\n    do {\n      for (let index = 0; index < count; index++) {\n        const ok = command.toLowerCase() === 'a' && (index === 3 || index === 4) ? flag() : number();\n        if (!ok) return false;\n      }\n      skip();\n    } while (at < text.length && !/[A-Za-z]/.test(text[at]));\n  }\n  return !first;\n}"],
    [78, "const TRANSFORM_ARGS: Readonly<Record<string, readonly number[]>> = { matrix: [6], translate: [1, 2], scale: [1, 2], rotate: [1, 3] };\n/** 숫자만 든 matrix·translate·scale·rotate 의 나열. */\nexport function isTransform(text: string): boolean {\n  if (text.length > 512) return false;\n  const pattern = /\\s*(matrix|translate|scale|rotate)\\s*\\(([^()]*)\\)\\s*,?/y;\n  let at = 0;\n  let any = false;\n  while (at < text.length) {\n    pattern.lastIndex = at;\n    const found = pattern.exec(text);\n    if (!found) return /^\\s*$/.test(text.slice(at)) && any;\n    const values = numberList(found[2]);\n    if (!values || !TRANSFORM_ARGS[found[1]].includes(values.length)) return false;\n    at = pattern.lastIndex;\n    any = true;\n  }\n  return any;\n}"],
    [98, "export function isIconAttr(name: string, value: unknown): value is string {\n  if (typeof value !== 'string' || value.length > THEME_LIMITS.iconSourceBytes) return false;\n  if (NUMBER_ATTRS.has(name)) { if (!finite(value.trim())) return false; const number = Number(value); return (!/^(opacity|fill-opacity|stroke-opacity)$/.test(name) || (number >= 0 && number <= 1)) && (!/^(r|rx|ry|width|height|stroke-width|stroke-miterlimit)$/.test(name) || number >= 0); }\n  if ((name === 'fill' || name === 'stroke') && HEX_COLOR.test(value)) return true;\n  if (name === 'stroke-dasharray') { const list = numberList(value); return list !== null && list.length > 0 && list.every(item => item >= 0); }\n  if (Object.hasOwn(WORDS, name)) return WORDS[name].includes(value);\n  if (name === 'd') return isPathData(value);\n  if (name === 'points') { const list = numberList(value); return list !== null && list.length >= 2 && list.length % 2 === 0; }\n  if (name === 'transform') return isTransform(value);\n  return false;\n}"],
    [110, "function checkAttrs(raw: unknown, allowed: (name: string) => boolean): Record<string, string> | null {\n  if (!isObject(raw)) return null;\n  const out: Record<string, string> = {};\n  for (const [name, value] of Object.entries(raw)) {\n    if (!allowed(name) || !isIconAttr(name, value)) return null;\n    out[name] = value;\n  }\n  return out;\n}"],
    [121, "function checkEls(raw: unknown, budget: { left: number }, depth: number): ThemeIconEl[] | null {\n  if (!Array.isArray(raw) || depth > MAX_DEPTH) return null;\n  const out: ThemeIconEl[] = [];\n  for (const item of raw) {\n    if (!isObject(item) || typeof item.t !== 'string' || !ELEMENTS.has(item.t) || --budget.left < 0) return null;\n    const attrs = checkAttrs(item.a, () => true);\n    if (!attrs) return null;\n    const el: ThemeIconEl = { t: item.t, a: attrs };\n    if (item.c !== undefined) {\n      if (item.t !== 'g') return null;\n      const children = checkEls(item.c, budget, depth + 1);\n      if (!children) return null;\n      el.c = children;\n    }\n    out.push(el);\n  }\n  return out;\n}\n"],
    [141, "export function checkIcon(raw: unknown, sourceCount: number): ThemeIcon | null {\n  if (!isObject(raw) || !Array.isArray(raw.vb) || raw.vb.length !== 4) return null;\n  const vb = raw.vb as unknown[];\n  if (!vb.every(value => typeof value === 'number' && Number.isFinite(value) && Math.abs(value) <= MAX_COORD)) return null;\n  if ((vb[2] as number) <= 0 || (vb[3] as number) <= 0) return null;\n  if (!Number.isInteger(raw.src) || (raw.src as number) < 0 || (raw.src as number) >= sourceCount) return null;\n  const root = checkAttrs(raw.root, name => ROOT_ATTRS.has(name));\n  if (!root) return null;\n  const els = checkEls(raw.els, { left: THEME_LIMITS.iconElements }, 0);\n  if (!els || els.length === 0) return null;\n  return { vb: vb as ThemeIcon['vb'], root, els, src: raw.src as number };\n}"],
  ],
};

const [lair, fixtures, ...outputs] = process.argv.slice(2);
const source = ['const MiB = 1024 * 1024;'];
for (const [file, blocks] of Object.entries(snapshots)) {
  const lines = readFileSync(join(lair, file), 'utf8').split(/\r?\n/);
  for (const [first, snippet] of blocks) {
    const pinned = snippet.split('\n');
    pinned.forEach((line, i) => assert.equal(lines[first + i - 1], line, `${file}:${first + i}`));
    source.push(snippet);
  }
}

const oracle = new Function(stripTypeScriptTypes(source.join('\n')).replace(/^export /gm, '') + `
  return { isIconPackName, isIconNoticeName, isIconLicense, ELEMENTS, ROOT_ATTRS,
    attrs: [...THEME_ICON_ATTRS.number, ...Object.keys(THEME_ICON_ATTRS.word),
           ...THEME_ICON_ATTRS.shape, 'stroke-dasharray'],
    THEME_LIMITS, MAX_DEPTH, finite, numberList, isPathData, isTransform, isIconAttr, checkEls, checkIcon };
`)();

function checkElements(items, left, depth) {
  const budget = { left };
  return oracle.checkEls(items, budget, depth) === null ? -1 : budget.left;
}

function fromBits(hex) {
  return Buffer.from(hex, 'hex').readDoubleBE();
}

function checkIcon(vb, src, sourceCount) {
  return oracle.checkIcon({ vb, src, root: {}, els: [{ t: 'path', a: {} }] }, sourceCount) !== null;
}

function lairResult(op, args) {
  const [x, y, a, b, c] = args;
  switch (op) {
    case 'pack_name_ok': return oracle.isIconPackName(x);
    case 'notice_name_ok': return oracle.isIconNoticeName(x);
    case 'license_ok': return oracle.isIconLicense(x);
    case 'element_ok': return oracle.ELEMENTS.has(x);
    case 'attr_code': return oracle.attrs.indexOf(x);
    case 'root_attr_ok': return oracle.ROOT_ATTRS.has(oracle.attrs[x]);
    case 'icon_source_bytes': return oracle.THEME_LIMITS.iconSourceBytes;
    case 'icon_elements': return oracle.THEME_LIMITS.iconElements;
    case 'icon_max_depth': return oracle.MAX_DEPTH;
    case 'number_ok': return oracle.finite(x);
    case 'number_list_count': return oracle.numberList(x)?.length ?? -1;
    case 'path_data_ok': return oracle.isPathData(x);
    case 'transform_ok': return oracle.isTransform(x);
    case 'attr_ok': return oracle.isIconAttr(oracle.attrs[x] ?? '', y);
    case 'el_step': {
      const node = { t: a ? (b ? 'g' : 'path') : 'unknown', a: {} };
      if (c) node.c = [];
      return checkElements([node], x, y);
    }
    case 'tree': return checkElements(x, oracle.THEME_LIMITS.iconElements, 0);
    case 'view_box_ok': return checkIcon(args.map(fromBits), 0, 1);
    case 'src_ok': return checkIcon([0, 0, 1, 1], x, y);
    default: throw new Error(op);
  }
}

const exactCases = JSON.parse(readFileSync(fixtures, 'utf8')).map((row) => {
  const ts = Number(lairResult(row.op, row.args));
  if (row.spec !== undefined) {
    // Independently enumerated spec vectors pin both sides of each known difference.
    assert.equal(ts, row.ts, JSON.stringify(row));
    assert.notEqual(ts, row.spec);
  }
  return { ...row, expected: row.spec ?? ts };
});

const reports = outputs.map((file) => {
  const answers = readFileSync(file, 'utf8').trimEnd().split('\n');
  assert.equal(answers.length, exactCases.length, file);
  const failures = [];
  let specCases = 0;
  let skipped = 0;
  exactCases.forEach(({ op, args, expected, spec }, i) => {
    if (answers[i] === '-2' && op === 'view_box_ok' && file.endsWith('/pruv-no-view.txt')) {
      skipped++;
      return;
    }
    if (spec !== undefined) specCases++;
    if (answers[i] !== String(expected)) {
      failures.push({ i, op, args: JSON.stringify(args).slice(0, 200), expected, got: answers[i] });
    }
  });
  return { differences: failures.length, examples: failures.slice(0, 8), specCases, skipped };
});
console.log(JSON.stringify(reports));
