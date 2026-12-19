package engineering

import (
	"strings"
	"testing"
)

func TestRegistryRecheck(t *testing.T) {
	for name, want := range map[string]string{"A": "1/a", "Ab": "2/ab", "Abc": "3/a/abc", "Abc_DE": "ab/c_/abc_de"} {
		if indexPath(name) != want {
			t.Fatal(name)
		}
	}
	sum := strings.Repeat("a", 64)
	lock := "[[package]]\nname = \"demo\"\nversion = \"1.2.3\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"" + sum + "\"\n"
	for _, bad := range []string{"", lock + lock, strings.Replace(lock, "github", "unknown", 1), strings.Replace(lock, sum, "", 1)} {
		if _, err := registryEntries([]byte(bad)); err == nil {
			t.Fatal("accepted incomplete lock")
		}
	}
	entries, err := registryEntries([]byte(lock))
	if err != nil || len(entries) != 1 {
		t.Fatal(err)
	}
	data := `{"name":"demo","vers":"1.2.3","cksum":"` + sum + `","yanked":false}`
	if err := entries[0].verify([]byte(data)); err != nil {
		t.Fatal(err)
	}
	for _, bad := range []string{"", data + "\n" + data, strings.Replace(data, sum, "", 1), strings.Replace(data, "false", "true", 1), strings.Replace(data, "false", "null", 1), strings.Replace(data, "demo", "other", 1), strings.Replace(data, "1.2.3", "1.2.4", 1)} {
		if entries[0].verify([]byte(bad)) == nil {
			t.Fatal("accepted invalid registry response")
		}
	}
}

func TestOnlyYankErrors(t *testing.T) {
	timeout := "error: couldn't check if the package is yanked: registry: timeout\n"
	if !onlyYankErrors([]byte(timeout+timeout)) || onlyYankErrors(nil) || onlyYankErrors([]byte(timeout+"error: database unavailable")) {
		t.Fatal("incorrect audit diagnostic classification")
	}
}

func TestVersionResponse(t *testing.T) {
	c := registryCrate{"demo", map[string]string{"1.2.3": "digest"}}
	data := `{"version":{"crate":"demo","num":"1.2.3","checksum":"digest","yanked":false}}`
	if err := c.verifyVersion([]byte(data), "1.2.3"); err != nil {
		t.Fatal(err)
	}
	for _, bad := range []string{"{}", strings.Replace(data, "demo", "other", 1), strings.Replace(data, "1.2.3", "1.2.4", 1), strings.Replace(data, "digest", "different", 1), strings.Replace(data, "false", "true", 1), strings.Replace(data, "false", "null", 1)} {
		if c.verifyVersion([]byte(bad), "1.2.3") == nil {
			t.Fatal("bad release accepted")
		}
	}
}
