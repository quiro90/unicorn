package main

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/pelletier/go-toml/v2"
)

const tomlTable = "mcp_servers." + mcpServerName

// mergeTOML devuelve data con la tabla [mcp_servers.unicorn] reemplazada (o
// agregada al final) y el resto del archivo igual, editado como texto.
func mergeTOML(data []byte, command string) ([]byte, error) {
	if err := validTOML(data); err != nil {
		return nil, fmt.Errorf("%w: el archivo no es TOML válido: %v", errUnmergeable, err)
	}
	text := string(data)
	eol := eolOf(data)
	block := "[" + tomlTable + "]" + eol +
		"command = " + strconv.Quote(command) + eol +
		`args = ["mcp"]` + eol

	merged, replaced := replaceTable(text, block)
	if !replaced {
		merged = appendTable(text, block, eol)
	}
	if err := validTOML([]byte(merged)); err != nil {
		return nil, fmt.Errorf("%w: el resultado no sería TOML válido: %v", errUnmergeable, err)
	}
	return []byte(merged), nil
}

// removeTOML devuelve data sin la tabla unicorn ni sus subtablas.
func removeTOML(data []byte) ([]byte, error) {
	if err := validTOML(data); err != nil {
		return nil, fmt.Errorf("%w: el archivo no es TOML válido: %v", errUnmergeable, err)
	}
	removed, _ := replaceTable(string(data), "")
	return []byte(removed), nil
}

func validTOML(data []byte) error {
	var parsed map[string]any
	return toml.Unmarshal(data, &parsed)
}

// replaceTable quita la tabla unicorn y sus subtablas, y deja block donde
// estaba la primera. Los comentarios y líneas en blanco que preceden a la
// tabla siguiente se conservan.
func replaceTable(text, block string) (string, bool) {
	var out strings.Builder
	var pending []string // blancos y comentarios que quizá pertenezcan a la tabla siguiente
	inside, replaced := false, false
	for _, line := range strings.SplitAfter(text, "\n") {
		name, isHeader := tableHeader(line)
		switch {
		case isHeader && (name == tomlTable || strings.HasPrefix(name, tomlTable+".")):
			pending = nil
			if !replaced {
				out.WriteString(block)
				replaced = true
			}
			inside = true
		case isHeader:
			inside = false
			out.WriteString(strings.Join(pending, ""))
			pending = nil
			out.WriteString(line)
		case inside && isBlankOrComment(line):
			pending = append(pending, line)
		case inside:
			pending = nil // línea de la tabla que se reemplaza
		default:
			out.WriteString(line)
		}
	}
	out.WriteString(strings.Join(pending, ""))
	return out.String(), replaced
}

// appendTable agrega block al final, separado del contenido por una línea en blanco.
func appendTable(text, block, eol string) string {
	if strings.TrimSpace(text) == "" {
		return block
	}
	if !strings.HasSuffix(text, "\n") {
		text += eol
	}
	lines := strings.Split(strings.TrimSuffix(text, "\n"), "\n")
	if strings.TrimSpace(lines[len(lines)-1]) != "" {
		text += eol
	}
	return text + block
}

var tomlNameCleaner = strings.NewReplacer(" ", "", "\t", "", `"`, "", "'", "")

// tableHeader reconoce una línea `[a.b]` o `[[a.b]]` y devuelve su nombre sin
// espacios ni comillas.
func tableHeader(line string) (name string, ok bool) {
	trimmed := strings.TrimSpace(line)
	if !strings.HasPrefix(trimmed, "[") {
		return "", false
	}
	trimmed = strings.TrimLeft(trimmed, "[")
	end := strings.Index(trimmed, "]")
	if end < 0 {
		return "", false
	}
	return tomlNameCleaner.Replace(trimmed[:end]), true
}

func isBlankOrComment(line string) bool {
	trimmed := strings.TrimSpace(line)
	return trimmed == "" || strings.HasPrefix(trimmed, "#")
}
