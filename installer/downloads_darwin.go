package main

import "path/filepath"

func downloadsDir(env environment) (string, error) {
	return filepath.Join(env.userHome, "Downloads"), nil
}
