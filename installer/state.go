package main

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
)

// State es la foto de la instalación para la ventana.
type State struct {
	Installed      bool            `json:"installed"`
	ManagerVersion string          `json:"managerVersion"`
	Language       string          `json:"language"`
	Clients        []ClientState   `json:"clients"`
	ClaudeProfiles []ProfileState  `json:"claudeProfiles"`
	CodexProfiles  []ProfileState  `json:"codexProfiles"`
	Providers      []ProviderState `json:"providers"`
	// ApisError es por qué no se pudo leer apis.toml (vacío si se leyó o no existe).
	ApisError   string   `json:"apisError"`
	FreeEngines []string `json:"freeEngines"`
	OnPath      bool     `json:"onPath"`
	Shortcut    bool     `json:"shortcut"`
	Home        string   `json:"home"`
	Config      string   `json:"config"`
	Bin         string   `json:"bin"`
	Models      string   `json:"models"`
	// ModelBytes es lo que pesan los dos modelos Blink según el catálogo.
	ModelBytes int64 `json:"modelBytes"`
}

// ClientState es un agente: Hook, si recibe hook; Skill, si tiene carpeta de skills de usuario
// documentada (si no, solo el hook o nada); Detected, si su carpeta está en el home.
type ClientState struct {
	Name     string `json:"name"`
	Hook     bool   `json:"hook"`
	Skill    bool   `json:"skill"`
	Detected bool   `json:"detected"`
	Selected bool   `json:"selected"`
}

type ProfileState struct {
	Path     string `json:"path"`
	Selected bool   `json:"selected"`
}

type ProviderState struct {
	Name       string `json:"name"`
	Label      string `json:"label"`
	Stage      string `json:"stage"`  // "answer" o "search"
	KeyURL     string `json:"keyUrl"` // dónde se crea la clave
	HelpES     string `json:"helpEs"`
	HelpEN     string `json:"helpEn"`
	Account    string `json:"account"`
	Configured bool   `json:"configured"`
	// Recommended y Alternative son los modelos que ofrece unicorn (vacíos antes de instalar:
	// la ventana pide solo la clave); Model y URL, lo guardado en apis.toml; Problem, por qué
	// esa entrada no sirve (la API queda apagada).
	Recommended string `json:"recommended"`
	Alternative string `json:"alternative"`
	Model       string `json:"model"`
	URL         string `json:"url"`
	Problem     string `json:"problem"`
}

// currentState arma la foto: con instalación, los elegidos salen del registro; sin ella, de
// las carpetas del home.
func currentState(env environment) State {
	installed := installedBefore(env)
	selected := defaultClients(env)
	if installed {
		selected = registeredClients(env)
	}
	out := State{
		Installed: installed, ManagerVersion: version, Language: string(initialLanguage(env)),
		FreeEngines: freeEngines, OnPath: onPath(env), Shortcut: hasShortcut(env),
		Home: env.home, Config: unicornConfigPath(env.home), Bin: binDir(env.home),
		Models: filepath.Join(env.home, "models"),
	}
	for _, client := range clients {
		out.Clients = append(out.Clients, ClientState{
			Name: client.Name, Hook: hasHook(client), Skill: client.UserSkills != "", Detected: clientDetected(env, client),
			Selected: slices.ContainsFunc(selected, func(c Client) bool { return c.Name == client.Name }),
		})
	}
	registered, _ := readRegistry(env.home)
	out.ClaudeProfiles = profileStates(env.claudeProfiles(), registered, installed)
	out.CodexProfiles = profileStates(env.codexProfiles(), registered, installed)
	apis, _ := readApis(env)
	out.ApisError = apis.FileError
	for _, p := range providers {
		stage := "answer"
		if p.stage == stageSearch {
			stage = "search"
		}
		ps := ProviderState{
			Name: p.name, Label: p.label, Stage: stage, KeyURL: p.url, HelpES: p.helpES, HelpEN: p.helpEN,
			Account: p.account, Configured: keyStored(p.keyID),
		}
		for _, a := range apis.APIs {
			if a.Name == p.name {
				ps.Recommended, ps.Alternative, ps.Model, ps.URL, ps.Problem = a.Recommended, a.Alternative, a.Model, a.URL, a.Problem
			}
		}
		out.Providers = append(out.Providers, ps)
	}
	if catalog, err := loadCatalog(); err == nil {
		for _, m := range catalog {
			out.ModelBytes += m.bytes()
		}
	}
	return out
}

// clientDetected dice si la carpeta del cliente (la primera de su carpeta de skills) está en el
// home del usuario.
func clientDetected(env environment, client Client) bool {
	if client.UserSkills == "" {
		return false
	}
	folder, _, _ := strings.Cut(client.UserSkills, "/")
	info, err := os.Stat(filepath.Join(env.userHome, folder))
	return err == nil && info.IsDir()
}

// profileStates marca los perfiles que tienen algo de unicorn según el registro; sin
// instalación, o si ninguno lo tiene, van todos marcados.
func profileStates(found []string, registered []installation, installed bool) []ProfileState {
	out := make([]ProfileState, len(found))
	anyUsed := false
	for i, profile := range found {
		used := slices.ContainsFunc(registered, func(entry installation) bool { return insideDir(entry.File, profile) })
		out[i] = ProfileState{Path: profile, Selected: used}
		anyUsed = anyUsed || used
	}
	if !installed || !anyUsed {
		for i := range out {
			out[i].Selected = true
		}
	}
	return out
}

func selectedPaths(list []ProfileState) []string {
	var out []string
	for _, p := range list {
		if p.Selected {
			out = append(out, p.Path)
		}
	}
	return out
}
