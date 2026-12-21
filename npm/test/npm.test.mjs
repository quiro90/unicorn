import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { deflateRawSync } from 'node:zlib';

import { run as runLauncher } from '../bin/unicorn-manager.mjs';
import {
  BIN_NAME,
  MAIN_PACKAGE,
  PLATFORMS,
  RELEASES_URL,
  archiveName,
  hasGlibc,
  resolvePlatform,
} from '../lib/platforms.mjs';
import {
  extractZipEntry,
  preparePackages,
  readCargoVersion,
} from '../prepare.mjs';
import { publishPackages } from '../publish.mjs';

const REPO_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const LAUNCHER_PATH = path.join(REPO_DIR, 'npm', 'bin', 'unicorn-manager.mjs');

function makeBufferStream() {
  let text = '';
  return {
    write(chunk) {
      text += String(chunk);
    },
    get value() {
      return text;
    },
  };
}

// CRC-32 local para armar ZIPs sintéticos válidos (Store y Deflate) sin depender de zip/PowerShell.
const CRC32_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let k = 0; k < 8; k++) {
      c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    table[i] = c >>> 0;
  }
  return table;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c = CRC32_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

function buildZip(entries) {
  const localParts = [];
  const centralParts = [];
  let offset = 0;

  for (const { name, data, method = 8 } of entries) {
    const nameBuf = Buffer.from(name, 'utf8');
    const raw = Buffer.isBuffer(data) ? data : Buffer.from(data);
    const comp = method === 8 ? deflateRawSync(raw) : raw;
    const checksum = crc32(raw);

    const loc = Buffer.alloc(30);
    loc.writeUInt32LE(0x04034b50, 0);
    loc.writeUInt16LE(20, 4);
    loc.writeUInt16LE(0, 6);
    loc.writeUInt16LE(method, 8);
    loc.writeUInt32LE(checksum, 14);
    loc.writeUInt32LE(comp.length, 18);
    loc.writeUInt32LE(raw.length, 22);
    loc.writeUInt16LE(nameBuf.length, 26);
    loc.writeUInt16LE(0, 28);
    localParts.push(loc, nameBuf, comp);

    const cen = Buffer.alloc(46);
    cen.writeUInt32LE(0x02014b50, 0);
    cen.writeUInt16LE(20, 4);
    cen.writeUInt16LE(20, 6);
    cen.writeUInt16LE(0, 8);
    cen.writeUInt16LE(method, 10);
    cen.writeUInt32LE(checksum, 16);
    cen.writeUInt32LE(comp.length, 20);
    cen.writeUInt32LE(raw.length, 24);
    cen.writeUInt16LE(nameBuf.length, 28);
    cen.writeUInt16LE(0, 30);
    cen.writeUInt16LE(0, 32);
    cen.writeUInt32LE(offset, 42);
    centralParts.push(cen, nameBuf);

    offset += loc.length + nameBuf.length + comp.length;
  }

  const centralDir = Buffer.concat(centralParts);
  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(centralDir.length, 12);
  eocd.writeUInt32LE(offset, 16);
  eocd.writeUInt16LE(0, 20);

  return Buffer.concat([...localParts, centralDir, eocd]);
}

function sha256(filePath) {
  return createHash('sha256').update(readFileSync(filePath)).digest('hex');
}

function createSyntheticRelease(distDir, versionTag) {
  const checksumLines = [];
  const payloads = new Map();
  const stageDir = path.join(distDir, '_stage');
  mkdirSync(stageDir, { recursive: true });

  for (const entry of PLATFORMS) {
    const fileName = archiveName(versionTag, entry);
    const outArchive = path.join(distDir, fileName);
    const payload = Buffer.from(`fake-binary:${entry.releaseName}:${versionTag}\n`, 'utf8');
    payloads.set(entry.releaseName, payload);

    if (entry.archiveExt === '.zip') {
      const method = entry.cpu[0] === 'x64' ? 8 : 0;
      const zipBuf = buildZip([
        { name: 'README.md', data: 'readme', method: 0 },
        { name: entry.binaryName, data: payload, method },
      ]);
      writeFileSync(outArchive, zipBuf);
    } else {
      const binFile = path.join(stageDir, entry.binaryName);
      writeFileSync(binFile, payload);
      const res = spawnSync('tar', ['-czf', outArchive, '-C', stageDir, entry.binaryName], {
        encoding: 'utf8',
      });
      assert.equal(res.status, 0, `tar falló creando fixture: ${res.stderr}`);
    }
    checksumLines.push(`${sha256(outArchive)}  ${fileName}`);
  }

  rmSync(stageDir, { recursive: true, force: true });
  const checksumsPath = path.join(distDir, 'SHA256SUMS.txt');
  writeFileSync(checksumsPath, `${checksumLines.join('\n')}\n`, 'utf8');
  return { checksumsPath, payloads };
}

