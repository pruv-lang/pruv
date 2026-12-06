import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const pinned = [
  [53, [
    "function subGroups(item: MenuItem | undefined): MenuGroup[] {",
    "  const sub = item?.submenu;",
    "  if (!sub || !sub.length) return [];",
    "  const groups: MenuGroup[] = Array.isArray(sub[0]) ? (sub as MenuItem[][]) : [sub as MenuItem[]];",
    "  return groups.filter(group => group.length > 0);",
    "}",
  ]],
  [511, [
    "function show(doc: Document, groups: MenuGroup[], ctx: MenuContext, at: Placement, origin: HTMLElement | null, refocus: boolean, started: number, anchored = false, extra?: ShowExtra): boolean {",
    "  const clean = groups.filter(group => group.length > 0);",
    "  if (!clean.length) return false;",
    "  // 공통 팝오버가 열려 있으면 먼저 닫는다. 그 닫힘 콜백이 팝오버나 다른 메뉴를 열었으면 이 열기를 그만둔다.",
    "  const prior = state;",
    "  if (popoverHook) {",
    "    popoverHook.close();",
    "    if (popoverHook.open() || state !== prior) return false;",
    "  }",
    "  // 다른 문서에 열려 있던 메뉴도 여기서 닫힌다(열린 메뉴는 늘 하나).",
    "  close(false);",
    "  // 닫힌 메뉴의 onClose 가 다른 메뉴나 팝오버를 열었으면 그것을 덮어쓰지 않고 이 열기를 그만둔다(덮어쓰면 그 메뉴의 감시 해제·onClose 가 사라진다).",
    "  if (state || popoverHook?.open()) return false;",
    "  ensureLevels(doc);",
    "  if (!main) return false;",
  ]],
  [632, [
    "function activate(el: HTMLElement) {",
    "  const item = itemOf.get(el);",
    "  if (!item || !state) return;",
    "  if (item.disabled) {",
    "    el.focus({ preventScroll: true });",
    "    return;",
    "  }",
    "  if (subGroups(item).length && main?.items.includes(el)) {",
    "    openSub(el, true);",
    "    return;",
    "  }",
    "  const { ctx, refocus } = state;",
    "  close(refocus);",
    "  item.run?.(ctx);",
    "}",
    "",
  ]],
  [649, [
    "export function openContextMenu(groups: MenuGroup[], anchor: { x: number; y: number } | Element, opts: {",
    "  source?: MenuSource;",
    "  target?: Element;",
    "  /** 좌표만 줄 때 열 문서. 기본은 target 의 문서, 없으면 주 창 문서 */",
    "  doc?: Document;",
    "  /** 메뉴 맨 위의 고를 수 없는 머리글. 메뉴 상자의 aria-label 도 이 글 */",
    "  title?: string;",
    "  /** 보이는 머리글 없이 메뉴 상자의 aria-label 만(title 이 있으면 title 이 이긴다) */",
    "  label?: string;",
    "  /** 이 열기로 연 메뉴가 닫힐 때 정확히 한 번 부른다(열지 못했으면 부르지 않는다) */",
    "  onClose?: () => void;",
    "} = {}): boolean {",
    "  const started = performance.now();",
    "  const anchorEl = isElement(anchor) ? anchor : null;",
    "  // 열 문서: anchor 요소의 문서 → target 의 문서 → opts.doc → 주 창 문서",
    "  const doc = anchorEl?.ownerDocument ?? opts.target?.ownerDocument ?? opts.doc ?? document;",
    "  if (anchorEl && closedByAnchor?.el === anchorEl && started - closedByAnchor.at < 600) { closedByAnchor = null; return false; }",
    "  closedByAnchor = null;",
    "  let at: Placement;",
    "  if (anchorEl) {",
    "    const r = anchorEl.getBoundingClientRect();",
    "    at = { x: r.left, y: r.bottom, altX: r.right, altY: r.top };",
    "  } else {",
    "    const point = anchor as { x: number; y: number };",
    "    at = { x: point.x, y: point.y, altX: point.x, altY: point.y };",
    "  }",
    "  const source = opts.source ?? (anchorEl ? 'keyboard' : 'mouse');",
    "  const target = opts.target ?? anchorEl ?? doc.activeElement ?? doc.body;",
    "  const ctx: MenuContext = { target, x: at.x, y: at.y, source, selectionText: selectionText(doc) };",
    "  const active = outsideActive(doc);",
    "  const origin = isHTMLElement(anchorEl) ? anchorEl : active;",
    "  return show(doc, groups, ctx, at, origin, source === 'keyboard' || anchorEl !== null, started, anchorEl !== null, { title: opts.title, label: opts.label, onClose: opts.onClose });",
    "}",
    "",
  ]],
  [684, [
    "function openFromEvent(target: Element, at: Placement, source: MenuSource, origin: HTMLElement | null, button?: Element): boolean {",
    "  const hit = resolve(target);",
    "  if (!hit) return false;",
    "  const started = performance.now();",
    "  const doc = target.ownerDocument;",
    "  // 더보기 단추로 열 때는 선택 글 그룹이 붙지 않게 빈 글로 만든다.",
    "  const ctx: MenuContext = { target, x: at.x, y: at.y, source, selectionText: button ? '' : selectionText(doc) };",
    "  let groups: MenuGroup[] | null;",
    "  try {",
    "    groups = hit.reg.build(hit.el, ctx);",
    "  } catch (error) {",
    "    console.error('context menu build failed', error);",
    "    return false;",
    "  }",
    "  // 고른 글 위에서 연 메뉴에는 선택 글 묶음을 덧붙인다(메뉴가 빈 곳은 그 묶음만으로 연다).",
    "  if (!button && selectionExtra && ctx.selectionText && selectionTouches(doc, target)) {",
    "    const hasMenu = Boolean(groups && groups.some(group => group.length > 0));",
    "    if (hasMenu || hit.reg.selectionFallback)",
    "    groups = [...(hasMenu ? groups! : []), ...selectionExtra(ctx, hasMenu)];",
    "  }",
    "  if (!groups || !groups.some(group => group.length > 0)) return false;",
    "  // 터미널은 마우스로 열어도 닫을 때 초점을 터미널로 돌린다(그대로 두면 숨은 메뉴 안에 초점이 남아 키 입력이 사라진다).",
    "  const anchored = hit.reg.anchored === true || button !== undefined;",
    "  const anchorOrigin = button !== undefined ? origin : anchored && isHTMLElement(hit.el) ? hit.el : origin;",
    "  const pressed = button;",
    "  const onClose = pressed ? () => { pressed.setAttribute('aria-expanded', 'false'); hit.reg.onClose?.(); } : hit.reg.onClose;",
    "  const opened = show(doc, groups, ctx, at, anchorOrigin, source === 'keyboard' || hit.reg.terminal === true, started, anchored, { onClose });",
    "  if (opened) {",
    "    button?.setAttribute('aria-expanded', 'true');",
    "    hit.reg.onOpen?.();",
    "  }",
    "  return opened;",
    "}",
    "",
    "/**",
    " * 더보기 단추(button)에서 target 의 오른쪽 클릭 메뉴와 같은 메뉴를 단추 아래에 연다. 등록 찾기와 build 는 오른쪽 클릭과 같고, 선택 글 그룹은 빈 글로 만든다.",
    " * 단추를 열린 메뉴 위에서 다시 누르면 닫기만 한다. 열었으면 true(단추 aria-expanded 는 열림·닫힘에 맞춘다).",
    " */",
    "export function openContextMenuFor(target: Element, button: Element): boolean {",
    "  const started = performance.now();",
    "  if (closedByAnchor?.el === button && started - closedByAnchor.at < 600) { closedByAnchor = null; return false; }",
    "  closedByAnchor = null;",
    "  const r = button.getBoundingClientRect();",
    "  const at = { x: r.left, y: r.bottom, altX: r.right, altY: r.top };",
    "  return openFromEvent(target, at, 'keyboard', isHTMLElement(button) ? button : null, button);",
    "}",
  ]],
  [733, [
    "function onMenuKey(event: KeyboardEvent) {",
    "  if (!state || !main) return;",
    "  const key = event.key;",
    "  if (key === 'ContextMenu' || (key === 'F10' && event.shiftKey)) {",
    "    close(true);",
    "    event.preventDefault();",
    "    event.stopPropagation();",
    "    return;",
    "  }",
    "  // 단축키(명령 팔레트·찾기·F6 등)가 초점을 메뉴 밖으로 옮겼으면 메뉴를 닫고 키는 그 자리로 보낸다.",
    "  // 열 때 초점은 늘 메뉴 안으로 가므로 밖에 있다는 건 다른 곳으로 옮겨 갔다는 뜻이다(B-93 확인 감사).",
    "  if (!activeDoc.activeElement?.closest?.(`.${HOST_CLASS}`)) {",
    "    close(false);",
    "    return;",
    "  }",
    "  const current = focusedItem();",
    "  const subOpen = isOpen(sub);",
    "  const inSub = Boolean(subOpen && sub && current && sub.root.activeElement === current);",
    "  const level = inSub && sub ? sub : main;",
    "  const items = level.items;",
    "  const count = items.length;",
    "  const index = current ? items.indexOf(current) : -1;",
    "  const move = (to: number) => {",
    "    if (count) items[(to + count) % count].focus({ preventScroll: false });",
    "  };",
    "  let handled = true;",
    "  if (key === 'ArrowDown') move(index < 0 ? 0 : index + 1);",
    "  else if (key === 'ArrowUp') move(index < 0 ? count - 1 : index - 1);",
    "  else if (key === 'Home') move(0);",
    "  else if (key === 'End') move(count - 1);",
    "  else if (key === 'ArrowRight') {",
    "    if (!inSub && current && subGroups(itemOf.get(current)).length) openSub(current, true);",
    "  } else if (key === 'ArrowLeft') {",
    "    if (inSub && state.subOwner) {",
    "      const owner = state.subOwner;",
    "      closeSub();",
    "      owner.focus({ preventScroll: true });",
    "    }",
    "  } else if (key === 'Escape') {",
    "    if (inSub && state.subOwner) {",
    "      const owner = state.subOwner;",
    "      closeSub();",
    "      owner.focus({ preventScroll: true });",
    "    } else close(true);",
    "  } else if (key === 'Enter' || key === ' ') {",
    "    if (current && index >= 0) activate(current);",
    "  } else if (key === 'Tab') {",
    "    close(true);",
    "  } else if (key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {",
    "    const letter = key.toLowerCase();",
    "    for (let step = 1; step <= count; step++) {",
    "      const candidate = items[(Math.max(index, -1) + step + count) % count];",
    "      if (itemOf.get(candidate)?.label.charAt(0).toLowerCase() === letter) {",
    "        candidate.focus({ preventScroll: false });",
    "        break;",
    "      }",
    "    }",
    "  } else handled = false;",
    "  if (handled) {",
    "    event.preventDefault();",
    "    event.stopPropagation();",
    "  }",
    "}",
    "",
  ]],
  [849, [
    "function onContextMenuEvent(event: MouseEvent) {",
    "  const target = elementOf(event.target);",
    "  if (!target) return;",
    "  if (target.closest(`.${HOST_CLASS}`)) {",
    "    event.preventDefault();",
    "    return;",
    "  }",
    "  if (event.defaultPrevented) return;",
    "  if (isWebClient() && event.shiftKey) return;",
    "  // 터미널 예외는 마우스 오른쪽 클릭에만. 키보드 메뉴 키가 만든 contextmenu 는 셸 프로그램 몫이라 거른다.",
    "  if (skipTarget(target) && (performance.now() - lastMenuKeyAt < 400 || !terminalRegistered(target))) return;",
    "  const now = performance.now();",
    "  // Shift+F10·메뉴 키가 keydown 에서 이미 열었는데 뒤따라 오는 contextmenu 로 다시 열지 않는다.",
    "  if (state && now - lastKeyOpenAt < 400) {",
    "    event.preventDefault();",
    "    return;",
    "  }",
    "  const kind = (event as PointerEvent).pointerType;",
    "  const fromTouch = kind ? kind === 'touch' : now - lastTouchAt < 800;",
    "  if (fromTouch) {",
    "    // 폰 길게 누르기는 pointer 처리기가 연다. 운영체제가 보내는 contextmenu 는 같은 대상이면 막기만 한다.",
    "    const hit = resolve(target);",
    "    if (!hit?.reg.longPress) return;",
    "    event.preventDefault();",
    "    if (press && !press.opened && press.timer) fireLongPress(press);",
    "    return;",
    "  }",
    "  const origin = outsideActive(target.ownerDocument);",
    "  const at = { x: event.clientX, y: event.clientY, altX: event.clientX, altY: event.clientY };",
    "  if (openFromEvent(target, at, 'mouse', origin)) event.preventDefault();",
    "}",
    "",
    "function onKeyOpen(doc: Document, event: KeyboardEvent) {",
    "  if (event.defaultPrevented) return;",
    "  if (!(event.key === 'ContextMenu' || (event.key === 'F10' && event.shiftKey))) return;",
    "  const active = doc.activeElement;",
    "  if (!active || active === doc.body || active === doc.documentElement) return;",
  ]],
];

