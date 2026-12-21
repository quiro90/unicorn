package main

import (
	"testing"
)

func TestCompareVersions(t *testing.T) {
	for _, c := range []struct {
		a, b string
		want int
	}{
		{"v0.5.3", "0.5.2", 1}, {"v0.5.2", "unicorn 0.5.2", 0}, {"0.4.9", "0.5.0", -1},
		{"v0.10.0", "0.9.9", 1}, {"dev", "0.5.2", 1}, {"0.5.2", "", 1},
	} {
		if got := compareVersions(c.a, c.b); got != c.want {
			t.Errorf("compareVersions(%q, %q) = %d, quiero %d", c.a, c.b, got, c.want)
		}
	}
}
