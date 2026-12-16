package main

import (
	"errors"
	"slices"
	"strings"
	"testing"
)

// fakeMemory registra los comandos y responde con JSON fijo, sin binario real.
type fakeMemory struct {
	calls   [][]string
	started [][]string
	killed  []int
	reply   map[string]string // por subcomando
}

func (f *fakeMemory) runner() cliRunner {
	return cliRunner{
		run: func(_ string, args ...string) ([]byte, error) {
			f.calls = append(f.calls, args)
			if reply, ok := f.reply[args[1]]; ok {
				return []byte(reply), nil
			}
			return []byte("{}"), nil
		},
		start: func(_ string, args ...string) error {
			f.started = append(f.started, args)
			return nil
		},
		kill: func(pid int) error {
			f.killed = append(f.killed, pid)
			return nil
		},
	}
}

func memoryService(t *testing.T, fake *fakeMemory) *ManagerService {
	t.Helper()
	env, _ := testEnvironment(t)
	env.cli = fake.runner()
	return newManagerService(env, func(string, any) {})
}

func TestMemoryStatusDecodesTheBinaryAnswer(t *testing.T) {
	fake := &fakeMemory{reply: map[string]string{"status": `{"projects":[{"root":"C:/p","files":3,"pairs":2,
		"excluded":false,"explored_at":10}],"size_bytes":4096,"budget_mb":300,"running":42,
		"progress":{"pid":42,"phase":"git","current":"C:/p","done":1,"total":3,"started":5,"finished":0,
		"notes":[],"error":null}}`}}
	status, err := memoryService(t, fake).MemoryStatus()
	if err != nil {
		t.Fatal(err)
	}
	if len(status.Projects) != 1 || status.Projects[0].Pairs != 2 || *status.Running != 42 || status.Progress.Phase != "git" {
		t.Fatalf("estado mal leído: %+v", status)
	}
}

func TestMemoryExploreStartsWithoutWaitingAndCancelKillsTheRunningOne(t *testing.T) {
	fake := &fakeMemory{reply: map[string]string{"status": `{"projects":[],"size_bytes":0,"budget_mb":300,"running":77}`}}
	s := memoryService(t, fake)
	if err := s.MemoryExplore(); err != nil {
		t.Fatal(err)
	}
	if !slices.Equal(fake.started[0], []string{"memory", "explore"}) {
		t.Fatalf("lanzó %v", fake.started)
	}
	if err := s.MemoryCancel(); err != nil {
		t.Fatal(err)
	}
	if !slices.Equal(fake.killed, []int{77}) {
		t.Fatalf("terminó %v", fake.killed)
	}
}

func TestMemoryCancelWithNothingRunningDoesNothing(t *testing.T) {
	fake := &fakeMemory{reply: map[string]string{"status": `{"running":null}`}}
	if err := memoryService(t, fake).MemoryCancel(); err != nil || len(fake.killed) != 0 {
		t.Fatalf("err %v, terminó %v", err, fake.killed)
	}
}

func TestMemoryListAndForgetPassTheirArguments(t *testing.T) {
	fake := &fakeMemory{reply: map[string]string{"list": `{"total":1,"files":[{"path":"a.rs",
		"relations":[{"path":"b.rs","score":2,"seen":2,"git":0,"used":1,"last_use":9}]}]}`}}
	s := memoryService(t, fake)
	listing, err := s.MemoryList("C:/p", "auth", 50, 25)
	if err != nil || listing.Files[0].Relations[0].Path != "b.rs" {
		t.Fatalf("listado %+v, %v", listing, err)
	}
	_ = s.MemoryForgetFile("C:/p", "a.rs")
	_ = s.MemoryForgetPair("C:/p", "a.rs", "b.rs")
	_ = s.MemoryForgetAll()
	got := make([]string, len(fake.calls))
	for i, c := range fake.calls {
		got[i] = strings.Join(c, " ")
	}
	want := []string{
		"memory list --project C:/p --filter auth --offset 50 --limit 25",
		"memory forget --project C:/p --file a.rs",
		"memory forget --project C:/p --pair a.rs b.rs",
		"memory forget --all",
	}
	if !slices.Equal(got, want) {
		t.Fatalf("comandos\n%v\nquería\n%v", got, want)
	}
}

func TestSeveralProjectsTravelInASingleCall(t *testing.T) {
	fake := &fakeMemory{}
	s := memoryService(t, fake)
	projects := []string{"C:/a", "C:/con espacio"}
	for _, err := range []error{
		s.MemoryForgetProjects(projects),
		s.MemoryExclude(projects, true),
		s.MemoryExclude(projects, false),
		s.SessionsForgetProjects(projects),
		s.SessionsExclude(projects, true),
		s.SessionsExclude(projects, false),
	} {
		if err != nil {
			t.Fatal(err)
		}
	}
	both := []string{"--project", "C:/a", "--project", "C:/con espacio"}
	want := [][]string{
		append([]string{"memory", "forget"}, both...),
		append([]string{"memory", "exclude"}, both...),
		append([]string{"memory", "exclude", "--undo"}, both...),
		append([]string{"memory", "sessions-forget"}, both...),
		append([]string{"memory", "sessions-exclude"}, both...),
		append([]string{"memory", "sessions-exclude", "--undo"}, both...),
	}
	if !slices.EqualFunc(fake.calls, want, slices.Equal) {
		t.Fatalf("comandos\n%q\nquería\n%q", fake.calls, want)
	}
	// no entra en la línea de comandos de Windows: se rechaza entera
	huge := slices.Repeat([]string{"C:/" + strings.Repeat("x", 200)}, 200)
	if err := s.MemoryForgetProjects(huge); err == nil || len(fake.calls) != len(want) {
		t.Fatalf("una selección enorme no tiene que llegar al binario: error %v, %d llamadas", err, len(fake.calls))
	}
}

