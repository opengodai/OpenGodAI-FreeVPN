package engineering

import (
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func syntheticReview(t *testing.T, root, dir string, m Manifest, now time.Time) releaseReview {
	t.Helper()
	r, err := reviewTemplate(dir, m)
	if err != nil {
		t.Fatal(err)
	}
	r.Approved = true
	r.Reviewer = "synthetic fixture"
	r.ApprovedAt = now
	for name, v := range r.Installers {
		v.OSVersion = "test OS"
		v.DeviceType = "physical"
		v.TestedAt = now
		for k := range v.Checks {
			v.Checks[k] = true
		}
		path := filepath.Join(reviewDirectory(root, m), name+".report")
		if err = os.MkdirAll(filepath.Dir(path), 0700); err != nil {
			t.Fatal(err)
		}
		if err = os.WriteFile(path, []byte("synthetic test only "+name), 0600); err != nil {
			t.Fatal(err)
		}
		v.ReportSHA256, _, err = digest(path)
		if err != nil {
			t.Fatal(err)
		}
		r.Installers[name] = v
	}
	return r
}

func TestReviewedDeviceEvidence(t *testing.T) {
	dir, m, _ := stagedFixture(t)
	now := time.Unix(1800000000, 0).UTC()
	for _, mode := range []string{"complete", "development", "dirty", "missing", "emulator", "unapproved", "missing-reviewer", "stale", "future", "wrong-commit", "wrong-tag", "wrong-repository", "wrong-package", "wrong-arch", "wrong-provenance", "missing-device", "missing-check", "failed-check", "missing-report", "changed-report", "empty-report", "link-report", "extra-report"} {
		t.Run(mode, func(t *testing.T) {
			candidate := m
			root := t.TempDir()
			review := syntheticReview(t, root, dir, m, now)
			private := reviewDirectory(root, m)
			const name = "OpenGodAI-FreeVPN-Android-arm64.apk"
			report := filepath.Join(private, name+".report")
			d := review.Installers[name]
			switch mode {
			case "development":
				candidate.Profile = "development"
			case "dirty":
				candidate.Dirty = true
			case "emulator":
				d.DeviceType = "emulator"
			case "unapproved":
				review.Approved = false
			case "missing-reviewer":
				review.Reviewer = " "
			case "stale":
				d.TestedAt = time.Unix(1700000000, 0)
			case "future":
				review.ApprovedAt = now.Add(time.Minute)
			case "wrong-commit":
				review.Commit = strings.Repeat("b", 40)
			case "wrong-tag":
				review.Tag = "v0.1.1"
			case "wrong-repository":
				review.Repository = "other/repo"
			case "wrong-package":
				d.SHA256 = strings.Repeat("b", 64)
			case "wrong-arch":
				d.Architecture = "amd64"
			case "wrong-provenance":
				review.ProvenanceSHA256 = strings.Repeat("b", 64)
			case "missing-device":
				delete(review.Installers, "OpenGodAI-FreeVPN-Linux-x64.rpm")
			case "missing-check":
				delete(d.Checks, "dns")
			case "failed-check":
				d.Checks["vpnConsent"] = false
			case "missing-report":
				if err := os.Remove(report); err != nil {
					t.Fatal(err)
				}
			case "changed-report":
				if err := os.WriteFile(report, []byte("changed"), 0600); err != nil {
					t.Fatal(err)
				}
			case "empty-report":
				if err := os.Truncate(report, 0); err != nil {
					t.Fatal(err)
				}
				d.ReportSHA256, _, _ = digest(report)
			case "link-report":
				if err := os.Rename(report, report+".bak"); err != nil {
					t.Fatal(err)
				}
				if err := os.Symlink(report+".bak", report); err != nil {
					t.Skip(err)
				}
			case "extra-report":
				review.Installers["alternate"] = d
			}
			review.Installers[name] = d
			if mode != "missing" {
				if err := writeJSON(filepath.Join(private, "review.json"), review); err != nil {
					t.Fatal(err)
				}
			}
			_, err := validateReview(root, dir, candidate, now)
			if (err == nil) != (mode == "complete") {
				t.Fatalf("unexpected evidence verdict: %v", err)
			}
		})
	}
}

func TestReviewWorkflow(t *testing.T) {
	root, id := fixtureRepository(t)
	dir := filepath.Join(root, "deliverables", "fixture")
	for target, names := range targets {
		r := Receipt{Identity: id, Profile: "formal", Platform: target.platform, Arch: target.arch, Paths: map[string]string{}}
		for _, name := range names {
			path := filepath.Join(root, "artifacts", name)
			if err := os.MkdirAll(filepath.Dir(path), 0700); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(path, []byte("synthetic "+name), 0600); err != nil {
				t.Fatal(err)
			}
			hash, n, err := digest(path)
			if err != nil {
				t.Fatal(err)
			}
			r.Artifacts = append(r.Artifacts, Artifact{File: name, Platform: r.Platform, Arch: r.Arch, BuildID: id.BuildID, Size: n, SHA256: hash})
			r.Paths[name] = path
		}
		if err := writeJSON(filepath.Join(root, "audit/engineering/builds", id.BuildID, r.filename()), r); err != nil {
			t.Fatal(err)
		}
	}
	run := func(action string) error { return Run(root, []string{action, "-dir", dir}) }
	for _, cmd := range []string{"stage", "verify", "review-template"} {
		if err := run(cmd); err != nil {
			t.Fatalf("%s: %v", cmd, err)
		}
	}
	m, err := readDelivery(dir)
	if err != nil {
		t.Fatal(err)
	}
	if err = compareSourcePayload(context.Background(), root, dir, m); err != nil {
		t.Fatal(err)
	}
	private := reviewDirectory(root, m)
	var template releaseReview
	b, err := os.ReadFile(filepath.Join(private, "review.json"))
	if err != nil {
		t.Fatal(err)
	}
	if err = json.Unmarshal(b, &template); err != nil {
		t.Fatal(err)
	}
	if template.Approved || len(template.Installers) != 9 {
		t.Fatal("invalid pending review")
	}
	for _, d := range template.Installers {
		for _, pass := range d.Checks {
			if pass {
				t.Fatal("pre-filled passing result")
			}
		}
	}
	if run("review") == nil || run("review-template") == nil {
		t.Fatal("accepted or replaced incomplete evidence")
	}
	review := syntheticReview(t, root, dir, m, time.Now().UTC())
	if err = writeJSON(filepath.Join(private, "review.json"), review); err != nil {
		t.Fatal(err)
	}
	if err = run("review"); err != nil {
		t.Fatal(err)
	}
	if err = run("publish"); err == nil || !strings.Contains(err.Error(), "signed release file") {
		t.Fatalf("unsigned candidate advanced: %v", err)
	}
	for _, name := range []string{"release-key.asc", "RELEASE-NOTES.md", "OpenGodAI-FreeVPN-Source-" + m.Version + ".tar.gz"} {
		path := filepath.Join(dir, name)
		data, err := read(path)
		if err != nil {
			t.Fatal(err)
		}
		if err = os.WriteFile(path, []byte("different"), 0600); err != nil {
			t.Fatal(err)
		}
		if compareSourcePayload(context.Background(), root, dir, m) == nil {
			t.Fatalf("unrelated %s accepted", name)
		}
		if err = os.WriteFile(path, data, 0600); err != nil {
			t.Fatal(err)
		}
	}
}
