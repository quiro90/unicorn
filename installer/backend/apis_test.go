package main

import (
	"errors"
	"fmt"
	"os"
	"strings"
	"testing"
)

// Un estado como el de `unicorn apis`.
const apisJSON = `{"file_error":"","apis":[
 {"name":"openai","stage":"answer","recommended":"gpt-6-luna","alternative":"gpt-6.1-terra","model":"","url":"","problem":""},
 {"name":"grok","stage":"answer","recommended":"grok-4.7","alternative":"","model":"","url":"","problem":"unknown field modle"}
],"unknown":[]}`

// apisService responde el estado y valida como Rust: rechaza un modelo vacío.
func apisService(t *testing.T) (*ManagerService, string, *[]string) {
	return apisServiceWith(t, apisJSON)
}

func apisServiceWith(t *testing.T, report string) (*ManagerService, string, *[]string) {
	t.Helper()
	env, _ := testEnvironment(t)
	var checked []string
	env.cli = cliRunner{run: func(_ string, args ...string) ([]byte, error) {
		if len(args) == 1 && args[0] == "apis" {
			return []byte(report), nil
		}
		// --compatible: un TOML ilegible no lo es (al instalar se pisa)
		if len(args) == 4 && args[3] == "--compatible" {
			_, err := readTOML(args[2])
			return []byte(fmt.Sprint(err == nil)), nil
		}
		if len(args) == 3 && args[0] == "apis" && args[1] == "--check" {
			data, err := os.ReadFile(args[2])
			if err != nil {
				return nil, err
			}
			checked = append(checked, string(data))
			if strings.Contains(string(data), "model = ''") {
				return nil, errors.New("error: apis.toml [openai]: invalid model\n")
			}
			return nil, nil
		}
		return nil, errors.New("unexpected " + strings.Join(args, " "))
	}}
	return newManagerService(env, func(string, any) {}), apisPath(env.home), &checked
}

func applyProviders(t *testing.T, s *ManagerService, providers ...ProviderRequest) error {
	t.Helper()
	_, err := s.Install(ApplyRequest{Language: "es", Providers: providers})
	return err
}

func TestStateCarriesTheModelsAndProblems(t *testing.T) {
	s, _, _ := apisService(t)
	state := s.State()
	for _, p := range state.Providers {
		switch p.Name {
		case "openai":
			if p.Recommended != "gpt-6-luna" || p.Alternative != "gpt-6.1-terra" || p.Problem != "" {
				t.Fatalf("%+v", p)
			}
		case "grok":
			if p.Problem == "" {
				t.Fatalf("falta el problema: %+v", p)
			}
		}
	}
}

func TestPreinstallPriorityWithoutCLI(t *testing.T) {
	home := t.TempDir()
	writeText(t, apisPath(home), "[priority]\nanswers=['brave','gemini']\nsearch=['tavily','brave']\n")
	order := preinstallPriority(home)
	if len(order) != 2 || order[0].Name != "tavily" || order[1].Name != "brave" {
		t.Fatal(order)
	}
}

func TestApplyAndReloadActivePriority(t *testing.T) {
	s, path, _ := apisServiceWith(t, `{"apis":[{"name":"gemini"},{"name":"tavily","pause_reason":"timeout","pause_until":1800000000},{"name":"brave"}]}`)
	if err := applyProviders(t, s, ProviderRequest{Name: "gemini", Key: "g"}, ProviderRequest{Name: "tavily", Key: "t"}, ProviderRequest{Name: "brave", Key: "b"}); err != nil {
		t.Fatal(err)
	}
	cfg := readText(t, path)
	if !strings.Contains(cfg, "search = ['tavily', 'brave']") || strings.Contains(cfg, "answers =") {
		t.Fatal(cfg)
	}
	var active []string
	for _, p := range s.State().Providers {
		if p.Configured {
			active = append(active, p.Name)
		}
		if p.Name == "tavily" && (p.PauseReason != "timeout" || p.PauseUntil != 1800000000) {
			t.Fatal(p)
		}
	}
	if strings.Join(active, ",") != "gemini,tavily,brave" {
		t.Fatal(active)
	}
}

func TestANewKeyResumesOnlyItsApi(t *testing.T) {
	s, _, _ := apisService(t)
	run := s.env.cli.run
	var resumed []string
	s.env.cli.run = func(home string, args ...string) ([]byte, error) {
		if len(args) == 3 && args[1] == "--resume" {
			resumed = append(resumed, args[2])
			return nil, nil
		}
		return run(home, args...)
	}
	if err := storeKey("UNICORN_KEY_OPENAI", "o-1"); err != nil {
		t.Fatal(err)
	}
	if err := applyProviders(t, s, ProviderRequest{Name: "openai"}, ProviderRequest{Name: "gemini", Key: "g"}); err != nil {
		t.Fatal(err)
	}
	if strings.Join(resumed, ",") != "gemini" {
		t.Fatal(resumed)
	}
}

