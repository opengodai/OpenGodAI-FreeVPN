package engineering

import (
	"context"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

const configEvent = `{"config":{"protocol_version":"v1.0.0","scanner_name":"govulncheck","scanner_version":"v1.9.0","db":"https://vuln.go.dev","db_last_modified":"2026-12-11T21:51:05Z","scan_level":"symbol","scan_mode":"binary"}}`
const inventoryEvent = `{"SBOM":{"go_version":"go1.27.5","modules":[{"path":"example.org/client"}]}}`
const sampleFinding = `{"finding":{"osv":"GO-2026-1234","trace":[{"module":"stdlib","package":"example","function":"Sample"}]}}`

func TestGoReport(t *testing.T) {
	for _, test := range []struct {
		report string
		good   bool
	}{
		{"", false}, {configEvent, false}, {inventoryEvent, false},
		{configEvent + inventoryEvent, true},
		{configEvent + inventoryEvent + sampleFinding, true},
		{configEvent + inventoryEvent + sampleFinding + "{", false},
		{configEvent + inventoryEvent + `{"finding":{}}`, false},
		{configEvent + inventoryEvent + `{"error":"unavailable"}`, false},
		{configEvent + inventoryEvent + configEvent, false},
		{strings.Replace(configEvent, "v1.9.0", "v0.0.1", 1) + inventoryEvent, false},
		{strings.Replace(configEvent, "binary", "source", 1) + inventoryEvent, false},
	} {
		if err := assessGo(strings.NewReader(test.report), "binary", &goAssessment{}); (err == nil) != test.good {
			t.Errorf("unexpected result %v for %q", err, test.report)
		}
	}
}

func TestGoReportDistinguishesSymbolEvidence(t *testing.T) {
	input := configEvent + inventoryEvent + `{"finding":{"osv":"GO-2026-1250","trace":[{"module":"example"}]}}` + sampleFinding + sampleFinding
	var result goAssessment
	if err := assessGo(strings.NewReader(input), "binary", &result); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(result.Matches, []string{"GO-2026-1234", "GO-2026-1250"}) || !reflect.DeepEqual(result.Symbols, []string{"GO-2026-1234"}) {
		t.Fatal(result)
	}
}

func TestGoScannerRequiresCleanReportAndMatchingPin(t *testing.T) {
	if os.PathSeparator != '/' {
		t.Skip("shell fixture")
	}
	dir := t.TempDir()
	t.Setenv("PATH", dir)
	input := filepath.Join(dir, "core")
	if err := os.WriteFile(input, []byte("fixture"), 0600); err != nil {
		t.Fatal(err)
	}
	sum, _, err := digest(input)
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct{ output, exit, pin, want string }{
		{"", "0", sum, "passed"},
		{sampleFinding, "0", sum, "review_required"},
		{"", "1", sum, "failed"},
		{"", "0", "bogus", "failed"},
	} {
		script := "#!/bin/sh\necho '" + configEvent + inventoryEvent + tc.output + "'\nexit " + tc.exit + "\n"
		if err := os.WriteFile(filepath.Join(dir, "govulncheck"), []byte(script), 0700); err != nil {
			t.Fatal(err)
		}
		if result := scanGo(context.Background(), dir, dir, "test", input, tc.pin); result.Status != tc.want {
			t.Fatalf("want %s, got %+v", tc.want, result)
		}
	}
}

func TestGoSourceScannerRequiresThePinnedToolchain(t *testing.T) {
	if os.PathSeparator != '/' {
		t.Skip("shell fixture")
	}
	dir := t.TempDir()
	t.Setenv("PATH", dir)
	sourceConfig := strings.Replace(configEvent, `"binary"`, `"source"`, 1)
	for _, tc := range []struct{ inventory, want string }{
		{inventoryEvent, "passed"},
		{strings.Replace(inventoryEvent, "go1.27.5", "go1.27.3", 1), "failed"},
	} {
		script := "#!/bin/sh\necho '" + sourceConfig + tc.inventory + "'\nexit 0\n"
		if err := os.WriteFile(filepath.Join(dir, "govulncheck"), []byte(script), 0700); err != nil {
			t.Fatal(err)
		}
		if result := scanGo(context.Background(), dir, dir, "source", "", ""); result.Status != tc.want {
			t.Fatalf("want %s, got %+v", tc.want, result)
		}
	}
}
