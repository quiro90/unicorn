package main

import (
	"bufio"
	"errors"
	"fmt"
	"io"
	"os"
	"slices"
	"strconv"
	"strings"

	"github.com/charmbracelet/huh"
	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/term"
	"github.com/muesli/termenv"
)

type language string

const (
	spanish language = "es"
	english language = "en"
)

func (lang language) text(es, en string) string {
	if lang == english {
		return en
	}
	return es
}

type installationCancelled language

func (cancelled installationCancelled) Error() string {
	return language(cancelled).text("instalación cancelada", "installation cancelled")
}

// terminal pregunta con una TUI (huh) o, en modo plain o sin terminal, con
// prompts numerados sobre in/out.
type terminal struct {
	language
	in          io.Reader
	out         io.Writer
	scanner     *bufio.Scanner
	interactive bool
	height      int
	renderer    *lipgloss.Renderer
	// note es una explicación breve que se muestra en gris bajo la próxima pregunta.
	note string
}

// explain devuelve el menú con una nota breve (en gris) para la próxima pregunta.
func (menu terminal) explain(note string) terminal {
	menu.note = note
	return menu
}

// description junta la nota y la ayuda de teclas, separadas por una línea en blanco.
func (menu terminal) description(keys string) string {
	if menu.note == "" {
		return keys
	}
	return menu.note + "\n\n" + keys
}

// printNote muestra la nota en modo plain, sangrada bajo la pregunta.
func (menu terminal) printNote() {
	if menu.note != "" {
		fmt.Fprintf(menu.out, "   %s\n", strings.ReplaceAll(menu.note, "\n", "\n   "))
	}
}

func newTerminal(input io.Reader, output io.Writer, lang language, plain bool) (terminal, func()) {
	menu := terminal{language: lang, in: input, out: output, scanner: bufio.NewScanner(input)}
	inFile, inputIsFile := input.(*os.File)
	outFile, outputIsFile := output.(*os.File)
	if plain || os.Getenv("TERM") == "dumb" || !inputIsFile || !outputIsFile ||
		!term.IsTerminal(inFile.Fd()) || !term.IsTerminal(outFile.Fd()) {
		return menu, func() {}
	}
	restore, err := termenv.EnableVirtualTerminalProcessing(termenv.NewOutput(outFile))
	if err != nil {
		return menu, func() {}
	}
	_, menu.height, _ = term.GetSize(outFile.Fd())
	menu.interactive = true
	menu.renderer = lipgloss.NewRenderer(output)
	return menu, func() { _ = restore() }
}

// accentColor es el color principal de Unicorn (verde agua).
const accentColor = "#2EB89E"

func (menu terminal) accent() lipgloss.Style {
	return menu.renderer.NewStyle().Foreground(lipgloss.Color(accentColor))
}

// header muestra el título con la versión. Solo en una terminal interactiva: con --plain o
// con la salida redirigida no se imprime nada (sin emoji ni color en logs).
func (menu terminal) header(version string) {
	if !menu.interactive {
		return
	}
	title := menu.accent().Bold(true).Render("🦄 Unicorn")
	dim := menu.renderer.NewStyle().Foreground(lipgloss.Color("#808080")).Render(version)
	fmt.Fprintf(menu.out, "\n%s %s\n\n", title, dim)
}

func (menu terminal) status(symbol, color, message string) {
	if menu.interactive {
		symbol = menu.renderer.NewStyle().Foreground(lipgloss.Color(color)).Render(symbol)
		message = symbol + " " + message
	}
	fmt.Fprintln(menu.out, message)
}

