// unicorn: Pi extension written by Unicorn Manager (replaced on reinstall, deleted on uninstall).
//
// Routes Pi's shell reads through `unicorn`, shrinks large shell output and adds the Unicorn
// guide to the system prompt. Every decision is made by `unicorn hook <event> --agent pi`; on any
// error, timeout or empty answer the tool runs unchanged.
import { spawn } from "node:child_process";

const UNICORN: string = __UNICORN_BIN__;
const TIMEOUT_MS = 5000;
const SHELLS = new Set(["bash", "powershell"]);
const SEARCHES = new Set(["grep", "find", "ls"]);

// ask sends the event to `unicorn hook` and resolves to its JSON answer, or undefined.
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
			child = spawn(UNICORN, ["hook", hook, "--agent", "pi"], {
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

export default function (pi: any) {
	let guide: string | undefined;

	pi.on("session_start", async (_event: any, ctx: any) => {
		const answer = await ask("session-start", { cwd: ctx.cwd });
		guide = answer?.hookSpecificOutput?.additionalContext;
	});

	// The same text on every run keeps the prompt cache; a message would be stored in each session.
	pi.on("before_agent_start", async (event: any) => {
		if (guide) return { systemPrompt: `${event.systemPrompt}\n\n${guide}` };
	});

	pi.on("tool_call", async (event: any, ctx: any) => {
		const tool = event.toolName;
		if (!SHELLS.has(tool) && !SEARCHES.has(tool)) return;
		const answer = await ask("pre-tool", { tool_name: tool, tool_input: event.input, cwd: ctx.cwd }, ctx.signal);
		const output = answer?.hookSpecificOutput;
		if (output?.permissionDecision === "deny") return { block: true, reason: output.permissionDecisionReason };
		const command = output?.updatedInput?.command;
		if (SHELLS.has(tool) && typeof command === "string") event.input.command = command;
	});

	pi.on("tool_result", async (event: any, ctx: any) => {
		if (!SHELLS.has(event.toolName) || event.isError || !Array.isArray(event.content)) return;
		if (event.content.some((part: any) => part?.type !== "text")) return;
		const response: Record<string, string> = { stdout: event.content.map((part: any) => part.text).join("") };
		// Pi cuts large output and keeps the full one in a file; Unicorn reads it from there.
		if (typeof event.details?.fullOutputPath === "string") response.persistedOutputPath = event.details.fullOutputPath;
		const answer = await ask(
			"post-tool",
			{ tool_name: event.toolName, tool_input: event.input, cwd: ctx.cwd, tool_response: response },
			ctx.signal,
		);
		const text = answer?.hookSpecificOutput?.updatedToolOutput?.stdout;
		if (typeof text === "string") return { content: [{ type: "text", text }] };
	});
}
