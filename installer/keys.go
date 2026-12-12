package main

import (
	"errors"
	"fmt"
	"slices"

	"github.com/zalando/go-keyring"
)

// keyringService es el servicio bajo el que se guardan las claves; la cuenta es el id de la
// clave (provider.keyID). Es la misma entrada que lee unicorn (sources/keys.rs).
const keyringService = "unicorn"

func storeKey(id, value string) error { return keyring.Set(keyringService, id, value) }

// readKey es la clave guardada bajo id: "" si no hay. Un almacén que no responde es un error,
// nunca "no hay clave": de eso depende no borrar una credencial que la persona no quitó.
func readKey(id string) (string, error) {
	value, err := keyring.Get(keyringService, id)
	if errors.Is(err, keyring.ErrNotFound) {
		return "", nil
	}
	return value, err
}

// storedProviders dice qué proveedores tienen su clave en el almacén.
func storedProviders() (map[string]bool, error) {
	stored, err := storedIDs(apiKeyIDs())
	if err != nil {
		return nil, err
	}
	out := map[string]bool{}
	for _, p := range providers {
		out[p.name] = slices.Contains(stored, p.keyID)
	}
	return out, nil
}

// apiKeyIDs son las claves de Servicios API que Unicorn puede tener en el almacén.
func apiKeyIDs() []string {
	var ids []string
	for _, p := range providers {
		ids = append(ids, p.keyID)
	}
	return ids
}

// sessionKeyIDs son las de Sesiones Cloud: se conservan o se borran aparte de las otras.
func sessionKeyIDs() []string {
	var ids []string
	for _, p := range cloudProviders {
		ids = append(ids, p.keyID)
	}
	return ids
}

// storedIDs son los ids que tienen una clave en el almacén.
func storedIDs(ids []string) ([]string, error) {
	var out []string
	for _, id := range ids {
		value, err := readKey(id)
		if err != nil {
			return out, err
		}
		if value != "" {
			out = append(out, id)
		}
	}
	return out, nil
}

// deleteKey borra la clave del almacén; que ya no esté no es un error.
func deleteKey(id string, lang language) error {
	if err := keyring.Delete(keyringService, id); err != nil && !errors.Is(err, keyring.ErrNotFound) {
		return fmt.Errorf(lang.text("no se pudo borrar la clave %s del almacén seguro: %w", "could not delete the key %s from the secure store: %w"), id, err)
	}
	return nil
}

// installKeys guarda en el almacén la clave nueva de cada proveedor elegido y borra solo las
// de los proveedores que la persona quitó (plan.Remove). Si el almacén no está disponible, la
// operación falla para que la ventana conserve el borrador.
func installKeys(plan Plan, ui UI) error {
	text := ui.Lang().text
	for _, c := range plan.Providers {
		if c.key == "" { // se conserva la que ya estaba
			continue
		}
		if err := storeKey(c.provider.keyID, string(c.key)); err != nil {
			return fmt.Errorf(text("No se pudo guardar la clave de %s. Sigue pendiente en esta ventana. Revisá el almacén seguro y volvé a aplicar.",
				"Could not save the key for %s. It is still pending in this window. Check the secure store and apply again."), c.provider.label)
		}
		ui.Info(fmt.Sprintf(text("Clave de %s guardada en el almacén seguro (%s)", "%s key saved in the secure store (%s)"),
			c.provider.label, c.provider.keyID))
	}
	for _, p := range plan.Remove {
		if err := deleteKey(p.keyID, ui.Lang()); err != nil {
			return err
		}
		ui.Info(fmt.Sprintf(text("Clave de %s borrada del almacén seguro", "%s key deleted from the secure store"), p.label))
	}
	return nil
}
