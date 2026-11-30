package main

import "fmt"

// UI es lo que los pasos de instalación usan para hablar con la persona.
// Respeta --yes (Confirm responde el valor por defecto sin preguntar) y --plain
// (sin colores ni barras de progreso que reescriben la línea).
type UI interface {
	// Lang es el idioma elegido; sirve para ui.Lang().text(es, en).
	Lang() language
	// Info informa un hecho o un avance.
	Info(message string)
	// Warn avisa de algo que la persona debería saber.
	Warn(message string)
	// Confirm pregunta sí o no; con --yes devuelve def sin preguntar.
	Confirm(question string, def bool) (bool, error)
	// Progress informa el avance de una tarea larga (por ejemplo una descarga).
	// total debe ser mayor que 0; la tarea termina cuando done >= total.
	Progress(label string, done, total int64)
}

type consoleUI struct {
	menu terminal
	yes  bool
}

var _ UI = (*consoleUI)(nil)

func newConsoleUI(menu terminal, yes bool) *consoleUI {
	return &consoleUI{menu: menu, yes: yes}
}

func (ui *consoleUI) Lang() language { return ui.menu.language }

func (ui *consoleUI) Info(message string) { ui.menu.status("✓", accentColor, message) }

func (ui *consoleUI) Warn(message string) { ui.menu.status("!", accentColor, message) }

func (ui *consoleUI) Confirm(question string, def bool) (bool, error) {
	if ui.yes {
		return def, nil
	}
	return ui.menu.confirm(question, def)
}

func (ui *consoleUI) Progress(label string, done, total int64) {
	if total <= 0 {
		return
	}
	finished := done >= total
	if !ui.menu.interactive {
		if finished {
			fmt.Fprintf(ui.menu.out, "%s: 100%%\n", label)
		}
		return
	}
	fmt.Fprintf(ui.menu.out, "\r%s %3d%%", label, min(100, done*100/total))
	if finished {
		fmt.Fprintln(ui.menu.out)
	}
}
