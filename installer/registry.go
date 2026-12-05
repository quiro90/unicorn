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
	// kindKey es una clave del almacén seguro: File es su id (nunca su valor).
	kindKey = "key"
	// kindShortcut es el acceso directo al manager (Menú Inicio, .desktop o .app).
	kindShortcut = "shortcut"
)

// installation es algo que el instalador dejó fuera de <home>: la skill o los hooks de un
// cliente, o una clave del almacén. File es la clave del registro.
type installation struct {
	Client      string    `json:"client"`
	Kind        string    `json:"kind"`
	File        string    `json:"file"`
	InstalledAt time.Time `json:"installed_at"`
}

func registryPath(home string) string { return filepath.Join(home, "installations.json") }

// stillInstalled dice si el archivo existe y todavía contiene unicorn, o si la
// key sigue en el almacén.
func (entry installation) stillInstalled() bool {
	switch entry.Kind {
	case kindHook:
		client, ok := lookupClient(entry.Client)
		if !ok || !hasHook(client) {
			return false
		}
		data, err := os.ReadFile(entry.File)
		return err == nil && containsHooks(data, client.hook.root, *client.hook)
	case kindKey:
		return keyStored(entry.File)
	case kindShortcut: // en macOS es una carpeta .app
		_, err := os.Stat(entry.File)
		return err == nil
	}
	return fileExists(entry.File)
}

// readRegistry lee <home>/installations.json y descarta las entradas cuyo
// archivo ya no existe o ya no contiene unicorn.
func readRegistry(home string) ([]installation, error) {
	data, err := os.ReadFile(registryPath(home))
	if errors.Is(err, fs.ErrNotExist) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	var entries []installation
	if err := json.Unmarshal(data, &entries); err != nil {
		return nil, err
	}
	return slices.DeleteFunc(entries, func(entry installation) bool { return !entry.stillInstalled() }), nil
}

// recordInstallation agrega o actualiza (por File) la entrada del archivo que
// el instalador acaba de escribir.
func recordInstallation(env environment, client, kind, file string) error {
	entry := installation{Client: client, Kind: kind, File: file, InstalledAt: time.Now().UTC()}
	entries, err := readRegistry(env.home)
	if err != nil {
		return err
	}
	if i := slices.IndexFunc(entries, func(old installation) bool { return old.File == file }); i >= 0 {
		entries[i] = entry
	} else {
		entries = append(entries, entry)
	}
	data, err := json.MarshalIndent(entries, "", "  ")
	if err != nil {
		return err
	}
	return writeAtomic(registryPath(env.home), 0o644, func(out *os.File) error {
		_, err := out.Write(append(data, '\n'))
		return err
	})
}

// installedBefore dice si ya hay una instalación de unicorn para este usuario.
func installedBefore(env environment) bool {
	return fileExists(unicornBin(env.home))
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
