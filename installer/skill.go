package main

import (
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
)

// skillFileName es la skill dentro del payload; el script de compilación la copia de
// skills/unicorn/SKILL.md. Se instala tal cual: su cuerpo es la guía que da el hook al iniciar sesión.
const skillFileName = "SKILL.md"

// skillFolder es la carpeta de la skill dentro de la carpeta de skills del cliente.
const skillFolder = "unicorn"

// skillTarget es una carpeta de skills y los clientes del plan que la usan.
type skillTarget struct {
	root    string
	clients []string
}

// skillTargets devuelve las carpetas de skills de usuario de los clientes del plan (todos la
// reciben, tengan o no hook), sin repetir las que comparten varios clientes, y los clientes
// sin una carpeta de usuario documentada.
func skillTargets(plan Plan, env environment) (targets []skillTarget, unsupported []string) {
	index := map[string]int{}
	for _, client := range plan.Clients {
		roots := env.userSkillRoots(client, plan.profiles())
		if len(roots) == 0 {
			unsupported = append(unsupported, client.Name)
		}
		for _, root := range roots {
			if i, ok := index[root]; ok {
				targets[i].clients = append(targets[i].clients, client.Name)
				continue
			}
			index[root] = len(targets)
			targets = append(targets, skillTarget{root, []string{client.Name}})
		}
	}
	return targets, unsupported
}

// installSkills instala la skill del payload para cada cliente del plan y devuelve los
// archivos escritos. Reemplaza solo unicorn/SKILL.md y deja las demás skills de la carpeta.
func installSkills(plan Plan, env environment, ui UI) ([]string, error) {
	text := ui.Lang().text
	targets, unsupported := skillTargets(plan, env)
	if len(targets) == 0 && len(unsupported) == 0 {
		return nil, nil
	}
	content, err := readSkill(env.payload, ui.Lang())
	if err != nil {
		return nil, err
	}
	if len(unsupported) > 0 {
		ui.Warn(fmt.Sprintf(text("Sin carpeta de skills de usuario documentada, se omite la skill para: %s.", "No documented user skills folder, skipping the skill for: %s."), strings.Join(unsupported, ", ")))
	}
	var installed []string
	for _, target := range targets {
		path, err := writeSkill(target.root, content)
		if err != nil {
			return installed, fmt.Errorf(text("no se pudo escribir la skill en %s: %w", "could not write the skill to %s: %w"), target.root, err)
		}
		ui.Info(fmt.Sprintf(text("Skill instalada en %s", "Skill installed at %s"), path))
		installed = append(installed, path)
		// una entrada por cliente: si no, al reabrir la ventana solo el primero se vería elegido
		for _, client := range target.clients {
			if err := recordInstallation(env, client, kindSkill, path); err != nil {
				return installed, err
			}
		}
	}
	return installed, nil
}

// readSkill lee la skill del payload.
func readSkill(payload fs.FS, lang language) (string, error) {
	data, err := fs.ReadFile(payload, skillFileName)
	if err != nil {
		return "", fmt.Errorf(lang.text("este instalador no incluye la skill (payload/%s): compílalo con unicorn_build.ps1 o unicorn_build.sh",
			"this installer does not include the skill (payload/%s): build it with unicorn_build.ps1 or unicorn_build.sh"), skillFileName)
	}
	return string(data), nil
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
