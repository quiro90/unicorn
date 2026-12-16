package main

import (
	"context"
	"encoding/json"
	"errors"
	"os/exec"
	"time"
)

// Cómo el Manager corre el binario `unicorn` instalado y lee su salida. Qué significa cada
// comando, y qué hacer si falla, es de quien lo pide.

// maxListArgs es cuántos caracteres puede ocupar una lista que viaja como argumentos: Windows admite
// 32.767 en toda la línea, y el resto queda para la ruta del binario y las demás opciones.
const maxListArgs = 30000

// cliRunner es cómo el Manager corre el binario `unicorn` (cualquier subcomando); los tests lo
// reemplazan.
type cliRunner struct {
	// run corre un comando corto y devuelve su salida.
	run func(home string, args ...string) ([]byte, error)
	// long corre un comando que puede tardar (la calibración: varios minutos).
	long func(home string, args ...string) ([]byte, error)
	// start lanza un comando desprendido, sin esperarlo.
	start func(home string, args ...string) error
	// kill termina un proceso y los que lanzó (killTree).
	kill func(pid int) error
}

func defaultCLIRunner() cliRunner {
	return cliRunner{run: runUnicorn, long: runUnicornLong, start: startUnicorn, kill: killTree}
}

func runUnicorn(home string, args ...string) ([]byte, error) {
	return runUnicornFor(30*time.Second, home, args...)
}

// runUnicornLong le da una hora: la calibración prueba cuatro configuraciones con un modelo
// de 5 GB y una entrada del tamaño de un bloque.
func runUnicornLong(home string, args ...string) ([]byte, error) {
	return runUnicornFor(time.Hour, home, args...)
}

func runUnicornFor(timeout time.Duration, home string, args ...string) ([]byte, error) {
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	defer cancel()
	cmd := exec.CommandContext(ctx, unicornBin(home), args...)
	hideWindow(cmd)
	out, err := cmd.Output()
	var exit *exec.ExitError
	if errors.As(err, &exit) && len(exit.Stderr) > 0 {
		return nil, errors.New(string(exit.Stderr))
	}
	return out, err
}

func startUnicorn(home string, args ...string) error {
	cmd := exec.Command(unicornBin(home), args...)
	if err := startDetached(cmd); err != nil {
		return err
	}
	// sin Wait: la exploración vive sola; Release suelta el handle
	return cmd.Process.Release()
}

// cliJSON corre `unicorn args…` y decodifica su salida en out (nil: se descarta).
func cliJSON(env environment, out any, args ...string) error {
	data, err := env.cli.run(env.home, args...)
	if err != nil {
		return err
	}
	return decodeJSON(data, out)
}

// cliLongJSON es cliJSON para un comando que puede pasar el plazo de los cortos.
func cliLongJSON(env environment, out any, args ...string) error {
	data, err := env.cli.long(env.home, args...)
	if err != nil {
		return err
	}
	return decodeJSON(data, out)
}

// decodeJSON lee la salida de un comando en out (nil: se descarta).
func decodeJSON(data []byte, out any) error {
	if out == nil {
		return nil
	}
	return json.Unmarshal(data, out)
}
