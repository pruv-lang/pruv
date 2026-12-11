/**
 * 원격 문 관리의 'tailscale-serve' 갈래 본문(B-810 묶음 C, C5). 켜기·끄기·포트 바꿔 열기와 그 뒤 설정 저장 묶음을 한다.
 * 서비스·설정 객체 전체를 받지 않고 필요한 값과 함수만 인자로 받는다.
 * 승인 대기(needs-approval)·실패면 설정을 바꾸지 않는다. 성공하면 설정 저장을 한 번의 save-settings 로 묶는다(원격 문 재시작 한 번).
 * 처리 전체(이전 포트 닫기~설정 저장)는 한 번에 하나만 돈다. 같은 요청(on·servePort 가 같음)은 진행 중인 결과를 같이 받고, 다른 요청은 거절한다.
 */
import { t } from '../../shared/i18n/desktop-remote';
import { channelOrigin, TAILSCALE_CANVAS_SERVE_PORT, type RemoteHostAction, type TailscaleServeState, type WebBinding } from '../../remote/shared';
import { isValidServePort } from '../../remote/route-guide';
import { readOwnedMark, readState, serveOff, serveOn, type ServeReadOptions } from '../../remote/tailscale-serve';

type SaveSettings = Extract<RemoteHostAction, { kind: 'save-settings' }>['settings'];

export interface TailscaleServeRequest {
  on: boolean;
  servePort?: number;
  force?: boolean;
}

/** 호출 시점의 설정 값. 중간에 기다림이 있어 매번 새로 읽을 수 있게 함수로 받는다. */
export interface TailscaleSettingsView {
  addresses: string[];
  tailscaleEnabled: boolean;
  servePort: number | undefined;
  bindings: readonly WebBinding[] | undefined;
}

export interface TailscaleServeInput {
  request: TailscaleServeRequest;
  /** 이 앱 원격 문의 Tailscale 수신 포트(127.0.0.1) */
  receivePort: number;
  /** 소유 표식 파일 경로 */
  markerPath: string;
  maxAddresses: number;
  current(): TailscaleSettingsView;
  /** 한 번의 save-settings 로 저장한다(검증·원자 저장·문 재시작은 호출한 쪽 몫). */
  save(settings: SaveSettings): Promise<void>;
}

function replaceOrigin(list: string[], from: string, to: string): string[] {
  const mapped = list.map(item => item === from ? to : item);
  return mapped.filter((item, index) => mapped.indexOf(item) === index);
}

let running: { on: boolean; servePort: number | undefined; promise: Promise<TailscaleServeState> } | null = null;

/** 처리 전체를 한 번에 하나로 직렬화한다. 진행 중에 온 요청은 on·servePort 가 같으면 같은 결과를 쓰고 다르면 busy 로 거절한다. */
export function runTailscaleServe(input: TailscaleServeInput): Promise<TailscaleServeState> {
  const on = input.request.on === true;
  const servePort = input.request.servePort;
  if (running) {
    if (running.on === on && running.servePort === servePort) return running.promise;
    return Promise.reject(new Error(t('desktopRemote.tsServe.busy')));
  }
  const promise = runOnce(input).finally(() => { running = null; });
  running = { on, servePort, promise };
  return promise;
}

