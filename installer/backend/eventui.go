package main

// UI es lo que los pasos de instalación usan para contarle a la persona qué pasa. Las
// confirmaciones las hace la ventana antes de llamar al servicio.
type UI interface {
	// Lang es el idioma elegido; sirve para ui.Lang().text(es, en).
	Lang() language
	// Info informa un hecho o un avance.
	Info(message string)
	// Warn avisa de algo que la persona debería saber.
	Warn(message string)
	// Progress informa el avance de una tarea larga (por ejemplo una descarga).
	// total debe ser mayor que 0; la tarea termina cuando done >= total.
	Progress(label string, done, total int64)
}

// LogEvent es una línea del registro de una operación (evento manager:log).
type LogEvent struct {
	Level   string `json:"level"` // "info" o "warn"
	Message string `json:"message"`
}

// ProgressEvent es el avance de una descarga (evento manager:progress).
type ProgressEvent struct {
	Label string `json:"label"`
	Done  int64  `json:"done"`
	Total int64  `json:"total"`
}

const (
	eventLog      = "manager:log"
	eventProgress = "manager:progress"
	// eventReleaseProgress es la descarga de una versión nueva: va al botón de la barra y no al
	// registro de la operación
	eventReleaseProgress = "manager:release-progress"
	// eventCloseRequested pide a la ventana el aviso de cambios sin aplicar antes de cerrar
	eventCloseRequested = "manager:close-requested"
)

// eventUI manda el registro y el progreso a la ventana como eventos.
type eventUI struct {
	lang language
	emit func(name string, data any)
	// progress es el evento del avance; vacío usa eventProgress
	progress string
	percent  map[string]int64
}

func (ui *eventUI) Lang() language { return ui.lang }

func (ui *eventUI) Info(message string) { ui.emit(eventLog, LogEvent{Level: "info", Message: message}) }

func (ui *eventUI) Warn(message string) { ui.emit(eventLog, LogEvent{Level: "warn", Message: message}) }

// Progress manda un evento por punto porcentual, no uno por bloque leído.
func (ui *eventUI) Progress(label string, done, total int64) {
	if total <= 0 {
		return
	}
	if ui.percent == nil {
		ui.percent = map[string]int64{}
	}
	percent := min(100, done*100/total)
	if last, ok := ui.percent[label]; ok && last == percent {
		return
	}
	ui.percent[label] = percent
	event := ui.progress
	if event == "" {
		event = eventProgress
	}
	ui.emit(event, ProgressEvent{Label: label, Done: done, Total: total})
}
