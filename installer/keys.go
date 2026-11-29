package main

import (
	"errors"
	"fmt"

	"github.com/zalando/go-keyring"
)

// keyringService es el servicio bajo el que se guardan las keys; la cuenta es
// el id de la key (sources.toml [keys]). Es la misma entrada que lee unicorn.
const keyringService = "unicorn"

func storeKey(id, value string) error { return keyring.Set(keyringService, id, value) }

// deleteKey borra la key del almacén; que ya no esté no es un error.
func deleteKey(id string) error {
	if err := keyring.Delete(keyringService, id); err != nil && !errors.Is(err, keyring.ErrNotFound) {
		return fmt.Errorf("no se pudo borrar la key %s del almacén seguro: %w", id, err)
	}
	return nil
}

func keyStored(id string) bool {
	_, err := keyring.Get(keyringService, id)
	return err == nil
}

// installKeys guarda la key de Brave en el almacén seguro del sistema y anota
// su id (nunca el valor) en el registro. Si el almacén no está disponible lo
// avisa y no la guarda en ningún otro lado.
func installKeys(plan Plan, env environment, ui UI) error {
	if !plan.Brave {
		return nil
	}
	text := ui.Lang().text
	if err := storeKey(braveKeyID, string(plan.BraveKey)); err != nil {
		ui.Warn(fmt.Sprintf(text("No se pudo usar el almacén seguro del sistema: define la variable de entorno %s.", "The system secure store is not available: set the %s environment variable."), braveKeyID))
		return nil
	}
	ui.Info(fmt.Sprintf(text("Key de Brave guardada en el almacén seguro (%s)", "Brave key saved in the secure store (%s)"), braveKeyID))
	return recordInstallation(env, plan, "", kindKey, braveKeyID)
}
