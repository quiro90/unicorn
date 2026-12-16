//go:build !windows

package main

// systemUILocale: fuera de Windows el idioma sale de LANG y compañía (systemLocale).
func systemUILocale() string { return "" }
