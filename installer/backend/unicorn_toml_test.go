package main

import (
	"errors"
	"slices"
	"testing"
)

// Solo un "false" explícito del CLI vacía la configuración de la persona: un fallo del validador
// no es una incompatibilidad.
func TestResetIncompatibleOnlyEmptiesWhatTheCLIRejects(t *testing.T) {
	const text = "[output]\nx = 1\n"
	cases := []struct {
		name, answer string
		err          error
		reset, fails bool
	}{
		{name: "compatible", answer: "true\n"},
		{name: "incompatible", answer: " false\n", reset: true},
		{name: "respuesta rara", answer: "no", fails: true},
		{name: "sin respuesta", fails: true},
		{name: "el CLI falla", answer: "false", err: errors.New("sin binario"), fails: true},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			env, _ := testEnvironment(t)
			path := unicornConfigPath(env.home)
			writeText(t, path, text)
			var calls [][]string
			env.cli.run = func(_ string, args ...string) ([]byte, error) {
				calls = append(calls, args)
				return []byte(tc.answer), tc.err
			}
			reset, err := resetIncompatible(env, &recordingUI{})
			want := text
			if tc.reset {
				want = ""
			}
			if (err != nil) != tc.fails || slices.Contains(reset, "unicorn.toml") != tc.reset || readText(t, path) != want {
				t.Errorf("restablecidos %v, error %v, archivo %q", reset, err, readText(t, path))
			}
			// apis.toml no existe: no se pregunta por él
			if len(calls) != 1 || !slices.Equal(calls[0], []string{"settings", "--check", path, "--compatible"}) {
				t.Errorf("llamadas %q", calls)
			}
		})
	}
}
