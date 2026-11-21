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
	dir := filepath.Join(root, "audit/engineering/dependencies")
	if e := os.MkdirAll(dir, 0700); e != nil {
		return e
	}
	checks := map[string]any{}
	failed := false
	tasks := []struct {
		name, dir, bin string
		args           []string
	}{{"rust", root, "cargo", []string{"audit", "--json"}}, {"go-tools", filepath.Join(root, "tools"), "govulncheck", []string{"-json", "./..."}}, {"go-core", root, "govulncheck", []string{"-json", "-mode=binary", filepath.Join(root, "artifacts/core/xray")}}}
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
			var r struct {
				Warnings        map[string][]json.RawMessage `json:"warnings"`
				Vulnerabilities struct {
					Count int `json:"count"`
				} `json:"vulnerabilities"`
			}
			if json.Unmarshal(b, &r) == nil {
				count := 0
				for _, w := range r.Warnings {
					count += len(w)
				}
				detail["vulnerabilities"] = r.Vulnerabilities.Count
				detail["warnings"] = count
				if count > 0 {
					detail["status"] = "review_required"
					failed = true
				}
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
