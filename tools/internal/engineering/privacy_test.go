package engineering

import (
	"os"
	"path/filepath"
	"testing"
)

func TestPrivacyGateRejectsReportingDependencies(t *testing.T) {
	root := t.TempDir()
	for _, path := range []string{"native/android/src/main", "plugins/vpn/android/src/main", "native/templates/android", "src-tauri/src"} {
		if err := os.MkdirAll(filepath.Join(root, path), 0700); err != nil {
			t.Fatal(err)
		}
	}
	write := func(path, body string) {
		t.Helper()
		if err := os.WriteFile(filepath.Join(root, path), []byte(body), 0600); err != nil {
			t.Fatal(err)
		}
	}
	write("Cargo.lock", "name = \"serde\"\n")
	write("src-tauri/src/traffic_stats.rs", "// Loopback counters only.\n")
	if err := checkPrivacy(root); err != nil {
		t.Fatal(err)
	}
	write("Cargo.lock", "name = \"sentry\"\n")
	if err := checkPrivacy(root); err == nil {
		t.Fatal("reporting SDK accepted")
	}
	write("Cargo.lock", "name = \"serde\"\n")
	write("native/templates/android/build.gradle.kts", "implementation(\"com.google.firebase:firebase-analytics:1\")")
	if err := checkPrivacy(root); err == nil {
		t.Fatal("Android analytics SDK accepted")
	}
}
