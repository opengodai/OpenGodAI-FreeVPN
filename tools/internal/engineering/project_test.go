package engineering

import (
	"bytes"
	"context"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func fixtureManifest(t *testing.T) (string, Manifest) {
	t.Helper()
	dir := t.TempDir()
	p := filepath.Join(dir, "package.apk")
	if e := os.WriteFile(p, []byte("fixture"), 0600); e != nil {
		t.Fatal(e)
	}
	hash, size, e := digest(p)
	if e != nil {
		t.Fatal(e)
	}
	id := "0.1.15+" + strings.Repeat("a", 12)
	return dir, Manifest{SchemaVersion: 1, Identity: Identity{Version: "0.1.15", BuildID: id, Commit: strings.Repeat("a", 40)}, Profile: "development", Artifacts: []Artifact{{File: "package.apk", SHA256: hash, Size: size, BuildID: id}}}
}
func TestVerifyRejectsTamperingAndMissingArtifacts(t *testing.T) {
	dir, m := fixtureManifest(t)
	if e := verify(dir, m); e != nil {
		t.Fatal(e)
	}
	os.WriteFile(filepath.Join(dir, "package.apk"), []byte("changed"), 0600)
	if verify(dir, m) == nil {
		t.Fatal("tamper accepted")
	}
	os.Remove(filepath.Join(dir, "package.apk"))
	if verify(dir, m) == nil {
		t.Fatal("missing file accepted")
	}
}
func TestVerifyRejectsTraversalSymlinkDuplicateAndMixedBuilds(t *testing.T) {
	for _, scenario := range []string{"traversal", "symlink", "duplicate", "build", "commit"} {
		t.Run(scenario, func(t *testing.T) {
			dir, m := fixtureManifest(t)
			switch scenario {
			case "traversal":
				m.Artifacts[0].File = "../package.apk"
			case "symlink":
				os.Remove(filepath.Join(dir, "package.apk"))
				if e := os.Symlink(filepath.Join(t.TempDir(), "other"), filepath.Join(dir, "package.apk")); e != nil {
					t.Skip(e)
				}
			case "duplicate":
				m.Artifacts = append(m.Artifacts, m.Artifacts[0])
			case "build":
				m.Artifacts[0].BuildID = "another"
			case "commit":
				m.Commit = strings.Repeat("z", 40)
			}
			if verify(dir, m) == nil {
				t.Fatal("unsafe manifest accepted")
			}
		})
	}
}
func TestFormalManifestNeedsCompleteBuildReceipts(t *testing.T) {
	dir, m := fixtureManifest(t)
	m.Profile = "formal"
	if formalRecords(dir, m) == nil {
		t.Fatal("unattested formal delivery accepted")
	}
	writeJSON(filepath.Join(dir, "build-records.json"), []Receipt{{Identity: m.Identity, Profile: "development", Artifacts: m.Artifacts}})
	if formalRecords(dir, m) == nil {
		t.Fatal("development receipt accepted")
	}
}
func TestIPCBoundaryRejectsUncontractedCommands(t *testing.T) {
	root := t.TempDir()
	files := map[string]string{"src-tauri/ipc/commands.json": "[\"get_snapshot\"]", "src-tauri/src/lib.rs": "#[tauri::command]\nfn get_snapshot() {}", "src-tauri/permissions/application.toml": "commands.allow = [\"get_snapshot\"]", "src-tauri/capabilities/default.json": "{\"windows\":[\"main\"]}"}
	for p, s := range files {
		os.MkdirAll(filepath.Dir(filepath.Join(root, p)), 0700)
		os.WriteFile(filepath.Join(root, p), []byte(s), 0600)
	}
	if e := checkIPC(root); e != nil {
		t.Fatal(e)
	}
	os.WriteFile(filepath.Join(root, "src-tauri/src/extra.rs"), []byte("#[tauri::command]\nfn run_shell() {}"), 0600)
	if checkIPC(root) == nil {
		t.Fatal("uncontracted command accepted")
	}
}
func TestDistributionAndPercentiles(t *testing.T) {
	d := distribution([]float64{5, 1, 3, 2, 4})
	if d.Median != 3 || d.P95 != 5 || d.Min != 1 {
		t.Fatal(d)
	}
}

func TestBenchmarkComparisonRejectsRegressionsAndDifferentHosts(t *testing.T) {
	makeReport := func(value float64) map[string]any {
		r := map[string]any{"host": map[string]any{"os": "test", "arch": "test", "logicalCpus": float64(8)}}
		for _, key := range []string{"coreStartupMs", "loopbackSocksHandshakeMs", "coreRssMiB", "coreCpuSecondsPerSample"} {
			r[key] = map[string]any{"median": value}
		}
		return r
	}
	before := makeReport(10)
	after := makeReport(11)
	if e := compareBenchmark(before, after, 25); e != nil {
		t.Fatal(e)
	}
	if compareBenchmark(before, makeReport(20), 25) == nil {
		t.Fatal("regression accepted")
	}
	after["host"].(map[string]any)["arch"] = "other"
	if compareBenchmark(before, after, 25) == nil {
		t.Fatal("cross-host comparison accepted")
	}
}

func TestReleaseAllowlistRejectsSecrets(t *testing.T) {
	for _, name := range []string{"key.p12", "debug.keystore", "profiles.json", ".env", "node-token.txt", "android-lineage.bin"} {
		if allowedReleaseFile(name, "0.1.15") {
			t.Fatalf("secret-like payload accepted: %s", name)
		}
	}
	if !allowedReleaseFile("OpenGodAI-FreeVPN-Android-arm64.apk", "0.1.15") {
		t.Fatal("installer rejected")
	}
}

func TestReleaseMarkdownUsesImmutableSourceLinks(t *testing.T) {
	root := t.TempDir()
	os.MkdirAll(filepath.Join(root, "docs"), 0700)
	os.MkdirAll(filepath.Join(root, "src-tauri"), 0700)
	os.WriteFile(filepath.Join(root, "Cargo.toml"), []byte("version = \"0.1.15\"\n"), 0600)
	os.WriteFile(filepath.Join(root, "src-tauri/tauri.conf.json"), []byte(`{"version":"0.1.15"}`), 0600)
	os.WriteFile(filepath.Join(root, "docs/product.json"), []byte(`{"repository":"owner/repo"}`), 0600)
	os.WriteFile(filepath.Join(root, "README.md"), []byte("[Terms](TERMS.md) [Site](https://example.invalid)"), 0600)
	b, e := releaseMarkdown(root, "README.md", strings.Repeat("a", 40))
	if e != nil {
		t.Fatal(e)
	}
	if !strings.Contains(string(b), "/blob/"+strings.Repeat("a", 40)+"/TERMS.md") || !strings.Contains(string(b), "](https://example.invalid)") {
		t.Fatal(string(b))
	}
}

func fixtureRepository(t *testing.T) (string, Identity) {
	t.Helper()
	root := t.TempDir()
	runGit := func(args ...string) {
		t.Helper()
		if b, e := output(root, "git", args...); e != nil {
			t.Fatalf("git: %s: %v", b, e)
		}
	}
	runGit("init", "-q")
	runGit("config", "user.name", "Fixture")
	runGit("config", "user.email", "fixture@example.invalid")
	runGit("config", "core.hooksPath", filepath.Join(root, "empty-hooks"))
	os.MkdirAll(filepath.Join(root, "docs"), 0700)
	os.MkdirAll(filepath.Join(root, "src-tauri"), 0700)
	os.WriteFile(filepath.Join(root, "Cargo.toml"), []byte("version = \"0.1.15\"\n"), 0600)
	os.WriteFile(filepath.Join(root, "src-tauri/tauri.conf.json"), []byte(`{"version":"0.1.15"}`), 0600)
	os.WriteFile(filepath.Join(root, "docs/product.json"), []byte(`{"version":"0.1.15","repository":"opengodai/OpenGodAI-FreeVPN"}`), 0600)
	os.WriteFile(filepath.Join(root, ".gitignore"), []byte("/audit/\n/artifacts/\n/deliverables/\n"), 0600)
	for _, n := range []string{"LICENSE", "NOTICE", "COPYRIGHT", "AUTHORS.md", "TERMS.md", "PRIVACY.md", "SECURITY.md", "README.md", "CHANGELOG.md"} {
		os.WriteFile(filepath.Join(root, n), []byte("Fixture [terms](TERMS.md)"), 0600)
	}
	os.MkdirAll(filepath.Join(root, "legal/signing"), 0700)
	for _, n := range verificationFiles {
		os.WriteFile(filepath.Join(root, "legal/signing", n), []byte("public fixture"), 0600)
	}
	runGit("add", ".")
	runGit("commit", "-qm", "fixture")
	id, e := identity(root)
	if e != nil {
		t.Fatal(e)
	}
	return root, id
}

func TestPortableReceiptCollectionAndDevelopmentStaging(t *testing.T) {
	root, id := fixtureRepository(t)
	os.MkdirAll(filepath.Join(root, "artifacts"), 0700)
	name := "OpenGodAI-FreeVPN-Android-arm64.apk"
	path := filepath.Join(root, "artifacts", name)
	os.WriteFile(path, []byte("fixture installer"), 0600)
	hash, size, _ := digest(path)
	receipt := Receipt{Identity: id, Profile: "development", Platform: "android", Arch: "arm64", Paths: map[string]string{name: path}, Artifacts: []Artifact{{File: name, Size: size, SHA256: hash, BuildID: id.BuildID, Platform: "android", Arch: "arm64"}}}
	if e := writeJSON(filepath.Join(root, "audit/engineering/builds", id.BuildID, "android-arm64.json"), receipt); e != nil {
		t.Fatal(e)
	}
	exported := filepath.Join(root, "artifacts/exported")
	if e := exchangeBuilds(root, "export", []string{"-dir", exported, "-platform", "android", "-arch", "arm64"}); e != nil {
		t.Fatal(e)
	}
	data, _ := read(filepath.Join(exported, "android-arm64.json"))
	if bytes.Contains(data, []byte(root)) {
		t.Fatal("export leaks builder absolute paths")
	}
	if e := exchangeBuilds(root, "collect", []string{"-dir", exported}); e != nil {
		t.Fatal(e)
	}
	staged := filepath.Join(root, "deliverables/staged")
	if e := stage(context.Background(), root, []string{"-dir", staged, "-profile", "development", "-platform", "android"}); e != nil {
		t.Fatal(e)
	}
	if e := delivery(context.Background(), root, "verify", []string{"-dir", staged}); e != nil {
		t.Fatal(e)
	}
	os.WriteFile(filepath.Join(exported, name), []byte("tampered"), 0600)
	if exchangeBuilds(root, "collect", []string{"-dir", exported}) == nil {
		t.Fatal("tampered downloaded package accepted")
	}
}
