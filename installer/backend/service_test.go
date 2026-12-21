package main

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

// recordedEvents guarda lo que el servicio emitiría a la ventana.
type recordedEvents struct{ events []string }

func (r *recordedEvents) emit(name string, data any) {
	encoded, _ := json.Marshal(data)
	r.events = append(r.events, name+" "+string(encoded))
}

func (r *recordedEvents) joined() string { return strings.Join(r.events, "\n") }

func testService(t *testing.T) (*ManagerService, *recordedEvents, *fakePath) {
	t.Helper()
	env, paths := testEnvironment(t)
	recorded := &recordedEvents{}
	return newManagerService(env, recorded.emit), recorded, paths
}

func TestStateWithoutInstallation(t *testing.T) {
	service, _, paths := testService(t)
	state := service.State()
	if state.Installed || state.Foreign || hasShortcut(service.env) || len(paths.dirs) != 0 {
		t.Fatalf("sin instalación: %+v", state)
	}
	if len(state.Clients) != len(clients) {
		t.Fatalf("faltan clientes: %d", len(state.Clients))
	}
	kinds := map[string]string{}
	for _, c := range state.Clients {
		kinds[c.Name] = fmt.Sprintf("hook=%v skill=%v", c.Hook, c.Skill)
		if c.Selected != (c.Name == claudeCodeName) {
			t.Errorf("sin clientes detectados solo va Claude Code marcado: %+v", c)
		}
	}
	if kinds["Codex"] != "hook=true skill=true" || kinds["Cursor"] != "hook=false skill=true" ||
		kinds["Devin Local"] != "hook=true skill=true" || kinds["Zed"] != "hook=false skill=true" {
		t.Errorf("tipos: %v", kinds)
	}
	if claude := profilesOf(state, claudeCodeName); len(claude) != 1 || !claude[0].Selected {
		t.Errorf("perfiles de Claude Code: %+v", claude)
	}
	if state.ModelBytes < 300*bytesPerMB {
		t.Errorf("tamaño de los modelos: %d", state.ModelBytes)
	}
}

func TestApplyRejectsUnknownProfiles(t *testing.T) {
	service, _, _ := testService(t)
	_, err := service.Install(ApplyRequest{Language: "es", Clients: []string{claudeCodeName},
		Profiles: map[string][]string{claudeCodeName: {filepath.Join(t.TempDir(), "otro")}}})
	if err == nil || !strings.Contains(err.Error(), "perfil desconocido") {
		t.Fatalf("se esperaba un error de perfil: %v", err)
	}
}

func TestStateAfterInstallReflectsRegistry(t *testing.T) {
	env, _, _ := installedEnvironment(t)
	service := newManagerService(env, func(string, any) {})
	state := service.State()
	var selected []string
	for _, c := range state.Clients {
		if c.Selected {
			selected = append(selected, c.Name)
		}
	}
	if got := strings.Join(selected, ","); got != "Codex,Claude Code,Cursor" {
		t.Errorf("clientes marcados: %s", got)
	}
	if claude := profilesOf(state, claudeCodeName); len(claude) != 2 || !claude[0].Selected || !claude[1].Selected {
		t.Errorf("perfiles: %+v", claude)
	}
}

func TestReapplyKeepsTheConfiguration(t *testing.T) {
	env, _, _ := installedEnvironment(t)
	service := newManagerService(env, func(string, any) {})
	if _, err := service.Reapply(); err != nil {
		t.Fatal(err)
	}
	if !fileExists(filepath.Join(env.userHome, ".cursor", "skills", "unicorn", "SKILL.md")) {
		t.Error("reaplicar quitó un cliente")
	}
}

func TestUninstallRemovesBothShortcuts(t *testing.T) {
	service, _, _ := testService(t)
	if _, err := service.Install(ApplyRequest{Language: "es", Shortcuts: Shortcuts{Menu: true, Desktop: true}}); err != nil {
		t.Fatal(err)
	}
	if !hasShortcut(service.env) {
		t.Fatal("faltan los accesos directos elegidos")
	}
	if err := service.Uninstall(UninstallKeep{}); err != nil {
		t.Fatal(err)
	}
	for _, file := range []string{shortcutFile(service.env), desktopShortcutFile(service.env)} {
		if _, err := os.Stat(file); err == nil {
			t.Errorf("la desinstalación dejó %s", file)
		}
	}
}

