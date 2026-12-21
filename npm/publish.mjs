import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { MAIN_PACKAGE, PLATFORMS } from './lib/platforms.mjs';

function runNpm(args, { cwd }) {
  if (process.platform === 'win32') {
    // Evita DEP0190 (shell: true con args) en Node 24+ invocando npm-cli.js directo si existe.
    const npmCli = path.join(path.dirname(process.execPath), 'node_modules', 'npm', 'bin', 'npm-cli.js');
    if (existsSync(npmCli)) {
      return spawnSync(process.execPath, [npmCli, ...args], { cwd, encoding: 'utf8' });
    }
    return spawnSync(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', 'npm', ...args], {
      cwd,
      encoding: 'utf8',
    });
  }
  return spawnSync('npm', args, { cwd, encoding: 'utf8' });
}

function defaultExec(args, opts) {
  return runNpm(args, opts);
}

function isNotFoundError(output) {
  return /\bE404\b|404 Not Found|is not in this registry/i.test(output);
}

function readPackageSpec(dir, expectedName) {
  const pkgPath = path.join(dir, 'package.json');
  if (!existsSync(pkgPath)) {
    throw new Error(`Falta package.json en ${dir}.`);
  }
  const pkg = JSON.parse(readFileSync(pkgPath, 'utf8'));
  if (pkg.name !== expectedName) {
    throw new Error(`Nombre inesperado en ${pkgPath}: ${pkg.name} != ${expectedName}.`);
  }
  if (!pkg.version) {
    throw new Error(`Falta version en ${pkgPath}.`);
  }
  return { name: pkg.name, version: pkg.version, dir };
}

function isAlreadyPublished(spec, exec) {
  const target = `${spec.name}@${spec.version}`;
  const res = exec(['view', target, 'version', '--json'], { cwd: spec.dir });
  if (res.error) {
    throw new Error(`No se pudo consultar npm para ${target}: ${res.error.message}`);
  }
  if (res.status === 0) {
    const raw = (res.stdout || '').trim();
    try {
      const parsed = JSON.parse(raw);
      if (parsed === spec.version) return true;
    } catch {
      if (raw === spec.version) return true;
    }
    return Boolean(raw);
  }
  const combined = `${res.stdout || ''}\n${res.stderr || ''}`;
  if (isNotFoundError(combined)) {
    return false;
  }
  throw new Error(
    `Error al consultar ${target} en npm (código ${res.status}): ${combined.trim()}`,
  );
}

export function publishPackages({
  dir,
  dryRun = false,
  provenance = true,
  exec = defaultExec,
  stdout = process.stdout,
}) {
  if (!dir) throw new Error('Falta --dir <carpeta-npm>.');

  // Orden estricto: primero los 6 paquetes de plataforma y al final el paquete principal.
  const specs = [
    ...PLATFORMS.map((entry) =>
      readPackageSpec(path.join(dir, entry.releaseName), entry.packageName),
    ),
    readPackageSpec(path.join(dir, 'unicorn'), MAIN_PACKAGE),
  ];

  const version = specs[0].version;
  for (const spec of specs) {
    if (spec.version !== version) {
      throw new Error(
        `Versión inconsistente en ${spec.name}: ${spec.version} != ${version}.`,
      );
    }
  }

  const publishArgs = ['publish', '--access', 'public'];
  if (provenance) publishArgs.push('--provenance');

  const results = [];
  for (const spec of specs) {
    if (isAlreadyPublished(spec, exec)) {
      stdout.write(`skip ${spec.name}@${spec.version} (ya publicado)\n`);
      results.push({ ...spec, action: 'skipped' });
      continue;
    }
    if (dryRun) {
      stdout.write(`[dry-run] npm ${publishArgs.join(' ')} (${spec.name}@${spec.version})\n`);
      results.push({ ...spec, action: 'dry-run', args: [...publishArgs] });
      continue;
    }
    stdout.write(`publish ${spec.name}@${spec.version}\n`);
    const res = exec(publishArgs, { cwd: spec.dir });
    if (res.error) {
      throw new Error(`No se pudo publicar ${spec.name}@${spec.version}: ${res.error.message}`);
    }
    if (res.status !== 0) {
      const combined = `${res.stdout || ''}\n${res.stderr || ''}`.trim();
      throw new Error(
        `Falló npm publish para ${spec.name}@${spec.version} (código ${res.status}): ${combined}`,
      );
    }
    results.push({ ...spec, action: 'published', args: [...publishArgs] });
  }

  return { version, results };
}

function parseArgs(argv) {
  const opts = { dryRun: false, provenance: true };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--dir') opts.dir = argv[++i];
    else if (arg === '--dry-run') opts.dryRun = true;
    else if (arg === '--provenance') opts.provenance = true;
    else if (arg === '--no-provenance') opts.provenance = false;
    else throw new Error(`Opción desconocida: ${arg}`);
  }
  return opts;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    publishPackages(parseArgs(process.argv.slice(2)));
  } catch (err) {
    process.stderr.write(`ERROR: ${err.message}\n`);
    process.exit(1);
  }
}
