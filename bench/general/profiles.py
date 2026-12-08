"""Perfiles efímeros; nunca modifica el home ni el Manager personal."""
import json
import os
import platform
import shutil
import subprocess
import sys
import tomllib
from urllib.parse import urlsplit
from pathlib import Path

from scenarios import REPO, seed_memory


def quoted(value):
    return json.dumps(str(value), ensure_ascii=False)


def resolve_client(value):
    binary = Path(value).resolve()
    if os.name != 'nt' or binary.suffix.lower() not in ('.cmd', '.bat', '.ps1'):
        return str(binary)
    # Evita el reenvío de comillas de cmd.exe y permite terminar todo el proceso.
    package = binary.parent / 'node_modules/@openai/codex'
    arch = 'aarch64' if platform.machine().lower() in ('arm64', 'aarch64') else 'x86_64'
    candidates = [*package.glob('vendor/*/bin/codex.exe'),
                  *package.glob('node_modules/@openai/codex-*/vendor/*/bin/codex.exe')]
    matches = [p for p in candidates if p.parent.parent.name == arch + '-pc-windows-msvc']
    if len(matches) != 1:
        raise ValueError('Usá --client con la ruta del codex.exe real; no se descarga ni ejecuta un wrapper desconocido')
    return str(matches[0])


def version(binary):
    result = subprocess.run([str(binary), '--version'], capture_output=True, text=True, timeout=10)
    if result.returncode:
        raise ValueError('No se pudo consultar --version: ' + str(binary))
    return result.stdout.strip()


def clean_path(unicorn):
    # Quitar un directorio no basta: también se deniega la ruta absoluta en el sandbox.
    result = []
    for entry in os.get_exec_path():
        if entry and not any((Path(entry) / name).exists() for name in
                             ('unicorn', 'unicorn.exe', 'unicorn.cmd', 'unicorn.bat')):
            result.append(entry)
    return os.pathsep.join(result)


def environment(home, unicorn_home, path):
    allowed = ('SystemRoot', 'WINDIR', 'COMSPEC', 'PATHEXT', 'TEMP', 'TMP',
               'LANG', 'LC_ALL', 'SYSTEMDRIVE', 'DBUS_SESSION_BUS_ADDRESS', 'XDG_RUNTIME_DIR')
    env = {key: os.environ[key] for key in allowed if key in os.environ}
    env.update(HOME=str(home), USERPROFILE=str(home), CODEX_HOME=str(home / '.codex'),
               XDG_CONFIG_HOME=str(home / '.config'), APPDATA=str(home / 'AppData/Roaming'),
               LOCALAPPDATA=str(home / 'AppData/Local'), PATH=path,
               UNICORN_HOME=str(unicorn_home), UNICORN_INDEX_DIR=str(unicorn_home / 'index'),
               UNICORN_STATS='0')
    env['PYTHONUTF8'] = '1'
    env['PYTHONNOUSERSITE'] = '1'
    return env


def isolated_install(binary, home):
    source = Path(binary)
    target = home / 'bin' / source.name
    target.parent.mkdir(parents=True, exist_ok=True)
    if not target.exists():
        shutil.copy2(source, target)
    models = source.parent.parent / 'models'
    if models.exists() and not (home / 'models').exists():
        # Los hardlinks comparten pesos sin copiar bytes ni introducir junctions en el sandbox.
        for item in models.rglob('*'):
            target_model = home / 'models' / item.relative_to(models)
            if item.is_dir():
                target_model.mkdir(parents=True, exist_ok=True)
            elif item.is_file():
                target_model.parent.mkdir(parents=True, exist_ok=True)
                try:
                    os.link(item, target_model)
                except OSError as error:
                    raise ValueError('Para compartir modelos sin copiarlos, elegí --work-root en el mismo volumen de Unicorn') from error
    # apis.toml solo admite ids, modelos y URLs sin credenciales.
    apis = source.parent.parent / 'apis.toml'
    if apis.exists():
        data = tomllib.loads(apis.read_text(encoding='utf-8'))
        lines = []
        for provider, options in data.items():
            if not isinstance(options, dict) or set(options) - {'model', 'url'}:
                raise ValueError('apis.toml contiene campos no permitidos para el bench')
            lines.append('[' + quoted(provider) + ']')
            for key, value in options.items():
                if key == 'url':
                    url = urlsplit(value)
                    if url.username or url.password or url.query or url.fragment:
                        raise ValueError('El bench requiere URL de API sin credenciales ni query')
                lines.append(key + ' = ' + quoted(value))
        (home / 'apis.toml').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    return str(target), models


