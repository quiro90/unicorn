package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
)

// Modelo y llama-server de la memoria de sesiones: buscarlos en el catálogo, dejarlos listos,
// cambiarlos y borrarlos.

// SessionsSetModel cambia el modelo con la memoria activa: lo baja y lo calibra primero, así un
// corte a mitad de camino deja funcionando el anterior, que además se conserva en disco.
func (s *ManagerService) SessionsSetModel(name string) error {
	chosenModel, err := s.catalogModel(name)
	if err != nil {
		return err
	}
	return s.run(initialLanguage(s.env), func(ui UI) error {
		cfg := readSessionsConfig(s.env.home)
		if !cfg.enabled || cfg.server == "" {
			return sessionsOffError(ui.Lang())
		}
		model, chosen, err := s.prepareModel(cfg.server, chosenModel, ui)
		if err != nil {
			return err
		}
		return writeSessions(s.env.home, func(t map[string]any) {
			t["model"] = model
			t["args"] = chosen
		})
	})
}

// SessionsRemoveModel borra un modelo del catálogo. Si es el que está en uso, primero desactiva la
// memoria de sesiones; las notas quedan.
func (s *ManagerService) SessionsRemoveModel(name string) error {
	m, err := s.catalogModel(name)
	if err != nil {
		return err
	}
	current, _ := s.env.llama.catalog.modelAt(s.env.home, readSessionsConfig(s.env.home).model)
	if current.Name == m.Name {
		if err := disableSessions(s.env, "model"); err != nil {
			return err
		}
	}
	return os.RemoveAll(m.dir(s.env.home))
}

func (s *ManagerService) catalogModel(name string) (llamaModel, error) {
	m, ok := s.env.llama.catalog.modelNamed(name)
	if !ok {
		return m, fmt.Errorf(initialLanguage(s.env).text("modelo desconocido %q", "unknown model %q"), name)
	}
	return m, nil
}

// prepareModel deja el modelo en disco, verificado, y lo calibra con server; devuelve su ruta y los
// flags elegidos. No cambia [sessions].
func (s *ManagerService) prepareModel(server string, m llamaModel, ui UI) (string, []string, error) {
	downloader := modelDownloader{host: s.env.llama.hfHost, client: s.env.llama.client}
	if err := downloader.fetchModel(m.model, s.env.home, ui); err != nil {
		return "", nil, err
	}
	path := m.path(s.env.home)
	chosen, err := s.calibrateAndSave(server, path, ui)
	return path, chosen, err
}

// catalogServer reutiliza la build ya bajada si está al día; si no, la descarga.
func (s *ManagerService) catalogServer(catalog llamaCatalog, ui UI) (string, error) {
	b, ok := catalog.pick(s.env.llama)
	if !ok {
		return "", errors.New(ui.Lang().text("no hay una build de llama.cpp para este sistema: elegí un llama-server instalado",
			"there is no llama.cpp build for this system: choose an installed llama-server"))
	}
	existing := filepath.Join(llamaDir(s.env.home), b.Accel, serverName(b.OS))
	if fileExists(existing) && s.env.llama.build(existing) >= catalog.Build {
		ui.Info(fmt.Sprintf(ui.Lang().text("Se usa %s, ya instalado.", "Using %s, already installed."), existing))
		return existing, nil
	}
	return installBuild(s.env.home, b, catalog.Tag, s.env.llama, ui)
}
