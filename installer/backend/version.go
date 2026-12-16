package main

import (
	"strconv"
	"strings"
)

// Versiones X.Y.Z de Unicorn y del Manager: leerlas y compararlas.

// versionNumber saca "0.5.2" de "unicorn 0.5.2" o de "v0.5.2".
func versionNumber(text string) string {
	fields := strings.Fields(text)
	if len(fields) == 0 {
		return ""
	}
	return strings.TrimPrefix(fields[len(fields)-1], "v")
}

// compareVersions compara versiones X.Y.Z (con o sin "v"): -1, 0 o 1. "dev" (sin los scripts
// de compilación) cuenta como la más nueva; una versión ilegible, como la más vieja.
func compareVersions(a, b string) int {
	parse := func(v string) []int {
		v = versionNumber(v)
		if v == "dev" {
			return []int{1 << 30}
		}
		v, _, _ = strings.Cut(v, "-")
		var out []int
		for _, part := range strings.Split(v, ".") {
			n, err := strconv.Atoi(part)
			if err != nil {
				return nil
			}
			out = append(out, n)
		}
		return out
	}
	x, y := parse(a), parse(b)
	for i := 0; i < max(len(x), len(y)); i++ {
		var p, q int
		if i < len(x) {
			p = x[i]
		}
		if i < len(y) {
			q = y[i]
		}
		if p != q {
			if p < q {
				return -1
			}
			return 1
		}
	}
	return 0
}
