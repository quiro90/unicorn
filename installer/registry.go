package main

import (
	"encoding/json"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"slices"
	"time"
)

const (
	kindSkill = "skill"
	kindHook  = "hook"
	// kindShortcut es el acceso directo al manager (Menú Inicio, .desktop o .app).
	kindShortcut = "shortcut"
)

// installRegistry es <home>/installations.json: lo que el instalador dejó fuera de <home> y si la
// instalación llegó al final. Las claves no se anotan: se consultan en el almacén.
type installRegistry struct {
	// CompletedAt es cuándo terminó la última instalación completa; nil si quedó a medias.
	CompletedAt *time.Time     `json:"completed_at"`
	Items       []installation `json:"items"`
	// Shortcuts es la elección de accesos directos del asistente; nil, los dos.
	Shortcuts *Shortcuts `json:"shortcuts,omitempty"`
}

// installation es la skill o los hooks de un cliente, o el acceso directo. La clave del registro
// es Client y File: una carpeta de skills compartida tiene una entrada por cliente.
type installation struct {
	Client      string    `json:"client"`
	Kind        string    `json:"kind"`
	File        string    `json:"file"`
	InstalledAt time.Time `json:"installed_at"`
}

func registryPath(home string) string { return filepath.Join(home, "installations.json") }

// stillInstalled dice si el archivo existe y todavía contiene unicorn.
func (entry installation) stillInstalled() bool {
	switch entry.Kind {
	case kindHook:
		client, ok := lookupClient(entry.Client)
		if !ok || !hasHook(client) {
			return false
		}
		data, err := os.ReadFile(entry.File)
		return err == nil && containsHooks(data, *client.hook)
	case kindShortcut: // en macOS es una carpeta .app
		_, err := os.Stat(entry.File)
		return err == nil
	}
	return fileExists(entry.File)
}

// loadRegistry lee el registro tal cual está guardado (vacío si no existe).
func loadRegistry(home string) (installRegistry, error) {
	data, err := os.ReadFile(registryPath(home))
	if errors.Is(err, fs.ErrNotExist) {
		return installRegistry{}, nil
	}
	if err != nil {
		return installRegistry{}, err
	}
	var reg installRegistry
	err = json.Unmarshal(data, &reg)
	return reg, err
}

func saveRegistry(home string, reg installRegistry) error {
	return writeJSON(registryPath(home), reg)
}

// readRegistry son las entradas del registro que siguen en el equipo.
func readRegistry(home string) ([]installation, error) {
	reg, err := loadRegistry(home)
	if err != nil {
		return nil, err
	}
	return slices.DeleteFunc(reg.Items, func(entry installation) bool { return !entry.stillInstalled() }), nil
}

// recordInstallation agrega o actualiza (por cliente y archivo) la entrada del archivo que el
// instalador acaba de escribir.
func recordInstallation(env environment, client, kind, file string) error {
	entry := installation{Client: client, Kind: kind, File: file, InstalledAt: time.Now().UTC()}
	reg, err := loadRegistry(env.home)
	if err != nil {
		return err
	}
	reg.Items = slices.DeleteFunc(reg.Items, func(old installation) bool { return !old.stillInstalled() })
	if i := slices.IndexFunc(reg.Items, func(old installation) bool { return old.Client == client && old.File == file }); i >= 0 {
		reg.Items[i] = entry
	} else {
		reg.Items = append(reg.Items, entry)
	}
	return saveRegistry(env.home, reg)
}

// forgetClientsExcept quita del registro las skills y hooks de los clientes que no están en
// chosen y las entradas cuyo archivo ya no tiene unicorn (un perfil desmarcado de un cliente
// elegido). Los archivos no se tocan: una carpeta compartida sigue para los clientes elegidos.
func forgetClientsExcept(env environment, chosen []Client) error {
	reg, err := loadRegistry(env.home)
	if err != nil {
		return err
	}
	reg.Items = slices.DeleteFunc(reg.Items, func(entry installation) bool {
		return !entry.stillInstalled() ||
			entry.Kind != kindShortcut && !slices.ContainsFunc(chosen, func(c Client) bool { return c.Name == entry.Client })
	})
	return saveRegistry(env.home, reg)
}

// saveShortcutChoice anota los accesos directos elegidos.
func saveShortcutChoice(env environment, chosen Shortcuts) error {
	reg, err := loadRegistry(env.home)
	if err != nil {
		return err
	}
	reg.Shortcuts = &chosen
	return saveRegistry(env.home, reg)
}

// shortcutChoice es la elección guardada; sin registro o sin elección, los dos.
func shortcutChoice(env environment) Shortcuts {
	reg, err := loadRegistry(env.home)
	if err != nil || reg.Shortcuts == nil {
		return Shortcuts{Menu: true, Desktop: true}
	}
	return *reg.Shortcuts
}

// markComplete anota que la instalación llegó al final: recién ahí la ventana deja el asistente.
func markComplete(env environment) error {
	reg, err := loadRegistry(env.home)
	if err != nil {
		return err
	}
	now := time.Now().UTC()
	reg.CompletedAt = &now
	return saveRegistry(env.home, reg)
}

// installationComplete dice si hay una instalación terminada: el binario y el registro con
// completed_at. Una instalación cortada (por ejemplo, en la descarga de modelos) no lo es.
func installationComplete(env environment) bool {
	if !fileExists(unicornBin(env.home)) {
		return false
	}
	reg, err := loadRegistry(env.home)
	return err == nil && reg.CompletedAt != nil
}

// installationStarted dice si una instalación dejó algo en <home> (terminada o no).
func installationStarted(env environment) bool {
	return fileExists(unicornBin(env.home)) || fileExists(registryPath(env.home))
}

// registeredClients son los clientes con algo instalado según el registro, en el orden de clients.
func registeredClients(env environment) []Client {
	entries, err := readRegistry(env.home)
	if err != nil {
		return nil
	}
	var out []Client
	for _, client := range clients {
		if slices.ContainsFunc(entries, func(entry installation) bool { return entry.Client == client.Name }) {
			out = append(out, client)
		}
	}
	return out
}
