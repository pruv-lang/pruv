import assert from 'node:assert/strict';
import { closeSync, openSync, readFileSync, writeSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const excerpts = [
  [27, `const IME_KEYS = new Set(['CapsLock', 'HangulMode', 'Hangul', 'HanjaMode', 'Hanja', 'Lang1', 'Lang2', 'KanaMode', 'Convert', 'NonConvert', 'Process', 'Dead', 'Unidentified']);
const MODIFIER_CODES = new Set(['ShiftLeft', 'ShiftRight', 'ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'MetaLeft', 'MetaRight', 'OSLeft', 'OSRight']);`],
  [376, `function inputReady(): boolean { return Boolean(state && !state.inputProblem && phase === 'open' && video.width); }`],
  [379, `function pointerReady(): boolean { return inputReady() && !pointerHold; }`],
  [401, `function hostCode(code: string): string {
  const hostMac = state?.hostOs === 'darwin';
  if (GUEST_MAC === hostMac) return code;
  const swap: Record<string, string> = { MetaLeft: 'ControlLeft', MetaRight: 'ControlRight', OSLeft: 'ControlLeft', OSRight: 'ControlRight', ControlLeft: 'MetaLeft', ControlRight: 'MetaRight' };
  return swap[code] ?? code;
}`],
  [408, `function keyDown(code: string): void { sentKeys.add(code); sendInput({ kind: 'key', code: hostCode(code), down: true }); }
function keyUp(code: string): void { if (!sentKeys.delete(code)) return; sendInput({ kind: 'key', code: hostCode(code), down: false }); }`],
  [412, `function releaseLocal(): void {
  if (down?.sent) sendInput({ kind: 'button', x: down.x, y: down.y, button: down.button, down: false });
  down = null;
  sentKeys.clear();
  if (phase === 'open') sendInput({ kind: 'release-all' });
}`],
  [425, `function onPasted(value: Record<string, unknown>): void {
  if (value.ok !== true) { toast(t('workPanels.screen.pasteFailed', { reason: String(value.message ?? t('workPanels.screen.pasteNotConnected')) }), 5000); return; }
  if (value.empty) { toast(t('workPanels.screen.clipboardEmpty'), 3000); return; }
  // 호스트 붙여넣기 단축키. 수정 키를 이미 누르고 있으면(키보드 잡기) V만 보낸다.
  const modifier = state?.hostOs === 'darwin' ? 'MetaLeft' : 'ControlLeft';
  const held = [...sentKeys].some(code => hostCode(code) === modifier);
  if (!held) sendInput({ kind: 'key', code: modifier, down: true });
  sendInput({ kind: 'key', code: 'KeyV', down: true });
  sendInput({ kind: 'key', code: 'KeyV', down: false });
  if (!held) sendInput({ kind: 'key', code: modifier, down: false });
}`],
  [437, `function onKey(event: KeyboardEvent): void {
  if (!root) return;
  const isDown = event.type === 'keydown';
  // 보낸 키의 뗌은 초점이 칸 밖이어도 먼저 보낸다. 안 그러면 호스트 키가 눌린 채 남는다.
  let sent = false;
  if (!isDown && sentKeys.has(event.code)) { keyUp(event.code); sent = true; }
  // 칸 밖 사건은 막지 않는다. 같은 창 모달의 키를 가로채면 안 된다.
  if (!(event.target instanceof Node) || !root.contains(event.target)) return;
  // 잡기를 끄면 팔레트 키는 앱 몫이다. 원격 화면 위에서 키로 받는 앱 명령은 팔레트뿐이고(keybindings.ts 155줄),
  // 다른 조합은 뒤쪽 처리기에 닿지 않게 막는다. Esc 는 원격 화면 몫이라 내보내지 않는다(뒤쪽 받아쓰기 취소 방지).
  if (isDown && !grab && isPaletteKey(event) && event.key !== 'Escape') return;
  // 이 칸의 키는 뒤의 앱 전역 단축키로 가지 않는다. 도구 막대의 고르기 칸은 제 키로 움직인다.
  event.stopImmediatePropagation();
  if (!isDown) {
    if (sent) event.preventDefault();
    return;
  }
  if (event.target !== ime || !inputReady()) return;
  // 한글 조합 중인 키는 입력기가 받는다. 조합이 끝난 글자는 compositionend로 보낸다.
  if (event.isComposing || composing || event.keyCode === 229 || IME_KEYS.has(event.key)) return;
  // 윈도우·리눅스 손님의 Alt 조합(메뉴 단축키)은 글자가 아니라 키로 보낸다. 맥 Option은 글자를 만든다.
  // AltGr로 만든 글자(독일어 자판 @ 등)는 윈도우에서 ctrlKey·altKey가 함께 켜져 오므로 단축키가 아니라 글자로 보낸다.
  const shortcut = !event.getModifierState('AltGraph') && (event.metaKey || event.ctrlKey || (event.altKey && !GUEST_MAC));
  // 붙여넣기 단축키: 이 컴퓨터 클립보드를 호스트에 넣고 호스트에서 붙여 넣는다.
  if (event.code === 'KeyV' && (GUEST_MAC ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey) && !event.altKey) {
    event.preventDefault();
    if (!event.repeat) paste();
    return;
  }
  if (MODIFIER_CODES.has(event.code)) {
    // 잡기를 끄면 ⌘·Ctrl은 이 앱 단축키 몫이라 보내지 않는다. Shift·Alt는 보낸다.
    const reserved = /Meta|OS|Control/.test(event.code);
    if (reserved && !grab) return;
    // 윈도우·리눅스 손님은 Windows 키를 손님 운영체제가 먼저 가져가므로 단독 누름을 보내지 않는다(조합은 아래에서 한 번에 보낸다).
    if (!GUEST_MAC && /Meta|OS/.test(event.code)) return;
    event.preventDefault();
    if (!event.repeat && !sentKeys.has(event.code)) keyDown(event.code);
    return;
  }
  if ((event.metaKey || event.ctrlKey) && !grab) return;
  // 글자: 수정 키 없이(Shift·맥 Option은 글자에 이미 담겼다) 한 글자를 내는 키는 유니코드로 보낸다.
  // 스페이스는 글자로 넣으면 호스트에서 단추 누르기·스크롤·재생 같은 동작이 안 돼 키로 보낸다(code 가 빈 스페이스·Option+스페이스는 글자로 간다).
  if (!shortcut && [...event.key].length === 1 && !(event.key === ' ' && event.code === 'Space')) {
    event.preventDefault();
    sendInput({ kind: 'text', text: event.key });
    return;
  }
  event.preventDefault();
  // Windows 키 조합은 반복하지 않는다. 조합마다 Meta 를 누르고 떼므로 쌓이고, 먼저 누른 키의 반복이 Meta 없이 나가면 안 된다.
  const winCombo = !GUEST_MAC && event.metaKey;
  if (winCombo && event.repeat) return;
  if (event.repeat && sentKeys.has(event.code)) { sendInput({ kind: 'key', code: hostCode(event.code), down: true }); return; }
  // 맥은 Command 를 쥔 동안 다른 키의 keyup 을 주지 않아 호스트에 눌린 채 남는다(noVNC·Guacamole 도 같은 방식). 바로 뗀다.
  // 윈도우·리눅스 손님은 손님 운영체제가 Windows 키의 뗌 사건을 언제 줄지 믿을 수 없어, 쥔 상태를 호스트에 남기지 않도록 조합을 한 번에 끝낸다.
  if (winCombo) keyDown('MetaLeft');
  keyDown(event.code);
  if (event.metaKey) keyUp(event.code);
  if (winCombo) keyUp('MetaLeft');
}`],
];

const [lair, work, step, arg, lane] = process.argv.slice(2);
const swapKeys = ['MetaLeft', 'MetaRight', 'OSLeft', 'OSRight', 'ControlLeft', 'ControlRight'];
const swapValues = ['ControlLeft', 'ControlRight', 'ControlLeft', 'ControlRight', 'MetaLeft', 'MetaRight'];
const imeKeys = ['CapsLock', 'HangulMode', 'Hangul', 'HanjaMode', 'Hanja', 'Lang1', 'Lang2',
  'KanaMode', 'Convert', 'NonConvert', 'Process', 'Dead', 'Unidentified'];
const modifiers = [...swapKeys, 'ShiftLeft', 'ShiftRight', 'AltLeft', 'AltRight'];
const prototypeKeys = Object.getOwnPropertyNames(Object.prototype);
const flag = (bits, i) => Boolean(bits & (1 << i));
const hostCode = (code, guest, host) => guest === host ? code : (swapValues[swapKeys.indexOf(code)] ?? code);
const modifier = host => host ? 'MetaLeft' : 'ControlLeft';
const buttonUp = {kind: 'button', x: 7, y: 11, button: 1, down: false};

function makeOracle() {
  const path = lair.endsWith('.ts') ? lair : join(lair, 'src/renderer/remote-screen.ts');
  const lines = readFileSync(path, 'utf8').split(/\r?\n/);
  for (const [start, excerpt] of excerpts) {
    excerpt.split('\n').forEach((line, i) => assert.equal(lines[start + i - 1], line, 'Lair line ' + (start + i)));
  }
  const code = stripTypeScriptTypes(excerpts.map(([, body]) => body).join('\n'));
  return new Function('buttonUp', code + '\n' + oracleGlobals)(buttonUp);
}

const oracleGlobals = String.raw
`
  class Node {}
  const ime = new Node(), toolbar = new Node(), outside = new Node();
  const screen = { contains: node => node === ime || node === toolbar };
  let root, state, phase, video, pointerHold, GUEST_MAC, sentKeys, down, grab, composing, effects;
  let pasteId = 0;
  const sendInput = payload => effects.push(['input', payload]);
  const send = payload => effects.push(['send', payload]);
  const paste = () => effects.push('paste');
  const toast = (message, duration) => effects.push(['toast', message, duration]);
  const t = (id, options) => options ? [id, options.reason] : id;
  const commonText = value => value;
  const isPaletteKey = event => event.palette;
  const flag = (bits, i) => Boolean(bits & (1 << i));
  return (kind, code, key, flags, number) => {
    const bit = i => flag(flags, i);
    effects = [];
    root = bit(0) ? screen : null;
    state = {hostOs: bit(1) ? 'darwin' : 'linux'};
    phase = 'open';
    video = {width: 1};
    GUEST_MAC = bit(0);
    pointerHold = bit(3);
    sentKeys = new Set();
    const add = sentKeys.add.bind(sentKeys), del = sentKeys.delete.bind(sentKeys);
    const clear = sentKeys.clear.bind(sentKeys);
    sentKeys.add = code => { effects.push(['add', code]); return add(code); };
    sentKeys.delete = code => {
      const deleted = del(code);
      if (deleted) effects.push(['delete', code]);
      return deleted;
    };
    sentKeys.clear = () => {
      if (down === null) effects.push('down=null');
      effects.push('clear');
      clear();
    };

    if (kind === 'H') return hostCode(code);
    if (kind === 'M' || kind === 'V') {
      if (kind === 'V') {
        GUEST_MAC = bit(3);
        state.hostOs = bit(4) ? 'darwin' : 'linux';
      }
      if (kind === 'M' || bit(2)) add(code);
      onPasted({ok: kind === 'M' || bit(0), empty: kind === 'V' && bit(1)});
      return kind === 'M' ? Number(effects.length === 2) : effects;
    }
    if (kind === 'I' || kind === 'P') {
      state = bit(0) ? {inputProblem: bit(1)} : null;
      phase = bit(2) ? 'open' : 'closed';
      video.width = number;
      return Number(kind === 'I' ? inputReady() : pointerReady());
    }
    if (kind === 'R') {
      down = {...buttonUp, sent: bit(0)};
      phase = bit(1) ? 'open' : 'closed';
      releaseLocal();
      return effects;
    }

    if (bit(2)) add(code);
    grab = bit(4);
    video.width = Number(bit(7));
    composing = bit(9);
    GUEST_MAC = bit(15);
    state.hostOs = bit(16) ? 'darwin' : 'linux';
    const target = bit(3) ? (bit(6) ? ime : toolbar) : (bit(17) ? outside : null);
    onKey({
      type: bit(1) ? 'keydown' : 'keyup', code, key, target, palette: bit(5),
      isComposing: bit(8), keyCode: number, getModifierState: name => name === 'AltGraph' && bit(10),
      metaKey: bit(11), ctrlKey: bit(12), altKey: bit(13), repeat: bit(14),
      stopImmediatePropagation: () => effects.push('stop'),
      preventDefault: () => effects.push('preventDefault'),
    });
    return effects;
  };
`;

function execute(kind, code, key, flags, answer) {
  if (kind === 'I' || kind === 'P' || kind === 'M') return answer;
  if (kind === 'H') {
    const expectedIndex = flag(flags, 0) === flag(flags, 1) ? -1 : swapKeys.indexOf(code);
    return answer === expectedIndex ? (swapValues[answer] ?? code) : ['invalid host index', answer];
  }
  if (!Number.isSafeInteger(answer) || answer < 0) return ['invalid action list', answer];
  const effects = [];
  const bit = i => flag(flags, i);
  const sent = new Set(bit(2) ? [code] : []);
  const input = payload => effects.push(['input', payload]);
  const rawKey = (code, down) => input({kind: 'key', code, down});
  const sendKey = (code, down) => rawKey(hostCode(code, bit(15), bit(16)), down);
  const down = code => { sent.add(code); effects.push(['add', code]); sendKey(code, true); };
  const up = code => { if (sent.delete(code)) { effects.push(['delete', code]); sendKey(code, false); } };
  const heldModifier = modifier(bit(4));
  const actions = kind === 'R' ? [
    null, () => input(buttonUp), () => effects.push('down=null'),
    () => { sent.clear(); effects.push('clear'); },
    () => input({kind: 'release-all'}),
  ] : kind === 'V' ? [
    null, () => rawKey(heldModifier, true), () => rawKey('KeyV', true), () => rawKey('KeyV', false),
    () => rawKey(heldModifier, false),
    () => effects.push(['toast', ['workPanels.screen.pasteFailed', 'workPanels.screen.pasteNotConnected'], 5000]),
    () => effects.push(['toast', 'workPanels.screen.clipboardEmpty', 3000]),
  ] : [
    null, () => effects.push('stop'), () => effects.push('preventDefault'), () => up(code),
    () => effects.push('paste'), () => down(code), () => input({kind: 'text', text: key}),
    () => sendKey(code, true), () => down('MetaLeft'), () => up('MetaLeft'),
  ];
  if (answer !== 0) {
    for (const digit of answer.toString(16)) {
      const action = actions[Number.parseInt(digit, 16)];
      if (!action) return ['invalid action digit', digit];
      action();
    }
  }
  return effects;
}

function* cases(seed, count) {
  for (let f = 0; f < 16; f++) {
    for (const width of [0, 1, -1, 1920]) {
      yield ['I', '', '', f, width];
      yield ['P', '', '', f, width];
    }
  }
  const codes = [...modifiers, ...prototypeKeys, '', 'KeyA', 'KeyV', 'Space',
    'MetaLeftx', 'metaleft', 'ControlLeft\n', 'OS', 'é', '😀'];
  for (const code of codes) {
    for (let f = 0; f < 4; f++) {
      yield ['H', code, '', f, 0];
      yield ['M', code, '', f, 0];
    }
  }
  for (let f = 0; f < 4; f++) yield ['R', '', '', f, 0];
  for (let f = 0; f < 32; f++) {
    const candidates = codes.filter(code => !prototypeKeys.includes(code));
    for (const code of candidates) {
      // The harness consumes the held flag, while Lair derives it from sent keys.
      const held = flag(f, 2) && hostCode(code, flag(f, 3), flag(f, 4)) === modifier(flag(f, 4));
      yield ['V', code, '', f, 0, (f & ~4) | (Number(held) << 2)];
    }
  }

  const pairs = [
    ['KeyA', 'a'], ['KeyV', 'v'], ['Space', ' '], ['', ' '], ['Escape', 'Escape'],
    ['KeyA', 'Escape'], ['MetaLeft', 'Meta'], ['ControlLeft', 'Control'], ['ShiftLeft', 'Shift'],
    ['KeyA', 'Dead'], ['KeyA', '😀'], ['KeyA', '한'],
  ];
  for (const [code, key] of pairs) {
    for (let f = 0; f < 65536; f++) yield ['K', code, key, f | ((f & 1) << 16), 0];
  }
  const base = 1 | 2 | 8 | 16 | 64 | 128;
  const keys = [...imeKeys, ...imeKeys.map(key => key + 'x'), ...pairs.map(([, key]) => key),
    '', 'e\u0301', '😀😀', '𐐀', 'é', 'a\n', '\u0000', '🧑‍💻'];
  for (const key of keys) {
    for (const code of ['KeyA', 'Space', 'KeyV', ...modifiers]) {
      for (const f of [0, 1024 | 4096 | 8192, 2048, 4096, 8192, 32768, 16384 | 4]) {
        yield ['K', code, key, base | f, 0];
      }
    }
  }
  let state = seed >>> 0;
  const next = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0);
  const pick = array => array[(next() >>> 8) % array.length];
  const eventCodes = codes.filter(code => !prototypeKeys.includes(code));
  for (let i = 0; i < count; i++) {
    const f = next() >>> 14;
    yield ['K', pick(eventCodes), pick(keys), f, pick([0, 0, 228, 229, 230, -1])];
    yield ['K', pick(eventCodes), pick(keys), f | base, pick([0, 0, 228, 229, 230, -1])];
  }
}

