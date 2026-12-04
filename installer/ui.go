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
