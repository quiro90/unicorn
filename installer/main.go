package main

import (
	"errors"
	"fmt"
	"io"
	"os"
)

// version se fija al compilar con -ldflags "-X main.version=vX.Y.Z" (scripts/build.ps1).
var version = "dev"

func main() {
	env, err := defaultEnvironment()
	if err == nil {
		err = run(os.Args[1:], os.Stdin, os.Stdout, env)
	}
	if err == nil {
		return
	}
	fmt.Fprintln(os.Stderr, "unicorn-installer:", err)
	var usage usageError
	if errors.As(err, &usage) {
		os.Exit(2)
	}
	os.Exit(1)
}

func run(args []string, input io.Reader, out io.Writer, env environment) error {
	if len(args) == 1 && (args[0] == "--version" || args[0] == "version") {
		fmt.Fprintln(out, version)
		return nil
	}
	opts, err := parseOptions(args)
	if errors.Is(err, errHelp) {
		fmt.Fprintln(out, "Uso / Usage:", usage)
		return nil
	}
	if err != nil {
		return err
	}

	menu, restore := newTerminal(input, out, opts.lang, opts.plain)
	defer restore()
	menu.header(version)
	plan, err := buildPlan(opts, &menu, env)
	if err != nil {
		return err
	}
	if plan.Uninstall {
		return uninstall(env, newConsoleUI(menu, opts.yes), opts.yes)
	}
	if err := confirmPlan(plan, menu, opts.yes); err != nil {
		return err
	}
	return install(plan, env, newConsoleUI(menu, opts.yes))
}
