"""Lanza cada cliente con el login de la persona, sin su configuración, dentro del sandbox del bench."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from profiles import sandbox_path


EXTERNAL = {'claude-code': 'claude', 'minimax-code': 'mcode', 'opencode': 'opencode'}
# El login guardado alcanza; si además hay una clave en el entorno, también llega al proceso.
CREDENTIALS = {'claude-code': ('ANTHROPIC_API_KEY', 'CLAUDE_CODE_OAUTH_TOKEN'),
               'minimax-code': ('MINIMAX_API_KEY', 'ANTHROPIC_API_KEY', 'OPENAI_API_KEY'),
               'opencode': ('ANTHROPIC_API_KEY', 'OPENAI_API_KEY', 'MINIMAX_API_KEY',
                            'GOOGLE_GENERATIVE_AI_API_KEY', 'GEMINI_API_KEY', 'OPENROUTER_API_KEY')}
# El home real da el login; estas variables lo ubican en cada sistema.
PERSONAL = ('HOME', 'USERPROFILE', 'APPDATA', 'LOCALAPPDATA', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME')
# Lo que el adaptador pasa a cada cliente; una versión que no lo anuncia no se mide.
FLAGS = {'claude-code': ('--output-format', '--setting-sources', 'append-system-prompt', '--no-session-persistence',
                         '--effort', '--strict-mcp-config', '--disable-slash-commands', '--permission-mode'),
         'minimax-code': ('--model', '--append-system-prompt-file', 'acp'),
         'opencode': ('acp',)}


def executable(agent, override):
    name = override or EXTERNAL.get(agent, agent)
    path = shutil.which(name) or (shutil.which('opencode2') if agent == 'opencode' and not override else None)
    if not path:
        raise ValueError(f'Falta {name} en PATH. Indicá --client con la ruta instalada.')
    path = Path(path).resolve()
    if agent in EXTERNAL and path.suffix.lower() in ('.cmd', '.bat', '.ps1'):
        entries = {'minimax-code': '@minimax-ai/code/cli.js', 'opencode': '@opencode-ai/cli/bin/opencode2.exe',
                   'claude-code': '@anthropic-ai/claude-code/cli.js'}
        path = path.parent / 'node_modules' / entries[agent]
        if not path.is_file():
            raise ValueError('Indicá --client con el ejecutable real o el punto de entrada JS instalado.')
    return str(path)


def launcher(state):
    path = state['client']
    if Path(path).suffix == '.js':
        return [executable('node', None), path]
    return [path]


def filesystem_permissions(state, home, personal, command):
    """Permisos del sandbox que suma el cliente: lee su ejecutable y escribe donde guarda estado.

    El home real guarda el login y el estado del cliente; el repo y Unicorn siguen denegados.
    El directorio del caso ya viene en escritura desde el perfil (`profiles.prepare`).
    """
    extra = {sandbox_path(p): 'read' for p in command}
    if state['client'].endswith('.js'):
        extra[sandbox_path(Path(state['client']).parent)] = 'read'
    extra[sandbox_path(home)] = 'write'
    extra[sandbox_path(personal)] = 'write'
    return extra


def shell():
    """El intérprete que el cliente usa para la terminal, o None para dejar el suyo.

    En Windows se fija el PowerShell del sistema: el de la Store no se puede lanzar dentro del
    sandbox (EPERM por ruta MSIX) y el del sistema conserva el directorio de trabajo del caso.
    En Linux y macOS el cliente usa su intérprete de siempre.
    """
    if os.name != 'nt':
        return None
    return str(Path(os.environ.get('SystemRoot', r'C:\Windows'), 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe'))


def check(state):
    agent = state['agent']
    help_text = subprocess.run([*launcher(state), '--help'], capture_output=True, text=True,
                               encoding='utf-8', errors='replace', timeout=10).stdout
    missing = [flag for flag in FLAGS[agent] if flag not in help_text]
    if missing:
        raise ValueError(f'Cliente no soportado: {agent} no anuncia ' + ', '.join(missing))


def git_bash():
    # En Windows, Claude Code corre su terminal con Git Bash; el bash.exe de System32 es WSL.
    git = shutil.which('git')
    if os.name != 'nt' or not git:
        return None
    candidate = Path(git).resolve().parent.parent / 'bin' / 'bash.exe'
    return candidate if candidate.is_file() else None


def client_version(state):
    return subprocess.check_output([*launcher(state), '--version'], text=True, timeout=10).strip()


def session(state, workspace, base, variant, profile, filesystem):
    agent = state['agent']
    home = Path(tempfile.mkdtemp(prefix='session-', dir=base)).resolve()
    temp = home / 'tmp'
    temp.mkdir()
    # Se usa el login de todos los días. Lo que podría contaminar (settings, hooks, skills, MCP,
    # instrucciones) se apaga con flags de cada cliente, y el control del inicio lo verifica.
    env = dict(profile, TEMP=str(temp), TMP=str(temp), TMPDIR=str(temp))
    env.update({key: os.environ[key] for key in PERSONAL + CREDENTIALS[agent] if key in os.environ})
    personal = Path(os.environ.get('USERPROFILE') or os.environ.get('HOME') or Path.home()).resolve()
    command = launcher(state)
    extra = filesystem_permissions(state, home, personal, command)
    guide = home / 'unicorn-guide.md'
    if variant == 'unicorn':
        guide.write_text(state['skill'], encoding='utf-8')
    if agent == 'claude-code':
        bash = git_bash()
        if bash:
            env['CLAUDE_CODE_GIT_BASH_PATH'] = str(bash)
            extra[sandbox_path(bash.parent.parent)] = 'read'
        command += ['-p', '--model', state['model'], '--effort', state['effort'], '--verbose',
                    '--output-format', 'stream-json', '--no-session-persistence',
                    '--setting-sources', '', '--strict-mcp-config', '--disable-slash-commands',
                    '--permission-mode', 'bypassPermissions']
        if variant == 'unicorn':
            command += ['--append-system-prompt-file', str(guide)]
    elif agent == 'minimax-code':
        command += ['--model', state['model']]
        if variant == 'unicorn':
            command += ['--append-system-prompt-file', str(guide)]
        command += ['acp']
    else:
        config = {'instructions': [str(guide)] if variant == 'unicorn' else [], 'autoupdate': False}
        if shell():
            config['shell'] = shell()
        # La configuración global (plugins, instrucciones) vive en XDG_CONFIG_HOME; el login, en XDG_DATA_HOME.
        # Sin esta variable el cliente busca opencode.json/.opencode subiendo hasta la raíz del disco y el
        # sandbox corta el recorrido con EPERM: la sesión no abre. El bench tampoco quiere configuración
        # de proyecto fuera del corpus.
        env.update(XDG_CONFIG_HOME=str(home / 'config'), OPENCODE_CONFIG_CONTENT=json.dumps(config), OPENCODE_DISABLE_AUTOUPDATE='1',
                   OPENCODE_DISABLE_CLAUDE_CODE='1', OPENCODE_DISABLE_EXTERNAL_SKILLS='1',
                   OPENCODE_DISABLE_PROJECT_CONFIG='1')
        command += ['acp']
    sandbox = [state['sandbox_client'], 'sandbox', '-P', 'bench', '-C', str(workspace),
               '-c', filesystem(env, extra), '--', *command]
    bridge = Path(__file__).with_name('client_events.py')
    return [sys.executable, '-X', 'utf8', str(bridge), agent, state['model'], state['effort'], *sandbox], env
