package main

import "golang.org/x/sys/windows"

func downloadsDir(env environment) (string, error) {
	return windows.KnownFolderPath(windows.FOLDERID_Downloads, 0)
}