func (menu terminal) form(field huh.Field) error {
	theme := huh.ThemeBase()
	theme.Focused.Base = menu.renderer.NewStyle().PaddingLeft(2)
	theme.Focused.Title = menu.renderer.NewStyle().Bold(true)
	theme.Focused.Description = menu.renderer.NewStyle().Foreground(lipgloss.Color("#808080"))
	theme.Focused.SelectSelector = menu.accent().SetString("› ")
	theme.Focused.MultiSelectSelector = theme.Focused.SelectSelector
	theme.Focused.SelectedPrefix = menu.accent().SetString("[✓] ")
	theme.Focused.UnselectedPrefix = menu.renderer.NewStyle().Faint(true).SetString("[ ] ")
	theme.Focused.SelectedOption = menu.accent().Bold(true)
	theme.Focused.FocusedButton = menu.accent().Bold(true).Padding(0, 1)
	theme.Focused.BlurredButton = menu.renderer.NewStyle().Faint(true).Padding(0, 1)
	theme.Blurred = theme.Focused
	keys := huh.NewDefaultKeyMap()
	keys.Quit.SetKeys("esc", "ctrl+c")
	form := huh.NewForm(huh.NewGroup(field)).WithTheme(theme).WithKeyMap(keys).
		WithInput(menu.in).WithOutput(menu.out).WithAccessible(false).WithShowHelp(false)
	err := form.Run()
	if form.State == huh.StateAborted || errors.Is(err, huh.ErrUserAborted) {
		return installationCancelled(menu.language)
	}
	return err
}

func (menu terminal) optionsHeight(count int) int {
	height := min(count+3, 11)
	if menu.height > 0 {
		height = min(height, max(4, menu.height-4))
	}
	return height
}

// choose pregunta por una opción y devuelve su índice; selected es la opción por defecto.
func (menu terminal) choose(title string, options []string, selected int) (int, error) {
	if menu.interactive {
		items := make([]huh.Option[int], len(options))
		for i, label := range options {
			items[i] = huh.NewOption(label, i)
		}
		choice := selected
		field := huh.NewSelect[int]().Title(title).Description(menu.description(menu.text(
			"↑ ↓ Moverse    Enter Elegir    Esc Cancelar",
			"↑ ↓ Move    Enter Choose    Esc Cancel",
		))).Options(items...).Value(&choice).Filtering(false).Height(menu.optionsHeight(len(options)))
		err := menu.form(field)
		return choice, err
	}
	fmt.Fprintln(menu.out, title)
	menu.printNote()
	for i, option := range options {
		fmt.Fprintf(menu.out, "%2d) %s\n", i+1, option)
	}
	answer, err := menu.ask(fmt.Sprintf(menu.text("Opción [%d]", "Option [%d]"), selected+1))
	if err != nil {
		return 0, err
	}
	if answer == "" {
		return selected, nil
	}
	index, err := parseListNumber(answer, len(options))
	if err != nil {
		return 0, errors.New(menu.text("elige un número de la lista", "choose a number from the list"))
	}
	return index, nil
}

// chooseMany pregunta por varias opciones y devuelve sus índices en orden;
// marked son las que empiezan marcadas (y el valor por defecto en modo plain).
// Con required hay que elegir al menos una; si no, en modo plain "none" no elige ninguna.
func (menu terminal) chooseMany(title string, options []string, marked []int, required bool) ([]int, error) {
	if menu.interactive {
		items := make([]huh.Option[int], len(options))
		for i, label := range options {
			items[i] = huh.NewOption(label, i).Selected(slices.Contains(marked, i))
		}
		choices := slices.Clone(marked)
		field := huh.NewMultiSelect[int]().Title(title).Description(menu.description(menu.text(
			"↑ ↓ Moverse    [Espacio] Marcar    [Enter] Confirmar    [Esc] Cancelar",
			"↑ ↓ Move    [Space] Mark    [Enter] Confirm    [Esc] Cancel",
		))).Options(items...).Value(&choices).Filterable(false).Height(menu.optionsHeight(len(options))).
			Validate(func(selected []int) error {
				if required && len(selected) == 0 {
					return errors.New(menu.text("Marca al menos una opción", "Mark at least one option"))
				}
				return nil
			})
		err := menu.form(field)
		slices.Sort(choices)
		return choices, err
	}
	fmt.Fprintln(menu.out, title)
	menu.printNote()
	for i, option := range options {
		fmt.Fprintf(menu.out, "%2d) %s\n", i+1, option)
	}
	defaults := make([]string, len(marked))
	for i, index := range marked {
		defaults[i] = strconv.Itoa(index + 1)
	}
	hint := menu.text("ej. 1,2", "e.g. 1,2")
	if !required {
		hint += menu.text(" o none", " or none")
	}
	answer, err := menu.ask(fmt.Sprintf(menu.text("Opciones, %s [%s]", "Options, %s [%s]"), hint, strings.Join(defaults, ",")))
	if err != nil {
		return nil, err
	}
	if answer == "" {
		return marked, nil
	}
	if !required && answer == "none" {
		return nil, nil
	}
	var choices []int
	for number := range strings.SplitSeq(answer, ",") {
		index, err := parseListNumber(strings.TrimSpace(number), len(options))
		if err != nil {
			return nil, errors.New(menu.text("elige uno o más números de la lista, separados por comas", "choose one or more numbers from the list, separated by commas"))
		}
		if !slices.Contains(choices, index) {
			choices = append(choices, index)
		}
	}
	slices.Sort(choices)
	return choices, nil
}

