import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const lines = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const pinned = new Map([
  [9, "export const MAX_TABS_PER_PROJECT = 8;\nexport const MAX_TABS = 24;"],
  [116, "  const list = (projectKey: string): T[] => {\n    const found: T[] = [];\n    for (const tab of tabs.values()) if (tab.info.projectKey === projectKey) found.push(tab);\n    return found.sort((a, b) => (a.info.order ?? 0) - (b.info.order ?? 0));\n  };"],
  [122, "  function place(ordered: T[], force?: T): void {\n    ordered.forEach((tab, index) => {\n      const same = tab.info.order === index;\n      tab.info.order = index;\n      if (!disposed && !tab.closed && (!same || tab === force)) notify(tab);\n    });\n  }"],
  [134, "    const item = record(projectKey);\n    const owned = list(projectKey).filter(tab => !tab.info.ownerSessionId && deps.isWebUrl(tab.info.url));\n    const next = owned.map(tab => redactPasswordQuery(tab.info.url));\n    const pins = owned.flatMap((tab, index) => tab.info.pinned ? [index] : []);\n    const left = unrestored.get(deps.scopeKey(projectKey));\n    if (left) next.push(...left.filter(url => !next.includes(url)));\n    // 저장 대상이 그대로면 예약하지 않는다(에이전트 탭 이동마다 동기 쓰기가 돌지 않게)\n    const same = next.length === item.tabs.length && next.every((url, index) => url === item.tabs[index])\n      && pins.length === (item.pins?.length ?? 0) && pins.every((pin, index) => pin === item.pins![index]);"],
  [177, "    /** 새 탭은 그 프로젝트 맨 끝(안 고정 쪽 끝)에 붙는다. */\n    add(tab: T): void {\n      tab.info.order = list(tab.info.projectKey).length;\n      tabs.set(tab.info.id, tab);\n    },"],
  [187, "    limit(projectKey: string, restoring: boolean): TabLimit | null {\n      let inProject = 0;\n      for (const tab of tabs.values()) if (tab.info.projectKey === projectKey && !(restoring && tab.info.ownerSessionId)) inProject++;\n      if (inProject >= MAX_TABS_PER_PROJECT) return { kind: 'projectTabLimit', max: MAX_TABS_PER_PROJECT };\n      if (tabs.size >= MAX_TABS) return { kind: 'tabLimit', max: MAX_TABS };\n      return null;\n    },"],
  [195, "    setPinned(tab: T, on: boolean): void {\n      if (Boolean(tab.info.pinned) === on) return;\n      const others = list(tab.info.projectKey).filter(other => other !== tab);\n      const boundary = others.filter(other => other.info.pinned).length;\n      if (on) tab.info.pinned = true; else delete tab.info.pinned;\n      others.splice(boundary, 0, tab);\n      place(others, tab);\n      if (!tab.info.ownerSessionId) saveTabs(tab.info.projectKey);\n    },"],
  [205, "    move(tab: T, toIndex: number): void {\n      const others = list(tab.info.projectKey).filter(other => other !== tab);\n      const boundary = others.filter(other => other.info.pinned).length;\n      const wanted = Math.trunc(toIndex);\n      const index = tab.info.pinned ? Math.min(Math.max(wanted, 0), boundary) : Math.min(Math.max(wanted, boundary), others.length);\n      others.splice(index, 0, tab);\n      place(others);\n      if (!tab.info.ownerSessionId) saveTabs(tab.info.projectKey);\n    },"],
]);
for (const [first, expected] of pinned) {
  const last = first + expected.split('\n').length - 1;
  assert.equal(lines.slice(first - 1, last).join('\n'), expected, `Lair lines ${first}-${last}`);
}
const source = (first, last) => lines.slice(first - 1, last).join('\n');
const factory = new Function('return (' + stripTypeScriptTypes(`
  (() => {
  type T = any;
  type TabLimit = any;
  ${source(9, 10).replaceAll('export ', '')}
  return ({tabs, notify, disposed, record, restored, unrestored, web}) => {
    const deps = { scopeKey: key => key, isSwitching: () => false, isWebUrl: web };
    const redactPasswordQuery = url => url;
    ${source(116, 120)}
    ${source(122, 128)}
    let selection;
    function saveTabs(projectKey: string): void {
      if (disposed || deps.isSwitching() || !restored.has(deps.scopeKey(projectKey))) return;
      ${source(134, 142)}
      selection = { owned: owned.map(tab => tab.info.id), next, pins, same };
    }
    function slot(pinned, wanted, boundary, length) {
      const tab = {info: {pinned}};
      const others = {length};
      ${source(209, 209)}
      return index;
    }
    return {MAX_TABS_PER_PROJECT, MAX_TABS, list, place, slot,
      saveTabs(key) { saveTabs(key); return selection; },
      ${source(177, 181)}
      ${source(187, 193)}
      ${source(195, 203)}
      ${source(205, 213)}
    };
  };
  })()
`) + ')')();