def prepare(base, workspace, variant, unicorn, skill, denied, effort, auth_base=None, windows_sandbox='mxc', real=False):
    home = (auth_base or base) / 'home'
    config_home = home / '.codex'
    config_home.mkdir(parents=True, exist_ok=True)
    unicorn_home = base / 'unicorn'
    unicorn_home.mkdir(parents=True, exist_ok=True)
    path = clean_path(unicorn)
    models = Path(unicorn).parent.parent / 'models'
    if variant == 'unicorn':
        effective = isolated_install(unicorn, unicorn_home)[0] if real else unicorn
        path = str(Path(effective).parent) + os.pathsep + path
    config = [
        'approval_policy = "never"', 'default_permissions = "bench"',
        'cli_auth_credentials_store = "keyring"', 'web_search = "live"',
        'check_for_update_on_startup = false',
        '[history]', 'persistence = "none"', '[skills.bundled]', 'enabled = false',
        '[memories]', 'generate_memories = false', 'use_memories = false',
        '[shell_environment_policy]', 'inherit = "all"', 'experimental_use_profile = false',
        '[permissions.bench.filesystem]', '":root" = "deny"', '":minimal" = "read"',
        '":tmpdir" = "deny"', '":slash_tmp" = "deny"',
    ]
    if variant == 'unicorn':
        config.insert(0, 'developer_instructions = ' + quoted(skill.decode('utf-8')))
    # Las herramientas necesitan sus bibliotecas, pero no el checkout ni otros casos.
    roots = {str(Path(sys.executable).parent.resolve())}
    for tool in ('python', 'python3', 'node', 'pwsh', 'powershell', 'bash'):
        executable = shutil.which(tool)
        if executable:
            folder = Path(executable).resolve().parent
            if folder not in (Path.home(), REPO) and folder.parent != folder:
                roots.add(str(folder))
    if Path(unicorn).is_file():
        roots.add(str(Path(unicorn).resolve().parent))
    for root in sorted(roots):
        config.append(quoted(root) + ' = "read"')
    if models.exists():
        config.append(quoted(models.resolve()) + ' = "read"')
    for item in [REPO, Path(denied[-1]).parent]:
        config.append(quoted(Path(item).resolve()) + ' = "deny"')
    # Las credenciales se reutilizan por perfil; la memoria se abre solo por sesión.
    profiles_root = (auth_base or base).parent
    config.append(quoted(profiles_root.resolve()) + ' = "deny"')
    if variant == 'native':
        config.append(quoted(Path(unicorn).resolve()) + ' = "deny"')
        for name in ('unicorn', 'unicorn.exe', 'unicorn.cmd', 'unicorn.bat'):
            candidate = Path(unicorn).parent / name
            if candidate.resolve() != Path(unicorn).resolve():
                config.append(quoted(candidate.resolve()) + ' = "deny"')
    config += ['[permissions.bench.filesystem.":workspace_roots"]', '"." = "read"',
               '[permissions.bench.network]', 'enabled = true',
               '[permissions.bench.network.domains]', '"*" = "allow"',
               '[skills]', 'include_instructions = true']
    if os.name == 'nt':
        config += ['[windows]', 'sandbox = ' + quoted(windows_sandbox)]
    for folder in (Path.home() / '.agents/skills', Path.home() / '.codex/skills', Path('/etc/codex/skills')):
        if folder.exists():
            for installed in sorted(folder.rglob('SKILL.md')):
                config += ['[[skills.config]]', 'path = ' + quoted(installed), 'enabled = false']
    config_file = config_home / 'config.toml'
    expected = '\n'.join(config) + '\n'
    tomllib.loads(expected)
    if config_file.exists() and config_file.read_text(encoding='utf-8') != expected:
        raise ValueError('El perfil cambió: crear otra corrida; no se sobrescribe ' + str(config_file))
    config_file.write_text(expected, encoding='utf-8')
    (unicorn_home / 'unicorn.toml').write_text('[sessions]\nenabled = true\n', encoding='utf-8')
    if not (unicorn_home / 'memory/sessions.db').exists():
        seed_memory(unicorn_home, workspace)
    return environment(home, unicorn_home, path)


def audit(base, workspace, variant, env):
    problems = []
    for root in (Path(env['CODEX_HOME']).parent, workspace):
        for item in root.rglob('*'):
            if item.name in ('hooks.json', 'AGENTS.md', 'AGENTS.override.md') or item.suffix == '.rules':
                problems.append('instrucción/hook inesperado: ' + str(item))
            if item.name == 'SKILL.md':
                problems.append('skill inesperada: ' + str(item))
    for parent in workspace.parents:
        for name in ('AGENTS.md', 'AGENTS.override.md', '.agents/skills', '.codex/config.toml'):
            if (parent / name).exists():
                problems.append('instrucción de un padre: ' + str(parent / name))
    if variant == 'native' and shutil.which('unicorn', path=env['PATH']):
        problems.append('Unicorn visible en PATH nativo')
    if not Path(env['CODEX_HOME']).is_relative_to(base.parents[2]):
        problems.append('CODEX_HOME heredado')
    return problems