// TestShortcutChoiceIsKeptOnReapply: solo se crea el acceso elegido, reaplicar respeta la
// elección y desmarcar uno que existe lo quita.
func TestShortcutChoiceIsKeptOnReapply(t *testing.T) {
	service, _, _ := testService(t)
	menu, desktop := shortcutFile(service.env), desktopShortcutFile(service.env)
	if _, err := service.Install(ApplyRequest{Language: "es", Shortcuts: Shortcuts{Menu: true}}); err != nil {
		t.Fatal(err)
	}
	if !status(menu).Exists || status(desktop).Exists {
		t.Fatalf("se esperaba solo el acceso del menú (menú %v, Escritorio %v)", status(menu).Exists, status(desktop).Exists)
	}
	if _, err := service.Reapply(); err != nil {
		t.Fatal(err)
	}
	if !status(menu).Exists || status(desktop).Exists {
		t.Fatal("reaplicar no respetó la elección")
	}
	if got := service.State().Shortcuts; got != (Shortcuts{Menu: true}) {
		t.Fatalf("estado: %+v", got)
	}
	if _, err := service.Install(ApplyRequest{Language: "es", Shortcuts: Shortcuts{Desktop: true}}); err != nil {
		t.Fatal(err)
	}
	if status(menu).Exists || !status(desktop).Exists {
		t.Fatal("desmarcar el menú debía quitar su acceso")
	}
}

// TestShortcutChoiceDefaultsToBoth: sin elección guardada se ofrecen los dos.
func TestShortcutChoiceDefaultsToBoth(t *testing.T) {
	service, _, _ := testService(t)
	if got := service.State().Shortcuts; got != (Shortcuts{Menu: true, Desktop: true}) {
		t.Fatalf("estado sin instalación: %+v", got)
	}
}

func TestOneOperationAtATime(t *testing.T) {
	service, _, _ := testService(t)
	service.busy.Lock()
	defer service.busy.Unlock()
	if err := service.VerifyModels(); err == nil {
		t.Fatal("se esperaba que rechazara una segunda operación")
	}
}

func TestClosingWaitsForOperationsAndAsksForUnsavedChanges(t *testing.T) {
	service, _, _ := testService(t)
	if cancel, ask := service.closing(); cancel || ask {
		t.Fatalf("sin nada pendiente cierra: cancel=%v ask=%v", cancel, ask)
	}
	service.SetUnsaved(true)
	if cancel, ask := service.closing(); !cancel || !ask {
		t.Fatalf("con cambios sin aplicar pregunta: cancel=%v ask=%v", cancel, ask)
	}
	service.busy.Lock()
	defer service.busy.Unlock()
	if cancel, ask := service.closing(); !cancel || ask {
		t.Fatalf("con una operación no cierra ni pregunta: cancel=%v ask=%v", cancel, ask)
	}
}

