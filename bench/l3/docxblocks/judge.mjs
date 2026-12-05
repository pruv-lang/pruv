import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, seed, randomCount] = process.argv.slice(2);
const pinned = readFileSync(join(lair, 'src/documents/docx.ts'), 'utf8').split(/\r?\n/);
const excerpts = [
  [13, [
    "const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '\"', apos: \"'\", nbsp: ' ' };",
    "const decode = (text: string): string => text.replace(/&(#x[0-9a-f]+|#\\d+|[a-z]+);/gi, (all, name: string) => {",
    "  if (name[0] === '#') {",
    "    const code = name[1].toLowerCase() === 'x' ? parseInt(name.slice(2), 16) : parseInt(name.slice(1), 10);",
    "    return Number.isFinite(code) && code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : '';",
    "  }",
    "  return ENTITIES[name.toLowerCase()] ?? all;",
    "});",
    "const escapeHtml = (text: string): string => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');",
    "const escapeAttr = (text: string): string => escapeHtml(text).replace(/\"/g, '&quot;');",
  ]],
  [48, [
    "const isEl = (node: El | string): node is El => typeof node !== 'string';",
  ]],
  [51, [
    "function inlineText(el: El, skip: (child: El) => boolean = () => false): string {",
    "  let out = '';",
    "  for (const child of el.children) {",
    "    if (!isEl(child)) { out += child; continue; }",
    "    if (skip(child)) continue;",
    "    if (child.tag === 'br') out += '\\n';",
    "    else if (child.tag === 'img') out += '[그림]';",
    "    else if (['p', 'div', 'li'].includes(child.tag)) out += `${out && !out.endsWith('\\n') ? ' ' : ''}${inlineText(child, skip)}`;",
    "    else out += inlineText(child, skip);",
    "  }",
    "  return out;",
    "}",
    "const collapse = (text: string): string => text.replace(/[ \\t\\r\\f\\v]+/g, ' ').replace(/ ?\\n ?/g, '\\n').trim();",
  ]],
  [67, [
    "const HEADING = /^h[1-6]$/;",
    "const isList = (el: El) => el.tag === 'ul' || el.tag === 'ol';",
    "",
    "function collectBlocks(nodes: Array<El | string>, out: Block[]): void {",
    "  const add = (kind: BlockRow['kind'], el: El, text: string) => {",
    "    const clean = collapse(text);",
    "    if (clean) out.push({ n: out.length + 1, kind, el, text: clean });",
    "  };",
    "  for (const node of nodes) {",
    "    if (!isEl(node)) continue;",
    "    if (node.tag === 'p') add('p', node, inlineText(node));",
    "    else if (HEADING.test(node.tag)) add('h', node, inlineText(node));",
    "    else if (isList(node)) {",
    "      for (const item of node.children.filter(isEl)) {",
    "        if (item.tag !== 'li') { collectBlocks([item], out); continue; }",
    "        add('li', item, inlineText(item, isList));",
    "        collectBlocks(item.children.filter(child => isEl(child) && isList(child)), out);",
    "      }",
    "    } else if (node.tag === 'table') {",
    "      const rows: El[] = [];",
    "      const gather = (parent: El) => { for (const child of parent.children.filter(isEl)) { if (child.tag === 'tr') rows.push(child); else if (['thead', 'tbody', 'tfoot'].includes(child.tag)) gather(child); } };",
    "      gather(node);",
    "      for (const row of rows) {",
    "        const cells = row.children.filter(isEl).filter(cell => cell.tag === 'td' || cell.tag === 'th').map(cell => collapse(inlineText(cell)).replace(/\\n+/g, ' '));",
    "        add('tr', row, cells.join(' | ').replace(/^( \\| )+$/, ''));",
    "      }",
    "    } else collectBlocks(node.children, out);",
    "  }",
    "}",
    "",
    "const INLINE_ALLOWED = new Set(['strong', 'em', 'u', 'sup', 'sub']);",
    "",
    "/** 허용한 태그만 남긴 미리보기 HTML. 블록 요소에 data-block 번호를 단다. */",
    "function renderHtml(nodes: Array<El | string>, numbers: Map<El, number>, inCell = false): string {",
    "  let out = '';",
    "  for (const node of nodes) {",
    "    if (!isEl(node)) { out += escapeHtml(node); continue; }",
    "    const n = numbers.get(node);",
    "    const mark = n ? ` data-block=\"${n}\"` : '';",
    "    const tag = node.tag;",
    "    if (tag === 'script' || tag === 'style') continue;",
    "    const inner = (cell = inCell) => renderHtml(node.children, numbers, cell);",
    "    if (tag === 'p' || HEADING.test(tag)) {",
    "      // 번호 없는 문단은 표 칸 안 것만 남긴다(바깥의 번호 없는 문단은 빈 문단)",
    "      if (n || inCell) out += `<${tag}${mark}>${inner()}</${tag}>`;",
    "    } else if (tag === 'ul' || tag === 'ol') out += `<${tag}>${inner()}</${tag}>`;",
    "    else if (tag === 'li') {",
    "      const nested = node.children.filter(child => isEl(child) && isList(child)).map(child => renderHtml([child], numbers)).join('');",
    "      out += n ? `<li${mark}>${inlineRender(node, numbers)}${nested}</li>` : nested;",
    "    }",
    "    else if (tag === 'table') out += `<table>${inner()}</table>`;",
    "    else if (tag === 'thead' || tag === 'tbody' || tag === 'tfoot') out += `<${tag}>${inner()}</${tag}>`;",
    "    else if (tag === 'tr') out += `<tr${mark}>${inner()}</tr>`;",
    "    else if (tag === 'td' || tag === 'th') {",
    "      const span = ['colspan', 'rowspan'].map(name => /^\\d{1,3}$/.test(node.attrs[name] ?? '') ? ` ${name}=\"${node.attrs[name]}\"` : '').join('');",
    "      out += `<${tag}${span}>${inner(true)}</${tag}>`;",
    "    } else if (INLINE_ALLOWED.has(tag)) out += `<${tag}>${inner()}</${tag}>`;",
    "    else if (tag === 'br') out += '<br>';",
    "    else if (tag === 'img') out += '[그림]';",
    "    else if (tag === 'a') {",
    "      const href = node.attrs.href ?? '';",
    "      out += /^https:\\/\\//i.test(href) ? `<a href=\"${escapeAttr(href)}\" rel=\"noopener noreferrer\">${inner()}</a>` : inner();",
    "    } else out += inner();",
    "  }",
    "  return out;",
    "}",
    "",
    "/** li 안에서 중첩 목록을 뺀 글머리 내용 */",
    "function inlineRender(li: El, numbers: Map<El, number>): string {",
    "  return renderHtml(li.children.filter(child => !(isEl(child) && isList(child))), numbers);",
    "}",
  ]],
];
const ts = excerpts.map(([start, lines]) => {
  lines.forEach((line, i) => {
    if (line !== pinned[start + i - 1]) throw new Error(`Lair source mismatch at docx.ts:${start + i}`);
  });
  return lines.join('\n');
}).join('\n');
const names = 'decode escapeHtml escapeAttr collapse inlineText collectBlocks renderHtml'.split(' ');
const oracle = new Function(stripTypeScriptTypes(ts) + '\nreturn {' + names.join(',') + '};')();

