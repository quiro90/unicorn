package main

import (
	"encoding/json"
	"path/filepath"
	"strings"
	"testing"
)

// TestPiExtensionHasTheBinaryAndTheEvents: la plantilla queda con la marca, la ruta del binario
// como texto de JS (con espacios y barras normales) y los cuatro eventos.
func TestPiExtensionHasTheBinaryAndTheEvents(t *testing.T) {
	bin := filepath.Join("C:", "Program Files", "unicorn", "unicorn.exe")
	ext := string(piScript.render(bin))
	quoted, _ := json.Marshal(filepath.ToSlash(bin))
	if !piScript.owns([]byte(ext)) || !strings.Contains(ext, "const UNICORN: string = "+string(quoted)+";") {
		t.Fatalf("marca o binario:\n%s", ext[:min(len(ext), 600)])
	}
	if strings.Contains(ext, "__UNICORN_BIN__") {
		t.Fatal("quedó el marcador de la plantilla")
	}
	for _, event := range []string{`"session_start"`, `"before_agent_start"`, `"tool_call"`, `"tool_result"`, `"--agent", "pi"`} {
		if !strings.Contains(ext, event) {
			t.Errorf("falta %s", event)
		}
	}
}

// TestPiExtensionFollowsTheSelection: elegir Pi escribe la extensión (y el aviso de /reload),
// reaplicar no la cambia, desmarcarlo la borra y un unicorn.ts de la persona no se toca.
func TestPiExtensionFollowsTheSelection(t *testing.T) {
	service, _, _ := testService(t)
	file := filepath.Join(service.env.userHome, ".pi", "agent", "extensions", "unicorn.ts")
	apply := func(clients ...string) Result {
		t.Helper()
		result, err := service.Install(ApplyRequest{Language: "es", Clients: append([]string{"Cursor"}, clients...)})
		if err != nil {
			t.Fatal(err)
		}
		return result
	}

	first := apply("Pi")
	if !piScript.owns([]byte(readText(t, file))) || !hasNote(first, "Pi") {
		t.Fatalf("extensión o aviso: %+v", first.Next)
	}
	if again := apply("Pi"); hasNote(again, "Pi") {
		t.Fatalf("sin cambios no se repite el aviso: %+v", again.Next)
	}
	apply()
	if fileExists(file) {
		t.Fatal("desmarcar Pi no borró la extensión")
	}

	writeText(t, file, "// mine\nexport default function () {}\n")
	result := apply("Pi")
	if readText(t, file) != "// mine\nexport default function () {}\n" {
		t.Fatal("se tocó el unicorn.ts de la persona")
	}
	manual := false
	for _, step := range result.Next {
		manual = manual || (step.Client == "Pi" && step.Kind == "manual" && piScript.owns([]byte(step.Snippet)) && strings.Contains(step.Text, "unicorn.ts"))
	}
	if !manual {
		t.Fatalf("falta el paso manual con la extensión: %+v", result.Next)
	}
	apply()
	if !fileExists(file) {
		t.Fatal("desmarcar Pi borró el archivo de la persona")
	}
}

func hasNote(result Result, client string) bool {
	for _, step := range result.Next {
		if step.Client == client && step.Kind == "note" {
			return true
		}
	}
	return false
}
