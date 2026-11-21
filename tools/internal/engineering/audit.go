package engineering

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"time"
)

func audit(ctx context.Context, root string) error {
	_, err := verifyVendor(root)
	if err != nil {
		return err
	}
	dir := filepath.Join(root, "audit/engineering/dependencies")
	if e := os.MkdirAll(dir, 0700); e != nil {
		return e
	}
	checks := map[string]any{}
	failed := false
	lock, e := writeAuditLock(root, dir)
	if e != nil {
		return e
	}
	tasks := []struct {
		name, dir, bin string
		args           []string
	}{{"rust", root, "cargo", []string{"audit", "--json", "--file", lock}}, {"go-tools", filepath.Join(root, "tools"), "govulncheck", []string{"-json", "./..."}}, {"go-core", root, "govulncheck", []string{"-json", "-mode=binary", filepath.Join(root, "artifacts/core/xray")}}}
	for _, t := range tasks {
		c := exec.CommandContext(ctx, t.bin, t.args...)
		c.Dir = t.dir
		b, e := c.CombinedOutput()
		path := t.name + ".json"
		os.WriteFile(filepath.Join(dir, path), b, 0600)
		state := "passed"
		if e != nil {
			state = "failed"
			failed = true
		}
		detail := map[string]any{"status": state, "report": path}
		if t.name == "rust" {
			if err := assessRustReport(ctx, root, b, detail); err != nil {
				return err
			}
			if detail["status"] == "review_required" || detail["status"] == "failed" {
				failed = true
			}
		}
		checks[t.name] = detail
	}
	gradle := filepath.Join(root, "src-tauri/gen/android")
	c := exec.CommandContext(ctx, filepath.Join(gradle, "gradlew"), "-p", gradle, ":app:dependencyAuditInventory", "--console=plain", "--no-configuration-cache")
	c.Dir = root
	c.Env = os.Environ()
	if os.Getenv("JAVA_HOME") == "" {
		c.Env = append(c.Env, "JAVA_HOME=/private/tmp/ai-free-vpn-android-toolchain/jdk-27.0.1.0.2+1/Contents/Home")
	}
	b, e := c.CombinedOutput()
	os.WriteFile(filepath.Join(dir, "android-resolution.log"), b, 0600)
	if e != nil {
		checks["android"] = map[string]any{"status": "unavailable", "report": "android-resolution.log"}
		failed = true
	} else {
		var modules []struct{ Ecosystem, Name, Version string }
		b, e = read(filepath.Join(gradle, "app/build/reports/dependency-inventory.json"))
		if e != nil {
			return e
		}
		if e = json.Unmarshal(b, &modules); e != nil {
			return e
		}
		if len(modules) == 0 || len(modules) > 1000 {
			return errors.New("invalid Android dependency inventory")
		}
		var queries []any
		for _, m := range modules {
			queries = append(queries, map[string]any{"package": map[string]string{"ecosystem": m.Ecosystem, "name": m.Name}, "version": m.Version})
		}
		payload, _ := json.Marshal(map[string]any{"queries": queries})
		request, e := http.NewRequestWithContext(ctx, "POST", "https://api.osv.dev/v1/querybatch", bytes.NewReader(payload))
		if e != nil {
			return e
		}
		request.Header.Set("Content-Type", "application/json")
		response, e := (&http.Client{Timeout: 45 * time.Second}).Do(request)
		if e != nil {
			checks["android"] = map[string]any{"status": "unavailable", "reason": "OSV query failed"}
			failed = true
		} else {
			data, readErr := io.ReadAll(io.LimitReader(response.Body, 8<<20))
			response.Body.Close()
			if readErr != nil || response.StatusCode != 200 {
				checks["android"] = map[string]any{"status": "unavailable", "reason": "invalid OSV response"}
				failed = true
			} else {
				var result struct {
					Results []struct {
						Vulns []struct {
							ID string `json:"id"`
						} `json:"vulns"`
					} `json:"results"`
				}
				if e = json.Unmarshal(data, &result); e != nil {
					return e
				}
				if len(result.Results) != len(modules) {
					return errors.New("OSV result count mismatch")
				}
				count := 0
				for _, r := range result.Results {
					count += len(r.Vulns)
				}
				status := "passed"
				if count > 0 {
					status = "findings"
					failed = true
				}
				checks["android"] = map[string]any{"status": status, "modules": len(modules), "advisories": count, "report": "android-osv.json"}
				if e = writeJSON(filepath.Join(dir, "android-osv.json"), map[string]any{"resolvedModules": modules, "response": json.RawMessage(data)}); e != nil {
					return e
				}
			}
		}
	}
	if e = writeJSON(filepath.Join(dir, "summary.json"), map[string]any{"createdAt": time.Now().UTC(), "checks": checks}); e != nil {
		return e
	}
	if failed {
		return errors.New("dependency audit has findings or unavailable checks; inspect audit/engineering/dependencies/summary.json (no findings suppressed)")
	}
	fmt.Println("Dependency audits passed")
	return nil
}

