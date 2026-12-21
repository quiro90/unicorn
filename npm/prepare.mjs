import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateRawSync } from 'node:zlib';
import {
  BIN_NAME,
  HOMEPAGE_URL,
  MAIN_PACKAGE,
  PLATFORMS,
  REPO_URL,
  archiveName,
} from './lib/platforms.mjs';

const VERSION_TAG_RE = /^v([0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?)$/;
const ZIP_EOCD_SIG = 0x06054b50;
const ZIP_CEN_SIG = 0x02014b50;
const ZIP_LOC_SIG = 0x04034b50;

// Tabla CRC-32 estándar (IEEE 802.3) para verificar integridad al extraer .zip sin dependencias.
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

export function readCargoVersion(cargoTomlPath) {
  const text = readFileSync(cargoTomlPath, 'utf8');
  let inWorkspacePkg = false;
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (line.startsWith('[')) {
      inWorkspacePkg = line === '[workspace.package]';
      continue;
    }
    if (!inWorkspacePkg) continue;
    const match = line.match(/^version\s*=\s*"([^"]+)"/);
    if (match) return match[1];
  }
  throw new Error(`No se encontró [workspace.package].version en ${cargoTomlPath}.`);
}

export function validateVersionTag(versionTag, cargoVersion) {
  const match = VERSION_TAG_RE.exec(versionTag || '');
  if (!match) {
    throw new Error(`Versión inválida: ${versionTag} (esperado vX.Y.Z).`);
  }
  const semver = match[1];
  if (semver !== cargoVersion && !semver.startsWith(`${cargoVersion}-`)) {
    throw new Error(
      `La versión ${versionTag} no coincide con la de Cargo.toml (${cargoVersion}).`,
    );
  }
  return semver;
}

export function parseChecksums(content) {
  const map = new Map();
  for (const rawLine of content.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;
    const match = line.match(/^([0-9a-fA-F]{64})\s+\*?(.+)$/);
    if (!match) {
      throw new Error(`Línea SHA256 inválida: ${line}`);
    }
    map.set(path.posix.basename(match[2].replace(/\\/g, '/')), match[1].toLowerCase());
  }
  return map;
}

function sha256File(filePath) {
  const hash = createHash('sha256');
  hash.update(readFileSync(filePath));
  return hash.digest('hex');
}

// Lector ZIP mínimo (Store=0, Deflate=8) para extraer unicorn-manager.exe en Windows, Linux y macOS sin `unzip`.
export function extractZipEntry(zipBuffer, targetEntryName) {
  const minEocd = Math.max(0, zipBuffer.length - 65557);
  let eocdOffset = -1;
  for (let i = zipBuffer.length - 22; i >= minEocd; i--) {
    if (zipBuffer.readUInt32LE(i) === ZIP_EOCD_SIG) {
      const commentLen = zipBuffer.readUInt16LE(i + 20);
      if (i + 22 + commentLen === zipBuffer.length) {
        eocdOffset = i;
        break;
      }
    }
  }
  if (eocdOffset < 0) {
    throw new Error('Archivo ZIP inválido: no se encontró el directorio central.');
  }

  const totalEntries = zipBuffer.readUInt16LE(eocdOffset + 10);
  const cdSize = zipBuffer.readUInt32LE(eocdOffset + 12);
  const cdOffset = zipBuffer.readUInt32LE(eocdOffset + 16);
  if (totalEntries === 0xffff || cdSize === 0xffffffff || cdOffset === 0xffffffff) {
    throw new Error('ZIP64 no soportado por el extractor mínimo.');
  }

  let cursor = cdOffset;
  const cdEnd = cdOffset + cdSize;
  for (let idx = 0; idx < totalEntries && cursor < cdEnd; idx++) {
    if (zipBuffer.readUInt32LE(cursor) !== ZIP_CEN_SIG) {
      throw new Error('Entrada corrupta en el directorio central del ZIP.');
    }
    const method = zipBuffer.readUInt16LE(cursor + 10);
    const expectedCrc = zipBuffer.readUInt32LE(cursor + 16);
    const compSize = zipBuffer.readUInt32LE(cursor + 20);
    const uncompSize = zipBuffer.readUInt32LE(cursor + 24);
    const nameLen = zipBuffer.readUInt16LE(cursor + 28);
    const extraLen = zipBuffer.readUInt16LE(cursor + 30);
    const commentLen = zipBuffer.readUInt16LE(cursor + 32);
    const localOffset = zipBuffer.readUInt32LE(cursor + 42);
    const entryName = zipBuffer.subarray(cursor + 46, cursor + 46 + nameLen).toString('utf8');
    cursor += 46 + nameLen + extraLen + commentLen;

    const normalized = entryName.replace(/\\/g, '/');
    if (normalized !== targetEntryName && path.posix.basename(normalized) !== targetEntryName) {
      continue;
    }
    if (compSize === 0xffffffff || uncompSize === 0xffffffff || localOffset === 0xffffffff) {
      throw new Error(`Entrada ZIP64 no soportada: ${entryName}`);
    }
    if (zipBuffer.readUInt32LE(localOffset) !== ZIP_LOC_SIG) {
      throw new Error(`Cabecera local inválida en ZIP para ${entryName}.`);
    }
    const locNameLen = zipBuffer.readUInt16LE(localOffset + 26);
    const locExtraLen = zipBuffer.readUInt16LE(localOffset + 28);
    const dataStart = localOffset + 30 + locNameLen + locExtraLen;
    const compressed = zipBuffer.subarray(dataStart, dataStart + compSize);

    let output;
    if (method === 0) {
      output = Buffer.from(compressed);
    } else if (method === 8) {
      output = inflateRawSync(compressed);
    } else {
      throw new Error(`Método de compresión ZIP no soportado (${method}) en ${entryName}.`);
    }
    if (output.length !== uncompSize) {
      throw new Error(
        `Tamaño extraído inesperado para ${entryName}: ${output.length} != ${uncompSize}.`,
      );
    }
    const actualCrc = crc32(output);
    if (actualCrc !== expectedCrc) {
      throw new Error(`CRC-32 inválido al extraer ${entryName} del ZIP.`);
    }
    return output;
  }

  throw new Error(`No se encontró ${targetEntryName} dentro del archivo ZIP.`);
}

