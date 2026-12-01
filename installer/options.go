package main

import (
	"errors"
	"flag"
	"fmt"
	"io"
	"strings"
)

const usage = `unicorn-installer [--lang es|en] [--scope project|user] [--project <ruta>]
                  [--clients <a,b>] [--components skill,mcp]
                  [--engine qwen|potion|none] [--rerank] [--other-mcp yes|no] [--brave]
                  [--agents-md] [--no-path] [--yes] [--plain]
                  [--uninstall] | --version`

// usageError es un error de flags o argumentos; termina con código 2.
type usageError struct{ message string }

func (err usageError) Error() string { return err.message }

var errHelp = errors.New("help")

// options son los flags ya validados. Un valor vacío (o nil) significa que no
// se pasó y que lo decide el asistente o, con --yes, el valor por defecto.
type options struct {
	lang          language
	scope         Scope
	project       string
	clients       []Client
	skill, mcp    bool
	componentsSet bool
	engine        Engine
	otherMCP      *bool // otros MCP de los clientes como fuentes (por defecto, no)
	brave         bool  // activar Brave Search (pide la key)
	rerank        bool
	noPath        bool
	agentsMD      bool // bloque de unicorn en AGENTS.md del proyecto
	yes, plain    bool
	uninstall     bool
}

// parseOptions devuelve errHelp si se pidió la ayuda.
func parseOptions(args []string) (options, error) {
	var opts options
	flags := flag.NewFlagSet("unicorn-installer", flag.ContinueOnError)
	flags.SetOutput(io.Discard)
	lang := flags.String("lang", "", "")
	scope := flags.String("scope", "", "")
	project := flags.String("project", "", "")
	clientList := flags.String("clients", "", "")
	components := flags.String("components", "", "")
	engine := flags.String("engine", "", "")
	otherMCP := flags.String("other-mcp", "", "")
	flags.BoolVar(&opts.rerank, "rerank", false, "")
	flags.BoolVar(&opts.brave, "brave", false, "")
	flags.BoolVar(&opts.noPath, "no-path", false, "")
	flags.BoolVar(&opts.agentsMD, "agents-md", false, "")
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
	if set["scope"] {
		if opts.scope, err = parseScope(*scope); err != nil {
			return opts, usageError{err.Error()}
		}
	}
	if set["project"] {
		if *project == "" {
			return opts, usageError{"--project no puede estar vacío"}
		}
		opts.project = *project
	}
	if set["clients"] {
		if opts.clients, err = parseClients(*clientList); err != nil {
			return opts, usageError{err.Error()}
		}
	}
	if set["components"] {
		if opts.skill, opts.mcp, err = parseComponents(*components); err != nil {
			return opts, usageError{err.Error()}
		}
		opts.componentsSet = true
	}
	if set["engine"] {
		if opts.engine, err = parseEngine(*engine); err != nil {
			return opts, usageError{err.Error()}
		}
	}
	if set["other-mcp"] {
		switch *otherMCP {
		case "yes", "no":
			choice := *otherMCP == "yes"
			opts.otherMCP = &choice
		default:
			return opts, usageError{fmt.Sprintf("valor inválido %q en --other-mcp (yes, no)", *otherMCP)}
		}
	}
	if opts.rerank && opts.engine != "" && opts.engine != engineQwen {
		return opts, usageError{"--rerank solo se puede usar con --engine qwen"}
	}
	return opts, nil
}
