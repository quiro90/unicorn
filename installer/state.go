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
	// Installed: hay una instalación completa. Partial: una instalación empezó y se cortó (por
	// ejemplo, en la descarga de modelos); la ventana vuelve al asistente para terminarla.
	Installed      bool   `json:"installed"`
	Partial        bool   `json:"partial"`
	ManagerVersion string `json:"managerVersion"`
	// Foreign: hay instalación y este ejecutable no es el Manager instalado; solo puede
	// ofrecer el reemplazo que permita la comparación con la versión instalada. Sin versión
	// legible (CLI roto o ausente) VersionOrder es 0: reinstalar es la forma de repararlo.
	Foreign          bool            `json:"foreign"`
	InstalledVersion string          `json:"installedVersion"`
	VersionOrder     int             `json:"versionOrder"`
	Language         string          `json:"language"`
	Clients          []ClientState   `json:"clients"`
	Providers        []ProviderState `json:"providers"`
	// ApisError es por qué no se pudo leer apis.toml (vacío si se leyó o no existe).
	ApisError string `json:"apisError"`
	// KeysError es por qué no se pudo leer el almacén seguro: los proveedores quedan sin
	// configured y la ventana no deja aplicar hasta que responda.
	KeysError   string   `json:"keysError"`
	FreeEngines []string `json:"freeEngines"`
	Home        string   `json:"home"`
	Config      string   `json:"config"`
	Bin         string   `json:"bin"`
	Models      string   `json:"models"`
	// ModelBytes es lo que pesan los dos modelos Blink según el catálogo.
	ModelBytes int64 `json:"modelBytes"`
	// Shortcuts es la elección de accesos directos guardada (los dos si no hay).
	Shortcuts Shortcuts `json:"shortcuts"`
	// SessionsOn y CloudOn: la memoria de sesiones y Sesiones Cloud están activas. Solo con las dos
	// salen conversaciones del equipo.
	SessionsOn bool `json:"sessionsOn"`
	CloudOn    bool `json:"cloudOn"`
}

// ClientState es un agente: Hook, si recibe hook; Skill, si tiene carpeta de skills de usuario
// documentada (si no, solo el hook o nada); Detected, si su carpeta está en el home; Note, lo
// que hay que hacer en el agente para que lea el hook ("" si nada); Profiles, sus carpetas de
// configuración encontradas (nil si el cliente no tiene perfiles).
type ClientState struct {
	Name     string         `json:"name"`
	Hook     bool           `json:"hook"`
	Skill    bool           `json:"skill"`
	Detected bool           `json:"detected"`
	Selected bool           `json:"selected"`
	Note     string         `json:"note"`
	Profiles []ProfileState `json:"profiles"`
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
	PauseReason string `json:"pauseReason"`
	PauseUntil  int64  `json:"pauseUntil"`
}

