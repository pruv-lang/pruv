export function engineInstallBusy(info: EngineInfo | undefined): boolean {
  const install = info?.install;
  return Boolean(install) && !(install!.action === 'update' && install!.phase === 'waiting');
}
