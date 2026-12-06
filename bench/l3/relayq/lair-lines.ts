// @source src/renderer/browser-relay-queue.ts 1-81
// B-798: 왕복마다 글자 하나씩 보내 밀리던 원격 글 입력을, 아직 차례를 기다리는 text 끼리 이어 붙여 한 번에 보낸다.
// 키·마우스·휠은 새 항목으로 세워 앞뒤 순서를 지킨다.
import type { RemoteBrowserInput } from '../shared/contracts.js';
import { REMOTE_TEXT_TOTAL_MAX } from '../shared/input-limits.js';
import { t } from '../shared/i18n/browser.js';
import { messageOf } from './util.js';

interface Pending {
  input: RemoteBrowserInput;
  /** input 이 text 일 때 글의 코드 포인트 수 */
  count: number;
  started: boolean;
}

/** 실패 알림에 보여 줄 글의 최대 코드 포인트 수 */
const FAILED_TEXT_PREVIEW = 80;

/** 줄마다 마지막으로 세운 항목(시작하면 started 로 표시) */
const lastPending = new WeakMap<object, Pending>();

function countOf(input: RemoteBrowserInput): number {
  return input.type === 'text' ? Array.from(input.text).length : 0;
}

export function queueRelayInput(
  line: { queue: Promise<void> },
  input: RemoteBrowserInput,
  run: (input: RemoteBrowserInput) => Promise<void> | undefined,
  done: () => void,
  fail: (reason: unknown, failed: RemoteBrowserInput) => void,
): void {
  const last = lastPending.get(line);
  const added = countOf(input);
  if (last && !last.started && last.input.type === 'text' && input.type === 'text'
    && last.count + added <= REMOTE_TEXT_TOTAL_MAX) {
    last.input = { ...last.input, text: last.input.text + input.text };
    last.count += added;
    return;
  }
  const item: Pending = { input, count: added, started: false };
  lastPending.set(line, item);
  line.queue = line.queue.then(() => { item.started = true; return run(item.input); }).then(done, reason => fail(reason, item.input));
}

/** 입력 하나를 줄에 세운다. 보기 전용이면 보내지 않는다. 실패는 알림으로 보이고 줄은 이어진다. */
export function sendRelayInput(
  view: { tabId: string; stopped: boolean; queue: Promise<void> },
  input: RemoteBrowserInput,
  deps: {
    inputOpen(): boolean;
    picking(): string | null;
    input(tabId: string, input: RemoteBrowserInput): Promise<void>;
    poke(): void;
    toast(message: string, duration: number): void;
  },
): void {
  // 이 탭을 고르는 동안은 그림의 마우스·글쇠를 연결한 컴퓨터로 보내지 않는다. 눌림이 남지 않게 마우스 up 만 보낸다.
  const release = (item: RemoteBrowserInput) => item.type === 'mouse' && item.phase === 'up';
  if (view.stopped || !deps.inputOpen()) return;
  if (deps.picking() === view.tabId && !release(input)) return;
  queueRelayInput(
    view,
    input,
    item => {
      // 줄에 쌓여 있다가 고르기 중에 차례가 온 입력도 버린다
      if (view.stopped) return undefined;
      if (deps.picking() === view.tabId && !release(item)) return undefined;
      return deps.input(view.tabId, item);
    },
    deps.poke,
    (reason, failed) => {
      if (failed.type !== 'text') {
        deps.toast(messageOf(reason), 4000);
        return;
      }
      const points = Array.from(failed.text);
      const shown = points.length > FAILED_TEXT_PREVIEW ? `${points.slice(0, FAILED_TEXT_PREVIEW).join('')}…` : failed.text;
      deps.toast(t('browser.panel.relayTextFailed', { text: shown, reason: messageOf(reason) }), 8000);
    },
  );
}
// @source src/shared/input-limits.ts 5-5
export const REMOTE_TEXT_TOTAL_MAX = 20000;
