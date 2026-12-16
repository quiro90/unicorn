package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"slices"
)

// Edición mínima de JSON: cambia solo los bytes de lo que agrega o quita y conserva el
// formato del resto (sangría, orden, saltos de línea). La usan los hooks de los clientes.

// errUnmergeable indica que el archivo existe pero no se puede editar sin
// riesgo (JSONC, estructura inesperada); la persona recibe la entrada para
// agregarla a mano.
var errUnmergeable = errors.New("no se puede fusionar de forma segura")

// span es un elemento de un arreglo, con sus posiciones.
type span struct{ start, end int }

// topObject valida data y devuelve dónde abre su objeto raíz. Un archivo vacío
// se trata como `{}`.
func topObject(data []byte) ([]byte, int, error) {
	if len(bytes.TrimSpace(data)) == 0 {
		data = []byte("{}\n")
	}
	if !json.Valid(data) {
		return nil, 0, fmt.Errorf("%w: el archivo no es JSON válido (¿tiene comentarios?)", errUnmergeable)
	}
	open := skipSpace(data, 0)
	if data[open] != '{' {
		return nil, 0, fmt.Errorf("%w: la raíz del archivo no es un objeto", errUnmergeable)
	}
	return data, open, nil
}

// upsertElement deja value en el arreglo de la ruta keys: reemplaza el primer
// elemento para el que mine es true o, si no hay, lo agrega al final. Crea los
// objetos y el arreglo que falten.
func upsertElement(data []byte, keys []string, value any, mine func([]byte) bool) ([]byte, error) {
	data, open, err := topObject(data)
	if err != nil {
		return nil, err
	}
	opens, err := descend(data, open, keys)
	if err != nil {
		return nil, err
	}
	if found := len(opens); found < len(keys) {
		parent := open
		if found > 0 {
			parent = opens[found-1]
		}
		return insertMember(data, parent, keys[found], nest(keys[found+1:], []any{value}))
	}
	array := opens[len(opens)-1]
	elements, closeIdx := scanElements(data, array)
	for _, element := range elements {
		if mine(data[element.start:element.end]) {
			indent, multiline := layoutAt(data, element.start)
			rendered, err := renderValue(data, value, indent, multiline)
			if err != nil {
				return nil, err
			}
			return splice(data, element.start, element.end, rendered), nil
		}
	}
	return appendChild(data, array, closeIdx, elements, func(indent string, multiline bool) ([]byte, error) {
		return renderValue(data, value, indent, multiline)
	})
}

// removeElements quita del arreglo de la ruta keys los elementos para los que
// mine es true; si el arreglo queda vacío, quita también su clave. Lo demás
// queda igual.
func removeElements(data []byte, keys []string, mine func([]byte) bool) ([]byte, error) {
	data, open, err := topObject(data)
	if err != nil {
		return nil, err
	}
	opens, err := descend(data, open, keys)
	if err != nil || len(opens) < len(keys) {
		return data, nil // no hay nada nuestro
	}
	array, parent := opens[len(opens)-1], open
	if len(opens) > 1 {
		parent = opens[len(opens)-2]
	}
	for {
		elements, _ := scanElements(data, array)
		index := slices.IndexFunc(elements, func(e span) bool { return mine(data[e.start:e.end]) })
		switch {
		case index < 0:
			return data, nil
		case len(elements) == 1:
			return removeMember(data, parent, keys[len(keys)-1]), nil
		case index == 0:
			data = splice(data, elements[0].start, elements[1].start, nil)
		default:
			data = splice(data, elements[index-1].end, elements[index].end, nil)
		}
	}
}

// removeMember quita la clave key del objeto que abre en data[open].
func removeMember(data []byte, open int, key string) []byte {
	members, closeIdx := scanMembers(data, open)
	index := slices.IndexFunc(members, func(m member) bool { return m.key == key })
	switch {
	case index < 0:
		return data
	case len(members) == 1:
		return splice(data, open+1, closeIdx, nil)
	case index == 0:
		return splice(data, members[0].keyStart, members[1].keyStart, nil)
	}
	return splice(data, members[index-1].valueEnd, members[index].valueEnd, nil)
}

