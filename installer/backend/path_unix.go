//go:build !windows

package main

import "os"

func newPathManager(userHome string) PathManager {
	return newRCPathManager(userHome, os.Getenv("SHELL"))
}
