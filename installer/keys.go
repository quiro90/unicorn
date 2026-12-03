package main

import (
	"errors"
	"fmt"

	"github.com/zalando/go-keyring"
)

// keyringService es el servicio bajo el que se guardan las claves; la cuenta es el id de la
// clave (provider.keyID). Es la misma entrada que lee unicorn (sources/keys.rs).
const keyringService = "unicorn"

func storeKey(id, value string) error { return keyring.Set(keyringService, id, value) }

// readKey es la clave guardada bajo id ("" si no hay).
func readKey(id string) string {
	value, err := keyring.Get(keyringService, id)
	if err != nil {
		return ""
	}
	return value
}

// deleteKey borra la clave del almacén; que ya no esté no es un error.
func deleteKey(id string) error {
	if err := keyring.Delete(keyringService, id); err != nil && !errors.Is(err, keyring.ErrNotFound) {
		return fmt.Errorf("no se pudo borrar la clave %s del almacén seguro: %w", id, err)
	}
	return nil
}

func keyStored(id string) bool { return readKey(id) != "" }

// storedProviders son los proveedores que ya tienen su clave en el almacén (lo configurado antes).
func storedProviders() map[string]bool {
	out := map[string]bool{}
	for _, p := range providers {
		if keyStored(p.keyID) {
			out[p.name] = true
		}
	}
	return out
}

// installKeys guarda en el almacén seguro la clave de cada proveedor elegido (bajo su id; el
// registro anota solo el id) y borra las de los que ya no están elegidos. Si el almacén no está
// disponible lo avisa y no guarda la clave en ningún otro lado.
func installKeys(plan Plan, env environment, ui UI) error {
	text := ui.Lang().text
	chosen := map[string]bool{}
	for _, c := range plan.Providers {
		chosen[c.provider.name] = true
		if c.key == "" { // se conserva la que ya estaba
			continue
		}
		if err := storeKey(c.provider.keyID, string(c.key)); err != nil {
			ui.Warn(fmt.Sprintf(text(
				"No se pudo usar el almacén seguro del sistema: define la variable de entorno %s.",
				"The system secure store is not available: set the %s environment variable."), c.provider.keyID))
			continue
		}
		ui.Info(fmt.Sprintf(text("Clave de %s guardada en el almacén seguro (%s)", "%s key saved in the secure store (%s)"),
			c.provider.label, c.provider.keyID))
		if err := recordInstallation(env, "", kindKey, c.provider.keyID); err != nil {
			return err
		}
	}
	for _, p := range providers {
		if chosen[p.name] || !keyStored(p.keyID) {
			continue
		}
		if err := deleteKey(p.keyID); err != nil {
			return err
		}
		ui.Info(fmt.Sprintf(text("Clave de %s borrada del almacén seguro", "%s key deleted from the secure store"), p.label))
	}
	return nil
}
