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

from scenarios import REPO, case_siblings, seed_memory


INHERITED = ('AGENTS.md', 'AGENTS.override.md', '.agents/skills', '.codex/config.toml',
             'CLAUDE.md', 'CLAUDE.local.md', '.claude', 'opencode.json', 'opencode.jsonc', '.opencode')


def sandbox_path(path):
    """La ruta como la resuelve el sandbox: absoluta y con el separador del sistema.

    En formato POSIX el sandbox de Windows no la resuelve y deja el subtree sin permisos de
    directorio; una misma carpeta escrita de dos formas daría dos claves distintas.
    """
    return str(Path(path).resolve())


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
    for name in ('blink-code-16m', 'blink-multilingual-64m'):
        for filename in ('config.json', 'model.safetensors', 'tokenizer.json'):
            if not (models / name / filename).is_file():
                raise ValueError('Falta el recurso instalado ' + name + '/' + filename + '; usá el Manager antes de medir (no se descarga automáticamente)')
    # Los hardlinks comparten solo Blink sin copiar bytes ni introducir junctions.
    for item in [p for name in ('blink-code-16m', 'blink-multilingual-64m') for p in (models / name).rglob('*')]:
        target_model = home / 'models' / item.relative_to(models)
        if not target_model.resolve().is_relative_to(home.resolve()):
            raise ValueError('El almacén de modelos contiene un enlace externo inesperado')
        if item.is_dir():
            target_model.mkdir(parents=True, exist_ok=True)
        elif item.is_file():
            target_model.parent.mkdir(parents=True, exist_ok=True)
            if target_model.exists():
                if not os.path.samefile(item, target_model):
                    raise ValueError('Un recurso de prueba fue sustituido')
                continue
            try:
                os.link(item, target_model)
            except OSError as error:
                raise ValueError('Para compartir modelos sin copiarlos, elegí --work-root en el mismo volumen de Unicorn') from error
    return str(target), models


def web_settings(binary):
    source = Path(os.environ.get('UNICORN_HOME', Path(binary).parent.parent))
    result = {'web': {}, 'apis': {}}
    config = source / 'unicorn.toml'
    if config.exists():
        result['web'] = tomllib.loads(config.read_text(encoding='utf-8')).get('web', {})
        allowed = {'language', 'candidates', 'timeout_secs', 'page_bytes', 'content_tokens', 'footer_tokens',
                   'top', 'suggestions', 'answer_tokens', 'answer_top', 'answer_suggestions', 'answer_content_tokens'}
        if set(result['web']) - allowed:
            raise ValueError('Configuración web no reconocida; revisar antes de medir')
    # apis.toml solo admite ids, modelos y URLs sin credenciales.
    apis = source / 'apis.toml'
    if apis.exists():
        data = tomllib.loads(apis.read_text(encoding='utf-8'))
        for provider, options in data.items():
            if not isinstance(options, dict) or set(options) - {'model', 'url'}:
                raise ValueError('apis.toml contiene campos no permitidos para el bench')
            for key, value in options.items():
                if key == 'url':
                    url = urlsplit(value)
                    if url.username or url.password or url.query or url.fragment:
                        raise ValueError('El bench requiere URL de API sin credenciales ni query')
        result['apis'] = data
    return result


def write_settings(home, settings):
    lines = ['[sessions]', 'enabled = true', '[web]']
    lines += [key + ' = ' + json.dumps(value, ensure_ascii=False) for key, value in settings.get('web', {}).items()]
    (home / 'unicorn.toml').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    lines = []
    for provider, options in settings.get('apis', {}).items():
        lines.append('[' + quoted(provider) + ']')
        lines.extend(key + ' = ' + quoted(value) for key, value in options.items())
    (home / 'apis.toml').write_text('\n'.join(lines) + '\n', encoding='utf-8')


