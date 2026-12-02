package main

import (
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// skillFileName es la skill dentro del payload; el script de compilación la copia de
// skills/unicorn/SKILL.md. Se instala tal cual: es el mismo texto que describe el MCP.
const skillFileName = "SKILL.md"

// skillFolder es la carpeta de la skill dentro de la carpeta de skills del cliente.
const skillFolder = "unicorn"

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

// installSkills instala la skill del payload para cada cliente del plan; no hace nada si
// plan.Skill es false. Reemplaza solo unicorn/SKILL.md y deja las demás skills de la carpeta.
func installSkills(plan Plan, env environment, ui UI) error {
	if !plan.Skill {
		return nil
	}
	text := ui.Lang().text
	content, err := readSkill(env.payload)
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

// readSkill lee la skill del payload.
func readSkill(payload fs.FS) (string, error) {
	data, err := fs.ReadFile(payload, skillFileName)
	if err != nil {
		return "", fmt.Errorf("este instalador no incluye la skill (payload/%s): compílalo con installer/scripts/build.ps1", skillFileName)
	}
	return string(data), nil
}

// skillBody es la skill sin su frontmatter (`---` … `---`).
func skillBody(skill string) string {
	rest, ok := strings.CutPrefix(skill, "---")
	if !ok {
		return skill
	}
	if _, body, ok := strings.Cut(rest, "\n---"); ok {
		return strings.TrimLeft(strings.TrimPrefix(body, "-"), "\r\n")
	}
	return skill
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