function extractTarGzBinary(archivePath, binaryName, destPath) {
  const tmpDir = mkdtempSync(path.join(os.tmpdir(), 'unicorn-npm-tar-'));
  try {
    const res = spawnSync('tar', ['-xzf', archivePath, '-C', tmpDir, binaryName], {
      encoding: 'utf8',
    });
    if (res.error) {
      throw new Error(`Error al ejecutar tar: ${res.error.message}`);
    }
    if (res.status !== 0) {
      throw new Error(
        `tar falló al extraer ${binaryName} de ${archivePath}: ${(res.stderr || '').trim()}`,
      );
    }
    const extracted = path.join(tmpDir, binaryName);
    if (!existsSync(extracted)) {
      throw new Error(`No se encontró ${binaryName} tras extraer ${archivePath}.`);
    }
    copyFileSync(extracted, destPath);
  } finally {
    rmSync(tmpDir, { recursive: true, force: true });
  }
}

function writeJson(filePath, data) {
  writeFileSync(filePath, `${JSON.stringify(data, null, 2)}\n`, 'utf8');
}

function buildPlatformPackageJson(entry, semver) {
  const pkg = {
    name: entry.packageName,
    version: semver,
    description: `Unicorn Manager binary for ${entry.os[0]} ${entry.cpu[0]}.`,
    license: 'MIT',
    repository: {
      type: 'git',
      url: REPO_URL,
    },
    homepage: HOMEPAGE_URL,
    os: [...entry.os],
    cpu: [...entry.cpu],
  };
  if (entry.libc) {
    pkg.libc = [...entry.libc];
  }
  pkg.files = ['bin/', 'LICENSE'];
  pkg.preferUnplugged = true;
  return pkg;
}

function buildMainPackageJson(semver) {
  const optionalDependencies = {};
  for (const entry of PLATFORMS) {
    optionalDependencies[entry.packageName] = semver;
  }
  return {
    name: MAIN_PACKAGE,
    version: semver,
    description: 'Search and context engine for AI agents — launches Unicorn Manager.',
    license: 'MIT',
    repository: {
      type: 'git',
      url: REPO_URL,
    },
    homepage: HOMEPAGE_URL,
    bin: {
      [BIN_NAME]: 'bin/unicorn-manager.mjs',
    },
    files: ['bin/', 'lib/', 'LICENSE', 'README.md'],
    engines: {
      node: '>=18',
    },
    optionalDependencies,
  };
}