const tags = '#text p h1 h2 h3 h4 h5 h6 br img ul ol li table thead tbody tfoot tr td th strong em u sup sub a script style div other'.split(' ');
const hex = s => Buffer.from(s).toString('hex') || '-';
const el = (tag, children = [], attrs = {}) => ({ tag, attrs, children });
const cases = [];
const add = (label, input, expected, kd = []) => cases.push({ label, input, expected, kd });

function scalar(op, text) {
  const lairAnswer = oracle[op](text);
  const kd = [];
  let answer = lairAnswer;
  if (op === 'decode') {
    // Ordinary matches still use the pinned decoder. Only the two spec
    // exceptions override its answer, and replacements are never rescanned.
    answer = text.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (all, name) => {
      if (name.toLowerCase() === 'constructor') {
        if (!kd.includes('constructor')) kd.push('constructor');
        return all;
      }
      const value = Number(/^#x/i.test(name) ? '0x' + name.slice(2) : name.slice(1));
      if (name[0] === '#' && value >= 0xd800 && value <= 0xdfff) {
        if (!kd.includes('surrogate')) kd.push('surrogate');
        return '\ufffd';
      }
      return oracle.decode(all);
    });
    if (!kd.length && answer !== lairAnswer) throw new Error('Ordinary entity oracle mismatch');
  }
  add(op, `${op} ${hex(text)}`, [hex(answer)], kd);
}

function tree(roots, customNumbers) {
  const blocks = [];
  oracle.collectBlocks(roots, blocks);
  const nodes = [...roots];
  const numbers = new Map(blocks.map(({ el, n }) => [el, n]));
  const byNode = new Map();
  const fields = [];
  for (let i = 0; i < nodes.length; ++i) {
    const node = nodes[i];
    const text = typeof node === 'string';
    const kind = text ? 0 : tags.indexOf(node.tag);
    const attrs = text ? {} : node.attrs;
    const first = nodes.length;
    const count = text ? 0 : node.children.length;
    const number = customNumbers?.get(node) ?? numbers.get(node) ?? 0;
    fields.push(kind < 0 ? 29 : kind, first, count, number,
      hex(text ? node : ''), hex(attrs.colspan ?? ''), hex(attrs.rowspan ?? ''), hex(attrs.href ?? ''));
    if (!text) {
      byNode.set(node, i);
      for (const child of node.children) nodes.push(child);
      numbers.set(node, number);
    }
  }
  const selected = nodes.findIndex(n => typeof n !== 'string');
  const inline = selected < 0 ? ['', ''] : [
    oracle.inlineText(nodes[selected]),
    oracle.inlineText(nodes[selected], n => n.tag === 'ul' || n.tag === 'ol'),
  ];
  const expected = [...inline.map(hex), hex(oracle.renderHtml(roots, numbers)), String(blocks.length)];
  for (const block of blocks) expected.push(String(byNode.get(block.el)), String(['p', 'h', 'li', 'tr'].indexOf(block.kind) + 1), hex(block.text));
  add('tree', ['tree', roots.length, nodes.length, selected, ...fields].join(' '), expected);
}

