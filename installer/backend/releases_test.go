package main

import (
	"archive/tar"
	"archive/zip"
	"bytes"
	"compress/gzip"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestReleaseSelection(t *testing.T) {
	for _, platform := range []string{"windows", "linux", "darwin"} {
		for _, arch := range []string{"amd64", "arm64"} {
			ext := ".tar.gz"
			if platform == "windows" {
				ext = ".zip"
			}
			item := func(tag string) map[string]any {
				return map[string]any{"tag_name": tag, "assets": []releaseAsset{{"unicorn-" + tag + "-" + platform + "-" + arch + ext, "sha256:" + strings.Repeat("a", 64), 1}}}
			}
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				if r.URL.Query().Get("page") == "2" {
					pre := item("v0.6.0-rc1")
					pre["prerelease"] = true
					json.NewEncoder(w).Encode([]any{pre})
					return
				}
				w.Header().Set("Link", `<>; rel="next"`)
				draft := item("v2.0.0")
				draft["draft"] = true
				other := item("v1.0.0")
				other["assets"] = []any{}
				json.NewEncoder(w).Encode([]any{draft, other, item("v0.5.12"), item("v8.bad.1")})
			}))
			for _, c := range []struct{ current, want string }{{"0.5.9", "v0.6.0-rc1"}, {"0.6.0", ""}, {"0.6.1", ""}} {
				got, err := findRelease(server.URL, "files/", c.current, platform, arch)
				if err != nil || got.tag != c.want {
					t.Fatalf("%s/%s %s: %+v %v", platform, arch, c.current, got, err)
				}
			}
			server.Close()
		}
	}
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { w.WriteHeader(403) }))
	defer server.Close()
	if _, err := findRelease(server.URL, "", "0.5.9", "windows", "amd64"); err == nil {
		t.Fatal("expected rate limit error")
	}
}

func TestReleasePatchOrdering(t *testing.T) {
	assets := []releaseAsset{{"unicorn-v0.5.12-linux-amd64.tar.gz", "sha256:" + strings.Repeat("f", 64), 42}}
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		json.NewEncoder(w).Encode([]publishedRelease{{Tag: "v0.5.12", Assets: assets}})
	}))
	defer server.Close()
	for _, c := range []struct{ current, want string }{{"v0.5.9", "v0.5.12"}, {"v0.5.12", ""}, {"v0.5.13", ""}} {
		r, err := findRelease(server.URL, "", c.current, "linux", "amd64")
		if err != nil || r.tag != c.want {
			t.Fatal(c, r, err)
		}
	}
}

func TestReleaseSameCorePrefersFinal(t *testing.T) {
	release := func(tag string) publishedRelease {
		return publishedRelease{Tag: tag, Assets: []releaseAsset{{releaseAssetName(tag, "linux", "amd64"), "sha256:" + strings.Repeat("b", 64), 1}}}
	}
	final, candidate := release("v0.5.14"), release("v0.5.14-rc1")
	for _, order := range [][]publishedRelease{{candidate, final}, {final, candidate}} {
		if got := bestRelease(order, "", "0.5.13", "linux", "amd64"); got.tag != "v0.5.14" {
			t.Fatal(got.tag)
		}
	}
}

func TestReleaseProgressUsesItsOwnEvent(t *testing.T) {
	var names []string
	ui := &eventUI{lang: english, emit: func(name string, _ any) { names = append(names, name) }, progress: eventReleaseProgress}
	ui.Progress("v0.5.14", 1, 2)
	ui.Info("note")
	if strings.Join(names, ",") != eventReleaseProgress+","+eventLog {
		t.Fatal(names)
	}
}

func TestInstalledManagerFileIdentity(t *testing.T) {
	env, _ := testEnvironment(t)
	installed := filepath.Join(binDir(env.home), managerName())
	writeText(t, installed, "installed")
	env.self = filepath.Join(t.TempDir(), managerName())
	if err := os.Link(installed, env.self); err != nil {
		t.Fatal(err)
	}
	if isForeign(env) {
		t.Fatal("shortcut to installed file classified as an external manager")
	}
}

func releasePackage(t *testing.T, format, name string, symlink bool) []byte {
	t.Helper()
	var buf bytes.Buffer
	body := []byte("test manager")
	if format == "zip" {
		z := zip.NewWriter(&buf)
		h := &zip.FileHeader{Name: name}
		h.SetMode(0700)
		if symlink {
			h.SetMode(os.ModeSymlink | 0700)
		}
		w, err := z.CreateHeader(h)
		if err != nil {
			t.Fatal(err)
		}
		if _, err = w.Write(body); err != nil {
			t.Fatal(err)
		}
		if err = z.Close(); err != nil {
			t.Fatal(err)
		}
	} else {
		gz := gzip.NewWriter(&buf)
		tr := tar.NewWriter(gz)
		h := &tar.Header{Name: name, Mode: 0700, Size: int64(len(body)), Typeflag: tar.TypeReg}
		if symlink {
			h.Size = 0
			h.Typeflag = tar.TypeSymlink
			h.Linkname = "other"
			body = nil
		}
		if err := tr.WriteHeader(h); err != nil {
			t.Fatal(err)
		}
		if _, err := tr.Write(body); err != nil {
			t.Fatal(err)
		}
		if err := tr.Close(); err != nil {
			t.Fatal(err)
		}
		if err := gz.Close(); err != nil {
			t.Fatal(err)
		}
	}
	return buf.Bytes()
}

