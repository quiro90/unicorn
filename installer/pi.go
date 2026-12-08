package main

import (
	"bytes"
	_ "embed"
	"encoding/json"
	"fmt"
	"path/filepath"
)

// Pi no tiene hooks en un JSON de configuración: los engancha una extensión TypeScript que carga
// al arrancar (o con /reload). El Manager la escribe entera; ella llama a `unicorn hook … --agent
// pi` y aplica la respuesta (paso 00 de hook-pi).

//go:embed pi_extension.ts
var piExtensionTemplate []byte

// piExtensionMark es la primera línea de la extensión: la reconoce como de unicorn. Un
// `unicorn.ts` sin ella es de la persona y no se toca.
var piExtensionMark = []byte("// unicorn: Pi extension written by Unicorn Manager")

// piExtension es la extensión con la ruta del binario. La extensión lanza el proceso sin shell,
// así que una ruta con espacios sirve tal cual.
func piExtension(binPath string) []byte {
	quoted, _ := json.Marshal(filepath.ToSlash(binPath))
	return bytes.Replace(piExtensionTemplate, []byte("__UNICORN_BIN__"), quoted, 1)
}

// mergePiExtension es el archivo nuevo: la extensión, salvo que ya haya un archivo de la persona.
func mergePiExtension(current []byte, binPath string) ([]byte, error) {
	if len(bytes.TrimSpace(current)) > 0 && !isPiExtension(current) {
		return nil, fmt.Errorf("%w: ya hay un unicorn.ts que no escribió Unicorn", errUnmergeable)
	}
	return piExtension(binPath), nil
}

func isPiExtension(data []byte) bool { return bytes.HasPrefix(data, piExtensionMark) }