test('platforms: resuelve las 6 plataformas y marca glibc en Linux', () => {
  assert.equal(PLATFORMS.length, 6);
  assert.equal(resolvePlatform('win32', 'x64')?.packageName, '@unicornhub/unicorn-win32-x64');
  assert.equal(resolvePlatform('win32', 'arm64')?.binaryName, 'unicorn-manager.exe');
  assert.deepEqual(resolvePlatform('linux', 'x64')?.libc, ['glibc']);
  assert.deepEqual(resolvePlatform('linux', 'arm64')?.libc, ['glibc']);
  assert.equal(resolvePlatform('darwin', 'x64')?.libc, undefined);
  assert.equal(resolvePlatform('darwin', 'arm64')?.packageName, '@unicornhub/unicorn-darwin-arm64');
  assert.equal(resolvePlatform('freebsd', 'x64'), null);
  assert.equal(resolvePlatform('linux', 'ia32'), null);

  assert.equal(hasGlibc({ header: { glibcVersionRuntime: '2.39' } }), true);
  assert.equal(hasGlibc({ header: {} }), false);
});

test('launcher: shebang LF y opciones --version / --help / flags desconocidos', () => {
  const src = readFileSync(LAUNCHER_PATH, 'utf8');
  assert.ok(src.startsWith('#!/usr/bin/env node\n'), 'debe empezar con shebang en LF');
  assert.equal(src.includes('\r\n'), false, 'no debe contener CRLF');

  const outV = makeBufferStream();
  const errV = makeBufferStream();
  assert.equal(runLauncher(['--version'], { version: '0.5.19', stdout: outV, stderr: errV }), 0);
  assert.equal(outV.value, `${MAIN_PACKAGE} v0.5.19\n`);
  assert.equal(errV.value, '');

  const outH = makeBufferStream();
  assert.equal(runLauncher(['-h'], { stdout: outH, stderr: makeBufferStream() }), 0);
  assert.match(outH.value, /npx @unicornhub\/unicorn@latest/);
  assert.ok(outH.value.includes(RELEASES_URL));

  let spawned = false;
  const errUnknown = makeBufferStream();
  assert.equal(
    runLauncher(['--cleanup-old'], {
      stderr: errUnknown,
      spawn: () => {
        spawned = true;
        return { status: 0 };
      },
    }),
    1,
  );
  assert.equal(spawned, false, 'no debe ejecutar el binario ante flags desconocidos');
  assert.match(errUnknown.value, /Unknown argument: --cleanup-old/);

  // Invocación directa real como proceso Node.
  const cliRes = spawnSync(process.execPath, [LAUNCHER_PATH, '--version'], { encoding: 'utf8' });
  assert.equal(cliRes.status, 0);
  assert.match(cliRes.stdout, /^@unicornhub\/unicorn v/);
});

test('launcher: errores claros por plataforma no soportada, musl y paquete faltante', () => {
  const errUnsupported = makeBufferStream();
  assert.equal(
    runLauncher([], { platform: 'freebsd', arch: 'x64', stderr: errUnsupported }),
    1,
  );
  assert.match(errUnsupported.value, /freebsd\/x64/);
  assert.ok(errUnsupported.value.includes(RELEASES_URL));

  const errMusl = makeBufferStream();
  assert.equal(
    runLauncher([], {
      platform: 'linux',
      arch: 'x64',
      glibc: false,
      stderr: errMusl,
      resolvePkg: () => {
        throw new Error('MODULE_NOT_FOUND');
      },
    }),
    1,
  );
  assert.match(errMusl.value, /glibc/i);
  assert.match(errMusl.value, /musl/i);

  const errOptional = makeBufferStream();
  assert.equal(
    runLauncher([], {
      platform: 'win32',
      arch: 'x64',
      stderr: errOptional,
      resolvePkg: () => {
        throw new Error('MODULE_NOT_FOUND');
      },
    }),
    1,
  );
  assert.match(errOptional.value, /@unicornhub\/unicorn-win32-x64/);
  assert.match(errOptional.value, /--no-optional/);
});

test('launcher: invoca el binario sin shell y propaga salida y señales', () => {
  let received = null;
  const code = runLauncher([], {
    platform: 'win32',
    arch: 'x64',
    resolvePkg: () => path.join('C:\\pkg\\@unicornhub\\unicorn-win32-x64', 'package.json'),
    existsSync: () => true,
    spawn: (bin, args, opts) => {
      received = { bin, args, opts };
      return { status: 42 };
    },
  });
  assert.equal(code, 42);
  assert.equal(
    received.bin,
    path.join('C:\\pkg\\@unicornhub\\unicorn-win32-x64', 'bin', 'unicorn-manager.exe'),
  );
  assert.deepEqual(received.args, []);
  assert.equal(received.opts.stdio, 'inherit');
  assert.equal(received.opts.shell, undefined);

  const sigCode = runLauncher([], {
    platform: 'linux',
    arch: 'x64',
    glibc: true,
    resolvePkg: () => '/pkg/@unicornhub/unicorn-linux-x64/package.json',
    existsSync: () => true,
    spawn: () => ({ status: null, signal: 'SIGTERM' }),
  });
  assert.equal(sigCode, 128 + os.constants.signals.SIGTERM);
});