export function preparePackages({
  versionTag,
  distDir,
  outDir,
  checksumsFile,
  repoDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'),
}) {
  if (!versionTag) throw new Error('Falta --version vX.Y.Z.');
  if (!distDir) throw new Error('Falta --dist <carpeta>.');

  const cargoVersion = readCargoVersion(path.join(repoDir, 'Cargo.toml'));
  const semver = validateVersionTag(versionTag, cargoVersion);
  const resolvedOut = outDir || path.join(repoDir, 'out', 'npm');

  const licensePath = path.join(repoDir, 'LICENSE');
  const readmePath = path.join(repoDir, 'README.md');
  const launcherSrc = path.join(repoDir, 'npm', 'bin', 'unicorn-manager.mjs');
  const platformsSrc = path.join(repoDir, 'npm', 'lib', 'platforms.mjs');

  const resolvedChecksums =
    checksumsFile ||
    (existsSync(path.join(distDir, 'SHA256SUMS.txt'))
      ? path.join(distDir, 'SHA256SUMS.txt')
      : null);
  const expectedHashes = resolvedChecksums
    ? parseChecksums(readFileSync(resolvedChecksums, 'utf8'))
    : null;

  // Validar todos los archivos y sus hashes antes de escribir en destino.
  const archives = PLATFORMS.map((entry) => {
    const fileName = archiveName(versionTag, entry);
    const fullPath = path.join(distDir, fileName);
    if (!existsSync(fullPath)) {
      throw new Error(`Falta el paquete de release: ${fullPath}`);
    }
    if (expectedHashes) {
      const expected = expectedHashes.get(fileName);
      if (!expected) {
        throw new Error(`${fileName} no aparece en ${resolvedChecksums}.`);
      }
      const actual = sha256File(fullPath);
      if (actual !== expected) {
        throw new Error(`SHA-256 inválido para ${fileName}: ${actual} != ${expected}.`);
      }
    }
    return { entry, fileName, fullPath };
  });

  rmSync(resolvedOut, { recursive: true, force: true });
  mkdirSync(resolvedOut, { recursive: true });

  const prepared = [];
  for (const { entry, fullPath } of archives) {
    const pkgDir = path.join(resolvedOut, entry.releaseName);
    const binDir = path.join(pkgDir, 'bin');
    mkdirSync(binDir, { recursive: true });
    const destBin = path.join(binDir, entry.binaryName);

    if (entry.archiveExt === '.zip') {
      const data = extractZipEntry(readFileSync(fullPath), entry.binaryName);
      writeFileSync(destBin, data);
    } else {
      extractTarGzBinary(fullPath, entry.binaryName, destBin);
    }

    // Los binarios Unix deben llevar permiso ejecutable dentro del tarball publicado.
    if (!entry.os.includes('win32')) {
      chmodSync(destBin, 0o755);
    }
    copyFileSync(licensePath, path.join(pkgDir, 'LICENSE'));
    writeJson(path.join(pkgDir, 'package.json'), buildPlatformPackageJson(entry, semver));
    prepared.push({ name: entry.packageName, dir: pkgDir, version: semver });
  }

  const mainDir = path.join(resolvedOut, 'unicorn');
  mkdirSync(path.join(mainDir, 'bin'), { recursive: true });
  mkdirSync(path.join(mainDir, 'lib'), { recursive: true });
  const launcherDest = path.join(mainDir, 'bin', 'unicorn-manager.mjs');
  copyFileSync(launcherSrc, launcherDest);
  chmodSync(launcherDest, 0o755);
  copyFileSync(platformsSrc, path.join(mainDir, 'lib', 'platforms.mjs'));
  copyFileSync(licensePath, path.join(mainDir, 'LICENSE'));
  copyFileSync(readmePath, path.join(mainDir, 'README.md'));
  writeJson(path.join(mainDir, 'package.json'), buildMainPackageJson(semver));
  prepared.push({ name: MAIN_PACKAGE, dir: mainDir, version: semver });

  return { version: semver, outDir: resolvedOut, packages: prepared };
}

function parseArgs(argv) {
  const opts = {};
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--version') opts.versionTag = argv[++i];
    else if (arg === '--dist') opts.distDir = argv[++i];
    else if (arg === '--out') opts.outDir = argv[++i];
    else if (arg === '--checksums') opts.checksumsFile = argv[++i];
    else if (arg === '--repo') opts.repoDir = argv[++i];
    else throw new Error(`Opción desconocida: ${arg}`);
  }
  return opts;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const result = preparePackages(parseArgs(process.argv.slice(2)));
    process.stdout.write(
      `Preparados ${result.packages.length} paquetes npm v${result.version} en ${result.outDir}\n`,
    );
  } catch (err) {
    process.stderr.write(`ERROR: ${err.message}\n`);
    process.exit(1);
  }
}
