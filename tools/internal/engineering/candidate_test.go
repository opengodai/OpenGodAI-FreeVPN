package engineering

import (
	"context"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// A complete synthetic matrix is useful even on hosts without platform signers.
func stagedFixture(t *testing.T) (string, Manifest, []Receipt) {
	t.Helper()
	dir := t.TempDir()
	id := Identity{Version: "0.1.18", BuildID: "0.1.18+aaaaaaaaaaaa", Commit: strings.Repeat("a", 40), SourceEpoch: "1740000000"}
	m := Manifest{SchemaVersion: 1, Identity: id, Profile: "formal"}
	var receipts []Receipt
	for _, row := range []struct {
		os, arch string
		names    []string
	}{
		{"darwin", "arm64", []string{"macOS-arm64.zip", "macOS-arm64.dmg"}},
		{"windows", "amd64", []string{"Windows-x64-setup.exe"}},
		{"windows", "arm64", []string{"Windows-arm64-setup.exe"}},
		{"android", "arm64", []string{"Android-arm64.apk"}},
		{"linux", "amd64", []string{"Linux-x64.deb", "Linux-x64.rpm"}},
		{"linux", "arm64", []string{"Linux-arm64.deb", "Linux-arm64.rpm"}},
	} {
		r := Receipt{Identity: id, Profile: m.Profile, Platform: row.os, Arch: row.arch}
		for _, suffix := range row.names {
			name := "OpenGodAI-FreeVPN-" + suffix
			r.Artifacts = append(r.Artifacts, Artifact{File: name, Platform: row.os, Arch: row.arch, BuildID: id.BuildID})
		}
		receipts = append(receipts, r)
	}
	add := func(name string) Artifact {
		p := filepath.Join(dir, name)
		if err := os.WriteFile(p, []byte("synthetic "+name), 0600); err != nil {
			t.Fatal(err)
		}
		hash, n, err := digest(p)
		if err != nil {
			t.Fatal(err)
		}
		a := Artifact{File: name, BuildID: id.BuildID, SHA256: hash, Size: n}
		m.Artifacts = append(m.Artifacts, a)
		return a
	}
	for _, r := range receipts {
		for j, a := range r.Artifacts {
			entry := add(a.File)
			r.Artifacts[j].Size = entry.Size
			r.Artifacts[j].SHA256 = entry.SHA256
		}
	}
	for _, name := range []string{"LICENSE", "NOTICE", "COPYRIGHT", "AUTHORS.md", "PRIVACY.md", "TERMS.md", "README.md", "SECURITY.md", "CHANGELOG.md", "RELEASE-NOTES.md", "android-certificates.json", "android-release.pem", "windows-certificate.pem", "release-key.asc", "OpenGodAI-FreeVPN-Source-0.1.18.tar.gz"} {
		add(name)
	}
	storeRecords(t, dir, &m, receipts)
	return dir, m, receipts
}

func storeRecords(t *testing.T, dir string, m *Manifest, records []Receipt) {
	t.Helper()
	p := filepath.Join(dir, "build-records.json")
	if err := writeJSON(p, records); err != nil {
		t.Fatal(err)
	}
	hash, n, err := digest(p)
	if err != nil {
		t.Fatal(err)
	}
	a := Artifact{File: "build-records.json", SHA256: hash, Size: n, BuildID: m.BuildID}
	if i := len(m.Artifacts) - 1; i >= 0 && m.Artifacts[i].File == a.File {
		m.Artifacts[i] = a
	} else {
		m.Artifacts = append(m.Artifacts, a)
	}
	if err := writeJSON(filepath.Join(dir, "provenance.json"), m); err != nil {
		t.Fatal(err)
	}
}

func TestFormalCandidateMatrix(t *testing.T) {
	for _, mode := range []string{"complete", "single-builder", "unknown-builder", "wrong-platform", "wrong-arch", "wrong-version", "epoch", "extra-path", "dirty", "missing-source", "missing-notes", "extra-file", "missing-record-hash", "mixed-profile", "missing-key", "empty-builder"} {
		t.Run(mode, func(t *testing.T) {
			dir, m, r := stagedFixture(t)
			switch mode {
			case "single-builder":
				for _, other := range r[1:] {
					r[0].Artifacts = append(r[0].Artifacts, other.Artifacts...)
				}
				r = r[:1]
			case "unknown-builder":
				r[0].Platform = "other"
			case "wrong-platform":
				r[0].Artifacts[0].Platform = "linux"
			case "wrong-arch":
				r[4].Arch = "arm64"
			case "wrong-version":
				r[1].Version = "0.1.15"
			case "epoch":
				r[3].SourceEpoch = "1640000000"
			case "extra-path":
				r[1].Paths = map[string]string{"path": "private"}
			case "dirty":
				m.Dirty = true
			case "empty-builder":
				other := r[0]
				other.Artifacts = nil
				r = append(r, other)
			case "mixed-profile":
				r[2].Profile = "development"
			case "extra-file":
				if err := os.WriteFile(filepath.Join(dir, "extra.asc"), []byte("unexpected"), 0600); err != nil {
					t.Fatal(err)
				}
			}
			storeRecords(t, dir, &m, r)
			drop := map[string]string{"missing-source": "OpenGodAI-FreeVPN-Source-0.1.18.tar.gz", "missing-notes": "RELEASE-NOTES.md", "missing-key": "release-key.asc", "missing-record-hash": "build-records.json"}[mode]
			if drop != "" {
				for i, a := range m.Artifacts {
					if a.File == drop {
						m.Artifacts = append(m.Artifacts[:i], m.Artifacts[i+1:]...)
						break
					}
				}
				if drop != "build-records.json" {
					if err := os.Remove(filepath.Join(dir, drop)); err != nil {
						t.Fatal(err)
					}
				}
				if err := writeJSON(filepath.Join(dir, "provenance.json"), m); err != nil {
					t.Fatal(err)
				}
			}
			err := delivery(context.Background(), t.TempDir(), "verify", []string{"-dir", dir})
			if (mode == "complete") != (err == nil) {
				t.Fatalf("unexpected release validation result: %v", err)
			}
		})
	}
}

func TestCollectionDoesNotPartiallyImportInvalidBatch(t *testing.T) {
	root, id := fixtureRepository(t)
	dir := filepath.Join(root, "artifacts", "inbox")
	if err := os.MkdirAll(dir, 0700); err != nil {
		t.Fatal(err)
	}
	name := "OpenGodAI-FreeVPN-Android-arm64.apk"
	p := filepath.Join(dir, name)
	if err := os.WriteFile(p, []byte("synthetic apk"), 0600); err != nil {
		t.Fatal(err)
	}
	h, n, err := digest(p)
	if err != nil {
		t.Fatal(err)
	}
	receipt := Receipt{Identity: id, Profile: "development", Platform: "android", Arch: "arm64", Artifacts: []Artifact{{File: name, Platform: "android", Arch: "arm64", SHA256: h, Size: n, BuildID: id.BuildID}}}
	if err = writeJSON(filepath.Join(dir, receipt.filename()), receipt); err != nil {
		t.Fatal(err)
	}
	for _, mode := range []string{"mislabelled", "corrupt", "duplicate"} {
		other := filepath.Join(dir, "z")
		if err = os.MkdirAll(other, 0700); err != nil {
			t.Fatal(err)
		}
		path := filepath.Join(other, "windows-arm64.json")
		switch mode {
		case "corrupt":
			err = os.WriteFile(path, []byte("{"), 0600)
		case "duplicate":
			path = filepath.Join(other, receipt.filename())
			err = writeJSON(path, receipt)
		default:
			err = writeJSON(path, receipt)
		}
		if err != nil {
			t.Fatal(err)
		}
		if err = exchangeBuilds(root, "collect", []string{"-dir", dir}); err == nil {
			t.Fatalf("accepted %s receipt", mode)
		}
		if _, err = os.Lstat(filepath.Join(root, "audit/engineering/builds", id.BuildID, receipt.filename())); !os.IsNotExist(err) {
			t.Fatalf("partial receipt written for %s", mode)
		}
		if err = os.Remove(path); err != nil {
			t.Fatal(err)
		}
	}
}