async function runOnce(input: TailscaleServeInput): Promise<TailscaleServeState> {
  const { request, receivePort, markerPath } = input;
  if (request.servePort !== undefined && !isValidServePort(request.servePort)) throw new Error(t('desktopRemote.tsServe.invalidPort'));
  const servePort = request.servePort;
  const base = (): ServeReadOptions => ({ markerPath, settingsServePort: input.current().servePort });

  if (request.on !== true) {
    const off = await serveOff(receivePort, { ...base(), ...(servePort !== undefined ? { viewPort: servePort } : {}), force: request.force === true });
    const origin = off.address ? channelOrigin(off.address) : null;
    if (origin && off.phase === 'ready' && input.current().addresses.includes(origin)) {
      await input.save({ addresses: input.current().addresses.filter(item => item !== origin) });
    }
    return off;
  }
  // 캔버스 전용 포트는 작업 화면 포트로 열지 않는다(한 출처가 두 역할을 오가면 출처별 저장소가 섞인다).
  if (servePort === TAILSCALE_CANVAS_SERVE_PORT) throw new Error(t('desktopRemote.tsServe.canvasPortReserved', { port: TAILSCALE_CANVAS_SERVE_PORT }));

  // 표식의 이전 포트가 새 포트와 다르고 앱이 연 것이면 옮기는 중이다. 이전 항목은 새 포트가 열 수 있다고 확인한 뒤에만 닫는다.
  let moving: { port: number; origin: string | null } | null = null;
  const mark = servePort !== undefined ? await readOwnedMark(markerPath) : null;
  if (servePort !== undefined && mark && mark.servePort !== servePort) {
    const old = await readState(receivePort, { ...base(), viewPort: mark.servePort });
    if (old.phase === 'on' && old.owned === true) {
      moving = { port: mark.servePort, origin: old.address ? channelOrigin(old.address) : null };
    } else if (old.phase !== 'ready' && old.phase !== 'on' && old.phase !== 'conflict') {
      return old;
    }
  }

  // 새 포트 상태를 먼저 읽는다. 옮기는 중인데 ready 가 아니면 아무것도 닫지 않고 그 상태를 돌려준다.
  const peek = await readState(receivePort, { ...base(), ...(servePort !== undefined ? { viewPort: servePort } : {}) });
  if (moving && peek.phase !== 'ready') return peek;
  // 주소 목록이 가득 차 새 주소를 저장할 수 없으면 이전 것도 닫지 않고 명령도 실행하지 않는다(바꿀 이전 주소가 목록에 있으면 개수는 그대로다).
  const peekOrigin = peek.address ? channelOrigin(peek.address) : null;
  const addresses = input.current().addresses;
  const replacing = moving?.origin != null && addresses.includes(moving.origin);
  if (peek.phase === 'ready' && peekOrigin && !addresses.includes(peekOrigin) && !replacing && addresses.length >= input.maxAddresses) {
    return { ...peek, phase: 'error', detail: t('desktopRemote.tsServe.addressesFull') };
  }

  let oldOrigin: string | null = null;
  if (moving) {
    const closed = await serveOff(receivePort, { ...base(), viewPort: moving.port });
    if (closed.phase !== 'ready') {
      return closed.phase === 'error' ? { ...closed, detail: t('desktopRemote.tsServe.closeOldFailed', { port: moving.port }) } : closed;
    }
    oldOrigin = moving.origin;
  }

  let served = await serveOn(receivePort, { ...base(), ...(servePort !== undefined ? { viewPort: servePort } : {}) });
  if (moving && served.phase !== 'on') {
    // 이전 항목은 이미 닫혔다. 새 포트가 안 열렸으니(needs-approval 포함) 이전 포트를 한 번 다시 연다(이전 표식 복원).
    const back = await serveOn(receivePort, { ...base(), viewPort: moving.port });
    if (back.phase !== 'on' && oldOrigin && input.current().addresses.includes(oldOrigin)) {
      // 다시 열기도 실패했다. 실제로 닫힌 상태와 맞추려고 이전 주소를 설정에서 뺀다.
      await input.save({ addresses: input.current().addresses.filter(item => item !== oldOrigin) });
    }
    return served;
  }
  const origin = served.address ? channelOrigin(served.address) : null;
  if (served.phase !== 'on' || !origin) return served;

  const now = input.current();
  const patch: SaveSettings = {};
  let addressesFull = false;
  const hasNew = now.addresses.includes(origin);
  if (oldOrigin && now.addresses.includes(oldOrigin)) {
    patch.addresses = replaceOrigin(now.addresses, oldOrigin, origin);
  } else if (!hasNew) {
    if (now.addresses.length >= input.maxAddresses) addressesFull = true;
    else patch.addresses = [...now.addresses, origin];
  }
  const tailscalePatch: NonNullable<SaveSettings['tailscale']> = {};
  if (!now.tailscaleEnabled) tailscalePatch.enabled = true;
  if (servePort !== undefined && servePort !== (now.servePort ?? 443)) tailscalePatch.servePort = servePort;
  if (Object.keys(tailscalePatch).length) patch.tailscale = tailscalePatch;
  // 명시적 웹 출처가 이전 주소를 가리키면 함께 바꾼다(같은 통로의 같은 주소만).
  if (oldOrigin && now.bindings?.some(item => item.tunnel === 'tailscale' && item.channelOrigin === oldOrigin)) {
    const moved = now.bindings.map(item => item.tunnel === 'tailscale' && item.channelOrigin === oldOrigin
      ? { ...item, channelOrigin: origin, upstreamHost: new URL(origin).host } : item);
    patch.web = { bindings: moved.filter((item, index) => !(item.tunnel === 'tailscale' && moved.findIndex(other => other.tunnel === 'tailscale' && other.channelOrigin === item.channelOrigin) !== index)) };
  }
  if (addressesFull) served = { ...served, detail: t('desktopRemote.tsServe.addressesFullOpen') };
  if (Object.keys(patch).length) await input.save(patch);
  return served;
}
