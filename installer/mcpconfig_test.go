package main

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const testCommand = "C:/Users/ana/.unicorn/bin/unicorn.exe"

func mcpPlan(project string, clientNames ...string) Plan {
	plan := Plan{Lang: spanish, Scope: scopeProject, Project: project, MCP: true}
	for _, name := range clientNames {
		plan.Clients = append(plan.Clients, Client{Name: name})
	}
	return plan
}

// mcpEnv es un entorno mínimo con el home del usuario indicado y sin variables.
func mcpEnv(t *testing.T, userHome string) environment {
	t.Helper()
	return environment{home: t.TempDir(), userHome: userHome, getenv: func(string) string { return "" }}
}

func mcpRead(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

func mcpWrite(t *testing.T, path, content string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

func TestInstallMCPCreatesMissingFile(t *testing.T) {
	project, userHome := t.TempDir(), t.TempDir()
	if err := installMCP(mcpPlan(project, "Claude Code"), testCommand, mcpEnv(t, userHome), &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	want := "{\n  \"mcpServers\": {\n    \"unicorn\": {\n      \"command\": \"" + testCommand + "\",\n      \"args\": [\n        \"mcp\"\n      ]\n    }\n  }\n}\n"
	if got := mcpRead(t, filepath.Join(project, ".mcp.json")); got != want {
		t.Fatalf("got:\n%s\nwant:\n%s", got, want)
	}
}

func TestInstallMCPKeepsOtherServersByteForByte(t *testing.T) {
	project := t.TempDir()
	path := filepath.Join(project, ".mcp.json")
	mcpWrite(t, path, "{\n\t\"mcpServers\": {\n\t\t\"otro\": {\"command\":  \"x\"}\n\t},\n\t\"extra\": [1,  2]\n}\n")

	if err := installMCP(mcpPlan(project, "Claude Code"), testCommand, mcpEnv(t, t.TempDir()), &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	got := mcpRead(t, path)
	for _, kept := range []string{"\t\t\"otro\": {\"command\":  \"x\"}", "\t\"extra\": [1,  2]\n}\n"} {
		if !strings.Contains(got, kept) {
			t.Fatalf("se perdió %q en:\n%s", kept, got)
		}
	}
	if !strings.Contains(got, `"unicorn"`) {
		t.Fatalf("falta unicorn en:\n%s", got)
	}
	if mcpRead(t, path+".bak-unicorn") != "{\n\t\"mcpServers\": {\n\t\t\"otro\": {\"command\":  \"x\"}\n\t},\n\t\"extra\": [1,  2]\n}\n" {
		t.Fatal("el respaldo no es el archivo original")
	}
}

func TestInstallMCPCompactExample(t *testing.T) {
	project := t.TempDir()
	path := filepath.Join(project, ".mcp.json")
	mcpWrite(t, path, `{"mcpServers":{"otro":{"command":"x"}}}`)

	if err := installMCP(mcpPlan(project, "Claude Code"), testCommand, mcpEnv(t, t.TempDir()), &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	want := `{"mcpServers":{"otro":{"command":"x"},"unicorn":{"command":"` + testCommand + `","args":["mcp"]}}}`
	if got := mcpRead(t, path); got != want {
		t.Fatalf("got %s\nwant %s", got, want)
	}
}

func TestInstallMCPReinstallDoesNotDuplicate(t *testing.T) {
	project := t.TempDir()
	path := filepath.Join(project, ".cursor", "mcp.json")
	plan := mcpPlan(project, "Cursor")
	for _, command := range []string{"/old/unicorn", testCommand, testCommand} {
		if err := installMCP(plan, command, mcpEnv(t, t.TempDir()), &recordingUI{}); err != nil {
			t.Fatal(err)
		}
	}
	got := mcpRead(t, path)
	if strings.Count(got, `"unicorn"`) != 1 || strings.Contains(got, "/old/") || !strings.Contains(got, testCommand) {
		t.Fatalf("reinstalación incorrecta:\n%s", got)
	}
}

func TestInstallMCPJSONCIsNotTouched(t *testing.T) {
	project := t.TempDir()
	path := filepath.Join(project, ".mcp.json")
	original := "{\n  // mis servidores\n  \"mcpServers\": {}\n}\n"
	mcpWrite(t, path, original)
	ui := &recordingUI{}

	if err := installMCP(mcpPlan(project, "Claude Code"), testCommand, mcpEnv(t, t.TempDir()), ui); err != nil {
		t.Fatal(err)
	}
	if mcpRead(t, path) != original {
		t.Fatal("se modificó un archivo con comentarios")
	}
	if _, err := os.Stat(path + ".bak-unicorn"); err == nil {
		t.Fatal("no debería haber respaldo")
	}
	if !ui.contains(`"unicorn"`) || !ui.contains("a mano") {
		t.Fatalf("falta la instrucción manual: %v", ui.messages)
	}
}

func TestInstallMCPNestedRootCreatedInsideExistingFile(t *testing.T) {
	project := t.TempDir()
	path := filepath.Join(project, "opencode.json")
	mcpWrite(t, path, "{\n  \"theme\": \"dark\"\n}\n")

	if err := installMCP(mcpPlan(project, "OpenCode"), testCommand, mcpEnv(t, t.TempDir()), &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	got := mcpRead(t, path)
	if !strings.HasPrefix(got, "{\n  \"theme\": \"dark\",\n  \"mcp\": {\n    \"servers\": {") || !strings.Contains(got, `"type": "local"`) {
		t.Fatalf("resultado inesperado:\n%s", got)
	}
}

func TestInstallMCPUserScopeUsesUserFile(t *testing.T) {
	userHome := t.TempDir()
	plan := Plan{Lang: spanish, Scope: scopeUser, MCP: true, Clients: []Client{{Name: "Antigravity"}}}
	if err := installMCP(plan, testCommand, mcpEnv(t, userHome), &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if !fileExists(filepath.Join(userHome, ".gemini", "config", "mcp_config.json")) {
		t.Fatal("falta el archivo de usuario")
	}
}

func TestInstallMCPClientWithoutFileInScopeIsSkipped(t *testing.T) {
	ui := &recordingUI{}
	plan := Plan{Lang: spanish, Scope: scopeUser, MCP: true, Clients: []Client{{Name: "GitHub Copilot"}}}
	if err := installMCP(plan, testCommand, mcpEnv(t, t.TempDir()), ui); err != nil {
		t.Fatal(err)
	}
	if !ui.contains("no tiene configuración MCP en este alcance") {
		t.Fatalf("falta el aviso: %v", ui.messages)
	}
}

func TestInstallMCPUnsupportedClientIsReported(t *testing.T) {
	ui := &recordingUI{}
	if err := installMCP(mcpPlan(t.TempDir(), "Zed"), testCommand, mcpEnv(t, t.TempDir()), ui); err != nil {
		t.Fatal(err)
	}
	if !ui.contains("solo recibe la skill") {
		t.Fatalf("falta el aviso: %v", ui.messages)
	}
}

func TestInstallMCPDisabledDoesNothing(t *testing.T) {
	project := t.TempDir()
	plan := mcpPlan(project, "Claude Code")
	plan.MCP = false
	if err := installMCP(plan, testCommand, mcpEnv(t, t.TempDir()), &recordingUI{}); err != nil {
		t.Fatal(err)
	}
	if fileExists(filepath.Join(project, ".mcp.json")) {
		t.Fatal("no debería escribir con MCP desactivado")
	}
}

func TestMergeTOMLKeepsOtherTables(t *testing.T) {
	original := "model = \"o3\"\n\n[mcp_servers.otro]\ncommand = \"x\"  # propio\n\n[projects.\"C:/p\"]\ntrust_level = \"trusted\"\n"
	merged, err := mergeTOML([]byte(original), testCommand)
	if err != nil {
		t.Fatal(err)
	}
	got := string(merged)
	if !strings.HasPrefix(got, original+"\n[mcp_servers.unicorn]\n") {
		t.Fatalf("el resto no se conservó:\n%s", got)
	}
	if !strings.HasSuffix(got, "command = \""+testCommand+"\"\nargs = [\"mcp\"]\n") {
		t.Fatalf("falta la tabla unicorn:\n%s", got)
	}
}

func TestMergeTOMLReplacesExistingTable(t *testing.T) {
	original := "[a]\nx = 1\n\n[mcp_servers.unicorn]\ncommand = \"/old\"\nargs = [\"mcp\"]\n\n[mcp_servers.unicorn.env]\nK = \"v\"\n\n# de b\n[b]\ny = 2\n"
	merged, err := mergeTOML([]byte(original), testCommand)
	if err != nil {
		t.Fatal(err)
	}
	want := "[a]\nx = 1\n\n[mcp_servers.unicorn]\ncommand = \"" + testCommand + "\"\nargs = [\"mcp\"]\n\n# de b\n[b]\ny = 2\n"
	if string(merged) != want {
		t.Fatalf("got:\n%s\nwant:\n%s", merged, want)
	}
	again, err := mergeTOML(merged, testCommand)
	if err != nil || string(again) != want {
		t.Fatalf("no es idempotente: %v\n%s", err, again)
	}
}

func TestMergeTOMLCreatesFileAndRejectsInvalid(t *testing.T) {
	created, err := mergeTOML(nil, testCommand)
	if err != nil || string(created) != "[mcp_servers.unicorn]\ncommand = \""+testCommand+"\"\nargs = [\"mcp\"]\n" {
		t.Fatalf("got %q, %v", created, err)
	}
	if _, err := mergeTOML([]byte("esto = = no es toml"), testCommand); !errors.Is(err, errUnmergeable) {
		t.Fatalf("error = %v, se esperaba errUnmergeable", err)
	}
}

func TestMergeJSONRejectsNonObjectPath(t *testing.T) {
	_, err := mergeJSON([]byte(`{"mcpServers": []}`), []string{"mcpServers"}, commandEntry(testCommand))
	if !errors.Is(err, errUnmergeable) {
		t.Fatalf("error = %v, se esperaba errUnmergeable", err)
	}
}

func TestMergeJSONIntoEmptyObject(t *testing.T) {
	merged, err := mergeJSON([]byte("{}\n"), []string{"mcpServers"}, commandEntry(testCommand))
	if err != nil {
		t.Fatal(err)
	}
	if !strings.HasPrefix(string(merged), "{\n  \"mcpServers\": {\n    \"unicorn\": {") || !strings.HasSuffix(string(merged), "}\n") {
		t.Fatalf("resultado inesperado:\n%s", merged)
	}
}
