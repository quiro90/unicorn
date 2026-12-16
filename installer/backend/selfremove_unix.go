//go:build !windows

package main

import "os"

// removeAfterExit vuelve a intentar: fuera de Windows un ejecutable en uso se puede borrar.
func removeAfterExit(dir string) error { return os.RemoveAll(dir) }
