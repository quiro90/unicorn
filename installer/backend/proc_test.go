package main

import (
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"testing"
	"time"
)

// TestKillTreeEndsTheChildren: terminar una corrida lanzada como la lanza el Manager también
// termina lo que ella lanzó (en la memoria de sesiones, llama-server). El test se relanza a sí
// mismo como padre, que lanza un hijo y espera.
func TestKillTreeEndsTheChildren(t *testing.T) {
	if mode := os.Getenv("UNICORN_TEST_TREE"); mode != "" {
		treeHelper(mode)
		return
	}
	pidFile := filepath.Join(t.TempDir(), "child.pid")
	parent := exec.Command(os.Args[0], "-test.run=^TestKillTreeEndsTheChildren$")
	parent.Env = append(os.Environ(), "UNICORN_TEST_TREE=parent", "UNICORN_TEST_PID="+pidFile)
	if err := startDetached(parent); err != nil {
		t.Fatal(err)
	}
	child := waitForPid(t, pidFile)

	if err := killTree(parent.Process.Pid); err != nil {
		t.Fatal(err)
	}
	_ = parent.Wait()
	deadline := time.Now().Add(10 * time.Second)
	for processAlive(child) {
		if time.Now().After(deadline) {
			_ = exec.Command("taskkill", "/PID", strconv.Itoa(child), "/F").Run() // no dejar basura
			t.Fatalf("el hijo %d sigue vivo", child)
		}
		time.Sleep(100 * time.Millisecond)
	}
}

// treeHelper: el padre lanza un hijo y espera; el hijo anota su PID y espera.
func treeHelper(mode string) {
	if mode == "parent" {
		child := exec.Command(os.Args[0], "-test.run=^TestKillTreeEndsTheChildren$")
		child.Env = append(os.Environ(), "UNICORN_TEST_TREE=child")
		if err := child.Start(); err != nil {
			os.Exit(1)
		}
	} else {
		_ = os.WriteFile(os.Getenv("UNICORN_TEST_PID"), []byte(strconv.Itoa(os.Getpid())), 0o644)
	}
	time.Sleep(time.Minute)
	os.Exit(0)
}

func waitForPid(t *testing.T, file string) int {
	t.Helper()
	deadline := time.Now().Add(15 * time.Second)
	for time.Now().Before(deadline) {
		if data, err := os.ReadFile(file); err == nil {
			if pid, err := strconv.Atoi(strings.TrimSpace(string(data))); err == nil {
				return pid
			}
		}
		time.Sleep(50 * time.Millisecond)
	}
	t.Fatal("el hijo no arrancó")
	return 0
}

// processAlive pregunta al sistema por el PID (sin abrirlo, para no retenerlo).
func processAlive(pid int) bool {
	if runtime.GOOS == "windows" {
		out, _ := exec.Command("tasklist", "/FI", "PID eq "+strconv.Itoa(pid), "/NH").Output()
		return strings.Contains(string(out), " "+strconv.Itoa(pid)+" ")
	}
	return exec.Command("kill", "-0", strconv.Itoa(pid)).Run() == nil
}