func TestStatsReadsTheFileWithoutWriting(t *testing.T) {
	home := t.TempDir()
	if got := readStats(home); got.Available || got.Reason != "missing" {
		t.Fatalf("sin archivo: %+v", got)
	}
	writeText(t, statsPath(home), `{"v":1,"projects":{"/a":{"tokens_avoided":150}}}`)
	if got := readStats(home); got.Available || got.Reason != "format" {
		t.Fatalf("otra versión: %+v", got)
	}
	writeText(t, statsPath(home), `{"v":2,"projects":{
		"/a":{"since":100,"last":200,"queries":4,"ms_total":400,"ms_hist":[1,0,0,0,0,0,3,0,0,0,0,0,0,0,0,0],"searches":2,"cache_hit":3,"cache_miss":1,
			"kinds":{"read":{"calls":4,"raw":1000,"out":200},"hook":{"calls":1,"raw":500,"out":100}}},
		"/b":{"since":50,"last":150,"queries":6,"ms_total":120,"ms_hist":[0,6,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"searches":1,"cache_hit":0,"cache_miss":4,
			"kinds":{"search":{"calls":6,"raw":100,"out":300},"read":{"calls":0,"raw":0,"out":0}}}}}`)
	before := readText(t, statsPath(home))
	got := readStats(home)
	if !got.Available || len(got.Projects) != 2 || got.Projects[0].Path != "/b" {
		t.Fatalf("proyectos: %+v", got.Projects)
	}
	total := got.Total
	if total.Queries != 10 || total.AvgMS != 52 || total.Since != 50 || total.Last != 200 ||
		total.CacheHitPct != 37 || total.Latency[1] != 6 || total.Latency[6] != 3 {
		t.Errorf("total: %+v", total)
	}
	// el ahorro neto suma todos los tipos; lo entregado al responder deja afuera el hook
	if total.TokensRaw != 1600 || total.TokensSaved != 1000 || total.SavedPct != 63 || total.TokensOut != 500 {
		t.Errorf("ahorro total: %+v", total)
	}
	wantKinds := []KindStats{
		{Kind: "search", Calls: 6, Raw: 100, Out: 300, Saved: 0, SavedPct: 0},
		{Kind: "read", Calls: 4, Raw: 1000, Out: 200, Saved: 800, SavedPct: 80},
		{Kind: "hook", Calls: 1, Raw: 500, Out: 100, Saved: 400, SavedPct: 80},
	}
	if !reflect.DeepEqual(total.Kinds, wantKinds) {
		t.Errorf("tipos: %+v", total.Kinds)
	}
	a := got.Projects[1]
	if a.AvgMS != 100 || a.CacheHitPct != 75 || a.TokensSaved != 1200 || len(a.Kinds) != 2 {
		t.Errorf("proyecto /a: %+v", a)
	}
	// un tipo sin llamadas no se muestra
	if b := got.Projects[0]; len(b.Kinds) != 1 || b.SavedPct != 0 {
		t.Errorf("proyecto /b: %+v", b)
	}
	if readText(t, statsPath(home)) != before {
		t.Error("readStats no debe escribir")
	}
	if len(got.BucketsMS) != 15 {
		t.Errorf("baldes: %v", got.BucketsMS)
	}
}

func TestDiagnoseReportsInstallation(t *testing.T) {
	service, _, _ := testService(t)
	if d := service.Diagnostics(); d.Binary.Exists || d.Version != "" || len(d.Models) != 2 {
		t.Fatalf("sin instalación: %+v", d)
	}
	if _, err := service.Install(ApplyRequest{Language: "es"}); err != nil {
		t.Fatal(err)
	}
	d := service.Diagnostics()
	if !d.Binary.Exists || d.Version != "unicorn 0.0.0-test" || !d.OnPath || !d.Config.Exists {
		t.Errorf("con instalación: %+v", d)
	}
	for _, m := range d.Models {
		if m.Present || m.Bytes == 0 || !strings.HasPrefix(m.Dir, service.env.home) {
			t.Errorf("modelo: %+v", m)
		}
	}
}

func TestInitialLanguage(t *testing.T) {
	env, _ := testEnvironment(t)
	if got := initialLanguage(withVars(env, map[string]string{"LANG": "es_AR.UTF-8"})); got != spanish {
		t.Errorf("LANG es_AR: %s", got)
	}
	if got := initialLanguage(withVars(env, map[string]string{"LANG": "de_DE"})); got != english {
		t.Errorf("LANG de_DE: %s", got)
	}
	if _, err := writeUnicornConfig(env.home, english); err != nil {
		t.Fatal(err)
	}
	if got := initialLanguage(withVars(env, map[string]string{"LANG": "es_AR"})); got != english {
		t.Errorf("unicorn.toml manda: %s", got)
	}
	_ = os.Remove(unicornConfigPath(env.home))
}

// TestErrorsFollowTheLanguage: un error que llega a la ventana sale en el idioma de la operación.
func TestWorkingIsTrueOnlyDuringAnOperation(t *testing.T) {
	service, _, _ := testService(t)
	if service.working() {
		t.Fatal("sin operación")
	}
	var during bool
	if err := service.run(spanish, func(UI) error { during = service.working(); return nil }); err != nil {
		t.Fatal(err)
	}
	if !during || service.working() {
		t.Fatalf("durante %v, después %v", during, service.working())
	}
}

