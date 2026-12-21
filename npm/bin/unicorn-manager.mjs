#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import { constants as osConstants } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  MAIN_PACKAGE,
  RELEASES_URL,
  hasGlibc,
  resolvePlatform,
} from '../lib/platforms.mjs';

function readOwnVersion() {
  try {
    const pkgPath = new URL('../package.json', import.meta.url);
    const pkg = JSON.parse(readFileSync(pkgPath, 'utf8'));
    return pkg.version || 'dev';
  } catch {
    return 'dev';
  }
}

function defaultResolvePkg(specifier) {
  const require = createRequire(import.meta.url);
  return require.resolve(specifier);
}

function writeHelp(stdout) {
  stdout.write(
    [
      `${MAIN_PACKAGE} — launches Unicorn Manager.`,
      '',
      'Usage:',
      `  npx ${MAIN_PACKAGE}@latest`,
      '',
      'Options:',
      '  -v, --version  Show package version',
      '  -h, --help     Show this help message',
      '',
      `Releases: ${RELEASES_URL}`,
      '',
    ].join('\n'),
  );
}

export function run(argv = process.argv.slice(2), deps = {}) {
  const platform = deps.platform ?? process.platform;
  const arch = deps.arch ?? process.arch;
  const glibc = deps.glibc ?? (platform === 'linux' ? hasGlibc() : true);
  const resolvePkg = deps.resolvePkg ?? defaultResolvePkg;
  const fileExists = deps.existsSync ?? existsSync;
  const spawn = deps.spawn ?? spawnSync;
  const stdout = deps.stdout ?? process.stdout;
  const stderr = deps.stderr ?? process.stderr;
  const version = deps.version ?? readOwnVersion();

  if (argv.length > 0) {
    const [arg] = argv;
    if (argv.length === 1 && (arg === '--version' || arg === '-v')) {
      stdout.write(`${MAIN_PACKAGE} v${version}\n`);
      return 0;
    }
    if (argv.length === 1 && (arg === '--help' || arg === '-h')) {
      writeHelp(stdout);
      return 0;
    }
    // Unicorn Manager no expone flags públicos: rechazar evita filtrar flags internos de Go.
    stderr.write(`Unknown argument: ${argv.join(' ')}\nRun with --help for usage.\n`);
    return 1;
  }

  const target = resolvePlatform(platform, arch);
  if (!target) {
    stderr.write(
      `Unsupported platform: ${platform}/${arch}.\n` +
        `Download a package or build from source: ${RELEASES_URL}\n`,
    );
    return 1;
  }

  let pkgJsonPath;
  try {
    pkgJsonPath = resolvePkg(`${target.packageName}/package.json`);
  } catch {
    if (platform === 'linux' && !glibc) {
      stderr.write(
        `Unsupported Linux C library on ${platform}/${arch}: prebuilt binaries require glibc (musl/Alpine is not supported).\n` +
          `See ${RELEASES_URL} or build from source.\n`,
      );
      return 1;
    }
    stderr.write(
      `Missing platform package ${target.packageName} for ${platform}/${arch}.\n` +
        `Make sure optional dependencies are enabled (do not pass --no-optional), or download from ${RELEASES_URL}\n`,
    );
    return 1;
  }

  const binaryPath = path.join(path.dirname(pkgJsonPath), 'bin', target.binaryName);
  if (!fileExists(binaryPath)) {
    stderr.write(
      `Unicorn Manager binary not found at ${binaryPath}.\n` +
        `Reinstall ${MAIN_PACKAGE} or download from ${RELEASES_URL}\n`,
    );
    return 1;
  }

  // Sin shell: evita problemas con espacios en rutas y no interpreta metacaracteres.
  const result = spawn(binaryPath, [], { stdio: 'inherit' });
  if (result.error) {
    stderr.write(
      `Failed to launch Unicorn Manager (${binaryPath}): ${result.error.message}\n` +
        `Releases: ${RELEASES_URL}\n`,
    );
    return 1;
  }
  if (result.signal) {
    const code = osConstants.signals[result.signal];
    return typeof code === 'number' ? 128 + code : 1;
  }
  return result.status ?? 1;
}

// Compara rutas reales para funcionar tanto en invocación directa como por symlink en .bin/.
function isMainModule() {
  if (!process.argv[1]) return false;
  try {
    return realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url));
  } catch {
    return false;
  }
}

if (isMainModule()) {
  process.exit(run());
}
