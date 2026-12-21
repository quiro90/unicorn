// Tabla única de plataformas soportadas por los paquetes npm de Unicorn.
// Mantiene alineados los nombres de release de GitHub con los paquetes de npm.

export const MAIN_PACKAGE = '@unicornhub/unicorn';
export const BIN_NAME = 'unicorn-manager';
export const REPO_URL = 'git+https://github.com/quiro90/unicorn.git';
export const HOMEPAGE_URL = 'https://github.com/quiro90/unicorn#readme';
export const RELEASES_URL = 'https://github.com/quiro90/unicorn/releases';

export const PLATFORMS = Object.freeze([
  Object.freeze({
    releaseName: 'windows-amd64',
    packageName: '@unicornhub/unicorn-win32-x64',
    os: Object.freeze(['win32']),
    cpu: Object.freeze(['x64']),
    binaryName: 'unicorn-manager.exe',
    archiveExt: '.zip',
  }),
  Object.freeze({
    releaseName: 'windows-arm64',
    packageName: '@unicornhub/unicorn-win32-arm64',
    os: Object.freeze(['win32']),
    cpu: Object.freeze(['arm64']),
    binaryName: 'unicorn-manager.exe',
    archiveExt: '.zip',
  }),
  Object.freeze({
    releaseName: 'linux-amd64',
    packageName: '@unicornhub/unicorn-linux-x64',
    os: Object.freeze(['linux']),
    cpu: Object.freeze(['x64']),
    libc: Object.freeze(['glibc']),
    binaryName: 'unicorn-manager',
    archiveExt: '.tar.gz',
  }),
  Object.freeze({
    releaseName: 'linux-arm64',
    packageName: '@unicornhub/unicorn-linux-arm64',
    os: Object.freeze(['linux']),
    cpu: Object.freeze(['arm64']),
    libc: Object.freeze(['glibc']),
    binaryName: 'unicorn-manager',
    archiveExt: '.tar.gz',
  }),
  Object.freeze({
    releaseName: 'darwin-amd64',
    packageName: '@unicornhub/unicorn-darwin-x64',
    os: Object.freeze(['darwin']),
    cpu: Object.freeze(['x64']),
    binaryName: 'unicorn-manager',
    archiveExt: '.tar.gz',
  }),
  Object.freeze({
    releaseName: 'darwin-arm64',
    packageName: '@unicornhub/unicorn-darwin-arm64',
    os: Object.freeze(['darwin']),
    cpu: Object.freeze(['arm64']),
    binaryName: 'unicorn-manager',
    archiveExt: '.tar.gz',
  }),
]);

export function resolvePlatform(platform = process.platform, arch = process.arch) {
  return PLATFORMS.find((entry) => entry.os.includes(platform) && entry.cpu.includes(arch)) ?? null;
}

// En Linux sin glibc (p. ej. Alpine/musl), glibcVersionRuntime es undefined.
export function hasGlibc(report = process.report?.getReport?.()) {
  return Boolean(report?.header?.glibcVersionRuntime);
}

export function archiveName(versionTag, entry) {
  return `unicorn-${versionTag}-${entry.releaseName}${entry.archiveExt}`;
}