func TestErrorsFollowTheLanguage(t *testing.T) {
	service, _, _ := testService(t)
	cases := []struct {
		lang string
		want string
	}{{"en", `unknown client "Nadie"`}, {"es", `cliente desconocido "Nadie"`}}
	for _, tc := range cases {
		_, err := service.Install(ApplyRequest{Language: tc.lang, Clients: []string{"Nadie"}})
		if err == nil || err.Error() != tc.want {
			t.Errorf("%s: %v", tc.lang, err)
		}
	}
}

func TestForeignManagerOnlyUpdatesAndCopiesBothBinaries(t *testing.T) {
	service, _, _ := testService(t)
	if _, err := service.Install(ApplyRequest{Language: "es"}); err != nil {
		t.Fatal(err)
	}
	if service.State().Foreign {
		t.Fatal("el Manager instalado no es ajeno")
	}
	downloaded := filepath.Join(t.TempDir(), managerName())
	if err := os.WriteFile(downloaded, []byte("manager nuevo"), 0o755); err != nil {
		t.Fatal(err)
	}
	var launched string
	service.env.self = downloaded
	service.env.launch = func(path string) error { launched = path; return nil }
	state := service.State()
	if !state.Foreign || state.InstalledVersion != "0.0.0-test" {
		t.Fatalf("otro ejecutable con instalación solo puede actualizar: %+v", state)
	}
	if _, err := service.Update(); err != nil {
		t.Fatal(err)
	}
	installed := filepath.Join(binDir(service.env.home), managerName())
	if got := readText(t, installed); got != "manager nuevo" {
		t.Errorf("no se pisó la copia del Manager: %q", got)
	}
	if got := readText(t, unicornBin(service.env.home)); got != "binario falso" {
		t.Errorf("no se copió el binario: %q", got)
	}
	if launched != "" {
		t.Fatal("reemplazar no debe lanzar el proceso por su cuenta")
	}
	if opened, err := service.OpenInstalled(); !opened || err != nil {
		t.Fatalf("abrir: %v, %v", opened, err)
	}
	if !samePath(launched, installed, true) {
		t.Errorf("se abrió %q y no el Manager instalado", launched)
	}
	service.env.self = installed
	if service.State().Foreign {
		t.Error("desde la copia instalada se usa normalmente")
	}
}

func TestReplacementRefusesChangedVersionBeforeWriting(t *testing.T) {
	s, _, _ := testService(t)
	if _, err := s.Install(ApplyRequest{Language: "en"}); err != nil {
		t.Fatal(err)
	}
	s.env.self = filepath.Join(t.TempDir(), managerName())
	previous := version
	version = "1.2.0"
	t.Cleanup(func() { version = previous })
	installed := "1.2.0"
	s.env.version = func(string) string { return installed }
	if s.State().VersionOrder != 0 {
		t.Fatal("la versión igual se puede reinstalar")
	}
	installed = "1.1.0"
	if s.State().VersionOrder <= 0 {
		t.Fatal("el archivo más nuevo permite actualizar")
	}
	installed = "1.3.0"
	if s.State().VersionOrder >= 0 {
		t.Fatal("el archivo anterior debe bloquearse")
	}
	cli := unicornBin(s.env.home)
	if err := writeFile(cli, []byte("installed version"), 0o644); err != nil {
		t.Fatal(err)
	}
	cfg := unicornConfigPath(s.env.home)
	before := readText(t, cfg)
	s.env.stopEngine = func(string) { t.Fatal("se detuvo el motor durante un intento bloqueado") }
	if _, err := s.Update(); err == nil {
		t.Fatal("el servicio permitió retroceder")
	}
	if readText(t, cli) != "installed version" || readText(t, cfg) != before {
		t.Fatal("el rechazo cambió la instalación")
	}

	// Un CLI que no responde la versión se repara reinstalando.
	installed = ""
	s.env.stopEngine = func(string) {}
	if err := writeFile(s.env.self, []byte("new manager"), 0o644); err != nil {
		t.Fatal(err)
	}
	if s.State().VersionOrder != 0 {
		t.Fatal("sin versión legible se ofrece reinstalar")
	}
	if _, err := s.Update(); err != nil {
		t.Fatalf("reinstalar sobre un CLI ilegible: %v", err)
	}
	if readText(t, cli) == "installed version" || !strings.Contains(readText(t, cfg), "language") {
		t.Fatal("la reinstalación debe reemplazar el CLI y conservar la configuración")
	}
}

