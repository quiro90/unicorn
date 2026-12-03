package main

import (
	"errors"
	"flag"
	"fmt"
	"io"
	"strings"
)

const usage = `unicorn-installer [--lang es|en] [--clients <a,b>]
                  [--answers <a,b>] [--search <a,b>]
                  [--no-path] [--yes] [--plain]
                  [--uninstall] | --version

  --answers  brave-answers, gemini, perplexity, openai, grok
  --search   brave, perplexity-search
  Las claves salen de la variable de entorno de cada proveedor (UNICORN_KEY_GEMINI…).
  Keys come from each provider's environment variable (UNICORN_KEY_GEMINI…).`

// usageError es un error de flags o argumentos; termina con código 2.
type usageError struct{ message string }

func (err usageError) Error() string { return err.message }

var errHelp = errors.New("help")

// options son los flags ya validados. Un valor vacío (o nil) significa que no
// se pasó y que lo decide el asistente o, con --yes, el valor por defecto.
type options struct {
	lang       language
	clients    []Client
	answers    []provider // nil: no se pasó
	search     []provider
	noPath     bool
	yes, plain bool
	uninstall  bool
}

// parseOptions devuelve errHelp si se pidió la ayuda.
func parseOptions(args []string) (options, error) {
	var opts options
	flags := flag.NewFlagSet("unicorn-installer", flag.ContinueOnError)
	flags.SetOutput(io.Discard)
	lang := flags.String("lang", "", "")
	clientList := flags.String("clients", "", "")
	answers := flags.String("answers", "", "")
	search := flags.String("search", "", "")
	flags.BoolVar(&opts.noPath, "no-path", false, "")
	flags.BoolVar(&opts.yes, "yes", false, "")
	flags.BoolVar(&opts.plain, "plain", false, "")
	flags.BoolVar(&opts.uninstall, "uninstall", false, "")
	if err := flags.Parse(args); errors.Is(err, flag.ErrHelp) {
		return opts, errHelp
	} else if err != nil {
		return opts, usageError{err.Error()}
	}
	if flags.NArg() != 0 {
		return opts, usageError{"argumentos inesperados: " + strings.Join(flags.Args(), " ")}
	}

	set := map[string]bool{}
	flags.Visit(func(f *flag.Flag) { set[f.Name] = true })
	var err error
	if set["lang"] {
		if opts.lang = language(*lang); opts.lang != spanish && opts.lang != english {
			return opts, usageError{fmt.Sprintf("idioma inválido %q (es, en)", *lang)}
		}
	}
	if set["clients"] {
		if opts.clients, err = parseClients(*clientList); err != nil {
			return opts, usageError{err.Error()}
		}
	}
	if set["answers"] {
		if opts.answers, err = parseProviders(*answers, stageAnswer); err != nil {
			return opts, usageError{err.Error()}
		}
	}
	if set["search"] {
		if opts.search, err = parseProviders(*search, stageSearch); err != nil {
			return opts, usageError{err.Error()}
		}
	}
	return opts, nil
}