def prepare(base, workspace, variant, unicorn, skill, denied, effort, auth_base=None, windows_sandbox='mxc',
            real=False, settings=None, work_root=None):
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
        '[features]', 'plugins = false', 'remote_plugin = false',
        '[history]', 'persistence = "none"', '[skills.bundled]', 'enabled = false',
        '[memories]', 'generate_memories = false', 'use_memories = false',
        '[shell_environment_policy]', 'inherit = "all"', 'experimental_use_profile = false',
        '[permissions.bench.filesystem]',
    ]
    if variant == 'unicorn':
        config.insert(0, 'developer_instructions = ' + quoted(skill.decode('utf-8')))
    # La tabla de permisos se arma en un solo diccionario: una ruta repetida rompe el TOML.
    table = {':root': 'deny', ':minimal': 'read', ':tmpdir': 'deny', ':slash_tmp': 'deny'}
    # Las herramientas necesitan sus bibliotecas, pero no el checkout ni otros casos.
    roots = {sandbox_path(Path(sys.executable).parent)}
    for tool in ('python', 'python3', 'node', 'pwsh', 'powershell', 'bash'):
        executable = shutil.which(tool)
        if executable:
            folder = Path(executable).resolve().parent
            if folder not in (Path.home(), REPO) and folder.parent != folder:
                roots.add(sandbox_path(folder))
    if Path(unicorn).is_file():
        roots.add(sandbox_path(Path(unicorn).parent))
    for root in sorted(roots):
        table[root] = 'read'
    # El checkout y lo que el runner marca como cerrado quedan denegados; el corpus se vuelve a abrir abajo.
    for item in [REPO, *denied]:
        table[sandbox_path(item)] = 'deny'
    # Las credenciales se reutilizan por perfil; la memoria se abre solo por sesión.
    table[sandbox_path((auth_base or base).parent)] = 'deny'
    if variant == 'native':
        for name in (Path(unicorn).name, 'unicorn', 'unicorn.exe', 'unicorn.cmd', 'unicorn.bat'):
            table[sandbox_path(Path(unicorn).parent / name)] = 'deny'
        # El almacén del perfil nativo tiene la memoria sembrada: sin Unicorn no hay de dónde
        # sacarla. La sesión no lo reabre (`run.filesystem_override` respeta esta negación).
        table[sandbox_path(unicorn_home)] = 'deny'
    if work_root:
        # La raíz de trabajo se concede en lectura: el sandbox de Windows solo resuelve el
        # directorio de trabajo si toda la cadena de ancestros está concedida. Lo que esté
        # denegado por debajo (la corrida, la caché, los logins) sigue cerrado.
        table[sandbox_path(work_root)] = 'read'
    # El directorio del caso se abre en escritura para todos los agentes: el runtime de un
    # cliente entra a él al arrancar y el sandbox de Windows lo rechaza (EPERM) en solo lectura.
    table[sandbox_path(workspace)] = 'write'
    # El material de los otros casos y de la otra variante no se puede leer desde el perfil.
    for other in case_siblings(workspace):
        table[sandbox_path(other)] = 'deny'
    config += [quoted(key) + ' = ' + quoted(value) for key, value in table.items()]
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
    # El login vive en el keyring y se conserva entre corridas; la configuración se rehace en cada una
    # y cada intento guarda su hash.
    config_file.write_text(expected, encoding='utf-8')
    write_settings(unicorn_home, settings or {})
    if not (unicorn_home / 'memory/sessions.db').exists():
        seed_memory(unicorn_home, workspace)
    return environment(home, unicorn_home, path)


def audit(base, workspace, variant, env):
    problems = []
    config_home = Path(env['CODEX_HOME'])
    config = tomllib.loads((config_home / 'config.toml').read_text(encoding='utf-8'))
    features = config.get('features', {})
    plugins_disabled = features.get('plugins') is False and features.get('remote_plugin') is False
    plugin_cache = config_home / 'plugins' / 'cache'
    for root in (config_home.parent, workspace):
        for item in root.rglob('*'):
            # El login reutilizado puede conservar plugins de una corrida anterior.
            if plugins_disabled and item.is_relative_to(plugin_cache):
                continue
            if item.name in ('hooks.json', 'AGENTS.md', 'AGENTS.override.md', 'CLAUDE.md', 'CLAUDE.local.md') or item.suffix == '.rules':
                problems.append('instrucción/hook inesperado: ' + str(item))
            if item.name == 'SKILL.md':
                problems.append('skill inesperada: ' + str(item))
    # Cada cliente sube por los padres buscando sus instrucciones; cualquiera contaminaría el perfil nativo.
    for parent in workspace.parents:
        for name in INHERITED:
            if (parent / name).exists():
                problems.append('instrucción de un padre: ' + str(parent / name))
    if variant == 'native' and shutil.which('unicorn', path=env['PATH']):
        problems.append('Unicorn visible en PATH nativo')
    # base = raíz/profiles/<corrida>/<caso>/<variante>: el home de Codex debe colgar de la raíz de trabajo.
    if not config_home.is_relative_to(base.parents[3]):
        problems.append('CODEX_HOME heredado')
    return problems
