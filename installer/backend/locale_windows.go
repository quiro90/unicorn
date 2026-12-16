//go:build windows

package main

import "golang.org/x/sys/windows"

// systemUILocale es el primer idioma de la interfaz de Windows ("es-ES", "en-US"…).
func systemUILocale() string {
	languages, err := windows.GetUserPreferredUILanguages(windows.MUI_LANGUAGE_NAME)
	if err != nil || len(languages) == 0 {
		return ""
	}
	return languages[0]
}