const ws = [...'\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
const strings = [
  '', 'a', 'A', '&', '"', '<', '>', "'",
  '한글<&😀>"', '&amp;&LT;&Gt;&quoT;&apos;&NBSP;&amp;lt;', '&x;&a9;&amp&amp;&&lt;',
  '&#X41;&#x41;&#65;&#0;&#x0;&#x10ffff;&#1114111;&#1114112;&#x110000;',
  '&#; &#x; &#a; &#xg; &#-1; &#９; &K;', '&#' + '9'.repeat(300) + ';',
  '&#' + '0'.repeat(300) + '65;', '&#x' + 'f'.repeat(300) + ';',
  '&#xd7ff;&#xd800;&#xdfff;&#xe000;', '&#xd83d;&#xde00;', '&constructor;&Constructor;&amp;constructor;',
  'a \t\n \n \r b', '\u0085a\u0085', 'a \u00a0 b',
  ...ws.flatMap(w => [w, w + 'a' + w, 'a' + w + w + 'b']),
];
for (const s of strings) for (const op of names.slice(0, 4)) scalar(op, s);

tree([]);
tree([el('img')]);
tree([el('p', ['A'])]);
tree(['plain<&😀', el('br'), el('img')]);
tree([el('p', ['a', el('div'), el('li', ['b']), el('br'), el('p', ['c']), el('img')])]);
tree([el('p', ['a', el('strong', [el('p'), 'b']), el('div', [el('ul', [el('li', ['skip'])])]), 'c'])]);
tree(tags.slice(1).map(tag => el(tag, ['text'])));
tree([el('ul', [
  'ignored', el('h2', ['heading']), el('li', ['one', el('div', ['two', el('ol', [el('li', ['hidden'])])]),
    el('ul', [el('li', ['nested'])])]), el('li', [el('ol', [el('li', ['only nested'])])]),
])]);
tree([el('table', [
  el('tbody', [el('thead', [el('tr', [el('td'), el('th')])]), el('div', [el('tr', [el('td', ['ignored'])])])]),
  el('tr', [el('td', ['a', el('br'), ' ', el('br'), 'b'], { colspan: '001', rowspan: '12' }),
    el('th', [el('p', ['p']), el('ul', [el('li', ['lost'])])], { colspan: '1234', rowspan: '１' })]),
  el('tr', [el('td', ['|']), el('br'), el('td')]),
])]);
tree([el('p', [
  el('a', ['yes'], { href: 'HTTPS://example.org/?q="<☃>&' }),
  el('a', ['no'], { href: 'http://example.org' }),
  el('a', ['no'], { href: ' https://example.org' }),
  el('script', ['script']), el('style', ['style']), el('section', ['other']),
])]);
tree([el('tr', [
  el('td', [el('p', ['sibling']), el('ul', [el('li', ['unnumbered', el('ul', [el('li', ['nested'])])])])],
    { colspan: '7\n', rowspan: '000' }),
  el('th', [el('a', ['short link'], { href: 'https://' })], { colspan: '999', rowspan: '9999' }),
])]);
const numbered = el('h6');
tree([numbered], new Map([[numbered, -9007199254740991]]));

let state = Number(seed) >>> 0;
const roll = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state * n / 2 ** 32);
};
const pick = values => values[roll(values.length)];
const attrs = ['', '0', '002', '999', '4\n', ' 2', '١٢', 'HTTPS://x"&', 'https://', 'ſttps://', 'http://x'];
const parts = [...strings.filter(s => s.length < 70), ' abc ', '|', ' | ', '\n', 'a\r\nb', '\u0085', '🐈'];
function randomNode(depth) {
  if (depth === 0 || roll(3) === 0) return pick(parts);
  return el(pick(tags.slice(1)), Array.from({ length: roll(4) }, () => randomNode(depth - 1)),
    { colspan: pick(attrs), rowspan: pick(attrs), href: pick(attrs) });
}
for (let i = 0; i < Number(randomCount); ++i) {
  tree(Array.from({ length: roll(5) }, () => randomNode(5)));
  const s = Array.from({ length: roll(8) }, () => pick(parts)).join('');
  for (const op of names.slice(0, 4)) scalar(op, s);
}
// Array guard contract: malformed range (negative, backward, or past end) is empty.
for (const [first, count] of [[-1, 1], [0, 1], [1, -1], [1, 9223372036854775807n], [2, 1]]) {
  add('invalid range', `tree 1 1 0 1 ${first} ${count} 1 - - - -`,
    ['-', '-', hex('<p data-block="1"></p>'), '0']);
}
add('negative roots and node', 'tree -1 0 -1', ['-', '-', '-', '0']);
add('roots past end', 'tree 1 0 0', ['-', '-', '-', '0']);
add('mismatched arrays', 'shape', ['-', '-', '-', '0']);

process.stdout.write(JSON.stringify(cases));