// TestReplacementValidatesWithIncomingCLI: al actualizar, unicorn.toml se valida con el CLI
// recién copiado; uno incompatible se restablece y lo avisa, uno vigente queda, y un fallo al
// validar lo conserva.
func TestReplacementValidatesWithIncomingCLI(t *testing.T) {
	s, events, _ := testService(t)
	if _, err := s.Install(ApplyRequest{Language: "en"}); err != nil {
		t.Fatal(err)
	}
	s.env.self = filepath.Join(t.TempDir(), managerName())
	if err := writeFile(s.env.self, []byte("new manager"), 0o644); err != nil {
		t.Fatal(err)
	}
	cfg := unicornConfigPath(s.env.home)
	legacy := filepath.Join(s.env.home, "apis.toml")
	writeText(t, legacy, "[gemini]\n")
	accessErr := false
	s.env.cli.run = func(_ string, args ...string) ([]byte, error) {
		if len(args) == 3 && args[0] == "settings" && args[1] == "--check" {
			return nil, nil
		}
		if len(args) != 4 || args[0] != "settings" || args[1] != "--check" || args[2] != cfg || args[3] != "--compatible" {
			t.Fatalf("argumentos: %v", args)
		}
		if readText(t, filepath.Join(binDir(s.env.home), managerName())) != "new manager" {
			t.Fatal("se validó antes de reemplazar los ejecutables")
		}
		if accessErr {
			return nil, os.ErrPermission
		}
		return []byte(fmt.Sprint(!strings.Contains(readText(t, args[2]), "obsolete"))), nil
	}
	for _, tc := range []struct {
		content string
		reset   bool
	}{
		{"[output]\nbudget = 799\n", false},
		{"[output]\nobsolete = 42\n", true},
	} {
		if err := writeFile(cfg, []byte(tc.content), 0o644); err != nil {
			t.Fatal(err)
		}
		result, err := s.Update()
		if err != nil {
			t.Fatal(err)
		}
		got := readText(t, cfg)
		if tc.reset {
			if len(result.Reset) != 1 || result.Reset[0] != "unicorn.toml" || strings.Contains(got, "obsolete") || !strings.Contains(events.joined(), "unicorn.toml") {
				t.Fatal("el restablecimiento no coincide con el aviso", result.Reset)
			}
		} else if len(result.Reset) != 0 || !strings.Contains(got, "799") {
			t.Fatal("cambió un archivo vigente", result.Reset)
		}
		if readText(t, legacy) != "[gemini]\n" {
			t.Fatal("el reemplazo tocó un resto de una versión anterior")
		}
	}
	accessErr = true
	if err := writeFile(cfg, []byte("preserve"), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := s.Update(); err == nil || readText(t, cfg) != "preserve" {
		t.Fatal("el fallo de acceso debe conservar el archivo")
	}
}

func TestXdgDesktopDir(t *testing.T) {
	home, config := t.TempDir(), t.TempDir()
	getenv := func(name string) string {
		if name == "XDG_CONFIG_HOME" {
			return config
		}
		return ""
	}
	if got := xdgDesktopDir(home, getenv); got != filepath.Join(home, "Desktop") {
		t.Errorf("sin user-dirs.dirs: %s", got)
	}
	dirs := "# comentario\nXDG_DOCUMENTS_DIR=\"$HOME/Documentos\"\nXDG_DESKTOP_DIR=\"$HOME/Escritorio\"\n"
	if err := os.WriteFile(filepath.Join(config, "user-dirs.dirs"), []byte(dirs), 0o644); err != nil {
		t.Fatal(err)
	}
	if got := xdgDesktopDir(home, getenv); got != filepath.Join(home, "Escritorio") {
		t.Errorf("con XDG_DESKTOP_DIR: %s", got)
	}
}
