export function compareVersions(a: string, b: string): number {
  const partsA = a.split('.').map(Number);
  const partsB = b.split('.').map(Number);
  for (let i = 0; i < Math.max(partsA.length, partsB.length); i++) {
    const na = partsA[i] || 0;
    const nb = partsB[i] || 0;
    if (na > nb) return 1;
    if (na < nb) return -1;
  }
  return 0;
}

type Package = { version: string; sha256?: string | null };
const valid = (hash: unknown): hash is string =>
  typeof hash === 'string' && /^[a-f0-9]{64}$/i.test(hash);

export function packageState(local: Package, remote: Package) {
  if (remote.sha256 != null && !valid(remote.sha256)) return 'reject';
  const order = compareVersions(remote.version, local.version);
  if (order < 0) return 'keep-local';
  if (order > 0) return 'update';
  if (remote.sha256 == null) return 'current';
  if (!valid(local.sha256)) return 'reverify';
  return local.sha256.toLowerCase() === remote.sha256.toLowerCase() ? 'current' : 'update';
}

export function needsUpdate(state: ReturnType<typeof packageState> | undefined) {
  return state === 'update' || state === 'reverify';
}