// currentState arma la foto: lo elegido sale del registro; sin instalación (o si una cortada no
// llegó a escribir ningún agente), de las carpetas del home.
func currentState(env environment) State {
	installed := installationComplete(env)
	selected := registeredClients(env)
	if len(selected) == 0 && !installed {
		selected = defaultClients(env)
	}
	lang := initialLanguage(env)
	out := State{
		Installed: installed, Partial: !installed && installationStarted(env),
		ManagerVersion: version, Language: string(lang),
		FreeEngines: freeEngines,
		Home:        env.home, Config: unicornConfigPath(env.home), Bin: binDir(env.home),
		Models: filepath.Join(env.home, "models"), Shortcuts: shortcutChoice(env),
		SessionsOn: readSessionsConfig(env.home).enabled, CloudOn: cloudEnabled(env.home),
	}
	if installed && isForeign(env) {
		out.Foreign = true
		out.InstalledVersion = versionNumber(env.version(unicornBin(env.home)))
		if out.InstalledVersion != "" {
			out.VersionOrder = compareVersions(version, out.InstalledVersion)
		}
	}
	registered, _ := readRegistry(env.home)
	for _, client := range clients {
		state := ClientState{
			Name: client.Name, Hook: hasHook(client), Skill: client.UserSkills != "", Detected: clientDetected(env, client),
			Selected: slices.ContainsFunc(selected, func(c Client) bool { return c.Name == client.Name }),
			Note:     client.hookNote(lang),
		}
		if client.profiles != nil {
			state.Profiles = profileStates(client.profiles(env), registered)
		}
		out.Clients = append(out.Clients, state)
	}
	apis, available := readApis(env)
	if !available && !installed {
		apis.APIs = preinstallPriority(env.home)
	}
	out.ApisError = apis.FileError
	stored, err := storedProviders()
	if err != nil {
		out.KeysError = storeError(err, lang).Error()
	}
	ordered := slices.Clone(providers)
	rank := map[string]int{}
	info := map[string]apiInfo{}
	for i, api := range apis.APIs {
		// Los nombres ausentes tienen rango cero y siguen en el orden del catálogo.
		rank[api.Name] = i - len(apis.APIs)
		info[api.Name] = api
	}
	slices.SortStableFunc(ordered, func(a, b provider) int {
		if a.stage != b.stage {
			return int(a.stage - b.stage)
		}
		return rank[a.name] - rank[b.name]
	})
	for _, p := range ordered {
		stage := "answer"
		if p.stage == stageSearch {
			stage = "search"
		}
		ps := ProviderState{
			Name: p.name, Label: p.label, Stage: stage, KeyURL: p.url, HelpES: p.helpES, HelpEN: p.helpEN,
			Account: p.account, Configured: stored[p.name],
		}
		a := info[p.name]
		ps.PauseReason, ps.PauseUntil = a.PauseReason, a.PauseUntil
		ps.Recommended, ps.Alternative, ps.Model, ps.URL, ps.Problem = a.Recommended, a.Alternative, a.Model, a.URL, a.Problem
		out.Providers = append(out.Providers, ps)
	}
	if catalog, err := loadCatalog(); err == nil {
		for _, m := range catalog {
			out.ModelBytes += m.bytes()
		}
	}
	return out
}

// clientDetected dice si el cliente está en el equipo, por la raíz efectiva cuando el cliente
// puede moverla: un cliente con perfiles, por cualquiera de ellos; uno que comparte su carpeta
// de skills, por la suya propia; los demás, por la carpeta de sus skills.
func clientDetected(env environment, client Client) bool {
	switch {
	case client.UserSkills == "":
		return false
	case client.profiles != nil:
		return slices.ContainsFunc(client.profiles(env), dirExists)
	case client.detectDir != nil:
		return dirExists(client.detectDir(env, client))
	}
	folder, _, _ := strings.Cut(client.UserSkills, "/")
	root := env.userPath(client, folder)
	if client.ConfigDir != "" {
		root = filepath.Dir(env.userPath(client, client.UserSkills))
	}
	return dirExists(root)
}

// profileStates marca los perfiles que tienen algo de unicorn según el registro; si ninguno lo
// tiene (sin instalación, o una cortada antes de los agentes), van todos marcados.
func profileStates(found []string, registered []installation) []ProfileState {
	out := make([]ProfileState, len(found))
	anyUsed := false
	for i, profile := range found {
		used := slices.ContainsFunc(registered, func(entry installation) bool { return owningProfile(entry.File, found) == profile })
		out[i] = ProfileState{Path: profile, Selected: used}
		anyUsed = anyUsed || used
	}
	if !anyUsed {
		for i := range out {
			out[i].Selected = true
		}
	}
	return out
}

// owningProfile es el perfil de found que contiene file, el más hondo si hay anidados (los de
// Hermes están dentro de la carpeta principal); "" si ninguno.
func owningProfile(file string, found []string) string {
	owner := ""
	for _, profile := range found {
		if insideDir(file, profile) && len(profile) > len(owner) {
			owner = profile
		}
	}
	return owner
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
	if env.self == "" || samePath(env.self, installed, runtime.GOOS == "windows") {
		return false
	}
	// El acceso .app de macOS puede llegar al mismo ejecutable mediante un enlace.
	self, err := os.Stat(env.self)
	target, targetErr := os.Stat(installed)
	return err != nil || targetErr != nil || !os.SameFile(self, target)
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
