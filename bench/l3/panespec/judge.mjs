import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {stripTypeScriptTypes} from 'node:module';

const pinned = String.raw`// 배치 글 <-> 칸 트리 변환(docs/notes/ai-pane-layout-2026-12-04.md "배치 글"). 순수 함수만 두고 DOM·앱 상태는 건드리지 않는다.
// 글: node = 칸번호 | '+' | ('h'|'v') '[' 항목 (',' 항목)+ ']', 항목 = [몫 ':'] node. h 는 좌우, v 는 위아래다.
import { createLeaf, MAX_LEAVES, SIZE_A_MAX, SIZE_A_MIN, type SplitDir, type TreeNode } from './pane-tree.js';

/** 읽은 배치 글. pane 은 지금 칸 번호(1부터), pane null 은 빈 새 칸('+')이다. */
export type LayoutSpec =
  | { type: 'pane'; pane: number | null }
  | { type: 'group'; dir: SplitDir; items: { share: number; node: LayoutSpec }[] };

/** syntax: 글 모양(몫을 일부만 적은 것 포함), panes: 지금 칸을 한 번씩 적지 않음, max: 칸 상한 넘음, ratio: 나눔 비율이 범위 밖. */
export type LayoutSpecError = 'syntax' | 'panes' | 'max' | 'ratio';

const RATIO_EPS = 1e-9;
/** 비율 범위 검사의 허용 오차. 정수 몫으로 적은 결과를 다시 적용할 때의 반올림 오차를 받아 준다(트리를 만들 때 범위 안으로 자른다). */
const RANGE_SLACK = 1e-4;

function read(text: string): LayoutSpec | null {
  const source = text.replace(/\s+/g, ' ').trim();
  let at = 0;
  const skip = () => { while (source[at] === ' ') at += 1; };
  const take = (char: string): boolean => { skip(); if (source[at] !== char) return false; at += 1; return true; };
  const number = (): number | null => {
    skip();
    const found = /^\d+/.exec(source.slice(at));
    if (!found) return null;
    at += found[0].length;
    return Number(found[0]);
  };
  const node = (): LayoutSpec | null => {
    skip();
    if (take('+')) return { type: 'pane', pane: null };
    const dir = source[at];
    if (dir !== 'h' && dir !== 'v') {
      const pane = number();
      return pane === null ? null : { type: 'pane', pane };
    }
    at += 1;
    if (!take('[')) return null;
    const items: { share: number | null; node: LayoutSpec }[] = [];
    do {
      skip();
      // 숫자 뒤에 ':' 가 오면 몫이고, 아니면 그 숫자는 칸 번호다.
      const mark = at;
      let share: number | null = number();
      if (share === null || !take(':')) { share = null; at = mark; }
      const child = node();
      if (!child) return null;
      items.push({ share, node: child });
    } while (take(','));
    if (!take(']') || items.length < 2) return null;
    const given = items.filter(item => item.share !== null).length;
    if ((given && given !== items.length) || items.some(item => item.share !== null && !(item.share > 0 && Number.isSafeInteger(item.share)))) return null;
    return { type: 'group', dir, items: items.map(item => ({ share: item.share ?? 1, node: item.node })) };
  };
  const root = node();
  skip();
  return root && at === source.length ? root : null;
}

/** n 항 묶음의 i 번째 분할 비율: 자기 몫 / 남은 몫 합. */
const ratioAt = (items: readonly { share: number }[], index: number): number =>
  items[index].share / items.slice(index).reduce((sum, item) => sum + item.share, 0);

function ratiosFit(spec: LayoutSpec): boolean {
  if (spec.type === 'pane') return true;
  for (let index = 0; index < spec.items.length - 1; index += 1) {
    const ratio = ratioAt(spec.items, index);
    if (ratio < SIZE_A_MIN - RANGE_SLACK || ratio > SIZE_A_MAX + RANGE_SLACK) return false;
  }
  return spec.items.every(item => ratiosFit(item.node));
}

function slots(spec: LayoutSpec): (number | null)[] {
  return spec.type === 'pane' ? [spec.pane] : spec.items.flatMap(item => slots(item.node));
}

/** 배치 글을 읽고 검사한다. count 는 지금 칸 수이고, 1..count 를 정확히 한 번씩 적어야 한다. */
export function parseLayoutSpec(text: string, count: number): { ok: true; spec: LayoutSpec } | { ok: false; error: LayoutSpecError } {
  const spec = read(text);
  if (!spec) return { ok: false, error: 'syntax' };
  const all = slots(spec);
  const numbers = all.filter((pane): pane is number => pane !== null);
  if (numbers.length !== count || new Set(numbers).size !== count || numbers.some(pane => pane < 1 || pane > count)) return { ok: false, error: 'panes' };
  if (all.length > MAX_LEAVES) return { ok: false, error: 'max' };
  if (!ratiosFit(spec)) return { ok: false, error: 'ratio' };
  return { ok: true, spec };
}

`;

