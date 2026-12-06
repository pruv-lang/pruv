// @source src/shared/browser-wait.ts 37-37
export const BROWSER_GIVE_BACK_IDLE_MS = 120_000;
// @source src/desktop/browser/give-back.ts 2-77

// 사람 차례인 탭에 사람 입력이 한동안 없으면 자동으로 AI 에게 돌려주는 시계(B-652, docs/notes/b652-browser-auto-giveback-2026-11-05.md G1·G2·G4).
// Electron·탭 구조를 모르고 필요한 칸과 함수만 받는다. 시계는 탭 객체를 열쇠로 한 WeakMap 에 탭마다 하나만 둔다.

/** 입력이 계속돼도 이만큼 이상 마감이 늦어졌을 때만 새 마감 시각을 알린다(입력마다 알리지 않음) */
const PUBLISH_STEP_MS = 5_000;

/** 시계를 시작하는 쪽이 읽고 쓰는 탭의 칸 */
interface StartTab {
  closed: boolean;
  info: { giveBackAt?: number };
}

/** 입력·멈춤 쪽이 읽고 쓰는 탭의 칸 */
interface InputTab {
  info: { giveBackAt?: number };
}

interface GiveBackDeps<T extends StartTab> {
  /** 탭 정보(giveBackAt)가 바뀌어 알려야 한다 */
  changed(tab: T): void;
  /** 입력 없이 마감이 지났다: 패널 돌려주기와 같은 길로 돌려준다 */
  giveBack(tab: T, auto: BrowserGiveBackAuto): void;
}

interface Clock {
  timer: ReturnType<typeof setTimeout>;
  /** 마지막 사람 입력(또는 시작) 시각 */
  last: number;
  /** 누름·휠·키·글자로 손댄 적이 있는가(마우스 이동만으로는 아니다) */
  touched: boolean;
  /** 타이머가 울릴 때 하는 일(시작 때 받은 탭·deps 를 닫아 둔 것) */
  fire(): void;
  /** 입력으로 마감이 늦어져 탭 정보가 바뀐 것을 알린다(시작 때 받은 deps.changed) */
  changed(): void;
}

const clocks = new WeakMap<object, Clock>();

/** 사람 차례가 시작됐다: 있던 시계는 지우고 새로 만든다. touched 는 이미 손댄 채 시작하는가(넘겨받기는 참, 넘기기는 거짓). */
export function startGiveBack<T extends StartTab>(tab: T, touched: boolean, deps: GiveBackDeps<T>): void {
  stopGiveBack(tab);
  const last = Date.now();
  tab.info.giveBackAt = last + BROWSER_GIVE_BACK_IDLE_MS;
  const clock: Clock = { timer: setTimeout(() => clock.fire(), BROWSER_GIVE_BACK_IDLE_MS), last, touched, fire: () => undefined, changed: () => deps.changed(tab) };
  clock.fire = (): void => {
    // 이미 지워졌거나 다른 시계로 바뀌었으면 아무것도 하지 않는다.
    if (clocks.get(tab) !== clock) return;
    if (tab.closed) { stopGiveBack(tab); return; }
    const due = clock.last + BROWSER_GIVE_BACK_IDLE_MS;
    const left = due - Date.now();
    if (left > 0) {
      // 그사이 입력이 있었다: 남은 만큼 한 번 더 건다.
      clock.timer = setTimeout(() => clock.fire(), left);
      if (tab.info.giveBackAt !== due) { tab.info.giveBackAt = due; deps.changed(tab); }
      return;
    }
    const auto: BrowserGiveBackAuto = clock.touched ? 'idle' : 'untouched';
    stopGiveBack(tab);
    deps.giveBack(tab, auto);
  };
  clocks.set(tab, clock);
}

/** 사람 입력이 있었다: 마지막 입력 시각만 적는다(타이머는 다시 만들지 않는다). touch 면 손댄 것으로 센다. 사람 차례가 아닌 탭은 바로 끝난다. */
export function noteGiveBackInput(tab: InputTab, touch: boolean): void {
  const clock = clocks.get(tab);
  if (!clock) return;
  clock.last = Date.now();
  if (touch) clock.touched = true;
  const due = clock.last + BROWSER_GIVE_BACK_IDLE_MS;
  if (tab.info.giveBackAt !== undefined && due - tab.info.giveBackAt >= PUBLISH_STEP_MS) {
    tab.info.giveBackAt = due;
    clock.changed();
  }
}
// @source src/desktop/browser/give-back.ts 78-84

/** 사람 차례가 끝났다: 시계와 남은 시간 표시를 지운다. 없으면 아무것도 하지 않는다(여러 번 불려도 된다). */
export function stopGiveBack(tab: InputTab): void {
  const clock = clocks.get(tab);
  if (clock) { clearTimeout(clock.timer); clocks.delete(tab); }
  delete tab.info.giveBackAt;
}