const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const unhex = value => value === '-' ? '' : Buffer.from(value, 'hex').toString('utf8');

if (step === 'prepare') {
  const oracle = makeOracle();
  const inputs = openSync(join(work, 'cases.txt'), 'w');
  const expected = openSync(join(work, 'expected.txt'), 'w');
  let total = 0, known = 0, inputBatch = '', expectedBatch = '';
  const flush = () => {
    writeSync(inputs, inputBatch);
    writeSync(expected, expectedBatch);
    inputBatch = expectedBatch = '';
  };
  try {
    for (const [kind, code, key, flags, number, inputFlags = flags] of cases(Number(arg), Number(lane))) {
      let want = oracle(kind, code, key, flags, number);
      if (kind === 'H' && prototypeKeys.includes(code) && flag(flags, 0) !== flag(flags, 1)) {
        assert.equal(want, code === '__proto__' ? Object.prototype : Object.prototype[code]);
        assert.equal(hostCode(code, flag(flags, 0), flag(flags, 1)), code);
        want = code;
        known++;
      }
      inputBatch += [kind, hex(code), hex(key), inputFlags, number].join(' ') + '\n';
      expectedBatch += JSON.stringify(want) + '\n';
      if (++total % 4096 === 0) flush();
    }
    flush();
  } finally {
    closeSync(inputs);
    closeSync(expected);
  }
  console.log(total + ' cases, ' + known + ' KD-1 differences');
} else if (step === 'check') {
  const lines = path => readFileSync(path, 'utf8').trimEnd().split('\n');
  const inputs = lines(join(work, 'cases.txt'));
  const expected = lines(join(work, 'expected.txt'));
  const actual = lines(arg);
  assert.equal(actual.length, expected.length);
  assert.equal(inputs.length, expected.length);
  assert(['0', '1'].includes(lane));
  let differences = 0;
  for (let i = 0; i < expected.length; i++) {
    const [kind, code, key, f] = inputs[i].split(' ');
    const answers = actual[i].split(' ');
    assert.match(actual[i], /^-?\d+ -?\d+$/);
    const got = JSON.stringify(execute(kind, unhex(code), unhex(key), Number(f), Number(answers[Number(lane)])));
    if (got !== expected[i]) {
      if (differences < 4) console.error(inputs[i] + ': expected ' + expected[i] + ', got ' + got);
      differences++;
    }
  }
  console.log(expected.length + ' cases, ' + differences + ' unexplained differences');
  process.exitCode = Number(differences !== 0);
} else {
  throw new Error('Expected prepare or check');
}
