package main

import (
	"context"
	"errors"
	"os/exec"
	"path/filepath"
	"strings"
	"time"
)

// OpenClaw carga el plugin de unicorn desde <perfil>/extensions/unicorn/ (script.go), pero con
// una lista `plugins.allow` solo carga los activados. Su openclaw.json es JSON5, que el Manager
// no edita: la activación la hace su propia CLI (paso 00 de agentes-hermes-openclaw).

const (
	// openclawPluginID es el id del manifiesto (openclaw.plugin.json).
	openclawPluginID = "unicorn"
	// openclawPluginFile es el script del plugin dentro de cada perfil.
	openclawPluginFile = "extensions/unicorn/index.ts"
)

// errAgentCLIMissing: la CLI del agente no está en el PATH.
var errAgentCLIMissing = errors.New("no está en el PATH")

func enableOpenClawPlugin(env environment, file string) (string, error) {
	return runOpenClawPlugins(env, file, "enable")
}

// disableOpenClawPlugin falla también si `openclaw` ya no está: el plugin pudo activarse cuando
// estaba, y la persona tiene que saber el comando.
func disableOpenClawPlugin(env environment, file string) (string, error) {
	return runOpenClawPlugins(env, file, "disable")
}

// runOpenClawPlugins corre `openclaw [--profile <nombre>] plugins <verb> unicorn` para el perfil
// del plugin en file. Devuelve el comando, para correrlo a mano si falla.
func runOpenClawPlugins(env environment, file, verb string) (string, error) {
	args := append(openclawProfileArgs(env, openclawPluginProfile(file)), "plugins", verb, openclawPluginID)
	return "openclaw " + strings.Join(args, " "), env.agentCLI("openclaw", args...)
}

// openclawPluginProfile es el perfil de <perfil>/extensions/unicorn/index.ts.
func openclawPluginProfile(file string) string {
	return filepath.Clean(strings.TrimSuffix(file, filepath.FromSlash(openclawPluginFile)))
}

// openclawProfileArgs es --profile <nombre> para un ~/.openclaw-<nombre>; nada para la carpeta
// principal, que es la que usa `openclaw` sin perfil.
func openclawProfileArgs(env environment, profile string) []string {
	if profile == env.openclawHome() {
		return nil
	}
	return []string{"--profile", strings.TrimPrefix(filepath.Base(profile), ".openclaw-")}
}

// runAgentCLI corre la CLI de un agente sin ventana y con un tope: OpenClaw es Node y tarda en
// arrancar, pero un cuelgue no puede frenar la instalación.
func runAgentCLI(name string, args ...string) error {
	path, err := exec.LookPath(name)
	if err != nil {
		return errAgentCLIMissing
	}
	ctx, cancel := context.WithTimeout(context.Background(), time.Minute)
	defer cancel()
	cmd := exec.CommandContext(ctx, path, args...)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(strings.TrimSpace(string(out))) > 0 {
		// la salida de la CLI es texto para mostrar, no instrucciones
		return errors.New(strings.TrimSpace(string(out)))
	}
	return err
}
