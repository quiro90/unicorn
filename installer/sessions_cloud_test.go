package main

import (
	"encoding/json"
	"errors"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/zalando/go-keyring"
)

// cloudService responde como `unicorn`: el estado sale de unicorn.toml y del almacén falso, y la
// validación rechaza una cuenta mal escrita. Anota las pausas levantadas.
func cloudService(t *testing.T, sessions bool) (*ManagerService, *[]string) {
	t.Helper()
	env, _ := testEnvironment(t)
	var resumed []string
	status := func() []byte {
		cfg, _ := readTOML(unicornConfigPath(env.home))
		table := section(cfg, "sessions_cloud")
		active := cloudOrder(table)
		rows := []cloudRow{}
		for _, p := range cloudProviders {
			row := cloudRow{Name: p.name, Active: slices.Contains(active, p.name)}
			if key, _ := readKey(p.keyID); key == "" {
				row.Missing = "key"
			} else if p.name == "cloudflare" && table["cloudflare_account"] == nil {
				row.Missing = "account"
			}
			rows = append(rows, row)
		}
		enabled, _ := table["enabled"].(bool)
		out, _ := json.Marshal(map[string]any{"enabled": enabled, "providers": rows})
		return out
	}
	env.cli = cliRunner{run: func(_ string, args ...string) ([]byte, error) {
		switch {
		case args[0] == "settings" && args[1] == "--check":
			data, err := os.ReadFile(args[2])
			if strings.Contains(string(data), "mal") {
				return nil, errors.New("error: sessions_cloud.cloudflare_account must have 32 hexadecimal characters")
			}
			return nil, err
		case args[1] == "sessions-cloud":
			return status(), nil
		case args[1] == "sessions-cloud-resume":
			resumed = append(resumed, args[3])
			return []byte("{}"), nil
		}
		return nil, errors.New("unexpected " + strings.Join(args, " "))
	}, long: func(_ string, args ...string) ([]byte, error) {
		return []byte(`{"ok":false,"ms":40,"failure":"` + args[len(args)-1] + `"}`), nil
	}}
	if err := writeSessions(env.home, func(t map[string]any) { t["enabled"] = sessions }); err != nil {
		t.Fatal(err)
	}
	return newManagerService(env, func(string, any) {}), &resumed
}

func activeClouds(t *testing.T, s *ManagerService) string {
	t.Helper()
	cfg, err := readTOML(unicornConfigPath(s.env.home))
	if err != nil {
		t.Fatal(err)
	}
	return strings.Join(cloudOrder(section(cfg, "sessions_cloud")), ",")
}

func TestCloudNeedsSessionMemoryAndWritesNothingWithoutIt(t *testing.T) {
	s, _ := cloudService(t, false)
	before := readText(t, unicornConfigPath(s.env.home))
	for name, call := range map[string]func() error{
		"enable": func() error { return s.SessionsCloudEnable(true) },
		"save":   func() error { return s.SessionsCloudSave(SessionsCloudRequest{Name: "groq", Key: "k"}) },
		"active": func() error { return s.SessionsCloudSetActive("groq", true) },
	} {
		if call() == nil {
			t.Errorf("%s debería fallar sin la memoria de sesiones", name)
		}
	}
	if readText(t, unicornConfigPath(s.env.home)) != before {
		t.Error("no debería escribir nada")
	}
	if key, _ := readKey("UNICORN_KEY_SESSIONS_GROQ"); key != "" {
		t.Error("no debería guardar la clave")
	}
}

func TestStateSaysWhenConversationsCanLeaveTheMachine(t *testing.T) {
	env, _ := testEnvironment(t)
	if state := currentState(env); state.SessionsOn || state.CloudOn {
		t.Fatalf("apagadas por defecto: %+v", state)
	}
	writeText(t, unicornConfigPath(env.home), "[sessions]\nenabled = true\n[sessions_cloud]\nenabled = true\n")
	if state := currentState(env); !state.SessionsOn || !state.CloudOn {
		t.Fatalf("%+v", state)
	}
}

func TestCloudKeepsOrderKeysAndModelWhenSessionMemoryIsTurnedOff(t *testing.T) {
	s, resumed := cloudService(t, true)
	s.env.schedule = scheduler{goos: "linux", home: s.env.home, userHome: s.env.userHome, system: func(string, ...string) error { return nil }}
	account := strings.Repeat("a1", 16)
	for _, req := range []SessionsCloudRequest{{Name: "cloudflare", Key: "c", Account: account, Alternative: true}, {Name: "groq", Key: " clave-groq "}} {
		if err := s.SessionsCloudSave(req); err != nil {
			t.Fatal(err)
		}
	}
	if err := s.SessionsCloudOrder([]string{"groq", "cloudflare"}); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsCloudEnable(true); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsDisable(); err != nil {
		t.Fatal(err)
	}
	text := readText(t, unicornConfigPath(s.env.home))
	if activeClouds(t, s) != "groq,cloudflare" || !strings.Contains(text, "gpt-oss") || !strings.Contains(text, account) {
		t.Fatalf("se perdió la configuración:\n%s", text)
	}
	if strings.Contains(text, "clave-groq") {
		t.Fatal("la clave no va en unicorn.toml")
	}
	if key, _ := readKey("UNICORN_KEY_SESSIONS_GROQ"); key != "clave-groq" {
		t.Fatalf("clave %q", key)
	}
	if strings.Join(*resumed, ",") != "cloudflare,groq" {
		t.Fatalf("una clave nueva levanta su pausa: %v", *resumed)
	}
	if err := s.SessionsCloudOrder([]string{"groq", "nvidia"}); err == nil {
		t.Fatal("el orden solo acepta a los activos")
	}
}

