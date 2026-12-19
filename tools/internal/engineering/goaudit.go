package engineering

import (
	"archive/zip"
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"time"
)

const govulncheckVersion = "v1.9.0"

// govulncheck -json returns exit status zero even with findings. Consume the
// stream through EOF and retain lower-confidence matches separately.
type goAssessment struct {
	Status    string    `json:"status"`
	Report    string    `json:"report"`
	SHA256    string    `json:"inputSHA256,omitempty"`
	Database  time.Time `json:"databaseUpdated"`
	Scanner   string    `json:"scannerVersion"`
	GoVersion string    `json:"goVersion"`
	Matches   []string  `json:"advisories"`
	Symbols   []string  `json:"symbolMatches"`
	Error     string    `json:"error,omitempty"`
}

func assessGo(r io.Reader, mode string, result *goAssessment) error {
	dec := json.NewDecoder(r)
	seen := make(map[string]bool)
	var configured, inventory bool
	for {
		var event map[string]json.RawMessage
		err := dec.Decode(&event)
		if err == io.EOF {
			break
		}
		if err != nil || len(event) != 1 {
			return errors.New("malformed govulncheck event")
		}
		for name, raw := range event {
			if bytes.Equal(raw, []byte("null")) {
				return fmt.Errorf("empty %s event", name)
			}
			switch name {
			case "config":
				var cfg struct {
					Protocol string    `json:"protocol_version"`
					Name     string    `json:"scanner_name"`
					Version  string    `json:"scanner_version"`
					DB       string    `json:"db"`
					Updated  time.Time `json:"db_last_modified"`
					Level    string    `json:"scan_level"`
					Mode     string    `json:"scan_mode"`
				}
				if configured || json.Unmarshal(raw, &cfg) != nil || cfg.Name != "govulncheck" || cfg.Version != govulncheckVersion || cfg.Protocol != "v1.0.0" || cfg.Level != "symbol" || cfg.Mode != mode || cfg.DB != "https://vuln.go.dev" || cfg.Updated.IsZero() {
					return errors.New("unexpected govulncheck configuration")
				}
				configured = true
				result.Database = cfg.Updated
				result.Scanner = cfg.Version
			case "SBOM":
				var sbom struct {
					Go      string `json:"go_version"`
					Modules []struct{ Path string }
				}
				if !configured || inventory || json.Unmarshal(raw, &sbom) != nil || sbom.Go == "" || len(sbom.Modules) == 0 || sbom.Modules[0].Path == "" {
					return errors.New("invalid Go inventory")
				}
				inventory = true
				result.GoVersion = sbom.Go
			case "finding":
				var f struct {
					OSV   string
					Trace []struct{ Module, Function string }
				}
				if !inventory || json.Unmarshal(raw, &f) != nil || f.OSV == "" || len(f.Trace) == 0 || f.Trace[0].Module == "" {
					return errors.New("invalid Go finding")
				}
				seen[f.OSV] = seen[f.OSV] || f.Trace[0].Function != ""
			case "progress", "osv":
				// Advisory metadata alone does not establish a dependency match.
			default:
				return fmt.Errorf("unrecognized govulncheck event %q", name)
			}
		}
	}
	if !configured || !inventory {
		return errors.New("missing govulncheck inventory")
	}
	for id, symbol := range seen {
		result.Matches = append(result.Matches, id)
		if symbol {
			result.Symbols = append(result.Symbols, id)
		}
	}
	slices.Sort(result.Matches)
	slices.Sort(result.Symbols)
	return nil
}

func scanGo(ctx context.Context, dir, work, name, input, pin string) goAssessment {
	result := goAssessment{Status: "failed", Report: name + ".json"}
	mode := "source"
	args := []string{"-json", "./..."}
	if input != "" {
		mode = "binary"
		sum, _, err := digest(input)
		if err != nil || sum != pin || pin == "" {
			result.Error = "missing or unverified core input"
			result.Report = ""
			return result
		}
		result.SHA256 = sum
		args = []string{"-json", "-mode=binary", input}
	}
	cmd := exec.CommandContext(ctx, "govulncheck", args...)
	cmd.Dir = work
	var stderr bytes.Buffer
	cmd.Stderr = &stderr
	data, runErr := cmd.Output()
	if err := os.WriteFile(filepath.Join(dir, result.Report), data, 0600); err != nil {
		result.Error = err.Error()
		return result
	}
	if runErr != nil {
		result.Error = "govulncheck failed: " + runErr.Error()
		if err := os.WriteFile(filepath.Join(dir, name+".stderr"), stderr.Bytes(), 0600); err != nil {
			result.Error = err.Error()
		}
		return result
	}
	if input != "" {
		if sum, _, err := digest(input); err != nil || sum != pin {
			result.Error = "core changed during scan"
			return result
		}
	}
	if err := assessGo(bytes.NewReader(data), mode, &result); err != nil {
		result.Error = err.Error()
		return result
	}
	if input == "" && result.GoVersion != "go1.27.5" {
		result.Error = "source scan requires Go 1.27.5"
		result.Status = "failed"
		return result
	}
	result.Status = "passed"
	if len(result.Matches) > 0 {
		result.Status = "review_required"
	}
	return result
}