for (const [first, lines] of pinned) {
  lines.forEach((line, i) => assert.equal(source[first + i - 1], line, `Lair line ${first + i}`));
}

const section = (first, last) => source.slice(first - 1, last).join('\n');
// Execute the show prefix through the main guard. Success is the hand-off to rendering.
const ts = [
  section(53, 58), section(511, 525).replace('function show(', 'function showGuards(') +
    '\nreturn true;\n}',
  section(632, 646).replace('function activate(', 'function activateItem('), section(649, 682), section(684, 729), section(733, 795),
  section(849, 879),
].join('\n').replaceAll('export function ', 'function ');
const evaluate = new Function('env', `
  let { state, main, sub, closedByAnchor } = env;
  const { activeDoc, HOST_CLASS, itemOf, focusedItem, isOpen, openSub, closeSub,
    performance, document, isElement, isHTMLElement, selectionText, selectionTouches,
    resolve, selectionExtra, outsideActive, show, elementOf, isWebClient, skipTarget,
    terminalRegistered, lastMenuKeyAt, lastKeyOpenAt, lastTouchAt, press, fireLongPress,
    popoverHook, onClose } = env;
  const close = refocus => { state = onClose(refocus); };
  const ensureLevels = () => { env.onEnsureLevels?.(); main = env.nextMain; };
  const activate = el => env.onActivate ? env.onActivate(el) : activateItem(el);
` + stripTypeScriptTypes(ts) +
  '\nreturn { subGroups, showGuards, activate, openContextMenu, openContextMenuFor, openFromEvent, onMenuKey, onContextMenuEvent, replaceState: next => { state = next; } };');