func TestMemoryErrorsFromTheBinaryReachTheWindow(t *testing.T) {
	env, _ := testEnvironment(t)
	env.cli = cliRunner{run: func(string, ...string) ([]byte, error) {
		return nil, errors.New("an exploration is running")
	}}
	s := newManagerService(env, func(string, any) {})
	if err := s.MemoryForgetAll(); err == nil || !strings.Contains(err.Error(), "exploration") {
		t.Fatalf("error %v", err)
	}
}

func TestSessionsEditsReachTheBinaryWithTheirArguments(t *testing.T) {
	fake := &fakeMemory{reply: map[string]string{"sessions-edit": `{"edited":true}`}}
	s := memoryService(t, fake)
	if err := s.SessionsRenameTopic(4, "Interfaz «gráfica»"); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsRenameTopic(5, "-x"); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsEditNote(9, []SessionsLineEdit{{ID: 12, Text: "Se eligió \"iced\""}, {ID: 13}}); err != nil {
		t.Fatal(err)
	}
	want := [][]string{
		{"memory", "sessions-edit", "--topic", "4", "--title=Interfaz «gráfica»"},
		{"memory", "sessions-edit", "--topic", "5", "--title=-x"},
		{"memory", "sessions-edit", "--note", "9", "--lines", `[{"id":12,"text":"Se eligió \"iced\""},{"id":13,"text":""}]`},
	}
	if !slices.EqualFunc(fake.calls, want, slices.Equal) {
		t.Fatalf("comandos\n%q\nquería\n%q", fake.calls, want)
	}
}

func TestSessionsEditOfSomethingGoneIsAnError(t *testing.T) {
	fake := &fakeMemory{reply: map[string]string{"sessions-edit": `{"edited":false}`}}
	s := memoryService(t, fake)
	if err := s.SessionsRenameTopic(4, "x"); err == nil {
		t.Fatal("un tema que ya no existe tiene que dar error")
	}
	if err := s.SessionsEditNote(9, []SessionsLineEdit{{ID: 1, Text: "y"}}); err == nil {
		t.Fatal("una nota que ya no existe tiene que dar error")
	}
}

func TestSessionsEditErrorsFromTheBinaryReachTheWindow(t *testing.T) {
	env, _ := testEnvironment(t)
	env.cli = cliRunner{run: func(string, ...string) ([]byte, error) {
		return nil, errors.New("a session memory run is in progress")
	}}
	s := newManagerService(env, func(string, any) {})
	if err := s.SessionsRenameTopic(1, "x"); err == nil || !strings.Contains(err.Error(), "in progress") {
		t.Fatalf("error %v", err)
	}
}

func TestSessionsDuplicatesAreReadAndOnlyTheChosenOnesCombine(t *testing.T) {
	fake := &fakeMemory{reply: map[string]string{
		"sessions-duplicates": `{"notes":3,"redundant":1,"groups":[{"fingerprint":"00ab","kind":"possible",
			"project":"C:/p","topic":"Base","lines":[{"id":1,"text":"Se activó WAL.","origins":[
			{"at":"","agent":"claude","session":"s1"}]},{"id":2,"text":"Se activó WAL","origins":[]}]}]}`,
		"sessions-combine": `{"removed":1}`,
	}}
	s := memoryService(t, fake)
	found, err := s.SessionsDuplicates()
	if err != nil {
		t.Fatal(err)
	}
	group := found.Groups[0]
	if found.Notes != 3 || found.Redundant != 1 || group.Kind != "possible" || group.Lines[0].Origins[0].Agent != "claude" {
		t.Fatalf("análisis mal leído: %+v", found)
	}
	if removed, err := s.SessionsCombine([]string{group.Fingerprint, "00cd"}); err != nil || removed != 1 {
		t.Fatalf("quitó %d, error %v", removed, err)
	}
	want := [][]string{{"memory", "sessions-duplicates"}, {"memory", "sessions-combine", "--groups", "00ab", "00cd"}}
	if !slices.EqualFunc(fake.calls, want, slices.Equal) {
		t.Fatalf("comandos %q, quería %q", fake.calls, want)
	}
	if _, err := s.SessionsCombine(make([]string, maxCombined+1)); err == nil || len(fake.calls) != 2 {
		t.Fatalf("una selección enorme no tiene que llegar al binario: error %v, %d llamadas", err, len(fake.calls))
	}
}

func TestSessionsDuplicatesErrorsReachTheWindowAndCanBeRetried(t *testing.T) {
	fail := true
	env, _ := testEnvironment(t)
	env.cli = cliRunner{run: func(string, ...string) ([]byte, error) {
		if fail {
			return nil, errors.New("the memory changed since the analysis; analyze again")
		}
		return []byte(`{"removed":2}`), nil
	}}
	s := newManagerService(env, func(string, any) {})
	if _, err := s.SessionsDuplicates(); err == nil {
		t.Fatal("un error de lectura no es una memoria vacía")
	}
	if _, err := s.SessionsCombine([]string{"a"}); err == nil || !strings.Contains(err.Error(), "analyze again") {
		t.Fatalf("error %v", err)
	}
	fail = false
	if removed, err := s.SessionsCombine([]string{"a"}); err != nil || removed != 2 {
		t.Fatalf("quitó %d, error %v", removed, err)
	}
}
