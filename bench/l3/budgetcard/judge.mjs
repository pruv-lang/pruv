import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
const read = path => readFileSync(path, 'utf8');
const template = read(new URL('lair-lines.ts', import.meta.url));
const sections = template.split(/^\/\/ @source /m);
assert.equal(sections.shift(), '');
const source = sections.map(section => {
  assert.ok(section.endsWith('\n'));
  const lines = section.slice(0, -1).split('\n');
  const [, file, first, last] = lines.shift().match(/^(\S+) (\d+)-(\d+)$/);
  const pinned = read(join(copy, file)).split(/\r?\n/).slice(Number(first) - 1, Number(last));
  assert.equal(lines.length, pinned.length);
  lines.forEach((line, i) => assert.equal(line, pinned[i], `${file}:${Number(first) + i}`));
  return lines.join('\n');
}).join('\n');

// The TypeScript below is stripped only after checking the original lines.
const compiled = stripTypeScriptTypes(source.replace(/^export /gm, '') + `
  ({BUDGET_SIZES, DEFAULT_BUDGET, CARD_FOLDS_MAX, extendedLimits, extendItems, plannedCount,
    incompleteOf, visibleParts, collapsedOf, toggleCard, verifyStateText, cardOf, workCardDetail,
    goToStopped, budgetClockNeeded, barOf, clearStrip, renderBudgetBar, budgetMenuGroups,
    cardFolds, stoppedCursor, deciding, drawnObjects, menuState})
`, { mode: 'strip' });

const counters = ['time', 'delegations', 'commands', 'reviews', 'checks'];
const fields = ['timeMinutes', ...counters.slice(1)];
const status = ['planned', 'done', 'skipped'];
const details = ['simple', 'full', 'other'];
let emptyTargetDifferences = 0;
const values = limits => fields.map(field => limits[field]);
const limitsOf = numbers => Object.fromEntries(fields.map((field, i) => [field, numbers[i]]));
const card = (statuses = [], targets = false, unknown = 0, done = 0, note = 0, conflicts = 0) => ({
  deliverable: 'deliverable', done: Array(done).fill('done'),
  verify: statuses.map(code => ({status: status[code], label: 'verify'})),
  targets: targets ? {confirmed: 1, candidate: 2, unknown, note: 'x'.repeat(note)} : undefined,
  conflicts: Array(conflicts).fill('conflict'),
});
const budget = (has, state, workCard, hasAuto, stopped) => has ? ({
  id: 'budget', state: ['open', 'halted', 'closed'][state], card: workCard,
  autoContinue: hasAuto ? {stopped: Boolean(stopped)} : undefined,
}) : undefined;
const partCode = parts => parts ? parts.bar ? parts.card ? 2 : 1 : 3 : 0;

