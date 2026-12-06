/** 앱 화면 배율 단계(크롬과 같다). 주 프로세스의 화면 배율이 쓴다. */
export const UI_ZOOM_STEPS: readonly number[] = [0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3];

/** 화면 통로의 배율 조회·지정·바뀜 알림(배율은 1 = 100%). window.lair.uiZoom 으로 쓴다. */
export type UiZoomBridge = {
  get(): Promise<number>;
  set(factor: number): void;
  onChange(listener: (factor: number) => void): () => void;
};
