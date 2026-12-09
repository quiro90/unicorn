"""Convierte eventos de Claude y ACP al formato de observación del runner."""
import json
from pathlib import Path
import subprocess
import sys


def emit(kind, **data):
    print(json.dumps(dict(type=kind, **data)), flush=True)


def plain(value):
    if isinstance(value, str):
        return value
    if isinstance(value, list):
        return '\n'.join(filter(None, (plain(part) for part in value)))
    if isinstance(value, dict):
        return plain(value.get('text') or value.get('content') or value.get('output') or value.get('stdout'))
    return ''


def tool(identity, name, args, *, done=False, output=None, failed=False, exit_code=None):
    if not isinstance(args, dict):
        args = {}
    command = args.get('command') or args.get('cmd')
    if isinstance(command, list):
        command = ' '.join(map(str, command))
    kind = 'command_execution' if command else 'web_search' if 'search' in name.lower() and 'web' in name.lower() else 'mcp_tool_call'
    item = dict(type=kind, id=identity, name=name, command=command or name, arguments=args)
    if done:
        item['exit_code'] = exit_code if isinstance(exit_code, int) else int(failed)
        if output is not None:
            item['aggregated_output'] = plain(output)
    emit('item.completed' if done else 'item.started', item=item)


def message(text):
    emit('item.completed', item=dict(type='agent_message', text=text))


def exit_code(raw):
    """El código de salida del comando, según lo que reporta el cliente.

    ACP no lo fija en un lugar único: Codex lo manda en `exitCode` y OpenCode en
    `rawOutput.metadata.exit`. Un comando denegado por el sandbox vuelve con salida
    distinta de cero y eso es lo que prueba el aislamiento.
    """
    if not isinstance(raw, dict):
        return None
    for value in (raw.get('exitCode'), raw.get('exit_code')):
        if isinstance(value, int):
            return value
    metadata = raw.get('metadata')
    if isinstance(metadata, dict) and isinstance(metadata.get('exit'), int):
        return metadata['exit']
    return None


def claude(process, prompt):
    process.stdin.write(prompt)
    process.stdin.close()
    pending = {}
    finished = False
    for line in process.stdout:
        event = json.loads(line)
        kind = event.get('type')
        if kind == 'system':
            metadata = [event.get(k) for k in ('skills', 'plugins', 'hook_name', 'hook_event', 'output')]
            if 'unicorn' in json.dumps(metadata).lower():
                emit('skill.observed')
        for part in event.get('message', {}).get('content', []) if kind in ('assistant', 'user') else []:
            if not isinstance(part, dict):
                continue
            if part.get('type') == 'tool_use':
                identity = part['id']
                pending[identity] = (part['name'], part.get('input', {}))
                tool(identity, *pending[identity])
            elif part.get('type') == 'tool_result':
                identity = part['tool_use_id']
                tool(identity, *pending.pop(identity), done=True, output=part.get('content'),
                     failed=part.get('is_error', False))
        if kind == 'result':
            if event.get('is_error') or event.get('subtype') != 'success':
                raise ValueError('Claude terminó sin completar la tarea')
            message(event.get('result', ''))
            emit('turn.completed', usage=event.get('usage'))
            finished = True
    if not finished:
        raise ValueError('Falta el resultado final de Claude')