function context(projects, orders = [], agent = [], pinned = [], closed = [], urls = [], options = {}) {
  const rows = projects.map((projectKey, id) => ({
    info: { id, projectKey, order: orders[id], ownerSessionId: agent[id] ? 'agent' : undefined,
      pinned: pinned[id], url: urls[id] },
    closed: closed[id],
  }));
  const notified = [];
  const leftIndices = [];
  const left = options.left;
  if (left) {
    // Record the positions selected by Lair's original filter callback.
    left.filter = callback => Array.prototype.filter.call(left, (url, i) => {
      const keep = callback(url);
      if (keep) leftIndices.push(i);
      return keep;
    });
  }
  const store = factory({
    tabs: new Map(rows.map(tab => [tab.info.id, tab])),
    notify: tab => notified.push(tab.info.id),
    disposed: options.disposed ?? false,
    record: () => options.item,
    restored: new Set(options.item ? [0] : []),
    unrestored: new Map(left ? [[0, left]] : []),
    web: url => options.web.get(url),
  });
  return {rows, store, notified, leftIndices};
}

const show = values => `[${values.join(',')}]`;
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';

function permutation(rows) {
  const out = [];
  for (const tab of rows) out[tab.info.order] = tab.info.id;
  return out;
}

function judge(line) {
  const [kind, ...words] = line.split(' ');
  let at = 0;
  const int = () => Number(words[at++]);
  const bool = () => Boolean(int());
  const vec = read => Array.from({length: int()}, read);
  const ints = () => vec(int);
  const flags = () => vec(bool);
  const urls = () => vec(() => {
    const token = words[at++];
    return token === '-' ? '' : Buffer.from(token, 'hex').toString('utf8');
  });
  let answer;
  switch (kind) {
    case 'C': {
      const {store} = context([]);
      answer = show([store.MAX_TABS_PER_PROJECT, store.MAX_TABS]);
      break;
    }
    case 'L': {
      const projects = ints(), orders = ints(), project = int();
      const {store} = context(projects, orders);
      answer = show(store.list(project).map(tab => tab.info.id));
      break;
    }
    case 'P': {
      const orders = ints(), closed = flags(), force = int(), disposed = bool();
      const {store, rows, notified} = context(orders.map(() => 0),
        orders.map(order => order === -1 ? undefined : order), [], [], closed, [], {disposed});
      store.place(rows, rows[force]);
      answer = show(notified);
      break;
    }
    case 'S': {
      const pinned = bool(), wanted = int(), boundary = int(), others = int();
      answer = String(context([]).store.slot(pinned, wanted, boundary, others));
      break;
    }
    case 'I':
    case 'M': {
      const pinned = flags(), tab = int(), target = int();
      const {store, rows, notified} = context(pinned.map(() => 0), pinned.map((_, i) => i), [], pinned);
      if (kind === 'I') {
        store.setPinned(rows[tab], Boolean(target));
        answer = show(notified.length ? permutation(rows) : []);
      } else {
        store.move(rows[tab], target);
        answer = show(permutation(rows));
      }
      break;
    }
    case 'A': {
      const projects = ints(), projectKey = int();
      const {store} = context(projects);
      const tab = {info: {id: projects.length, projectKey}};
      store.add(tab);
      answer = String(tab.info.order);
      break;
    }
    case 'T': {
      const projects = ints(), agent = flags(), project = int(), restoring = bool();
      const {store} = context(projects, [], agent);
      const limit = store.limit(project, restoring);
      answer = String(limit ? {projectTabLimit: 1, tabLimit: 2}[limit.kind] : 0);
      break;
    }
    case 'V': {
      const agent = flags(), web = flags(), pinned = flags(), current = urls();
      const left = urls(), saved = urls(), savedPins = ints(), missing = bool();
      const item = missing ? {tabs: saved} : {tabs: saved, pins: savedPins};
      const {store, leftIndices} = context(agent.map(() => 0), agent.map((_, i) => i),
        agent, pinned, [], current, {item, left, web: new Map(current.map((url, i) => [url, web[i]]))});
      const {owned, next, pins, same} = store.saveTabs(0);
      const value = same ? 'same' : `${show(next.map(hex))} ${show(pins)}`;
      answer = `${show(owned)} ${show(pins)} ${show(leftIndices)} ${value}`;
      break;
    }
    default: throw new Error(`Unknown case ${kind}`);
  }
  assert.equal(at, words.length, line);
  return answer;
}

// JavaScript splice coerces NaN to zero after the clamp, crossing the pinned boundary.
{
  const {store, rows} = context([0, 0], [0, 1], [], [true, false]);
  store.move(rows[1], NaN);
  assert.deepEqual(permutation(rows), [1, 0]);
  store.move(rows[1], 0);
  assert.deepEqual(permutation(rows), [0, 1]);
}

for (const line of readFileSync(process.argv[3], 'utf8').trimEnd().split('\n')) {
  console.log(judge(line));
}