// elementsAt devuelve los elementos del arreglo de la ruta keys (nil si no hay).
func elementsAt(data []byte, keys []string) [][]byte {
	data, open, err := topObject(data)
	if err != nil {
		return nil
	}
	opens, err := descend(data, open, keys)
	if err != nil || len(opens) < len(keys) {
		return nil
	}
	elements, _ := scanElements(data, opens[len(opens)-1])
	out := make([][]byte, len(elements))
	for i, element := range elements {
		out[i] = data[element.start:element.end]
	}
	return out
}

// descend baja por keys desde el objeto que abre en data[open]: las claves intermedias tienen
// que ser objetos y la última un arreglo. Devuelve dónde abre el valor de cada clave encontrada;
// si falta una, corta ahí (menos posiciones que claves). Una clave con otra forma es un error.
func descend(data []byte, open int, keys []string) ([]int, error) {
	var opens []int
	for i, key := range keys {
		members, _ := scanMembers(data, open)
		index := slices.IndexFunc(members, func(m member) bool { return m.key == key })
		if index < 0 {
			return opens, nil
		}
		open = members[index].valueStart
		want := byte('{')
		if i == len(keys)-1 {
			want = '['
		}
		if data[open] != want {
			return nil, fmt.Errorf("%w: %q no tiene la forma esperada", errUnmergeable, key)
		}
		opens = append(opens, open)
	}
	return opens, nil
}

// scanElements recorre el arreglo que abre en data[open]; data es JSON válido.
func scanElements(data []byte, open int) (elements []span, closeIdx int) {
	i := open + 1
	for {
		i = skipSpace(data, i)
		switch data[i] {
		case ']':
			return elements, i
		case ',':
			i++
			continue
		}
		end := valueEndAt(data, i)
		elements = append(elements, span{i, end})
		i = end
	}
}

type jsonField struct {
	key   string
	value any
}

// jsonObject es un objeto JSON que conserva el orden de sus campos.
type jsonObject []jsonField

func (object jsonObject) MarshalJSON() ([]byte, error) {
	var out bytes.Buffer
	out.WriteByte('{')
	for i, field := range object {
		if i > 0 {
			out.WriteByte(',')
		}
		key, err := encodeJSON(field.key, "", "")
		if err != nil {
			return nil, err
		}
		value, err := encodeJSON(field.value, "", "")
		if err != nil {
			return nil, err
		}
		out.Write(key)
		out.WriteByte(':')
		out.Write(value)
	}
	out.WriteByte('}')
	return out.Bytes(), nil
}

// encodeJSON serializa sin escapar <, > ni & (las rutas pueden tenerlos).
func encodeJSON(value any, prefix, indent string) ([]byte, error) {
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent(prefix, indent)
	if err := encoder.Encode(value); err != nil {
		return nil, err
	}
	return bytes.TrimRight(out.Bytes(), "\n"), nil
}

// nest envuelve leaf en objetos anidados, uno por clave.
func nest(keys []string, leaf any) any {
	for i := len(keys) - 1; i >= 0; i-- {
		leaf = jsonObject{{keys[i], leaf}}
	}
	return leaf
}

// member es una entrada `"clave": valor` de un objeto, con sus posiciones.
type member struct {
	key        string
	keyStart   int
	valueStart int
	valueEnd   int
}

// insertMember agrega `"key": value` al final del objeto que abre en data[open].
func insertMember(data []byte, open int, key string, value any) ([]byte, error) {
	members, closeIdx := scanMembers(data, open)
	children := make([]span, len(members))
	for i, m := range members {
		children[i] = span{m.keyStart, m.valueEnd}
	}
	return appendChild(data, open, closeIdx, children, func(indent string, multiline bool) ([]byte, error) {
		return renderMember(data, key, value, indent, multiline)
	})
}

// appendChild agrega al final del objeto o arreglo que abre en data[open] (y cierra en
// closeIdx) lo que devuelve render, con el estilo de sus hijos: la sangría y los saltos del
// primero, o los del archivo si está vacío. children son los hijos que ya tiene.
func appendChild(data []byte, open, closeIdx int, children []span, render func(indent string, multiline bool) ([]byte, error)) ([]byte, error) {
	if len(children) == 0 {
		base := lineIndent(data, open)
		indent := base + indentUnit(data)
		multiline := bytes.Contains(data, []byte("\n")) || open == skipSpace(data, 0)
		text, err := render(indent, multiline)
		if err != nil {
			return nil, err
		}
		if multiline {
			eol := eolOf(data)
			text = []byte(eol + indent + string(text) + eol + base)
		}
		return splice(data, open+1, closeIdx, text), nil
	}
	first, last := children[0], children[len(children)-1]
	indent, multiline := layoutAt(data, first.start)
	text, err := render(indent, multiline)
	if err != nil {
		return nil, err
	}
	separator := string(data[open+1 : first.start]) // espacios entre la apertura y el primer hijo
	if multiline {
		separator = eolOf(data) + indent
	}
	return splice(data, last.end, last.end, []byte(","+separator+string(text))), nil
}

