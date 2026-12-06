package main

import (
	"embed"
	"fmt"
	"io/fs"
	"runtime"
)

// payloadFS embebe la carpeta payload/. Siempre contiene al menos README.md,
// de modo que el instalador compila sin el binario de unicorn; su ausencia se
// detecta al instalar (ver openPayloadBinary).
//
//go:embed payload
var payloadFS embed.FS

// payloadRoot devuelve el contenido de payload/ como raíz del sistema de archivos.
func payloadRoot() fs.FS {
	root, err := fs.Sub(payloadFS, "payload")
	if err != nil {
		panic(err) // la ruta es constante y válida
	}
	return root
}

// binaryName es el nombre del ejecutable de unicorn en el sistema actual.
func binaryName() string {
	if runtime.GOOS == "windows" {
		return "unicorn.exe"
	}
	return "unicorn"
}

// openPayloadBinary abre el binario de unicorn embebido en payload.
func openPayloadBinary(payload fs.FS, lang language) (fs.File, error) {
	file, err := payload.Open(binaryName())
	if err != nil {
		return nil, fmt.Errorf(lang.text("este instalador no incluye el binario de unicorn (payload/%s): compílalo con unicorn_build.ps1 o unicorn_build.sh",
			"this installer does not include the unicorn binary (payload/%s): build it with unicorn_build.ps1 or unicorn_build.sh"), binaryName())
	}
	return file, nil
}