// confirm hace una pregunta de sí o no; def se usa con Enter en modo plain.
func (menu terminal) confirm(question string, def bool) (bool, error) {
	if menu.interactive {
		answer := def
		field := huh.NewConfirm().Title(question).Value(&answer).
			Affirmative(menu.text("Sí", "Yes")).Negative("No").
			Description(menu.description(menu.text("←/→ Elegir    Enter Confirmar    Esc Cancelar", "←/→ Choose    Enter Confirm    Esc Cancel")))
		err := menu.form(field)
		return answer, err
	}
	if menu.note != "" {
		fmt.Fprintln(menu.out, question)
		menu.printNote()
		question = menu.text("Respuesta", "Answer")
	}
	hint := menu.text("[S/n]", "[Y/n]")
	if !def {
		hint = menu.text("[s/N]", "[y/N]")
	}
	for {
		answer, err := menu.ask(question + " " + hint)
		if err != nil {
			return false, err
		}
		switch strings.ToLower(answer) {
		case "":
			return def, nil
		case "s", "si", "sí", "y", "yes":
			return true, nil
		case "n", "no":
			return false, nil
		}
		fmt.Fprintln(menu.out, menu.text("responde s o n", "answer y or n"))
	}
}

func (menu terminal) ask(label string) (string, error) {
	fmt.Fprint(menu.out, label+": ")
	if !menu.scanner.Scan() {
		if err := menu.scanner.Err(); err != nil {
			return "", err
		}
		return "", io.EOF
	}
	return strings.TrimSpace(menu.scanner.Text()), nil
}

// parseListNumber convierte un número de lista (desde 1) en un índice válido.
func parseListNumber(text string, count int) (int, error) {
	number, err := strconv.Atoi(text)
	if err != nil || number < 1 || number > count || strconv.Itoa(number) != text {
		return 0, errors.New("número fuera de la lista")
	}
	return number - 1, nil
}

// askSecret pide un valor sin mostrarlo: con entrada oculta (huh) o, en modo
// plain, sin eco si la entrada es una terminal.
func (menu terminal) askSecret(label string) (string, error) {
	if menu.interactive {
		var value string
		input := huh.NewInput().Title(label).EchoMode(huh.EchoModePassword).Value(&value)
		if menu.note != "" {
			input = input.Description(menu.note)
		}
		err := menu.form(input)
		return strings.TrimSpace(value), err
	}
	menu.printNote()
	if file, ok := menu.in.(*os.File); ok && term.IsTerminal(file.Fd()) {
		fmt.Fprint(menu.out, label+": ")
		value, err := term.ReadPassword(file.Fd())
		fmt.Fprintln(menu.out)
		return strings.TrimSpace(string(value)), err
	}
	return menu.ask(label)
}
