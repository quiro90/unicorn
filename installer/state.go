package main

import (
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strconv"
	"strings"
)

// State es la foto de la instalación para la ventana.
type State struct {
	Installed      bool   `json:"installed"`
	ManagerVersion string `json:"managerVersion"`
	// Foreign: hay instalación y este ejecutable no es el Manager instalado; solo puede
	// ofrecer el reemplazo que permita la comparación con la versión instalada. Sin versión
	// legible (CLI roto o ausente) VersionOrder es 0: reinstalar es la forma de repararlo.
	Foreign          bool            `json:"foreign"`
	InstalledVersion string          `json:"installedVersion"`
	VersionOrder     int             `json:"versionOrder"`
	Language         string          `json:"language"`
	Clients          []ClientState   `json:"clients"`
	ClaudeProfiles   []ProfileState  `json:"claudeProfiles"`
	CodexProfiles    []ProfileState  `json:"codexProfiles"`
	MiniMaxProfiles  []ProfileState  `json:"minimaxProfiles"`
	Providers        []ProviderState `json:"providers"`
	// ApisError es por qué no se pudo leer apis.toml (vacío si se leyó o no existe).
	ApisError   string   `json:"apisError"`
	FreeEngines []string `json:"freeEngines"`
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
		FreeEngines: freeEngines,
		Home:        env.home, Config: unicornConfigPath(env.home), Bin: binDir(env.home),
		Models: filepath.Join(env.home, "models"),
	}
	if installed && isForeign(env) {
		out.Foreign = true
		out.InstalledVersion = versionNumber(env.version(unicornBin(env.home)))
		if out.InstalledVersion != "" {
			out.VersionOrder = compareVersions(version, out.InstalledVersion)
		}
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
	out.MiniMaxProfiles = profileStates(env.minimaxProfiles(), registered, installed)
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

// La detección usa la raíz efectiva cuando el cliente puede moverla.
func clientDetected(env environment, client Client) bool {
	if client.UserSkills == "" {
		return false
	}
	if client.profile == minimaxProfile {
		for _, dir := range env.minimaxProfiles() {
			if info, err := os.Stat(dir); err == nil && info.IsDir() {
				return true
			}
		}
		return false
	}
	folder, _, _ := strings.Cut(client.UserSkills, "/")
	root := filepath.Join(env.userHome, folder)
	if client.ConfigDir != "" {
		root = filepath.Dir(env.userPath(client, client.UserSkills))
	}
	info, err := os.Stat(root)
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

// isForeign dice si este ejecutable no es la copia instalada del Manager (por ejemplo, uno
// recién descargado). Sin ruta propia (los tests) se toma como el instalado.
func isForeign(env environment) bool {
	installed := filepath.Join(binDir(env.home), managerName())
	return env.self != "" && !samePath(env.self, installed, runtime.GOOS == "windows")
}

// versionNumber saca "0.5.2" de "unicorn 0.5.2" o de "v0.5.2".
func versionNumber(text string) string {
	fields := strings.Fields(text)
	if len(fields) == 0 {
		return ""
	}
	return strings.TrimPrefix(fields[len(fields)-1], "v")
}

// compareVersions compara versiones X.Y.Z (con o sin "v"): -1, 0 o 1. "dev" (sin los scripts
// de compilación) cuenta como la más nueva; una versión ilegible, como la más vieja.
func compareVersions(a, b string) int {
	parse := func(v string) []int {
		v = versionNumber(v)
		if v == "dev" {
			return []int{1 << 30}
		}
		v, _, _ = strings.Cut(v, "-")
		var out []int
		for _, part := range strings.Split(v, ".") {
			n, err := strconv.Atoi(part)
			if err != nil {
				return nil
			}
			out = append(out, n)
		}
		return out
	}
	x, y := parse(a), parse(b)
	for i := 0; i < max(len(x), len(y)); i++ {
		var p, q int
		if i < len(x) {
			p = x[i]
		}
		if i < len(y) {
			q = y[i]
		}
		if p != q {
			if p < q {
				return -1
			}
			return 1
		}
	}
	return 0
}
