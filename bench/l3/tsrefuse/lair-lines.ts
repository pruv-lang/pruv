// @source src/remote/refusal.ts 17-50
const MISSING = new Set(['ENOENT', 'ENOTDIR']);
/** 운영체제(EACCES 등)와 Node(ERR_FS_EISDIR 등) 오류 코드 모양. 이런 오류의 문구는 영어이고 호스트 경로가 들어 있다. */
const SYSTEM_CODE = /^(E[A-Z0-9]{2,20}|ERR_[A-Z0-9_]{2,60})$/;

/** i18n: 사람 글의 전송 키 + 인자(다국어-6 E5). message 문장은 그대로 둔다. */
export interface DeviceRefusal { code: string; message: string; detail?: unknown; i18n?: WireText }

/**
 * 거절을 기기에 넘길 모양으로 바꾼다. 약속 코드는 그대로 둔다. 대상이 없다는 운영체제 코드는 not-found, 그 밖의 운영체제·Node 코드는
 * rejected로 바꾸고 원래 문구와 detail을 싣지 않는다. 약속에 없는 다른 코드와 코드가 없는 오류는 호스트 문구 그대로 rejected다.
 */
export function deviceRefusal(code: unknown, message: string, detail?: unknown, i18n?: unknown): DeviceRefusal {
  const text = isWireText(i18n) ? { i18n } : {};
  if (typeof code === 'string' && REFUSAL_CODES.has(code)) return { code, message, ...(detail === undefined ? {} : { detail }), ...text };
  // 운영체제 코드로 바꿔 문장을 감출 때는 원래 i18n 을 버리고 바꾼 문장과 짝인 키를 싣는다.
  if (typeof code === 'string' && MISSING.has(code)) return { code: 'not-found', message: '대상을 찾지 못했어.', i18n: wire('wireDoor.refuse.targetNotFound') };
  if (typeof code === 'string' && SYSTEM_CODE.test(code)) return { code: 'rejected', message: `연결한 컴퓨터에서 처리하지 못했어(${code}).`, i18n: wire('wireDoor.refuse.hostFailedCode', { code }) };
  return { code: 'rejected', message, ...text };
}

/** 폰 약속 4.4의 코드(호출마다 배열을 훑지 않게 집합으로 둔다) */
const PHONE_CODES: ReadonlySet<string> = new Set(REASON_CODES);

/** 판 2 에서 더해진 공통 규칙 판 대조 코드. 판 1 연결은 모르는 코드라 전송 때 rejected 로 낮춘다(접수 기록에는 원래 코드를 둔다). */
const RULES_CODES: ReadonlySet<string> = new Set(['rules-conflict', 'rules-revision-required']);

/** 연결 판(숫자)이 판 1 이면 판 2 코드를 rejected 로 낮춘다(문장·키 유지). 판 2 는 그대로다. */
export function lowerRulesCode(refusal: DeviceRefusal, contract = 1): DeviceRefusal {
  return contract < 2 && RULES_CODES.has(refusal.code) ? { ...refusal, code: 'rejected' } : refusal;
}

/** 폰 문 출구: 화면 판정 코드는 폰 약속 밖이라 rejected 로 낮춘다(문장·키 유지). 원격 문이 더한 다른 코드는 폰에도 가도록 설계된 거절이라 그대로 둔다(4c C7). contract 는 연결 판(기본 1). */
export function phoneRefusal(refusal: DeviceRefusal, contract = 1): DeviceRefusal {
  return lowerRulesCode(SCREEN_CODES.has(refusal.code) && !PHONE_CODES.has(refusal.code) ? { ...refusal, code: 'rejected' } : refusal, contract);
// @source src/remote/tailscale-cli.ts 34-61
export type TailscaleOwner = { login: string } | { unknown: string; unknownI18n?: WireText };

interface StatusShape {
  BackendState?: unknown;
  Self?: { UserID?: unknown; Tags?: unknown };
  User?: Record<string, { LoginName?: unknown }>;
}

/**
 * 이 컴퓨터(호스트) 사용자의 테일스케일 로그인(소문자). 요청마다 새로 읽고 기억하지 않는다(설계 3.2, 토론 1차 1번).
 * 동시에 온 요청은 진행 중인 한 번 읽기를 같이 쓴다. 실행 중이 아니거나, 태그 기기거나, 읽지 못하면 모름이다(모름이면 허용하지 않는다).
 */
let reading: Promise<TailscaleOwner> | null = null;
export function readTailscaleOwner(): Promise<TailscaleOwner> {
  reading ??= (async (): Promise<TailscaleOwner> => {
    const file = tailscaleBinary();
    if (!file) return { unknown: '테일스케일을 찾지 못함', unknownI18n: wire('wireDoor.refuse.tailscaleOwnerMissing') };
    let status: StatusShape;
    try { status = await readTailscaleJson(file, ['status', '--json']) as StatusShape; }
    catch { return { unknown: '테일스케일 상태를 읽지 못함', unknownI18n: wire('wireDoor.refuse.tailscaleOwnerStatusUnread') }; }
    if (status.BackendState !== 'Running') return { unknown: '테일스케일이 실행 중이 아님', unknownI18n: wire('wireDoor.refuse.tailscaleOwnerNotRunning') };
    if (Array.isArray(status.Self?.Tags) && status.Self!.Tags.length) return { unknown: '연결한 컴퓨터가 태그 기기임', unknownI18n: wire('wireDoor.refuse.tailscaleOwnerTagged') };
    const id = status.Self?.UserID;
    const login = (typeof id === 'number' || typeof id === 'string') ? status.User?.[String(id)]?.LoginName : undefined;
    if (typeof login !== 'string' || !login.trim()) return { unknown: '연결한 컴퓨터 사용자를 알 수 없음', unknownI18n: wire('wireDoor.refuse.tailscaleOwnerNoUser') };
    return { login: login.trim().toLowerCase() };
  })().finally(() => { reading = null; });
  return reading;
