package main

// Plan es lo que la ventana pide instalar o modificar. Todo se instala para el usuario actual
// (~/.unicorn, sus clientes y su almacén seguro); los pasos de instalación lo reciben sin
// modificarlo. Cada cliente recibe la skill y, si lo soporta, el hook.
type Plan struct {
	Lang    language
	Clients []Client
	// ClaudeProfiles y CodexProfiles son las carpetas de configuración elegidas de esos
	// clientes (~/.claude, ~/.claude-personal…).
	ClaudeProfiles []string
	CodexProfiles  []string
	// Providers son las API elegidas, con su clave (que solo va al almacén seguro).
	Providers []choice
	// AddPath agrega <home>/bin al PATH del usuario; en falso no se toca (quitarlo es aparte).
	AddPath bool
	// Shortcut crea el acceso directo al manager; en falso no se toca.
	Shortcut bool
	// Modify indica que ya había una instalación: se cambia lo elegido y se quita lo que se
	// desmarcó.
	Modify bool
}

// sensitive es un valor que nunca debe mostrarse: ni en logs ni al imprimir el plan.
type sensitive string

func (sensitive) String() string   { return "***" }
func (sensitive) GoString() string { return `"***"` }