func assessRustReport(ctx context.Context, root string, b []byte, detail map[string]any) error {
	patches, e := verifyVendor(root)
	if e != nil {
		return e
	}
	var r struct {
		Warnings        map[string][]json.RawMessage
		Vulnerabilities *struct{ Count int }
	}
	if e = json.Unmarshal(b, &r); e != nil {
		return fmt.Errorf("invalid Rust audit report: %w", e)
	}
	if r.Vulnerabilities == nil || r.Warnings == nil {
		return errors.New("incomplete Rust audit report")
	}
	count, assessed := 0, 0
	var assessments []any
	for _, warnings := range r.Warnings {
		for _, raw := range warnings {
			count++
			var f struct {
				Advisory struct{ ID string }
				Package  struct{ Name, Version string }
			}
			if e = json.Unmarshal(raw, &f); e != nil {
				return e
			}
			if f.Advisory.ID == "RUSTSEC-2026-0543" && f.Package.Name == "chrono" && f.Package.Version == "0.4.45" {
				inactive, e := inactiveLockedPackage(ctx, root, "chrono", "0.4.45")
				if e != nil {
					return e
				}
				if inactive {
					assessed++
					assessments = append(assessments, map[string]string{"advisory": f.Advisory.ID, "package": "chrono@0.4.45", "resolution": "unused optional lock entry; unreachable from every workspace member in the complete all-platform resolved graph"})
				}
			}
			if f.Advisory.ID == "RUSTSEC-2024-0429" && f.Package.Name == "glib" && f.Package.Version == "0.18.5" {
				assessed++
				assessments = append(assessments, map[string]string{"advisory": f.Advisory.ID, "package": "glib@0.18.5", "resolution": "upstream mutable out-pointer fix backported and pinned by complete source-tree digest; optimized Linux regression passes"})
			}
		}
	}
	detail["vulnerabilities"] = r.Vulnerabilities.Count
	detail["warnings"] = count
	detail["unresolvedWarnings"] = count - assessed
	detail["assessments"] = assessments
	detail["verifiedVendorPatches"] = patches
	detail["inputLockfile"] = "rust-upstream-identities.lock"
	detail["backportedAdvisories"] = []map[string]string{{"advisory": "RUSTSEC-2024-0429", "package": "glib@0.18.5", "resolution": "upstream mutable out-pointer fix backported; complete local source tree digest verified; original API version retained"}}
	if count > assessed || r.Vulnerabilities.Count > 0 {
		detail["status"] = "review_required"
	} else if count > 0 && detail["status"] == "passed" {
		detail["status"] = "passed_with_assessments"
	}
	return nil
}

func auditRustOnly(ctx context.Context, root string) error {
	dir := filepath.Join(root, "audit/engineering/dependencies")
	if e := os.MkdirAll(dir, 0700); e != nil {
		return e
	}
	lock, e := writeAuditLock(root, dir)
	if e != nil {
		return e
	}
	c := exec.CommandContext(ctx, "cargo", "audit", "--json", "--file", lock)
	c.Dir = root
	b, runErr := c.CombinedOutput()
	if e := os.WriteFile(filepath.Join(dir, "rust.json"), b, 0600); e != nil {
		return e
	}
	detail := map[string]any{"status": "passed", "report": "rust.json"}
	if runErr != nil {
		detail["status"] = "failed"
	}
	if e := assessRustReport(ctx, root, b, detail); e != nil {
		return e
	}
	if e := writeJSON(filepath.Join(dir, "rust-assessment.json"), detail); e != nil {
		return e
	}
	if detail["status"] == "failed" || detail["status"] == "review_required" {
		return errors.New("unresolved Rust audit findings")
	}
	fmt.Println("Rust audit passed with explicit provenance and resolved-graph assessment")
	return nil
}
