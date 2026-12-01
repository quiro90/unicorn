package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// kindAgents es el bloque de unicorn dentro del AGENTS.md de un proyecto.
const kindAgents = "agents"

const (
	agentsStart = "<!-- unicorn:start -->"
	agentsEnd   = "<!-- unicorn:end -->"
)

// agentsBlock es lo que el agente ve siempre: cuándo usar Unicorn, el flujo y cuándo
// parar. Dice lo mismo que las instrucciones del servidor MCP y la skill, en 5 líneas.
const agentsBlock = `## Unicorn (code search)
- ` + "`unicorn search \"<words>\"`" + ` locates code and docs: ranked, grep-like hits (` + "`path:line`" + ` + the matching line). Best for concepts without an exact name, many matches, big files or an unknown area; ` + "`unicorn def`/`unicorn refs <Name>`" + ` for an exact identifier.
- Then ` + "`unicorn read path:a-b`" + ` just the part you need. A hit's ` + "`path:line`" + ` is citable as is.
- Stop when you have the value and its ` + "`file:line`" + `. A 2nd ` + "`EMPTY`" + ` in a task = no evidence; ` + "`WEAK`" + ` hits are not evidence.`

// agentsFile es el AGENTS.md del proyecto del plan.
func agentsFile(plan Plan) string { return filepath.Join(plan.Project, "AGENTS.md") }

// installAgents agrega (o actualiza) el bloque de unicorn en AGENTS.md del proyecto, entre
// marcadores; el resto del archivo no se toca. Solo con alcance de proyecto y si se pidió.
func installAgents(plan Plan, env environment, ui UI) error {
	if !plan.Agents || plan.Scope != scopeProject {
		return nil
	}
	text := ui.Lang().text
	file := agentsFile(plan)
	current, err := os.ReadFile(file)
	if err != nil && !os.IsNotExist(err) {
		return err
	}
	updated := withAgentsBlock(string(current))
	if err := writeAtomic(file, 0o644, func(out *os.File) error {
		_, err := out.WriteString(updated)
		return err
	}); err != nil {
		return fmt.Errorf("no se pudo escribir %s: %w", file, err)
	}
	ui.Info(fmt.Sprintf(text("Bloque de unicorn en %s", "Unicorn block in %s"), file))
	return recordInstallation(env, plan, "", kindAgents, file)
}

// withAgentsBlock reemplaza el bloque entre marcadores o lo agrega al final.
func withAgentsBlock(content string) string {
	block := agentsStart + "\n" + agentsBlock + "\n" + agentsEnd + "\n"
	if rest, ok := withoutAgentsBlock(content); ok {
		content = rest
	}
	content = strings.TrimRight(content, "\n")
	if content == "" {
		return block
	}
	return content + "\n\n" + block
}

// withoutAgentsBlock quita el bloque entre marcadores; ok = había uno.
func withoutAgentsBlock(content string) (string, bool) {
	start := strings.Index(content, agentsStart)
	end := strings.Index(content, agentsEnd)
	if start < 0 || end < start {
		return content, false
	}
	end += len(agentsEnd)
	if end < len(content) && content[end] == '\n' {
		end++
	}
	rest := strings.TrimRight(content[:start], "\n")
	if tail := content[end:]; tail != "" {
		rest += "\n\n" + strings.TrimLeft(tail, "\n")
	}
	return rest, true
}

// removeAgentsBlock quita el bloque de AGENTS.md; si el archivo queda vacío, lo borra.
func removeAgentsBlock(file string) error {
	data, err := os.ReadFile(file)
	if os.IsNotExist(err) {
		return nil
	}
	if err != nil {
		return err
	}
	rest, ok := withoutAgentsBlock(string(data))
	if !ok {
		return nil
	}
	if strings.TrimSpace(rest) == "" {
		return os.Remove(file)
	}
	return writeAtomic(file, 0o644, func(out *os.File) error {
		_, err := out.WriteString(strings.TrimRight(rest, "\n") + "\n")
		return err
	})
}