func zipMember(data []byte, name string) ([]byte, error) {
	z, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
	if err != nil {
		return nil, err
	}
	f, err := z.Open(name)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	return io.ReadAll(f)
}

// Extract from the pinned official archive, never from a mutable Gradle cache.
func androidCore(root, dir string) (string, string, error) {
	var lock struct {
		LibXray struct{ AndroidSHA256 string }
	}
	data, err := read(filepath.Join(root, "native/toolchain-lock.json"))
	if err != nil {
		return "", "", err
	}
	if err = json.Unmarshal(data, &lock); err != nil {
		return "", "", err
	}
	archive, err := read(filepath.Join(root, "native/vendor/libxray-android.zip"))
	if err != nil {
		return "", "", err
	}
	if fmt.Sprintf("%x", sha256.Sum256(archive)) != lock.LibXray.AndroidSHA256 {
		return "", "", errors.New("unverified Android core archive")
	}
	aar, err := zipMember(archive, "libxray-android/libXray.aar")
	if err != nil {
		return "", "", err
	}
	lib, err := zipMember(aar, "jni/arm64-v8a/libgojni.so")
	if err != nil {
		return "", "", err
	}
	path := filepath.Join(dir, "libgojni.so")
	return path, fmt.Sprintf("%x", sha256.Sum256(lib)), os.WriteFile(path, lib, 0600)
}

func auditGo(ctx context.Context, root, dir string, cores bool) (map[string]goAssessment, error) {
	checks := map[string]goAssessment{}
	checks["go-tools"] = scanGo(ctx, dir, filepath.Join(root, "tools"), "go-tools", "", "")
	checks["go-torbundle"] = scanGo(ctx, dir, filepath.Join(root, "tools/torbundle"), "go-torbundle", "", "")
	if cores {
		var pins struct{ Cores map[string]string }
		data, err := read(filepath.Join(root, "upstream/core-pins.json"))
		if err != nil {
			return nil, err
		}
		if err = json.Unmarshal(data, &pins); err != nil {
			return nil, err
		}
		for _, target := range []struct{ name, key, path string }{
			{"macos-arm64", "macos/aarch64", "core/xray"},
			{"windows-x64", "windows/x86_64", "windows-x64/core/xray.exe"},
			{"windows-arm64", "windows/aarch64", "windows-arm64/core/xray.exe"},
			{"linux-x64", "linux/x86_64", "linux-amd64/core/xray"},
			{"linux-arm64", "linux/aarch64", "linux-arm64/core/xray"},
		} {
			name := "go-core-" + target.name
			checks[name] = scanGo(ctx, dir, root, name, filepath.Join(root, "artifacts", target.path), pins.Cores[target.key])
		}
		tmp, err := os.MkdirTemp(dir, "android-core-")
		if err != nil {
			return nil, err
		}
		defer os.RemoveAll(tmp)
		path, pin, err := androidCore(root, tmp)
		const name = "go-core-android-arm64"
		if err != nil {
			checks[name] = goAssessment{Status: "failed", Error: err.Error()}
		} else {
			checks[name] = scanGo(ctx, dir, root, name, path, pin)
		}
	}
	return checks, nil
}

func auditGoOnly(ctx context.Context, root string, cores bool) error {
	dir := filepath.Join(root, "audit/engineering/dependencies")
	if err := os.MkdirAll(dir, 0700); err != nil {
		return err
	}
	checks, err := auditGo(ctx, root, dir, cores)
	if err != nil {
		return err
	}
	report := "go-assessment.json"
	if !cores {
		report = "go-tools-assessment.json"
	}
	if err = writeJSON(filepath.Join(dir, report), checks); err != nil {
		return err
	}
	for _, result := range checks {
		if result.Status != "passed" {
			return fmt.Errorf("Go audit incomplete or findings require review; see %s", report)
		}
	}
	return nil
}
