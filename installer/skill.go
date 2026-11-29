package main

import (
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"strings"
)

// skillTemplateName es la plantilla dentro del payload; el script de
// compilación la copia de skills/unicorn/SKILL.md.
const skillTemplateName = "SKILL.md"

// skillFolder es la carpeta de la skill dentro de la carpeta de skills del cliente.
const skillFolder = "unicorn"

// marker es el comentario HTML que cierra las líneas de la plantilla que
// dependen del motor (<!-- engine: any|none|potion|qwen -->) o de los otros
// MCP (<!-- sources: mcp -->).
var marker = regexp.MustCompile(`\s*<!-- (engine|sources): (\w+) -->\s*$`)

// webPlaceholder se reemplaza por los nombres de las fuentes web activas.
const webPlaceholder = "{{web_sources}}"

// renderSkill genera el texto de la skill para el plan: conserva las líneas sin
// marcador y las cuyo marcador se cumple (`any` siempre; si no, el motor elegido
// o los otros MCP activos), y quita los marcadores.
func renderSkill(template string, plan Plan) (string, error) {
	webSources := strings.Join(plan.webSources(), ", ")
	var out strings.Builder
	for line := range strings.Lines(template) {
		body := strings.TrimRight(line, "\r\n")
		match := marker.FindStringSubmatch(body)
		if match == nil {
			out.WriteString(strings.ReplaceAll(line, webPlaceholder, webSources))
			continue
		}
		keep, err := plan.keepsLine(match[1], match[2])
		if err != nil {
			return "", err
		}
		if keep {
			out.WriteString(strings.ReplaceAll(strings.TrimSuffix(body, match[0]), webPlaceholder, webSources) + "\n")
		}
	}
	return out.String(), nil
}

// keepsLine dice si una línea marcada `<!-- kind: value -->` va en la skill del plan.
func (plan Plan) keepsLine(kind, value string) (bool, error) {
	switch kind + ": " + value {
	case "engine: any":
		return true, nil
	case "engine: " + string(engineNone), "engine: " + string(enginePotion), "engine: " + string(engineQwen):
		return Engine(value) == plan.Engine, nil
	case "sources: mcp":
		return plan.OtherMCP, nil
	}
	return false, fmt.Errorf("marcador %s desconocido %q en la plantilla de la skill", kind, value)
}

// skillTarget es una carpeta de skills y el primer cliente que la usa.
type skillTarget struct{ root, client string }

// skillTargets devuelve las carpetas de skills del plan, sin repetir las que
// comparten varios clientes, y los clientes sin carpeta en el alcance elegido.
func skillTargets(plan Plan, env environment) (targets []skillTarget, unsupported []string) {
	seen := map[string]bool{}
	for _, client := range plan.Clients {
		roots := []string{filepath.Join(plan.Project, filepath.FromSlash(client.ProjectSkills))}
		if plan.Scope == scopeUser {
			roots = env.userSkillRoots(client, plan.ClaudeProfiles)
		}
		if len(roots) == 0 {
			unsupported = append(unsupported, client.Name)
		}
		for _, root := range roots {
			if !seen[root] {
				seen[root] = true
				targets = append(targets, skillTarget{root, client.Name})
			}
		}
	}
	return targets, unsupported
}

// installSkills genera la skill según el motor y las fuentes del plan, y la instala para cada
// cliente del plan; no hace nada si plan.Skill es false. Reemplaza solo
// unicorn/SKILL.md y deja las demás skills de la carpeta.
func installSkills(plan Plan, env environment, ui UI) error {
	if !plan.Skill {
		return nil
	}
	text := ui.Lang().text
	content, err := generateSkill(env.payload, plan)
	if err != nil {
		return err
	}
	targets, unsupported := skillTargets(plan, env)
	if len(unsupported) > 0 {
		ui.Warn(fmt.Sprintf(text("Sin carpeta de skills de usuario documentada, se omite la skill para: %s.", "No documented user skills folder, skipping the skill for: %s."), strings.Join(unsupported, ", ")))
	}
	for _, target := range targets {
		path, err := writeSkill(target.root, content)
		if err != nil {
			return fmt.Errorf("no se pudo escribir la skill en %s: %w", target.root, err)
		}
		ui.Info(fmt.Sprintf(text("Skill instalada en %s", "Skill installed at %s"), path))
		if err := recordInstallation(env, plan, target.client, kindSkill, path); err != nil {
			return err
		}
	}
	return nil
}

// generateSkill lee la plantilla del payload y la adapta al plan.
func generateSkill(payload fs.FS, plan Plan) (string, error) {
	template, err := fs.ReadFile(payload, skillTemplateName)
	if err != nil {
		return "", fmt.Errorf("este instalador no incluye la plantilla de la skill (payload/%s): compílalo con installer/scripts/build.ps1", skillTemplateName)
	}
	return renderSkill(string(template), plan)
}

// writeSkill escribe <root>/unicorn/SKILL.md y devuelve su ruta.
func writeSkill(root, content string) (string, error) {
	dir := filepath.Join(root, skillFolder)
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return "", err
	}
	path := filepath.Join(dir, "SKILL.md")
	err := writeAtomic(path, 0o644, func(file *os.File) error {
		_, err := file.WriteString(content)
		return err
	})
	return path, err
}
