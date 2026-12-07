import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {runInNewContext} from 'node:vm';

const [pinPath, source, casesPath] = process.argv.slice(2);
const [ranges] = Object.values(JSON.parse(readFileSync(pinPath, 'utf8')));
const actual = readFileSync(source, 'utf8').split(/\r?\n/);
for (const [range, lines] of Object.entries(ranges)) {
  const [first, last] = range.split(':').map(Number);
  assert.deepEqual(actual.slice(first - 1, last), lines, range);
}
const kinds = ['detected', 'ports', 'recent'];
const ascii = text => text.replace(/[A-Z]/g, c => String.fromCharCode(c.charCodeAt(0) + 32));
const oracle = runInNewContext(stripTypeScriptTypes(`(facts => {
  const {local = [], tabs = [], marks, history, typed, fresh, available} = facts;
  const candidates = Object.fromEntries(['detected', 'ports', 'recent'].map((kind, i) => [kind, local[i] ?? []]));
  const t = key => key;
  const ui = {key: 'project', address: {value: typed}, bookmarks: {
    available: () => available, list: () => marks, recent: n => marks.slice(0, n),
  }};
  const panelUi = () => ui;
  const dep = () => ({tabsOf: () => tabs, isEditing: () => true});
  const currentTab = () => tabs.find(tab => tab.shown);
  const tabName = tab => tab.title;
  const candGen = 1;
  const suggestHistory = {gen: fresh ? 1 : 0, key: ui.key, text: typed, items: history};
  ${Object.values(ranges).map(lines => lines.join('\n').replace(/^export /, '')).join('\n')}
  return {candidateGroups, suggestGroups, typedText};
})`));

const kindOf = title => kinds.indexOf(title.slice('browser.panel.cand'.length).toLowerCase());
function lair(c) {
  const api = oracle(c);
  const typed = api.typedText();
  assert.equal(typed, c.typed, 'host-normalized input');
  if (c.op === 'C') return c.text.toLowerCase().includes(typed);
  if (c.op === 'G') {
    return api.candidateGroups(url => !typed || (url.toLowerCase().includes(typed) && url.toLowerCase() !== typed))
      .map(([title, urls]) => [kindOf(title), urls]);
  }
  return api.suggestGroups(typed).flatMap(({title, items}) => items.map(item => {
    switch (item.kind) {
      case 'tab': return [0, item.tab.id];
      case 'bookmark': return [1, c.marks.findIndex(mark => mark.url === item.url &&
        [mark.title, mark.url].some(text => text.toLowerCase().includes(typed)))];
      case 'history': return [2, c.history.findIndex(row => row.url === item.url)];
      case 'local': {
        const group = kindOf(title);
        const offset = c.local.slice(0, group).reduce((n, urls) => n + urls.length, 0);
        return [3, offset + c.local[group].indexOf(item.url)];
      }
      default: throw new Error(item.kind);
    }
  }));
}

// LMAPRB-P2 spec. Only the searched text is folded and exact URL keys retain their case.
function spec(c) {
  const match = text => ascii(text).includes(c.typed);
  if (c.op === 'C') return match(c.text);
  const localSeen = new Set();
  let source = 0;
  const local = c.local.map(urls => urls.map(url => ({url, source: source++})).filter(({url}) => {
    if ((c.typed && (!match(url) || ascii(url) === c.typed)) || localSeen.has(url)) return false;
    localSeen.add(url);
    return true;
  }));
  if (c.op === 'G') return local.flatMap((rows, i) => rows.length ? [[i, rows.map(row => row.url)]] : []);
  const indexed = rows => rows.map((row, source) => ({...row, source}));
  const matches = row => match(row.title) || match(row.url);
  const tabs = c.typed ? indexed(c.tabs).filter(row =>
    !row.shown && row.url && row.url !== 'about:blank' && matches(row)) : [];
  const marks = !c.available ? [] : c.typed ? indexed(c.marks).filter(matches) : indexed(c.marks).slice(0, 5);
  const history = c.typed && c.fresh ? indexed(c.history) : [];
  const seen = new Set();
  const out = [];
  for (const [kind, rows] of [tabs, marks, history, ...local].entries()) {
    let count = 0;
    for (const {url, source} of rows) {
      if (out.length === 12) return out;
      if (count === 5) break;
      if (seen.has(url)) continue;
      seen.add(url);
      out.push([Math.min(kind, 3), source]);
      count++;
    }
  }
  return out;
}

for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const native = lair(c);
  const expected = spec(c);
  const kd = JSON.stringify(native) !== JSON.stringify(expected);
  assert.ok(!kd || c.kd, JSON.stringify({c, native, expected}));
  assert.ok(!c.kd || kd, 'stale LMAPRB-P2 fixture');
  console.log(JSON.stringify({expected, kd}));
}