func TestPrepareRelease(t *testing.T) {
	for _, format := range []string{"zip", "tar.gz"} {
		for _, problem := range []string{"", "hash", "size", "missing", "link", "traversal", "destination"} {
			t.Run(format+"/"+problem, func(t *testing.T) {
				dir := t.TempDir()
				name := managerName()
				original := filepath.Join(dir, name)
				writeText(t, original, "unrelated")
				entry := name
				if problem == "traversal" {
					entry = "../" + name
				}
				if problem == "missing" {
					entry = "readme"
				}
				data := releasePackage(t, format, entry, problem == "link")
				server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { w.Write(data) }))
				defer server.Close()
				asset := releaseAsset{"release." + format, fmt.Sprintf("sha256:%x", sha256.Sum256(data)), int64(len(data))}
				if problem == "hash" {
					asset.Digest = strings.Repeat("0", 64)
				}
				if problem == "size" {
					asset.Size++
				}
				downloads := dir
				if problem == "destination" {
					downloads = original
				}
				path, sum, err := prepareRelease(releaseOffer{"v0.5.14", server.URL, asset}, downloads, name, &recordingUI{})
				if problem == "" {
					if err != nil || readText(t, path) != "test manager" || sum != fmt.Sprintf("%x", sha256.Sum256([]byte("test manager"))) {
						t.Fatal(path, sum, err)
					}
				} else {
					entries, _ := os.ReadDir(dir)
					if err == nil || path != "" || len(entries) != 1 {
						t.Fatal(problem, path, entries, err)
					}
				}
				if readText(t, original) != "unrelated" {
					t.Fatal("overwrote unrelated file")
				}
			})
		}
	}
}

func TestReleaseServiceHandoff(t *testing.T) {
	s, events, _ := testService(t)
	if _, err := s.Install(ApplyRequest{Language: "en"}); err != nil {
		t.Fatal(err)
	}
	old := version
	version = "v0.5.13"
	t.Cleanup(func() { version = old })
	dir := t.TempDir()
	s.updates.downloads = func(environment) (string, error) { return dir, nil }
	data := releasePackage(t, "zip", managerName(), false)
	downloads := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) { downloads++; w.Write(data) }))
	defer server.Close()
	checks := 0
	s.updates.lookup = func() (releaseOffer, error) {
		checks++
		return releaseOffer{"v0.5.14", server.URL, releaseAsset{"release.zip", fmt.Sprintf("sha256:%x", sha256.Sum256(data)), int64(len(data))}}, nil
	}
	for range 2 {
		if s.CheckRelease() != "v0.5.14" {
			t.Fatal("missing offer")
		}
	}
	if checks != 1 || downloads != 0 {
		t.Fatal(checks, downloads)
	}
	launches := 0
	s.env.launch = func(path string) error {
		launches++
		if !insideDir(path, dir) || path != s.updates.prepared {
			t.Fatal(path)
		}
		if launches == 1 {
			return errors.New("launch failed")
		}
		return nil
	}
	for range 2 {
		if err := s.DownloadRelease(); err != nil {
			t.Fatal(err)
		}
	}
	if downloads != 1 || launches != 0 || !strings.Contains(events.joined(), "manager:release-progress") {
		t.Fatal(downloads, launches, events)
	}
	for _, remove := range []bool{false, true} {
		if remove {
			if err := os.Remove(s.updates.prepared); err != nil {
				t.Fatal(err)
			}
		} else {
			writeText(t, s.updates.prepared, "changed")
		}
		if ok, err := s.OpenRelease(); err != nil || ok || launches != 0 {
			t.Fatal(ok, err, launches)
		}
		if err := s.DownloadRelease(); err != nil {
			t.Fatal(err)
		}
	}
	s.busy.Lock()
	ok, err := s.OpenRelease()
	s.busy.Unlock()
	if ok || err == nil || launches != 0 {
		t.Fatal(ok, err, launches)
	}
	if ok, err := s.OpenRelease(); ok || err == nil || s.working() {
		t.Fatal(ok, err)
	}
	for range 2 {
		if ok, err := s.OpenRelease(); !ok || err != nil {
			t.Fatal(ok, err)
		}
	}
	if launches != 2 {
		t.Fatal(launches)
	}
	if cancel, _ := s.closing(); cancel {
		t.Fatal("close veto after launch")
	}
}
