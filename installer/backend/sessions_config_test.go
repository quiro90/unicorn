package main

import (
	"reflect"
	"strings"
	"testing"
)

func TestSessionsSetupReadsWhatItCanAndFallsBackToTheDefaultInterval(t *testing.T) {
	chosen := []string{"-ngl", "99"}
	cases := []struct {
		name, data string
		interval   int
		chosen     []string
	}{
		{"completo", `{"interval":30,"calibration":{"trials":[],"chosen":["-ngl","99"]}}`, 30, chosen},
		{"sin intervalo", `{"calibration":{"chosen":["-ngl","99"]}}`, defaultInterval, chosen},
		{"intervalo que no se ofrece, con la calibración buena", `{"interval":7,"calibration":{"chosen":["-ngl","99"]}}`, defaultInterval, chosen},
		{"elegido vacío no es lo mismo que sin elegir", `{"interval":5,"calibration":{"chosen":[]}}`, 5, []string{}},
		{"cortado", `{"interval":30,"calib`, defaultInterval, nil},
		{"un campo de otro tipo no pierde los demás", `{"interval":30,"calibration":"x"}`, 30, nil},
		{"vacío", ``, defaultInterval, nil},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			home := t.TempDir()
			writeText(t, sessionsSetupPath(home), tc.data)
			setup := readSessionsSetup(home)
			if setup.Interval != tc.interval || !reflect.DeepEqual(setup.Calibration.Chosen, tc.chosen) {
				t.Errorf("%+v", setup)
			}
		})
	}
	if setup := readSessionsSetup(t.TempDir()); setup.Interval != defaultInterval || setup.Calibration.Chosen != nil {
		t.Errorf("sin archivo: %+v", setup)
	}
}

func TestSessionsSetupSurvivesARoundTrip(t *testing.T) {
	home := t.TempDir()
	read, failure := 110.5, "ErrorDeviceLost"
	want := sessionsSetup{Interval: 60, Calibration: calibration{Chosen: []string{"-ub", "64"}, Trials: []CalibrationTrial{
		{Args: []string{"-ub", "256"}, Seconds: 3, Error: &failure},
		{Args: []string{"-ub", "64"}, OK: true, Read: &read, Write: &read, Seconds: 40},
	}}}
	if err := writeSessionsSetup(home, want); err != nil {
		t.Fatal(err)
	}
	if got := readSessionsSetup(home); !reflect.DeepEqual(got, want) {
		t.Errorf("%+v, esperado %+v", got, want)
	}
}

func TestSessionsConfigIsEmptyWhenItCannotBeRead(t *testing.T) {
	home := t.TempDir()
	if got := readSessionsConfig(home); got != (sessionsConfig{}) {
		t.Errorf("sin archivo: %+v", got)
	}
	writeText(t, unicornConfigPath(home), "[sessions]\nenabled = true\nmodel = 3\nserver = '/x/llama-server'\n")
	if got := readSessionsConfig(home); got != (sessionsConfig{enabled: true, server: "/x/llama-server"}) {
		t.Errorf("una clave de otro tipo se ignora sola: %+v", got)
	}
	broken := "[sessions\nenabled = true\n"
	writeText(t, unicornConfigPath(home), broken)
	if got := readSessionsConfig(home); got != (sessionsConfig{}) {
		t.Errorf("inválido: %+v", got)
	}
	if err := writeSessions(home, func(t map[string]any) { t["enabled"] = false }); err == nil {
		t.Error("un archivo inválido no se puede editar")
	}
	if readText(t, unicornConfigPath(home)) != broken {
		t.Error("un archivo inválido queda como estaba")
	}
}

func TestWriteSessionsKeepsTheOtherSections(t *testing.T) {
	home := t.TempDir()
	writeText(t, unicornConfigPath(home), "propia = 1\n[ui]\nlanguage = 'es'\n[sessions]\nbudget_mb = 700\n[sessions_cloud]\nenabled = true\n")
	if err := writeSessions(home, func(t map[string]any) { t["enabled"] = true }); err != nil {
		t.Fatal(err)
	}
	text := readText(t, unicornConfigPath(home))
	for _, want := range []string{"propia = 1", "language = 'es'", "budget_mb = 700", "[sessions_cloud]"} {
		if !strings.Contains(text, want) {
			t.Errorf("se perdió %q:\n%s", want, text)
		}
	}
	if !readSessionsConfig(home).enabled {
		t.Errorf("no se guardó el cambio:\n%s", text)
	}
}