test('prepare: arma los 7 paquetes válidos, verifica Cargo.toml/SHA-256 y pasa npm pack --dry-run', () => {
  const cargoVersion = readCargoVersion(path.join(REPO_DIR, 'Cargo.toml'));
  const versionTag = `v${cargoVersion}`;
  const workDir = mkdtempSync(path.join(os.tmpdir(), 'unicorn-npm-test-'));

  try {
    const distDir = path.join(workDir, 'dist');
    const outDir = path.join(workDir, 'out-npm');
    mkdirSync(distDir, { recursive: true });
    const { checksumsPath, payloads } = createSyntheticRelease(distDir, versionTag);

    const prepared = preparePackages({
      versionTag,
      distDir,
      outDir,
      checksumsFile: checksumsPath,
      repoDir: REPO_DIR,
    });
    assert.equal(prepared.version, cargoVersion);
    assert.equal(prepared.packages.length, 7);

    // Validar el paquete principal.
    const mainPkg = JSON.parse(readFileSync(path.join(outDir, 'unicorn', 'package.json'), 'utf8'));
    assert.equal(mainPkg.name, MAIN_PACKAGE);
    assert.equal(mainPkg.version, cargoVersion);
    assert.deepEqual(mainPkg.bin, { [BIN_NAME]: 'bin/unicorn-manager.mjs' });
    assert.equal(mainPkg.bin.unicorn, undefined, 'no debe declarar bin "unicorn"');
    assert.equal(mainPkg.dependencies, undefined);
    assert.equal(mainPkg.scripts, undefined);
    assert.equal(Object.keys(mainPkg.optionalDependencies).length, 6);
    for (const entry of PLATFORMS) {
      assert.equal(mainPkg.optionalDependencies[entry.packageName], cargoVersion);
    }

    // Validar los 6 paquetes de plataforma y los binarios extraídos.
    for (const entry of PLATFORMS) {
      const pkgDir = path.join(outDir, entry.releaseName);
      const pkg = JSON.parse(readFileSync(path.join(pkgDir, 'package.json'), 'utf8'));
      assert.equal(pkg.name, entry.packageName);
      assert.equal(pkg.version, cargoVersion);
      assert.deepEqual(pkg.os, [...entry.os]);
      assert.deepEqual(pkg.cpu, [...entry.cpu]);
      if (entry.libc) assert.deepEqual(pkg.libc, ['glibc']);
      else assert.equal(pkg.libc, undefined);
      assert.equal(pkg.preferUnplugged, true);

      const binPath = path.join(pkgDir, 'bin', entry.binaryName);
      assert.deepEqual(readFileSync(binPath), payloads.get(entry.releaseName));
      if (process.platform !== 'win32' && !entry.os.includes('win32')) {
        assert.notEqual(statSync(binPath).mode & 0o111, 0, 'el binario Unix debe ser ejecutable');
      }
    }

    // Verificar npm pack --dry-run sobre el paquete principal y uno de plataforma.
    const npmCli = path.join(
      path.dirname(process.execPath),
      'node_modules',
      'npm',
      'bin',
      'npm-cli.js',
    );
    const runPack = (dir) => {
      if (process.platform === 'win32') {
        if (statSync(npmCli, { throwIfNoEntry: false })) {
          return spawnSync(process.execPath, [npmCli, 'pack', '--dry-run', '--json'], {
            cwd: dir,
            encoding: 'utf8',
          });
        }
        return spawnSync(
          process.env.ComSpec || 'cmd.exe',
          ['/d', '/s', '/c', 'npm', 'pack', '--dry-run', '--json'],
          { cwd: dir, encoding: 'utf8' },
        );
      }
      return spawnSync('npm', ['pack', '--dry-run', '--json'], { cwd: dir, encoding: 'utf8' });
    };
    for (const dir of [path.join(outDir, 'unicorn'), path.join(outDir, 'windows-amd64')]) {
      const pack = runPack(dir);
      assert.equal(pack.status, 0, `npm pack --dry-run falló en ${dir}: ${pack.stderr}`);
      const parsed = JSON.parse(pack.stdout);
      const info = Array.isArray(parsed) ? parsed[0] : parsed;
      const paths = info.files.map((f) => f.path).sort();
      if (dir.endsWith('unicorn')) {
        assert.deepEqual(paths, [
          'LICENSE',
          'README.md',
          'bin/unicorn-manager.mjs',
          'lib/platforms.mjs',
          'package.json',
        ]);
      } else {
        assert.deepEqual(paths, ['LICENSE', 'bin/unicorn-manager.exe', 'package.json']);
      }
    }

    // Rechaza versión distinta de Cargo.toml.
    assert.throws(
      () =>
        preparePackages({
          versionTag: 'v99.99.99',
          distDir,
          outDir,
          checksumsFile: checksumsPath,
          repoDir: REPO_DIR,
        }),
      /no coincide con la de Cargo\.toml/,
    );

    // Rechaza SHA-256 corrupto.
    const badSums = path.join(workDir, 'BAD.txt');
    writeFileSync(
      badSums,
      readFileSync(checksumsPath, 'utf8').replace(/^[0-9a-f]{64}/, '0'.repeat(64)),
      'utf8',
    );
    assert.throws(
      () =>
        preparePackages({
          versionTag,
          distDir,
          outDir,
          checksumsFile: badSums,
          repoDir: REPO_DIR,
        }),
      /SHA-256 inválido/,
    );

    // Rechaza ZIP con CRC corrupto.
    const zipPath = path.join(distDir, archiveName(versionTag, PLATFORMS[0]));
    const corruptedZip = Buffer.from(readFileSync(zipPath));
    // Alterar 1 byte del payload comprimido (después de la cabecera local del segundo archivo).
    corruptedZip[corruptedZip.length - 30] ^= 0xff;
    assert.throws(() => extractZipEntry(corruptedZip, 'unicorn-manager.exe'));
  } finally {
    rmSync(workDir, { recursive: true, force: true });
  }
});