const keys = ['ContextMenu', 'F10', 'ArrowDown', 'ArrowUp', 'Home', 'End',
  'ArrowRight', 'ArrowLeft', 'Escape', 'Enter', ' ', 'Tab', 'x', '😀'];
const unhex = word => word === '-' ? '' : Buffer.from(word, 'hex').toString('utf8');
function pack(first) {
  if (!first.length) return -1;
  if (first.length === 1) return first.charCodeAt(0);
  assert.equal(first.length, 2);
  return 65536 + first.charCodeAt(0) * 65536 + first.charCodeAt(1);
}

function keyboard(key, [shift, ctrl, meta, alt, ready, inside, inSub, hasCurrent, hasSub, hasOwner],
                  index, labels) {
  const trace = [];
  const items = labels.map((_, i) => ({ focus: () => trace.push([3, i]) }));
  const current = hasCurrent ? items[index] ?? {} : undefined;
  const owner = hasOwner ? { focus: () => trace.push([6, -1]) } : null;
  const itemOf = new Map(items.map((el, i) => [el, { label: labels[i] }]));
  if (current) {
    itemOf.set(current, {
      label: labels[index] ?? '', submenu: hasSub ? [[{}]] : [],
    });
  }
  const active = { closest: () => inside };
  const menu = { items, root: { activeElement: inSub ? current : null } };
  let prevented = 0;
  let stopped = 0;
  // Record the call at the activation boundary, which has its own cases.
  evaluate({
    state: ready ? { subOwner: owner, refocus: true } : null, main: menu,
    sub: inSub ? menu : null, activeDoc: { activeElement: active },
    focusedItem: () => current, isOpen: Boolean, itemOf,
    openSub: el => { assert.equal(el, current); trace.push([5, -1]); },
    closeSub: () => {}, onActivate: el => { assert.equal(el, current); trace.push([7, -1]); },
    onClose: refocus => { trace.push([refocus ? 1 : 2, -1]); return null; },
  }).onMenuKey({
    key, shiftKey: shift, ctrlKey: ctrl, metaKey: meta, altKey: alt,
    preventDefault: () => prevented++, stopPropagation: () => stopped++,
  });
  assert.equal(prevented, stopped);
  assert(prevented <= 1);
  return { trace, handled: Boolean(prevented) };
}