class ACP:
    def __init__(self, process):
        self.process = process
        self.sequence = 0
        self.tools = {}
        self.answer = []

    def send(self, **packet):
        self.process.stdin.write(json.dumps(dict(jsonrpc='2.0', **packet)) + '\n')
        self.process.stdin.flush()

    def request(self, method, params):
        self.sequence += 1
        self.send(id=self.sequence, method=method, params=params)
        for line in self.process.stdout:
            packet = json.loads(line)
            incoming = packet.get('method')
            if incoming == 'session/update':
                self.update(packet['params']['update'])
            elif incoming == 'session/request_permission':
                # El proceso entero ya está encerrado por el sandbox del sistema.
                options = packet['params']['options']
                choice = next((o for o in options if o['kind'] == 'allow_once'), None)
                outcome = dict(outcome='selected', optionId=choice['optionId']) if choice else dict(outcome='cancelled')
                self.send(id=packet['id'], result=dict(outcome=outcome))
            elif incoming and 'id' in packet:
                self.send(id=packet['id'], error=dict(code=-32601, message='Unsupported client method'))
            elif not incoming and packet.get('id') == self.sequence:
                if 'error' in packet:
                    raise ValueError(f"ACP {method}: {packet['error'].get('message', 'error')}")
                return packet['result']
        raise ValueError(f'ACP terminó durante {method}')

    def update(self, update):
        kind = update['sessionUpdate']
        if kind == 'agent_message_chunk':
            self.answer.append(plain(update.get('content')))
        elif kind in ('tool_call', 'tool_call_update'):
            identity = update['toolCallId']
            first = identity not in self.tools
            current = self.tools.setdefault(identity, {})
            current.update(update)
            args = current.get('rawInput') or {}
            name = current.get('title') or current.get('kind', 'tool')
            if first:
                tool(identity, name, args)
            if current.get('status') in ('completed', 'failed'):
                raw = current.get('rawOutput')
                output = current.get('content') or raw
                code = exit_code(raw)
                tool(identity, name, args, done=True, output=output,
                     failed=current['status'] == 'failed', exit_code=code)
        elif ('hook' in kind or 'skill' in kind) and 'unicorn' in json.dumps(update).lower():
            emit('skill.observed')

    def run(self, prompt, model, effort):
        self.request('initialize', dict(protocolVersion=1, clientCapabilities={}))
        session = self.request('session/new', dict(cwd=str(Path.cwd()), mcpServers=[]))
        sid = dict(sessionId=session['sessionId'])
        options = session.get('configOptions', [])
        model_option = next((o for o in options if o.get('category') == 'model'), None)
        if model_option:
            if model_option.get('currentValue') != model:
                # El cliente devuelve las opciones del modelo nuevo: los niveles de esfuerzo
                # dependen del modelo y no del que estaba configurado por defecto.
                changed = self.request('session/set_config_option', dict(**sid, configId=model_option['id'], value=model))
                options = changed.get('configOptions') or options
        elif (session.get('models') or {}).get('currentModelId') != model:
            self.request('session/set_model', dict(**sid, modelId=model))
        thought = next((o for o in options if o.get('category') == 'thought_level'), None)
        applied, reason = 'client-default', None
        if thought:
            offered = [o.get('value') for o in (thought.get('options') or [])]
            value = effort if effort in offered else 'default'
            if value not in offered:
                value = thought.get('currentValue')
            if value != thought.get('currentValue'):
                self.request('session/set_config_option', dict(**sid, configId=thought['id'], value=value))
            applied = value
            if value != effort:
                reason = 'El modelo no ofrece el nivel de esfuerzo pedido; se usa el del cliente'
        emit('client.settings', model=model, effort=applied, effort_reason=reason)
        result = self.request('session/prompt', dict(**sid, prompt=[dict(type='text', text=prompt)]))
        if result.get('stopReason') != 'end_turn':
            raise ValueError('ACP terminó con ' + str(result.get('stopReason')))
        message(''.join(self.answer))
        emit('turn.completed', usage=result.get('usage'))


def main():
    agent, model, effort, *command = sys.argv[1:]
    prompt = sys.stdin.read()
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding='utf-8', errors='replace') as process:
        try:
            if agent == 'claude-code':
                claude(process, prompt)
                if process.wait():
                    raise ValueError('Claude terminó con error')
            else:
                ACP(process).run(prompt, model, effort)
        finally:
            if process.poll() is None:
                process.terminate()


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, KeyError, TypeError) as error:
        emit('turn.failed', error=str(error))
        sys.exit(1)
