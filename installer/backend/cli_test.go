package main

import (
	"errors"
	"fmt"
	"os"
	"slices"
	"strings"
	"testing"
	"time"
)

func TestCLIJSONPassesTheHomeAndEachArgumentApart(t *testing.T) {
	var home string
	var got []string
	env := environment{home: "C:/mi casa", cli: cliRunner{run: func(h string, args ...string) ([]byte, error) {
		home, got = h, args
		return []byte(`{"n":3}`), nil
	}}}
	var out struct{ N int }
	if err := cliJSON(env, &out, "memory", "list", "--project", "C:/mis proyectos/ñandú", "--filter", ""); err != nil {
		t.Fatal(err)
	}
	want := []string{"memory", "list", "--project", "C:/mis proyectos/ñandú", "--filter", ""}
	if home != "C:/mi casa" || !slices.Equal(got, want) || out.N != 3 {
		t.Errorf("home %q, argumentos %q, salida %+v", home, got, out)
	}
}

func TestCLIJSONTellsAFailureFromAnEmptyAnswer(t *testing.T) {
	failure := errors.New("sin binario")
	cases := []struct {
		name, data string
		err        error
		discard    bool
		fails      bool
	}{
		{name: "el comando falla: no se mira la salida", data: `{"n":3}`, err: failure, fails: true},
		{name: "salida que no es JSON", data: "hola", fails: true},
		{name: "sin salida", data: "", fails: true},
		{name: "null", data: "null"},
		{name: "sin destino se descarta cualquier salida", data: "hola", discard: true},
		{name: "sin destino, el fallo del comando llega igual", err: failure, discard: true, fails: true},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			env := environment{cli: cliRunner{run: func(string, ...string) ([]byte, error) { return []byte(tc.data), tc.err }}}
			var value *struct{ N int }
			var out any = &value
			if tc.discard {
				out = nil
			}
			err := cliJSON(env, out, "x")
			if (err != nil) != tc.fails || (tc.err != nil && !errors.Is(err, tc.err)) || value != nil {
				t.Errorf("error %v, valor %+v", err, value)
			}
		})
	}
}

func TestCLILongJSONUsesTheLongDeadline(t *testing.T) {
	failure := errors.New("sin respuesta")
	var got []string
	env := environment{cli: cliRunner{
		run: func(string, ...string) ([]byte, error) {
			t.Error("no va por el plazo corto")
			return nil, nil
		},
		long: func(_ string, args ...string) ([]byte, error) {
			got = args
			if args[0] == "falla" {
				return nil, failure
			}
			return []byte(`{"n":3}`), nil
		},
	}}
	var out struct{ N int }
	if err := cliLongJSON(env, &out, "memory", "largo"); err != nil || out.N != 3 || !slices.Equal(got, []string{"memory", "largo"}) {
		t.Errorf("error %v, salida %+v, argumentos %q", err, out, got)
	}
	if err := cliLongJSON(env, &out, "falla"); !errors.Is(err, failure) {
		t.Errorf("error %v", err)
	}
}

// fakeCLIVariable hace que el binario de tests, copiado como `unicorn`, se porte como la CLI.
const fakeCLIVariable = "UNICORN_TEST_FAKE_CLI"

// Con un proceso de verdad: la salida vuelve sola, lo que va a stderr es el texto del error y el
// plazo corta.
func TestCLIRunsTheInstalledBinary(t *testing.T) {
	switch os.Getenv(fakeCLIVariable) {
	case "ok":
		fmt.Fprint(os.Stderr, "aviso")
		fmt.Print(`{"ok":true}`)
		os.Exit(0)
	case "stderr":
		fmt.Print("a medias")
		fmt.Fprint(os.Stderr, "error: no se pudo")
		os.Exit(1)
	case "silent":
		os.Exit(3)
	case "slow":
		time.Sleep(time.Minute)
		os.Exit(0)
	}

	home := t.TempDir()
	self, err := os.ReadFile(os.Args[0])
	if err != nil {
		t.Fatal(err)
	}
	if err := ensureLayout(home); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(unicornBin(home), self, 0o755); err != nil {
		t.Fatal(err)
	}
	call := func(mode string, timeout time.Duration) (string, error) {
		t.Setenv(fakeCLIVariable, mode)
		out, err := runUnicornFor(timeout, home, "-test.run=^TestCLIRunsTheInstalledBinary$")
		return string(out), err
	}
	if out, err := call("ok", time.Minute); err != nil || out != `{"ok":true}` {
		t.Errorf("salida %q, error %v", out, err)
	}
	if out, err := call("stderr", time.Minute); err == nil || err.Error() != "error: no se pudo" || out != "" {
		t.Errorf("salida %q, error %v", out, err)
	}
	if _, err := call("silent", time.Minute); err == nil || !strings.Contains(err.Error(), "exit status 3") {
		t.Errorf("sin stderr queda el error del proceso: %v", err)
	}
	start := time.Now()
	if _, err := call("slow", 200*time.Millisecond); err == nil || time.Since(start) > 30*time.Second {
		t.Errorf("el plazo tiene que cortar: %v en %s", err, time.Since(start))
	}
}
