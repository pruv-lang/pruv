// @source src/desktop/remote-host.ts 125, 127-128, 161-164, 167-170, 399-407, 888-895, 935-945
const MAX_ADDRESSES = 8;

const LOOPBACK_HOSTS = new Set(['127.0.0.1', 'localhost', '[::1]']);
const DOMAIN_PATTERN = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$/;

function validPort(value: unknown, fallback: number): number {
  const port = Number(value);
  return Number.isInteger(port) && port >= 1024 && port <= 65535 ? port : fallback;
}

function appOwnPorts(): number[] {
  const value = Number(app.commandLine.getSwitchValue('remote-debugging-port'));
  return Number.isInteger(value) && value > 0 && value < 65536 ? [value] : [];
}

  private loadAddresses(list: unknown[]): string[] {
    const kept: string[] = [];
    for (const item of list) {
      const origin = typeof item === 'string' ? channelOrigin(item) : null;
      if (origin) kept.push(origin);
      else this.options.log(`통로 주소 규칙에 맞지 않아 불러오지 않았어 · ${String(item).slice(0, 200)}`);
    }
    return kept.slice(0, MAX_ADDRESSES);
  }

  private oidcIssuerProblem(issuer: string): string | null {
    let url: URL;
    try { url = new URL(issuer); } catch { return t('desktopRemote.host.issuerCheck'); }
    if (issuer.length > 500 || url.search || url.hash || url.username || url.password) return t('desktopRemote.host.issuerCheck');
    if (url.protocol === 'https:') return null;
    if (url.protocol === 'http:' && !app.isPackaged && LOOPBACK_HOSTS.has(url.hostname)) return null;
    return t('desktopRemote.host.issuerHttps');
  }

    const issuer = typeof action.issuer === 'string' ? action.issuer.trim() : '';
    const problem = this.oidcIssuerProblem(issuer);
    if (problem) throw new Error(problem);
    const clientId = typeof action.clientId === 'string' ? action.clientId.trim() : '';
    if (clientId.length < 1 || clientId.length > 200) throw new Error(t('desktopRemote.host.clientIdLength'));
    const label = typeof action.label === 'string' ? action.label.trim() : '';
    if (label.length < 1 || label.length > 40) throw new Error(t('desktopRemote.host.labelLength'));
    const rawDomains = Array.isArray(action.domains) ? action.domains : [];
    const domains = [...new Set(rawDomains.map(item => String(item).trim().toLowerCase()).filter(Boolean))];
    if (domains.length > 20) throw new Error(t('desktopRemote.host.domainsMax'));
    if (domains.some(item => item.length > 253 || !DOMAIN_PATTERN.test(item))) throw new Error(t('desktopRemote.host.domainFormat'));