test('publish: orden 6 plataformas -> principal, idempotencia, fallo no-404 y dry-run', () => {
  const cargoVersion = readCargoVersion(path.join(REPO_DIR, 'Cargo.toml'));
  const workDir = mkdtempSync(path.join(os.tmpdir(), 'unicorn-npm-pub-'));

  try {
    const distDir = path.join(workDir, 'dist');
    const outDir = path.join(workDir, 'out-npm');
    mkdirSync(distDir, { recursive: true });
    const { checksumsPath } = createSyntheticRelease(distDir, `v${cargoVersion}`);
    preparePackages({
      versionTag: `v${cargoVersion}`,
      distDir,
      outDir,
      checksumsFile: checksumsPath,
      repoDir: REPO_DIR,
    });

    // Caso 1: primero ya publicado, el resto 404 -> publica los 6 restantes en orden exacto.
    const calls = [];
    const already = `${PLATFORMS[0].packageName}@${cargoVersion}`;
    const out = makeBufferStream();
    const res = publishPackages({
      dir: outDir,
      stdout: out,
      exec: (args, { cwd }) => {
        calls.push({ args, dir: path.basename(cwd) });
        if (args[0] === 'view') {
          if (args[1] === already) {
            return { status: 0, stdout: JSON.stringify(cargoVersion), stderr: '' };
          }
          return { status: 1, stdout: '', stderr: 'npm error code E404' };
        }
        return { status: 0, stdout: '', stderr: '' };
      },
    });

    assert.equal(res.results[0].action, 'skipped');
    assert.equal(res.results[6].name, MAIN_PACKAGE);
    assert.equal(res.results[6].action, 'published');
    const publishedDirs = calls.filter((c) => c.args[0] === 'publish').map((c) => c.dir);
    assert.deepEqual(publishedDirs, [
      'windows-arm64',
      'linux-amd64',
      'linux-arm64',
      'darwin-amd64',
      'darwin-arm64',
      'unicorn',
    ]);
    for (const c of calls.filter((c) => c.args[0] === 'publish')) {
      assert.deepEqual(c.args, ['publish', '--access', 'public', '--provenance']);
    }

    // Caso 2: --dry-run no llama a npm publish.
    const dryCalls = [];
    const dryRes = publishPackages({
      dir: outDir,
      dryRun: true,
      stdout: makeBufferStream(),
      exec: (args) => {
        dryCalls.push(args);
        return { status: 1, stdout: '', stderr: 'E404' };
      },
    });
    assert.equal(dryRes.results.every((r) => r.action === 'dry-run'), true);
    assert.equal(dryCalls.some((a) => a[0] === 'publish'), false);

    // Caso 3: error de red/500 en npm view aborta sin publicar.
    assert.throws(
      () =>
        publishPackages({
          dir: outDir,
          stdout: makeBufferStream(),
          exec: () => ({ status: 1, stdout: '', stderr: 'npm error code E503 Service Unavailable' }),
        }),
      /Error al consultar/,
    );
  } finally {
    rmSync(workDir, { recursive: true, force: true });
  }
});