func renderMember(data []byte, key string, value any, indent string, multiline bool) ([]byte, error) {
	name, err := encodeJSON(key, "", "")
	if err != nil {
		return nil, err
	}
	rendered, err := renderValue(data, value, indent, multiline)
	if err != nil {
		return nil, err
	}
	colon := ":"
	if multiline {
		colon = ": "
	}
	return append(append(name, colon...), rendered...), nil
}

func renderValue(data []byte, value any, indent string, multiline bool) ([]byte, error) {
	if !multiline {
		return encodeJSON(value, "", "")
	}
	out, err := encodeJSON(value, indent, indentUnit(data))
	if err != nil {
		return nil, err
	}
	if eol := eolOf(data); eol != "\n" {
		out = bytes.ReplaceAll(out, []byte("\n"), []byte(eol))
	}
	return out, nil
}

func splice(data []byte, from, to int, text []byte) []byte {
	out := make([]byte, 0, len(data)-(to-from)+len(text))
	out = append(out, data[:from]...)
	out = append(out, text...)
	return append(out, data[to:]...)
}

func eolOf(data []byte) string {
	if bytes.Contains(data, []byte("\r\n")) {
		return "\r\n"
	}
	return "\n"
}

func indentUnit(data []byte) string {
	if bytes.Contains(data, []byte("\n\t")) {
		return "\t"
	}
	return "  "
}

// layoutAt dice si la clave en keyStart abre su propia línea y con qué sangría.
func layoutAt(data []byte, keyStart int) (indent string, multiline bool) {
	start := keyStart
	for start > 0 && (data[start-1] == ' ' || data[start-1] == '\t') {
		start--
	}
	if start > 0 && data[start-1] == '\n' {
		return string(data[start:keyStart]), true
	}
	return "", false
}

// lineIndent es la sangría de la línea que contiene data[pos].
func lineIndent(data []byte, pos int) string {
	start := bytes.LastIndexByte(data[:pos], '\n') + 1
	end := start
	for end < pos && (data[end] == ' ' || data[end] == '\t') {
		end++
	}
	return string(data[start:end])
}

// scanMembers recorre el objeto que abre en data[open]; data es JSON válido.
func scanMembers(data []byte, open int) (members []member, closeIdx int) {
	i := open + 1
	for {
		i = skipSpace(data, i)
		switch data[i] {
		case '}':
			return members, i
		case ',':
			i++
			continue
		}
		keyEnd := stringEnd(data, i)
		var key string
		_ = json.Unmarshal(data[i:keyEnd], &key) // data ya se validó
		valueStart := skipSpace(data, skipSpace(data, keyEnd)+1)
		stop := valueEndAt(data, valueStart)
		members = append(members, member{key: key, keyStart: i, valueStart: valueStart, valueEnd: stop})
		i = stop
	}
}

func skipSpace(data []byte, i int) int {
	for i < len(data) && (data[i] == ' ' || data[i] == '\t' || data[i] == '\r' || data[i] == '\n') {
		i++
	}
	return i
}

// stringEnd devuelve la posición posterior a la comilla de cierre.
func stringEnd(data []byte, i int) int {
	for i++; ; i++ {
		switch data[i] {
		case '\\':
			i++
		case '"':
			return i + 1
		}
	}
}

// valueEndAt devuelve la posición posterior al valor que empieza en data[i].
func valueEndAt(data []byte, i int) int {
	switch data[i] {
	case '"':
		return stringEnd(data, i)
	case '{', '[':
		depth := 0
		for ; ; i++ {
			switch data[i] {
			case '"':
				i = stringEnd(data, i) - 1
			case '{', '[':
				depth++
			case '}', ']':
				if depth--; depth == 0 {
					return i + 1
				}
			}
		}
	}
	if length := bytes.IndexAny(data[i:], ",}] \t\r\n"); length >= 0 {
		return i + length
	}
	return len(data)
}