function node(tag, className = '', text = '') {
  const classes = new Set(className.split(' '));
  return {
    tag, className, text, children: [], dataset: {}, listeners: {}, attributes: {},
    append(...children) { this.children.push(...children); },
    replaceChildren(...children) { this.children = children; this.replaced = true; },
    setAttribute(name, value) { this.attributes[name] = value; },
    addEventListener(name, callback) { this.listeners[name] = callback; },
    classList: {contains: name => classes.has(name), add: name => classes.add(name), remove: name => classes.delete(name)},
  };
}
function walk(root) {
  return typeof root === 'string' ? [] : [root, ...root.children.flatMap(walk)];
}
function host() {
  const trace = { action: 0, found: -1, usage: [], cleared: 0, minutes: 0 };
  const config = {open: true, block: '', detail: 'other', exists: false};
  const app = {snapshot: {attention: []}};
  const strip = node('div');
  const api = runInNewContext(compiled, {
    app, node, icon: () => '', uiLocale: () => 'en', answerDetail: () => config.detail,
    budgetText: (key, args) => {
      if (key === 'budget.size.detail') return JSON.stringify(args);
      if (key.startsWith('budget.unit.') || key === 'budget.bar.minutes') return String(args.n);
      if (key === 'budget.extend.by') return String(args.n);
      if (key === 'budget.halt.after') return args.limit;
      return key;
    },
    usageOf: (_budget, full, name) => { trace.usage.push(full); return node('div', name); },
    shownMinutes: () => { trace.minutes++; return 0; },
    inputOpen: () => config.open, inputBlockReason: () => config.block,
    paneSession: pane => pane.session, sessionExists: () => config.exists,
    jumpToDelegation: pane => { trace.action = pane.revealed ? 2 : 1; },
    revealSession: id => ({revealed: true, session: {id}}),
    scheduleRender: () => {},
    closeContextMenuIn: () => { trace.cleared++; },
    JSON: {stringify: value => {
      trace.keyBudget = value[2];
      return JSON.stringify(value);
    }},
  });
  return {api, app, trace, config, strip, element: {querySelector: () => strip, closest: () => strip}};
}
function setLimits(app, numbers, hasUnit, unit) {
  app.snapshot.budgetUnit = hasUnit ? limitsOf(unit) : undefined;
  return limitsOf(numbers);
}
function check(entry, a) {
  const {api, app, trace, config, strip, element} = host();
  switch (entry) {
    case 'size_at': return api.BUDGET_SIZES[a[0]] === 'unlimited' ? -1 : api.BUDGET_SIZES[a[0]];
    case 'default_budget': return values(api.DEFAULT_BUDGET);
    case 'card_folds_max': return api.CARD_FOLDS_MAX;
    case 'extended_limits': {
      const [numbers, hasUnit, unit, size] = a;
      return values(api.extendedLimits({limits: setLimits(app, numbers, hasUnit, unit)}, size));
    }
    case 'extend_items_plan': {
      const [reason, numbers, hasUnit, unit] = a;
      const b = {limits: setLimits(app, numbers, hasUnit, unit), halt: {reason: counters[reason]}};
      const sizes = [];
      return api.extendItems(b, undefined, size => sizes.push(size)).flatMap(item => {
        item.run();
        const size = sizes.at(-1);
        const lead = item.label.match(/ · budget\.counter\.(\w+) (\d+)$/);
        if (item.hint !== undefined) assert.equal(Object.keys(JSON.parse(item.hint)).length, 5);
        assert.equal(item.disabled, undefined);
        return [size === 'unlimited' ? -1 : size, lead ? counters.indexOf(lead[1]) : -1, lead ? Number(lead[2]) : 0];
      });
    }
    case 'planned_count': return api.plannedCount(card(a[0]));
    case 'incomplete_of': {
      const [has, targets, unknown, statuses] = a;
      return api.incompleteOf(has ? card(statuses, targets, unknown) : undefined);
    }
    case 'visible_parts': {
      const [has, state, hasCard, auto, stopped] = a;
      return partCode(api.visibleParts(budget(has, state, hasCard ? card() : undefined, auto, stopped)));
    }
    case 'collapsed_of':
    case 'toggle_card_plan': {
      const toggle = entry === 'toggle_card_plan';
      const [keys, flags, key] = toggle ? a : [[], [], 'key'];
      const [halted, detail, incomplete] = toggle ? a.slice(3) : a.slice(1);
      keys.forEach((name, i) => api.cardFolds.set(name, Boolean(flags[i])));
      if (!toggle && a[0] !== -1) api.cardFolds.set(key, Boolean(a[0]));
      config.detail = details[detail];
      const b = budget(true, halted, card([], true, incomplete), false, false);
      if (!toggle) return api.collapsedOf(key, b);
      const deleted = [];
      const remove = api.cardFolds.delete.bind(api.cardFolds);
      api.cardFolds.delete = name => { deleted.push(name); return remove(name); };
      api.toggleCard(key, b);
      return [keys.indexOf(key), api.cardFolds.get(key), deleted.length > 1 ? keys.indexOf(deleted[1]) : -1];
    }
    case 'verify_state_code': return ['Planned', 'Done', 'Skipped'].indexOf(api.verifyStateText(status[a[0]] ?? 'planned').split('verify')[1]);
    case 'card_sections': {
      const [collapsed, done, verify, targets, note, conflicts, incomplete] = a;
      const b = card(Array(verify).fill(incomplete && !targets ? 0 : 1), targets, incomplete, done, note, conflicts);
      if (incomplete && !targets && !verify) {
        // The entry receives this already-computed decision independently of section lengths.
        let reads = 0;
        Object.defineProperty(b, 'verify', {get: () => ++reads <= 2 ? [{status: 'planned'}] : undefined});
      }
      const root = api.cardOf('s', {}, b, collapsed);
      const nodes = walk(root);
      return [root.classList.contains('is-incomplete'), root.classList.contains('is-collapsed'),
        nodes.some(x => x.className === 'budget-card-body'),
        ...['done', 'verify', 'targets', 'note', 'conflicts'].map(field =>
          field === 'note' ? nodes.some(x => x.text.includes?.(' — ')) : field === 'targets'
            ? nodes.some(x => x.text.startsWith?.('budget.card.targets'))
            : nodes.some(x => x.text === 'budget.card.' + field))];
    }
    case 'detail_gate': {
      const [hasCard, hasTurn, turnId, id, hasBudget, state, auto, stopped] = a;
      // A real card implies a budget. The pure entry also accepts a visibility flag independently.
      assert.ok(hasBudget || !hasCard);
      const b = budget(hasBudget, state, hasCard ? card() : undefined, auto, stopped);
      if (b) b.id = id;
      return Boolean(api.workCardDetail({budget: b}, {budget: hasTurn ? {budgetId: turnId} : undefined}));
    }
    case 'go_next':
    case 'owner_pick':
    case 'go_action': {
      const b = budget(true, 1);
      b.halt = {stoppedDelegationIds: ['target']};
      const pane = {};
      let fallback = 'self';
      if (entry === 'go_next') {
        const [hasLast, last, n] = a;
        if (hasLast) api.stoppedCursor.set(b.id, last);
        b.halt.stoppedDelegationIds = Array.from({length: n}, (_, i) => String(i));
        api.goToStopped(pane, fallback, b);
        return n ? api.stoppedCursor.get(b.id) : -1;
      }
      if (entry === 'owner_pick') {
        const [ids, sessions, target] = a;
        b.halt.stoppedDelegationIds = [target];
        // Empty-target cases exercise explicit empty IDs. Otherwise the empty code means absent.
        app.snapshot.attention = ids.map((id, i) => ({
          delegationId: id || (target === '' ? '' : undefined), sessionId: sessions[i],
        }));
        app.snapshot.attention.find = function (predicate) {
          trace.found = this.findIndex(predicate);
          return this[trace.found];
        };
        api.goToStopped(pane, fallback, b);
        const actual = sessions[trace.found] ? trace.found : -1;
        if (target !== '') return actual;
        if (actual !== -1) emptyTargetDifferences++;
        return -1;
      }
      const [owner, hasSession, paneId, exists] = a;
      fallback = owner;
      pane.session = hasSession ? {id: paneId} : undefined;
      config.exists = Boolean(exists);
      api.goToStopped(pane, fallback, b);
      return trace.action;
    }
    case 'clock_needed': {
      const [terminal, showingNew, hasSession, active] = a;
      return api.budgetClockNeeded({terminal, showingNew, session: hasSession ? {budget: {activeSince: 'x'.repeat(active)}} : undefined});
    }
    case 'bar_plan': {
      const [halted, reason, stopped, busy, open, block, numbers, unitSet, unit] = a;
      config.open = Boolean(open);
      config.block = 'x'.repeat(block);
      const b = budget(true, halted);
      b.limits = setLimits(app, numbers, unitSet, unit);
      b.halt = {reason: counters[reason], stoppedDelegationIds: Array(stopped).fill('s')};
      if (busy) api.deciding.add(b.id);
      const nodes = walk(api.barOf({}, 's', b));
      const find = name => nodes.find(x => x.classList.contains('budget-' + name));
      const after = find('halt-after');
      const buttons = nodes.filter(x => x.classList.contains('budget-action'));
      assert.equal(buttons.length, find('actions') ? 2 : 0);
      if (buttons.length) {
        assert.equal(buttons[0].disabled, buttons[1].disabled);
        assert.equal(buttons[0].title, buttons[1].title);
      }
      return [trace.usage[0], Boolean(find('halt-title')), Boolean(find('halt-stopped')), Boolean(after),
        Number(after?.text ?? 0), Boolean(find('halt-overrun')), Boolean(find('actions')),
        Boolean(buttons[0]?.disabled), Boolean(buttons[0]?.title)];
    }
    case 'clear_needed': {
      if (a[0]) strip.dataset.budgetKey = 'key';
      if (a[1]) strip.classList.add('hidden');
      api.clearStrip(strip);
      return strip.replaced === true;
    }
    case 'render_gate': {
      const [terminal, showingNew, session, hasBudget, state, hasCard, auto, stopped] = a;
      const b = budget(hasBudget, state, hasCard ? card() : undefined, auto, stopped);
      if (b) Object.assign(b, {used: 1, activeSince: 'active'});
      api.renderBudgetBar({terminal, showingNew, session: session ? {id: 's', budget: b} : undefined}, element);
      const bar = strip.children.some(x => x.classList.contains('budget-bar'));
      const shownCard = strip.children.some(x => x.classList.contains('budget-card'));
      if (trace.keyBudget) {
        assert.equal(trace.keyBudget.used !== undefined, bar);
        assert.equal(trace.keyBudget.activeSince !== undefined, bar);
      }
      return [strip.classList.contains('hidden'), trace.minutes > 0, bar, shownCard];
    }
    case 'redraw_code': {
      const [hidden, same, foldEqual, keyEqual] = a;
      const b = budget(true, 1);
      const pane = {session: {id: 's', budget: b}};
      api.renderBudgetBar(pane, element);
      if (hidden) strip.classList.add('hidden');
      if (!same) api.drawnObjects.set(strip, {});
      if (!foldEqual) strip.dataset.budgetFold = 'different';
      if (!keyEqual) strip.dataset.budgetKey = 'different';
      strip.replaced = false;
      let writes = 0;
      const set = api.drawnObjects.set.bind(api.drawnObjects);
      api.drawnObjects.set = (...args) => { writes++; return set(...args); };
      api.renderBudgetBar(pane, element);
      return strip.replaced ? 2 : writes ? 1 : 0;
    }
    case 'menu_disabled':
    case 'menu_groups_plan': {
      const disabled = entry === 'menu_disabled';
      const [hasState, halted, hasCard, collapsed] = disabled ? [1, 1, 0, 0] : a;
      if (disabled) [config.open, config.block] = [Boolean(a[0]), 'x'.repeat(a[1])];
      const b = budget(true, halted);
      b.limits = api.DEFAULT_BUDGET;
      if (hasState) api.menuState.set(strip, {budget: b, halted, hasCard, collapsed});
      const groups = api.budgetMenuGroups(element) ?? [];
      if (disabled) {
        const blocked = Boolean(groups[1][0].disabled);
        assert.ok(groups[0].every(item => Boolean(item.disabled) === blocked));
        return blocked;
      }
      const codes = new Map([['budget.action.end', 2], ['budget.card.expand', 3], ['budget.card.collapse', 4]]);
      return groups.map(group => group.length === 5 ? 1 : codes.get(group[0].label));
    }
    default: throw new Error('Unknown entry: ' + entry);
  }
}

for (const [index, [entry, ...args]] of JSON.parse(read(casesPath)).entries()) {
  try {
    const result = check(entry, args);
    const fields = Array.isArray(result) ? result : [result];
    assert.ok(fields.every(value => typeof value === 'boolean' || Number.isSafeInteger(value)));
    console.log(fields.map(Number).join(','));
  } catch (error) {
    throw new Error(`Case ${index} (${entry})`, {cause: error});
  }
}
console.error(`Node judge known differences: ${emptyTargetDifferences} empty-target matches normalized to -1`);
