package main

import (
	"embed"
	"log"
	"os"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"
)

// version se fija al compilar con -ldflags "-X main.version=vX.Y.Z" (unicorn_build.ps1 y unicorn_build.sh).
var version = "dev"

// Vite escribe en dist para que el Manager pueda incluir la interfaz en el ejecutable.
//
//go:embed all:dist
var assets embed.FS

func init() {
	// eventos con tipo: el generador de bindings los expone tipados al frontend
	application.RegisterEvent[LogEvent](eventLog)
	application.RegisterEvent[ProgressEvent](eventProgress)
	application.RegisterEvent[ProgressEvent](eventReleaseProgress)
	application.RegisterEvent[bool](eventCloseRequested)
}

func main() {
	env, err := defaultEnvironment()
	if err != nil {
		log.Fatal(err)
	}
	if len(os.Args) == 2 && os.Args[1] == cleanupFlag {
		cleanupUntilEmpty(binDir(env.home), cleanupInterval, cleanupLimit, replacedCheck(env.self))
		return
	}
	// silenciosa: borra los ejecutables apartados en una actualización que ya se liberaron
	removeOldExecutables(binDir(env.home))
	// la tarea que dejó una versión anterior lo sigue lanzando hasta que se borre: sin ventana
	if len(os.Args) == 2 && os.Args[1] == legacyTaskFlag {
		return
	}
	var app *application.App
	service := newManagerService(env, func(name string, data any) { app.Event.Emit(name, data) })
	app = application.New(application.Options{
		Name:        "Unicorn Manager",
		Description: "Unicorn Manager",
		Services:    []application.Service{application.NewService(service)},
		Assets:      application.AssetOptions{Handler: application.AssetFileServerFS(assets)},
		Mac:         application.MacOptions{ApplicationShouldTerminateAfterLastWindowClosed: true},
	})
	// sin marco: la barra con el logo, el tema y los botones de ventana la dibuja el frontend
	window := app.Window.NewWithOptions(application.WebviewWindowOptions{
		Title:            "Unicorn Manager",
		Width:            1180,
		Height:           780,
		MinWidth:         900,
		MinHeight:        600,
		Frameless:        true,
		BackgroundColour: application.NewRGB(212, 243, 235),
		URL:              "/",
	})
	// cerrar a mitad de una descarga deja archivos a medias, y con cambios sin
	// aplicar se perderían: Alt+F4 o la barra de tareas no cierran; con cambios, la ventana pregunta
	window.RegisterHook(events.Common.WindowClosing, func(e *application.WindowEvent) {
		cancel, ask := service.closing()
		if cancel {
			e.Cancel()
		}
		if ask {
			app.Event.Emit(eventCloseRequested, true)
		}
	})
	if err := app.Run(); err != nil {
		log.Fatal(err)
	}
}
