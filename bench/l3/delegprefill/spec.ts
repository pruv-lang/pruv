const timeoutDefault = (mode: WorkerMode): number => mode === 'write' ? WRITE_TIMEOUT_DEFAULT : mode === 'check' ? CHECK_TIMEOUT_DEFAULT : DELEGATION_TIMEOUT_DEFAULT;
export interface DirectPrefill { task?: string; mode?: WorkerMode; role?: RoleId; target?: DelegateTargetInput; folder?: string; timeoutMinutes?: number; fromRun?: true; continueOf?: string }
export function prefillOf(item: Delegation): DirectPrefill {
  const { requested, direct } = item;
  const task = direct?.task ?? item.task;
  if (!requested && !direct) {
    const mode = item.mode === 'command' ? undefined : item.mode;
    const target: DelegateTargetInput | undefined = item.resolved?.by === 'target' && item.engine
      ? { engine: item.engine, ...(item.model ? { model: item.model } : {}), ...(item.effort ? { effort: item.effort } : {}), ...(item.speed ? { speed: item.speed } : {}), ...(item.account ? { account: item.account.id } : {}) }
      : undefined;
    return { task, ...(mode ? { mode } : {}), ...(target ? { target } : {}),
      ...(item.directory ? { folder: item.directory } : {}), ...(item.timeoutMinutes !== undefined ? { timeoutMinutes: item.timeoutMinutes } : {}), fromRun: true };
  }
  const mode = requested?.mode ?? direct?.mode;
  const role = requested?.role ?? direct?.role;
  const target = requested?.target ?? direct?.target;
  const folder = requested?.folder ?? direct?.folder;
  const timeoutMinutes = requested?.timeoutMinutes ?? direct?.timeoutMinutes;
  return { task, ...(mode ? { mode } : {}), ...(role ? { role } : {}), ...(target ? { target } : {}),
    ...(folder !== undefined ? { folder } : {}), ...(timeoutMinutes !== undefined ? { timeoutMinutes } : {}) };
}

/** 위임을 바꾸는 단추(맡기기·멈추기·다시 맡기기·명령 승인)를 닫을 까닭. 열려 있으면 빈 글. 참여자 화면은 참여자 글, 보기 전용 등은 입력 닫힘 이유를 쓴다. */
export function delegationChangeBlock(): string {
  if (participantMode()) return composerText('composer.direct.participant');
  return inputOpen() ? '' : inputBlockReason();
}

export function directDelegationBlock(sessionId: string | undefined): string {
  const closed = delegationChangeBlock();
  if (closed) return closed;
  const summary = sessionId ? app.snapshot?.sessions.find(item => item.id === sessionId) : undefined;
  if (!summary) return composerText('composer.direct.noChat');
  if (summary.temporary) return composerText('composer.direct.temporary');
  return '';
}

function engineReady(info: EngineInfo | undefined): boolean {
  return Boolean(info?.capabilities?.worker && !['missing', 'unsupported-version'].includes(info.state) && !engineInstallBusy(info));
}
  const effectiveMode = (): WorkerMode => mode || (role ? roleDefaultMode(role) : 'research');
  const accountsOf = (engine: EngineId) => infoOf(engine)?.accounts ?? [];
  const modelsOf = (engine: EngineId, account?: string): EngineModel[] => {
    // 'default' 는 실행부 기본 계정 표지(정책 편집기와 같은 값)라 추가 계정 모델 목록이 없다.
    const own = account !== undefined && account !== 'default' ? accountsOf(engine).find(item => item.id === account) : undefined;
    return (own?.models?.length ? own.models : infoOf(engine)?.models ?? []).filter(model => model.id !== 'default');
  };
  const modeChanged = (): void => {
    if (!timeoutTouched) timeout.value = String(timeoutDefault(effectiveMode()));
    if (target.engine !== undefined && !supports(target.engine)) { delete target.engine; delete target.model; delete target.effort; delete target.account; delete target.speed; }
    renderSettings();
  };
