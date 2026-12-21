package main

import (
	"os"
	"path/filepath"
	"runtime"
	"slices"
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
	Foreign          bool          `json:"foreign"`
	InstalledVersion string        `json:"installedVersion"`
	VersionOrder     int           `json:"versionOrder"`
	Language         string        `json:"language"`
	Clients          []ClientState `json:"clients"`
	Home             string        `json:"home"`
	Config           string        `json:"config"`
	Bin              string        `json:"bin"`
	Models           string        `json:"models"`
	// ModelBytes es lo que pesan los dos modelos Blink según el catálogo.
	ModelBytes int64 `json:"modelBytes"`
	// Shortcuts es la elección de accesos directos guardada (los dos si no hay).
	Shortcuts Shortcuts `json:"shortcuts"`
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
		Home: env.home, Config: unicornConfigPath(env.home), Bin: binDir(env.home),
		Models: filepath.Join(env.home, "models"), Shortcuts: shortcutChoice(env),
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
	if catalog, err := loadCatalog(); err == nil {
		for _, m := range catalog {
			out.ModelBytes += m.bytes()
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