func TestApplyWritesOnlyWhatIsNotRecommended(t *testing.T) {
	s, path, checked := apisService(t)
	err := applyProviders(t, s,
		ProviderRequest{Name: "openai", Key: "o-1", Model: "gpt-6.1-terra"},
		ProviderRequest{Name: "grok", Key: "g-1", Model: " grok-5-mini ", URL: "https://proxy.dev"},
		ProviderRequest{Name: "gemini", Key: "k-1"})
	if err != nil {
		t.Fatal(err)
	}
	text := readText(t, path)
	for _, want := range []string{"[openai]", "model = 'gpt-6.1-terra'", "[grok]", "model = 'grok-5-mini'", "url = 'https://proxy.dev'"} {
		if !strings.Contains(text, want) {
			t.Fatalf("falta %q en\n%s", want, text)
		}
	}
	if strings.Contains(text, "[gemini]") {
		t.Fatalf("lo recomendado no se escribe:\n%s", text)
	}
	if len(*checked) != 1 || (*checked)[0] != text || fileExists(path+".check") {
		t.Fatalf("lo validado no es lo escrito: %v", *checked)
	}

	// volver a lo recomendado y quitar el otro: el archivo queda sin secciones y se borra
	if err := applyProviders(t, s, ProviderRequest{Name: "openai"}); err != nil {
		t.Fatal(err)
	}
	if fileExists(path) {
		t.Fatalf("quedó %s:\n%s", path, readText(t, path))
	}
}

func TestApplyKeepsUnknownSectionsAndRefusesWhatRustRejects(t *testing.T) {
	s, path, _ := apisService(t)
	writeText(t, path, "[claude]\nmodel = 'x'\n[grok]\nmodle = 'y'\n")
	if err := applyProviders(t, s, ProviderRequest{Name: "openai", Key: "o-1", URL: "https://proxy.dev"}); err != nil {
		t.Fatal(err)
	}
	text := readText(t, path)
	// la sección ajena se conserva; la de grok (quitado) se va
	if !strings.Contains(text, "[claude]") || strings.Contains(text, "grok") || !strings.Contains(text, "[openai]") {
		t.Fatalf("%s", text)
	}

	before := readText(t, path)
	err := saveApis(s.env, map[string]any{"openai": map[string]any{"model": ""}})
	if err == nil || !strings.Contains(err.Error(), "invalid model") {
		t.Fatalf("error esperado de Rust, vino %v", err)
	}
	if readText(t, path) != before {
		t.Fatal("un archivo rechazado no debe escribirse")
	}
}

func TestAnUnreadableFileIsLeftAloneAndResetRemovesIt(t *testing.T) {
	s, path, _ := apisService(t)
	if err := applyProviders(t, s); err != nil {
		t.Fatal(err)
	}
	writeText(t, path, "[openai\nmodel = ")
	_, err := s.Apply(ApplyRequest{Language: "es", Providers: []ProviderRequest{{Name: "openai", Key: "o-1", Model: "gpt-6.1-terra"}}})
	if err != nil {
		t.Fatal(err) // avisa y sigue con lo demás
	}
	if readText(t, path) != "[openai\nmodel = " {
		t.Fatal("no debe pisar un archivo ilegible")
	}
	if err := s.ResetApis(nil); err != nil {
		t.Fatal(err)
	}
	if fileExists(path) {
		t.Fatal("restablecer todo borra el archivo")
	}
}

func TestResetOneApiRemovesOnlyItsSection(t *testing.T) {
	s, path, _ := apisService(t)
	writeText(t, path, "[openai]\nmodel = 'gpt-6.1-terra'\n[grok]\nmodel = 'grok-5-mini'\n")
	if err := s.ResetApis([]string{"openai"}); err != nil {
		t.Fatal(err)
	}
	text := readText(t, path)
	if strings.Contains(text, "openai") || !strings.Contains(text, "grok-5-mini") {
		t.Fatalf("%s", text)
	}
}

func TestReapplyKeepsTheChosenModels(t *testing.T) {
	saved := strings.Replace(apisJSON, `"alternative":"gpt-6.1-terra","model":""`, `"alternative":"gpt-6.1-terra","model":"gpt-6.1-terra"`, 1)
	s, path, _ := apisServiceWith(t, saved)
	if err := storeKey("UNICORN_KEY_OPENAI", "o-1"); err != nil {
		t.Fatal(err)
	}
	if _, err := s.Reapply(); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(readText(t, path), "model = 'gpt-6.1-terra'") {
		t.Fatalf("Reapply perdió el modelo elegido")
	}
}

func TestWebSearchLogsReadAndClear(t *testing.T) {
	s, _, _ := apisService(t)
	var cleared bool
	s.env.cli.run = func(_ string, args ...string) ([]byte, error) {
		switch strings.Join(args, " ") {
		case "apis --log":
			return []byte(`{"limit":50,"entries":[{"id":1,"at":1700000000,"agent":"claude","query":"rust","url":"","provider":"gemini","error":"","ms":420,"chars":900}]}`), nil
		case "apis --log-clear":
			cleared = true
			return nil, nil
		}
		return nil, errors.New("unexpected " + strings.Join(args, " "))
	}
	logs, err := s.WebSearchLogs()
	if err != nil {
		t.Fatal(err)
	}
	if logs.Limit != 50 || len(logs.Entries) != 1 || logs.Entries[0].Provider != "gemini" || logs.Entries[0].Chars != 900 {
		t.Fatalf("%+v", logs)
	}
	if err := s.ClearWebSearchLogs(); err != nil || !cleared {
		t.Fatalf("cleared=%v err=%v", cleared, err)
	}
}