function expected(line) {
  const [op, ...words] = line.split(' ');
  const v = words.map(Number);
  if (op === 'G' || op === 'Y') {
    const [flat, ...sizes] = v;
    const groups = sizes.map((length, i) => Object.assign(Array(Math.max(0, length)), { i }));
    const input = [op, ...sizes].join(' ');
    if (op === 'G') {
      const item = groups.length ? { submenu: flat ? Array(sizes[0]).fill({}) : groups } : undefined;
      return [input, JSON.stringify(evaluate({}).subGroups(item).map(group => group.i ?? 0))];
    }
    const target = { ownerDocument: {} };
    const opened = evaluate({
      resolve: () => ({ el: target, reg: { build: () => groups } }),
      performance: { now: () => 0 }, selectionText: () => '', show: () => true,
    }).openFromEvent(target, { x: 0, y: 0 }, 'mouse', null);
    return [input, Number(opened)];
  }
  if (op === 'A') {
    const [ready, disabled, hasSub, inMain] = v.map(Boolean);
    const el = { focus: () => { action = 1; } };
    let action = 0;
    const item = { disabled, submenu: hasSub ? [[{}]] : [], run: () => { assert(closed); action = 3; } };
    let closed = false;
    evaluate({ state: ready ? {} : null, main: { items: inMain ? [el] : [] },
      itemOf: new Map([[el, item]]), openSub: () => { action = 2; },
      onClose: () => { closed = true; return null; } }).activate(el);
    // Also exercise the no-item half of the ready guard.
    if (!ready) evaluate({ state: {}, itemOf: new Map() }).activate(el);
    return [line, action];
  }
  if (op === 'R') {
    const [same, elapsed] = v;
    const anchor = { ownerDocument: {}, getBoundingClientRect: () => ({}) };
    const env = { performance: { now: () => elapsed }, closedByAnchor: { at: 0, el: same ? anchor : {} },
      isElement: () => true, isHTMLElement: () => true, selectionText: () => '',
      outsideActive: () => null, show: () => true, resolve: () => ({ el: anchor, reg: { build: () => [[{}]] } }) };
    anchor.setAttribute = () => {};
    const direct = evaluate(env).openContextMenu([[{}]], anchor);
    const button = evaluate(env).openContextMenuFor(anchor, anchor);
    assert.equal(direct, button);
    return [line, Number(!direct)];
  }
  if (op === 'S' || op === 'F') {
    const [hasButton, extra, text, touches, hasMenu, fallback] = v.map(Boolean);
    const [, anchored, html, keyboardSource, terminal] = v.map(Boolean);
    const origin = {};
    const el = {};
    const button = hasButton ? { setAttribute: () => {} } : undefined;
    let extraCalled = false;
    let flags;
    const reg = {
      build: () => op === 'F' || hasMenu ? [[{}]] : [[]],
      anchored: op === 'F' && anchored, terminal: op === 'F' && terminal,
      selectionFallback: fallback,
    };
    evaluate({
      resolve: () => ({ reg, el }), performance: { now: () => 0 },
      selectionText: () => text ? 'text' : '', selectionTouches: () => touches,
      selectionExtra: op === 'S' && extra ? () => { extraCalled = true; return [[{}]]; } : undefined,
      isHTMLElement: () => html,
      show: (_doc, _groups, _ctx, _at, chosen, refocus, _started, anchored) => {
        assert(chosen === el || chosen === origin);
        flags = [anchored, chosen === el, refocus].map(Number).join(' ');
        return true;
      },
    }).openFromEvent({ ownerDocument: {} }, { x: 0, y: 0 }, keyboardSource ? 'keyboard' : 'mouse', origin, button);
    return [line, op === 'S' ? Number(extraCalled) : flags];
  }
  if (op === 'O') {
    const [keep, hook, hookOpen, stateChanged, after, ownHookOpen, hasMain] = v.map(Boolean);
    let stage = 1;
    let openCalls = 0;
    const env = {
      nextMain: hasMain ? {} : null, onEnsureLevels: () => { stage = 4; },
      onClose: refocus => { assert.equal(refocus, false); stage = 3; return after ? {} : null; },
      popoverHook: hook ? {
        close: () => { stage = 2; },
        open: () => ++openCalls === 1 ? hookOpen : ownHookOpen,
      } : undefined,
    };
    // Keep the source's state identity comparison verbatim. The fake hook calls back
    // into a closure in the extracted functions' scope to simulate opening another menu.
    const observe = evaluate(env);
    if (hook && stateChanged) {
      const closeHook = env.popoverHook.close;
      env.popoverHook.close = () => { closeHook(); observe.replaceState({}); };
    }
    const success = observe.showGuards({}, keep ? [[], [{}]] : [[]], {}, {}, null, false, 0);
    return [line, success ? 0 : stage];
  }
  if (op === 'K') {
    const [code, index, count, ...facts] = v;
    const { trace, handled } = keyboard(keys[code], facts.map(Boolean), index, Array(count).fill(''));
    assert(trace.length <= 1);
    const last = trace[0];
    if (last) {
      assert.equal(handled, last[0] !== 2);
      return [line, last.join(' ')];
    }
    if (!handled) return [line, '0 -1'];
    return [line, code === 12 ? `8 ${index}` : '4 -1'];
  }
  if (op === 'T') {
    const index = v[0];
    const [key, ...labels] = words.slice(1).map(unhex);
    assert.equal(key.length, 1);
    const facts = [false, false, false, false, true, true, false, index >= 0, false, false];
    const { trace, handled } = keyboard(key, facts, index, labels);
    assert(handled);
    assert(trace.length <= 1 && trace.every(([action]) => action === 3));
    return [[op, index, pack(key.toLowerCase()), ...labels.map(label => pack(label.charAt(0).toLowerCase()))].join(' '),
      trace[0]?.[1] ?? -1];
  }
  assert.equal(op, 'C');
  const [inside, prevented, web, shift, skip, sinceMenu, terminal, hasState, sinceOpen,
    kind, sinceTouch, longPress, pending, opens] = v;
  const target = { closest: () => inside };
  let action = 0;
  let preventedCalls = 0;
  evaluate({
    elementOf: t => t, isWebClient: () => web, skipTarget: () => skip,
    terminalRegistered: () => terminal, performance: { now: () => 0 },
    lastMenuKeyAt: -sinceMenu, lastKeyOpenAt: -sinceOpen, lastTouchAt: -sinceTouch,
    state: hasState ? {} : null, resolve: () => ({ el: {}, reg: { longPress, build: () => opens ? [[{}]] : [] } }),
    press: pending ? { opened: false, timer: 1 } : { opened: true, timer: 1 },
    fireLongPress: () => { assert.equal(preventedCalls, 1); action = 3; },
    // The mouse path reaches this host call immediately before trying openFromEvent.
    outsideActive: () => { action = 2; return null; },
    selectionText: () => '', show: () => Boolean(opens),

  }).onContextMenuEvent({
    target, defaultPrevented: prevented, shiftKey: shift,
    pointerType: [undefined, 'touch', 'mouse'][kind],
    preventDefault: () => preventedCalls++,
  });
  assert(preventedCalls <= 1);
  if (action === 2) assert.equal(preventedCalls, opens);
  return [`C ${v.slice(0, -1).join(' ')}`, action || preventedCalls];
}

// No target is handled by the host before calling the port.
evaluate({ elementOf: () => null }).onContextMenuEvent({
  preventDefault: () => assert.fail('no target must leave the default action alone'),
});

const cases = readFileSync(process.argv[3], 'utf8').trimEnd().split('\n');
process.stdout.write(cases.map(line => expected(line).join('|')).join('\n') + '\n');