func TestCloudKeysAreSeparateFromTheWebOnes(t *testing.T) {
	for _, p := range cloudProviders {
		if slices.ContainsFunc(providers, func(q provider) bool { return q.keyID == p.keyID }) {
			t.Errorf("%s comparte la clave con Servicios API", p.name)
		}
	}
	s, _ := cloudService(t, true)
	if err := storeKey("UNICORN_KEY_GEMINI", "web"); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsCloudSave(SessionsCloudRequest{Name: "google", Key: "memoria"}); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsCloudRemoveKey("google"); err != nil {
		t.Fatal(err)
	}
	if key, _ := readKey("UNICORN_KEY_GEMINI"); key != "web" {
		t.Fatal("se tocó la clave de la web")
	}
	if activeClouds(t, s) != "" {
		t.Fatal("sin clave queda desactivado")
	}
}

func TestCloudTurningAProviderOffKeepsItsKey(t *testing.T) {
	s, _ := cloudService(t, true)
	if err := s.SessionsCloudSave(SessionsCloudRequest{Name: "zai", Key: "z"}); err != nil {
		t.Fatal(err)
	}
	if err := s.SessionsCloudSetActive("zai", false); err != nil {
		t.Fatal(err)
	}
	if key, _ := readKey("UNICORN_KEY_SESSIONS_ZAI"); key != "z" || activeClouds(t, s) != "" {
		t.Fatalf("clave %q, activos %q", key, activeClouds(t, s))
	}
	if err := s.SessionsCloudSetActive("groq", true); err == nil {
		t.Fatal("sin clave no se activa")
	}
}

func TestCloudRefusesAWrongAccountBeforeSavingTheKey(t *testing.T) {
	s, _ := cloudService(t, true)
	err := s.SessionsCloudSave(SessionsCloudRequest{Name: "cloudflare", Key: "c", Account: "mal"})
	if err == nil || !strings.Contains(err.Error(), "32 hexadecimal") {
		t.Fatalf("error %v", err)
	}
	if key, _ := readKey("UNICORN_KEY_SESSIONS_CLOUDFLARE"); key != "" {
		t.Fatal("no debería guardar la clave")
	}
	if err := s.SessionsCloudSave(SessionsCloudRequest{Name: "cloudflare", Key: "c"}); err == nil || activeClouds(t, s) != "" {
		t.Fatal("sin cuenta queda incompleto y sin activar")
	}
}

func TestCloudTestUsesTheStoredKeyAndReportsTheReason(t *testing.T) {
	s, _ := cloudService(t, true)
	check, err := s.SessionsCloudTest("groq")
	if err != nil || check.OK || check.Failure != "groq" || check.MS != 40 {
		t.Fatalf("%+v %v", check, err)
	}
	if _, err := s.SessionsCloudTest("otro"); err == nil {
		t.Fatal("un proveedor desconocido es un error")
	}
}

func TestCloudKeyThatCannotBeDeletedStaysActive(t *testing.T) {
	s, _ := cloudService(t, true)
	if err := s.SessionsCloudSave(SessionsCloudRequest{Name: "groq", Key: "g"}); err != nil {
		t.Fatal(err)
	}
	keyring.MockInitWithError(errors.New("bloqueado"))
	t.Cleanup(keyring.MockInit)
	if err := s.SessionsCloudRemoveKey("groq"); err == nil || activeClouds(t, s) != "groq" {
		t.Fatalf("error %v, activos %q", err, activeClouds(t, s))
	}
}

// TestUninstallDecidesTheCloudKeysApart: las claves de Sesiones Cloud y las de Servicios API se
// conservan o se borran por separado.
func TestUninstallDecidesTheCloudKeysApart(t *testing.T) {
	const cloud, api = "UNICORN_KEY_SESSIONS_GROQ", "UNICORN_KEY_GEMINI"
	for _, keepCloud := range []bool{true, false} {
		s, _ := cloudService(t, true)
		for _, id := range []string{cloud, api} {
			if err := storeKey(id, "valor"); err != nil {
				t.Fatal(err)
			}
		}
		preview, err := previewUninstall(s.env)
		if err != nil || !slices.Equal(preview.SessionKeys, []string{cloud}) || !slices.Equal(preview.Keys, []string{api}) {
			t.Fatalf("%v %v %v", preview.SessionKeys, preview.Keys, err)
		}
		if err := uninstall(s.env, UninstallKeep{SessionKeys: keepCloud, Keys: !keepCloud}, &recordingUI{}); err != nil {
			t.Fatal(err)
		}
		cloudKey, _ := readKey(cloud)
		apiKey, _ := readKey(api)
		if (cloudKey != "") != keepCloud || (apiKey != "") == keepCloud {
			t.Fatalf("conservar cloud=%v: cloud %v, api %v", keepCloud, cloudKey != "", apiKey != "")
		}
	}
}
