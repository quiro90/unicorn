package main

import (
	"errors"
	"slices"
	"testing"
)

func TestStatusOffersTheIntervalsGoAccepts(t *testing.T) {
	s, fake, _, _ := sessionsEnv(t, "")
	fake.reply = map[string]string{"sessions-status": `{"budget_min":300,"budget_max":3072}`}
	status, err := s.SessionsStatus()
	if err != nil {
		t.Fatal(err)
	}
	if len(status.Intervals) == 0 || !slices.Contains(status.Intervals, status.Interval) {
		t.Fatalf("intervalos %v, actual %d", status.Intervals, status.Interval)
	}
	for _, minutes := range status.Intervals {
		if err := s.SessionsSetInterval(minutes); err != nil {
			t.Errorf("se ofrece %d y no se acepta: %v", minutes, err)
		}
	}
	if status.BudgetMin != 300 || status.BudgetMax != 3072 {
		t.Errorf("rango del tope: %d a %d", status.BudgetMin, status.BudgetMax)
	}
	status.Intervals[0] = 1
	if validInterval(1) {
		t.Error("el estado lleva una copia")
	}
}

func TestIntervalWithSessionsOffIsSavedWithoutScheduling(t *testing.T) {
	s, _, system, _ := sessionsEnv(t, "")
	if err := s.SessionsSetInterval(60); err != nil {
		t.Fatal(err)
	}
	if got := readSessionsSetup(s.env.home).Interval; got != 60 || len(*system) != 0 {
		t.Fatalf("intervalo %d, sistema %v", got, *system)
	}
	if err := s.SessionsSetInterval(7); err == nil || readSessionsSetup(s.env.home).Interval != 60 {
		t.Fatal("un intervalo que no se ofrece falla antes de escribir")
	}
}

// Activar no es atómico: si el sistema rechaza la tarea, la configuración y el intervalo ya
// quedaron escritos y el error lo dice.
func TestEnableKeepsTheConfigurationWhenTheTaskCannotBeScheduled(t *testing.T) {
	s, _, _, server := sessionsEnv(t, `{"trials":[],"chosen":["-ngl","0"]}`)
	failure := errors.New("sin systemd")
	s.env.schedule.system = func(string, ...string) error { return failure }
	if err := s.SessionsEnable(server, "gemma-test", 30); !errors.Is(err, failure) {
		t.Fatalf("esperaba el fallo del sistema: %v", err)
	}
	if !readSessionsConfig(s.env.home).enabled || readSessionsSetup(s.env.home).Interval != 30 {
		t.Fatal("la configuración y el intervalo quedan guardados")
	}
}
