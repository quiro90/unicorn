// Command syso genera los recursos de Windows de Unicorn Manager (rsrc_windows_*.syso):
// el ícono del ejecutable, a partir del logo PNG, más el manifiesto y la información de
// versión de build/windows. go build los toma solo, por estar junto a main.go.
//
// Uso, desde installer/backend/: go run ./cmd/syso ../../assets/unicorn.logo.png
//
// Los scripts de compilación lo corren en cada compilación de Windows, así el ícono
// siempre es el logo actual.
package main

import (
	"fmt"
	"image"
	_ "image/png"
	"os"

	"github.com/tc-hib/winres"
	"github.com/tc-hib/winres/version"
)

const (
	manifestFile = "build/windows/unicorn-manager.exe.manifest"
	infoFile     = "build/windows/info.json"
)

// Tamaños que Windows pide al Explorador, la barra de tareas y los accesos directos.
var iconSizes = []int{256, 128, 64, 48, 32, 16}

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "uso: go run ./cmd/syso LOGO.png")
		os.Exit(2)
	}
	if err := generate(os.Args[1]); err != nil {
		fmt.Fprintln(os.Stderr, "syso:", err)
		os.Exit(1)
	}
}

func generate(logo string) error {
	rs, err := resources(logo)
	if err != nil {
		return err
	}
	for name, arch := range map[string]winres.Arch{"amd64": winres.ArchAMD64, "arm64": winres.ArchARM64} {
		if err := writeObject(rs, "rsrc_windows_"+name+".syso", arch); err != nil {
			return err
		}
	}
	return nil
}

func resources(logo string) (*winres.ResourceSet, error) {
	img, err := readImage(logo)
	if err != nil {
		return nil, err
	}
	// Un logo no cuadrado saldría deformado en todos los tamaños.
	if b := img.Bounds(); b.Dx() != b.Dy() || b.Dx() < 256 {
		return nil, fmt.Errorf("%s mide %dx%d: el logo tiene que ser cuadrado y de al menos 256 px", logo, b.Dx(), b.Dy())
	}
	icon, err := winres.NewIconFromResizedImage(img, iconSizes)
	if err != nil {
		return nil, err
	}
	rs := &winres.ResourceSet{}
	if err := rs.SetIcon(winres.Name("APPICON"), icon); err != nil {
		return nil, err
	}

	manifest, err := os.ReadFile(manifestFile)
	if err != nil {
		return nil, err
	}
	appManifest, err := winres.AppManifestFromXML(manifest)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", manifestFile, err)
	}
	rs.SetManifest(appManifest)

	info, err := os.ReadFile(infoFile)
	if err != nil {
		return nil, err
	}
	var v version.Info
	if err := v.UnmarshalJSON(info); err != nil {
		return nil, fmt.Errorf("%s: %w", infoFile, err)
	}
	rs.SetVersionInfo(v)
	return rs, nil
}

func readImage(file string) (image.Image, error) {
	f, err := os.Open(file)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	img, _, err := image.Decode(f)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", file, err)
	}
	return img, nil
}

func writeObject(rs *winres.ResourceSet, file string, arch winres.Arch) (err error) {
	out, err := os.Create(file)
	if err != nil {
		return err
	}
	defer func() {
		if closeErr := out.Close(); err == nil {
			err = closeErr
		}
	}()
	return rs.WriteObject(out, arch)
}
