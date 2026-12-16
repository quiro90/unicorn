// unicorn: OpenClaw plugin written by Unicorn Manager (replaced on reinstall, deleted on uninstall).
//
// Fino a propósito: arma el evento al estilo Claude Code, `unicorn hook <evento> --agent
// openclaw` decide y acá solo se aplica la respuesta. Así las reglas y sus tests quedan en Rust.
// Ante un error, una demora o una respuesta vacía la herramienta corre como estaba.
import { spawn } from "node:child_process";

const UNICORN: string = __UNICORN_BIN__;
const TIMEOUT_MS = 5000;
const TOOLS = ["exec", "grep", "find", "ls", "web_search", "web_fetch"];

// ask manda el evento a `unicorn hook` sin shell (una ruta con espacios sirve tal cual) y
// resuelve su respuesta JSON, o undefined.
function ask(hook: string, event: unknown, signal?: AbortSignal): Promise<any> {
	return new Promise((resolve) => {
		let done = false;
		let timer: ReturnType<typeof setTimeout> | undefined;
		const finish = (value: any) => {
			if (done) return;
			done = true;
			if (timer) clearTimeout(timer);
			resolve(value);
		};
		let child: ReturnType<typeof spawn>;
		try {
			child = spawn(UNICORN, ["hook", hook, "--agent", "openclaw"], {
				stdio: ["pipe", "pipe", "ignore"],
				windowsHide: true,
				signal,
			});
		} catch {
			finish(undefined);
			return;
		}
		timer = setTimeout(() => {
			child.kill();
			finish(undefined);
		}, TIMEOUT_MS);
		let out = "";
		child.on("error", () => finish(undefined));
		child.stdout?.setEncoding("utf8");
		child.stdout?.on("data", (chunk: string) => {
			out += chunk;
		});
		child.on("close", () => {
			try {
				finish(out.trim() ? JSON.parse(out) : undefined);
			} catch {
				finish(undefined);
			}
		});
		child.stdin?.on("error", () => {});
		child.stdin?.end(JSON.stringify(event));
	});
}

export default function register(api: any) {
	// la guía se pide una vez por sesión y se repite igual: el texto estable no rompe la caché
	// del prompt
	const guides = new Map<string, string | null>();

	api.on(
		"before_tool_call",
		async (event: any, ctx: any) => {
			// el matcher ya filtra; esto cubre una versión que lo ignore
			if (!TOOLS.includes(event?.toolName)) return;
			const params = event.params ?? {};
			const cwd = typeof params.workdir === "string" ? params.workdir : process.cwd();
			const answer = await ask("pre-tool", { tool_name: event.toolName, tool_input: params, cwd }, ctx?.signal);
			const output = answer?.hookSpecificOutput;
			if (output?.permissionDecision === "deny") return { block: true, blockReason: output.permissionDecisionReason };
			const command = output?.updatedInput?.command;
			if (event.toolName === "exec" && typeof command === "string") return { params: { ...params, command } };
		},
		{ matcher: TOOLS },
	);

	// pide plugins.entries.unicorn.hooks.allowConversationAccess, que da la persona; sin eso
	// OpenClaw no registra este hook y la reescritura sigue igual
	api.on("before_prompt_build", async (_event: any, ctx: any) => {
		const key = String(ctx?.sessionKey ?? "");
		if (!guides.has(key)) {
			const answer = await ask("session-start", { cwd: process.cwd() });
			guides.set(key, answer?.hookSpecificOutput?.additionalContext ?? null);
		}
		const guide = guides.get(key);
		if (guide) return { appendSystemContext: guide };
	});
}
