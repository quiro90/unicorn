//go:build !windows

package main

import "os/exec"

// hideWindow: fuera de Windows un comando hijo no abre ventanas.
func hideWindow(*exec.Cmd) {}