const [copy, input] = process.argv.slice(2);
const read = path => readFileSync(join(copy, path), 'utf8').replace(/\r\n/g, '\n');
const source = read('src/renderer/pane-layout-spec.ts').split('\n');
for (const [index, line] of pinned.trimEnd().split('\n').entries()) {
    assert.equal(source[index], line, `pane-layout-spec.ts:${index + 1}`);
}
const tree = read('src/renderer/pane-tree.ts').split('\n');
const session = read('src/shared/session-run.ts').split('\n');
assert(tree.includes("import { PANES_MAX } from '../shared/session-run.js';"));
assert(tree.includes('export const MAX_LEAVES = PANES_MAX;'));
assert(tree.includes('export const SIZE_A_MIN = 0.05;'));
assert(tree.includes('export const SIZE_A_MAX = 0.95;'));
assert(session.includes('export const PANES_MAX = 16;'));

source[2] = 'const MAX_LEAVES = 16, SIZE_A_MIN = 0.05, SIZE_A_MAX = 0.95;';
const stripped = stripTypeScriptTypes(source.slice(0, pinned.trimEnd().split('\n').length).join('\n'));
const {parseLayoutSpec} = await import('data:text/javascript;base64,' + Buffer.from(stripped).toString('base64'));

function encode(node, share, out) {
    if (node.type === 'pane') {
        out.push(node.pane === null ? 1 : 0, node.pane ?? 0, share, 0);
    } else {
        out.push(node.dir === 'h' ? 2 : 3, 0, share, node.items.length);
        for (const item of node.items) encode(item.node, item.share, out);
    }
}

function oracle(text, count) {
    let result;
    try {
        result = parseLayoutSpec(text, count);
    } catch (error) {
        if (error instanceof RangeError && /call stack/i.test(error.message)) return 'RangeError';
        throw error;
    }

    if (!result.ok) {
        const code = ['syntax', 'panes', 'max', 'ratio'].indexOf(result.error) + 1;
        assert(code > 0, `unexpected error ${result.error}`);
        return [code];
    }
    const out = [0];
    encode(result.spec, 0, out);
    return out;
}

for (const {text, count, expected, lair, kd, code} of JSON.parse(readFileSync(input, 'utf8'))) {
    const actual = oracle(text, count);
    if (kd) {
        assert.deepEqual(actual, lair, kd);
        assert.notDeepEqual(lair, expected, kd);
    } else {
        assert.notEqual(actual, 'RangeError', 'unexpected Lair stack overflow');
        if (expected) assert.deepEqual(actual, expected, JSON.stringify({text, count}));
        if (code !== null) assert.equal(actual[0], code, JSON.stringify({text, count}));
    }
    const bytes = Buffer.from(text, 'utf8');
    console.log((expected ?? actual).join(' ') + '\t' + count + ' ' + bytes.toString('hex'));
}
