// @source src/desktop/app-action-origin.ts 15-17, 31-58
export function windowOrigin(page: Pick<PageContext, 'pageId'> | null): Origin {
  return page ? { kind: 'window', pageId: page.pageId } : WINDOW_ORIGIN;
}

export function createAppActionOrigin(deps: OriginDeps): (root: SentFromRoot, callId: string) => Origin | { refused: string; refusedI18n: WireText } {
  const { doorEpochs } = deps;
  return (root, callId) => {
    if (root.via === 'local') return WINDOW_ORIGIN;
    const remoteHost = deps.remoteHost();
    const state = doorEpochs.state();
    const live = state?.deviceAuth.get(root.deviceId);
    const device = remoteHost?.status.devices.find(item => item.deviceId === root.deviceId);
    const notConnected = { refused: /* i18n-keep: AI 앱 동작 도구 결과로 모델에게만 가는 문장(화면 문구 아님). 지시문 언어별 문장은 후속(docs/notes/app-actions-2026-10-13.md) */ '요청을 보낸 원격 기기가 지금 연결되어 있지 않습니다.', refusedI18n: wire('wireDoor.appAction.originNotConnected') };
    if (remoteHost?.status.state !== 'on' || !state || !device || device.revokedAt) return notConnected;
    if (live?.revokedAt) return notConnected;
    // 브라우저 기기인데 실시간 자격이 아직 없으면 연결 전으로 본다.
    if (!live && device.webCredential) return notConnected;
    // 원격 문이 켜진 뒤 첫 자격 표가 아직 안 왔으면 연결 전으로 본다(표가 오면 빈 열쇠 문맥이 관문에서 어긋난다, B-246).
    if (!live && state.lastAuthRevision === 0) return notConnected;
    if (device.personId) return { refused: /* i18n-keep: AI 앱 동작 도구 결과로 모델에게만 가는 문장(화면 문구 아님). 지시문 언어별 문장은 후속(docs/notes/app-actions-2026-10-13.md) */ '참여자 기기에서 보낸 요청은 앱 동작을 쓸 수 없습니다.', refusedI18n: wire('wireDoor.appAction.originPersonDevice') };
    if (device.permission !== 'full' || (live && live.permission !== 'full')) return { refused: /* i18n-keep: AI 앱 동작 도구 결과로 모델에게만 가는 문장(화면 문구 아님). 지시문 언어별 문장은 후속(docs/notes/app-actions-2026-10-13.md) */ '보기만 할 수 있는 기기라 앱 동작을 쓸 수 없습니다.', refusedI18n: wire('wireDoor.appAction.originViewOnly') };
    // 원격 문은 모든 기기의 실시간 자격을 등록·열쇠·권한·해제 변경 때마다 싣는다(B-246). 표에 없는 경우(첫 표 뒤 아직 반영 전)만 keyHash 를 비워 두고, 그때는 원격 고르기 증거(picked)를 쓰지 못한다.
    const ctx = live
      ? { registryEpoch: live.registryEpoch, deviceId: live.deviceId, keyHash: live.keyHash, permission: live.permission, ...(live.webCredential ? { webTrusted: true } : {}) }
      : { registryEpoch: state.registryEpoch, deviceId: device.deviceId, keyHash: '', permission: device.permission };
    // AI 앱 동작은 이 컴퓨터 권한으로 실행되므로 임시 대화를 숨기지 않는다(폰 화면 자신의 요청은 관문이 따로 계산한다).
    return {
      kind: 'remote', deviceId: device.deviceId, deviceName: device.name, permission: 'full', deviceKind: device.kind, tempVisible: true,
      ctx,
      doorInstanceId: doorEpochs.instanceId(), requestId: callId, accept: () => undefined,
    };
  };
