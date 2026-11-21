package engineering

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
	"time"
)

type Identity struct {
	Version     string `json:"version"`
	BuildID     string `json:"buildId"`
	Commit      string `json:"sourceCommit"`
	SourceEpoch string `json:"sourceEpoch"`
	Dirty       bool   `json:"dirty"`
}
type Artifact struct {
	File     string `json:"file"`
	Platform string `json:"platform"`
	Arch     string `json:"architecture"`
	Size     int64  `json:"size"`
	SHA256   string `json:"sha256"`
	BuildID  string `json:"buildId"`
}
type Manifest struct {
	SchemaVersion int `json:"schemaVersion"`
	Identity
	Profile   string     `json:"profile"`
	Artifacts []Artifact `json:"artifacts"`
}

func read(path string) ([]byte, error) { return os.ReadFile(path) }
func output(dir, name string, args ...string) ([]byte, error) {
	c := exec.Command(name, args...)
	c.Dir = dir
	return c.Output()
}
func command(ctx context.Context, dir string, env []string, name string, args ...string) error {
	c := exec.CommandContext(ctx, name, args...)
	c.Dir = dir
	c.Env = append(os.Environ(), env...)
	c.Stdout = os.Stdout
	c.Stderr = os.Stderr
	return c.Run()
}
func writeJSON(path string, v any) error {
	b, e := json.MarshalIndent(v, "", "  ")
	if e != nil {
		return e
	}
	if e = os.MkdirAll(filepath.Dir(path), 0700); e != nil {
		return e
	}
	tmp := path + ".tmp"
	if e = os.WriteFile(tmp, append(b, '\n'), 0600); e != nil {
		return e
	}
	return os.Rename(tmp, path)
}
func identity(root string) (Identity, error) {
	var p struct{ Version string }
	b, e := read(filepath.Join(root, "docs/product.json"))
	if e != nil {
		return Identity{}, e
	}
	if e = json.Unmarshal(b, &p); e != nil {
		return Identity{}, e
	}
	cargo, e := read(filepath.Join(root, "Cargo.toml"))
	if e != nil {
		return Identity{}, e
	}
	match := regexp.MustCompile(`(?m)^version\s*=\s*"([^"]+)"`).FindSubmatch(cargo)
	var app struct{ Version string }
	config, e := read(filepath.Join(root, "src-tauri/tauri.conf.json"))
	if e != nil {
		return Identity{}, e
	}
	if e = json.Unmarshal(config, &app); e != nil {
		return Identity{}, e
	}
	if len(match) != 2 || string(match[1]) != p.Version || app.Version != p.Version {
		return Identity{}, errors.New("product, Cargo and application versions differ")
	}
	commit, e := output(root, "git", "rev-parse", "HEAD")
	if e != nil {
		return Identity{}, e
	}
	epoch, e := output(root, "git", "show", "-s", "--format=%ct", "HEAD")
	if e != nil {
		return Identity{}, e
	}
	diff, e := output(root, "git", "status", "--porcelain")
	if e != nil {
		return Identity{}, e
	}
	i := Identity{Version: p.Version, Commit: strings.TrimSpace(string(commit)), SourceEpoch: strings.TrimSpace(string(epoch)), Dirty: len(diff) > 0}
	if len(i.Commit) != 40 {
		return i, errors.New("unexpected source commit")
	}
	i.BuildID = i.Version + "+" + i.Commit[:12]
	if i.Dirty {
		changes, e := output(root, "git", "diff", "--binary", "HEAD")
		if e != nil {
			return i, e
		}
		untracked, e := output(root, "git", "ls-files", "--others", "--exclude-standard", "-z")
		if e != nil {
			return i, e
		}
		h := sha256.New()
		h.Write(changes)
		for _, p := range strings.Split(string(untracked), "\x00") {
			if p == "" {
				continue
			}
			h.Write([]byte(p))
			b, e := read(filepath.Join(root, p))
			if e != nil {
				return i, e
			}
			h.Write(b)
		}
		i.BuildID += ".dirty." + hex.EncodeToString(h.Sum(nil))[:12]
	}
	return i, nil
}
func Run(root string, args []string) error {
	absolute, e := filepath.Abs(root)
	if e != nil {
		return e
	}
	root = absolute
	if len(args) == 0 {
		return errors.New("usage: scripts/project provision-signing|sign-android|android-acceptance|identity|doctor|check|build|export|collect|stage|manifest|sign|verify|publish|audit|audit-rust|fuzz|bench|observe|energy")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Minute)
	defer cancel()
	switch args[0] {
	case "android-acceptance":
		if e := loadSigningConfig("android"); e != nil {
			return e
		}
		if e := signingDoctor(root, "android"); e != nil {
			return e
		}
		return command(ctx, root, nil, "sh", append([]string{"scripts/mobile/android_acceptance.sh"}, args[1:]...)...)
	case "audit-rust":
		return auditRustOnly(ctx, root)
	case "provision-signing":
		return command(ctx, root, nil, "swift", "scripts/release/provision.swift")
	case "sign-android":
		return androidSign(ctx, root, args[1:])
	case "identity":
		i, e := identity(root)
		if e != nil {
			return e
		}
		b, _ := json.MarshalIndent(i, "", "  ")
		fmt.Println(string(b))
		return nil
	case "doctor", "build":
		return build(ctx, root, args[0], args[1:])
	case "check":
		return checks(ctx, root)
	case "manifest", "verify", "publish":
		return delivery(ctx, root, args[0], args[1:])
	case "export", "collect":
		return exchangeBuilds(root, args[0], args[1:])
	case "stage":
		return stage(ctx, root, args[1:])
	case "sign":
		return signDelivery(ctx, root, args[1:])
	case "audit":
		return audit(ctx, root)
	case "fuzz":
		f := flag.NewFlagSet("fuzz", flag.ContinueOnError)
		seconds := f.Int("seconds", 30, "time budget per offline target")
		if e = f.Parse(args[1:]); e != nil {
			return e
		}
		if *seconds < 1 || *seconds > 3600 {
			return errors.New("fuzz seconds must be 1..3600")
		}
		if e = checkFuzzLock(ctx, root); e != nil {
			return e
		}
		for _, target := range []string{"import", "share_roundtrip", "routing"} {
			if e = command(ctx, filepath.Join(root, "fuzz"), nil, "cargo", "+nightly-2026-11-21", "fuzz", "run", target, "--", "-max_total_time="+fmt.Sprint(*seconds), "-max_len=65536"); e != nil {
				return e
			}
		}
		return nil
	case "observe":
		return observe(ctx, root, args[1:])
	case "bench":
		return bench(ctx, root, args[1:])
	case "energy":
		return energy(ctx, root, args[1:])
	default:
		return fmt.Errorf("unknown command %q", args[0])
	}
}
func checks(ctx context.Context, root string) error {
	if e := checkFuzzLock(ctx, root); e != nil {
		return e
	}
	if e := checkPrivacy(root); e != nil {
		return e
	}
	if _, e := verifyVendor(root); e != nil {
		return e
	}
	if e := checkIPC(root); e != nil {
		return e
	}
	steps := []struct {
		dir, name string
		args      []string
	}{
		{root, "cargo", []string{"fmt", "--all", "--", "--check"}},
		{root, "cargo", []string{"test", "--locked", "-p", "ai-free-vpn", "-p", "ai-free-vpn-model", "-p", "ai-free-vpn-parser", "-p", "ai-free-vpn-platform-checks", "--lib"}},
		{root, "perl", []string{"scripts/i18n/audit.pl"}},
		{filepath.Join(root, "tools"), "go", []string{"test", "./..."}},
		{filepath.Join(root, "tools"), "go", []string{"run", "./cmd/docs", "-root", root, "-check"}},
		{filepath.Join(root, "tools"), "go", []string{"run", "./cmd/presentation-check", "-root", root}},
	}
	for _, s := range steps {
		if e := command(ctx, s.dir, nil, s.name, s.args...); e != nil {
			return fmt.Errorf("%s check failed: %w", s.name, e)
		}
	}
	return nil
}
func checkFuzzLock(ctx context.Context, root string) error {
	cmd := exec.CommandContext(ctx, "cargo", "metadata", "--manifest-path", filepath.Join(root, "fuzz/Cargo.toml"), "--locked", "--no-deps", "--format-version", "1")
	cmd.Dir = root
	cmd.Stdout = io.Discard
	cmd.Stderr = os.Stderr
	if e := cmd.Run(); e != nil {
		return fmt.Errorf("fuzz lockfile is inconsistent: %w", e)
	}
	return nil
}
func checkIPC(root string) error {
	var contract []string
	b, e := read(filepath.Join(root, "src-tauri/ipc/commands.json"))
	if e != nil {
		return e
	}
	if e = json.Unmarshal(b, &contract); e != nil {
		return e
	}
	allowed := map[string]bool{}
	for _, n := range contract {
		if allowed[n] {
			return fmt.Errorf("duplicate IPC command %s", n)
		}
		allowed[n] = true
	}
	names := map[string]bool{}
	re := regexp.MustCompile(`(?s)#\[tauri::command\]\s*(?:pub(?:\(crate\))?\s+)?(?:async\s+)?fn\s+(\w+)`)
	e = filepath.WalkDir(filepath.Join(root, "src-tauri/src"), func(path string, d os.DirEntry, e error) error {
		if e != nil {
			return e
		}
		if d.IsDir() || !strings.HasSuffix(path, ".rs") {
			return nil
		}
		b, e := read(path)
		if e != nil {
			return e
		}
		for _, m := range re.FindAllSubmatch(b, -1) {
			names[string(m[1])] = true
		}
		return nil
	})
	if e != nil {
		return e
	}
	for n := range names {
		if !allowed[n] {
			return fmt.Errorf("uncontracted application IPC command: %s", n)
		}
	}
	for n := range allowed {
		if !names[n] {
			return fmt.Errorf("stale IPC contract: %s", n)
		}
	}
	permissions, e := read(filepath.Join(root, "src-tauri/permissions/application.toml"))
	if e != nil {
		return e
	}
	for n := range allowed {
		if bytes.Count(permissions, []byte(`"`+n+`"`)) != 1 {
			return fmt.Errorf("IPC permission missing/duplicated: %s", n)
		}
	}
	var caps struct {
		Windows []string
		Remote  any
	}
	b, e = read(filepath.Join(root, "src-tauri/capabilities/default.json"))
	if e != nil {
		return e
	}
	if e = json.Unmarshal(b, &caps); e != nil {
		return e
	}
	if len(caps.Windows) != 1 || caps.Windows[0] != "main" || caps.Remote != nil {
		return errors.New("application IPC must remain local-main-window only")
	}
	return nil
}
func build(ctx context.Context, root, action string, args []string) error {
	f := flag.NewFlagSet(action, flag.ContinueOnError)
	platform := f.String("platform", runtime.GOOS, "darwin/windows/linux/android")
	arch := f.String("arch", runtime.GOARCH, "arm64/amd64")
	profile := f.String("profile", "formal", "formal/development")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *profile != "formal" && *profile != "development" {
		return errors.New("invalid profile")
	}
	if *arch != "arm64" && *arch != "amd64" {
		return errors.New("unsupported architecture")
	}
	i, e := identity(root)
	if e != nil {
		return e
	}
	if *platform == "android" || *profile == "formal" {
		if e = loadSigningConfig(*platform); e != nil {
			return e
		}
	}
	if *profile == "formal" {
		if e = signingDoctor(root, *platform); e != nil {
			return e
		}
		if i.Dirty && action == "build" {
			return errors.New("formal build requires committed, clean source")
		}
	}
	fmt.Printf("%s %s/%s [%s]\n", i.BuildID, *platform, *arch, *profile)
	if action == "doctor" {
		return nil
	}
	env := []string{"OPENGODAI_BUILD_PROFILE=" + *profile, "OPENGODAI_BUILD_ID=" + i.BuildID, "OPENGODAI_SOURCE_COMMIT=" + i.Commit, "SOURCE_DATE_EPOCH=" + i.SourceEpoch}
	switch *platform {
	case "darwin":
		if runtime.GOOS != "darwin" || *arch != "arm64" {
			return errors.New("macOS build requires an ARM64 Mac")
		}
		e = command(ctx, root, env, "perl", "scripts/build_macos.pl")
	case "android":
		if *arch != "arm64" {
			return errors.New("only Android ARM64 is supported")
		}
		e = command(ctx, root, env, "sh", "scripts/mobile/android_apk.sh")
	case "windows":
		label := "x64"
		if *arch == "arm64" {
			label = "arm64"
		}
		e = command(ctx, root, env, "sh", "scripts/build_windows.sh", label)
	case "linux":
		if runtime.GOOS != "linux" || runtime.GOARCH != *arch {
			return errors.New("run Linux builds in the matching Linux builder")
		}
		if e = command(ctx, root, env, "perl", "scripts/build_ui.pl"); e != nil {
			return e
		}
		e = command(ctx, root, env, "cargo-tauri", "build", "--bundles", "deb,rpm", "--config", "src-tauri/tauri.linux.conf.json", "--", "--locked")
	default:
		return errors.New("unsupported platform")
	}
	if e != nil {
		return e
	}
	return recordBuild(ctx, root, i, *platform, *arch, *profile)
}
func signingDoctor(root, platform string) error {
	required := map[string][]string{"darwin": {"OPENGODAI_MAC_SIGNING_IDENTITY", "OPENGODAI_NOTARY_PROFILE"}, "android": {"OPENGODAI_ANDROID_KEYSTORE", "OPENGODAI_ANDROID_KEY_ALIAS", "OPENGODAI_ANDROID_STORE_PASSWORD", "OPENGODAI_ANDROID_KEY_PASSWORD"}, "windows": {"OPENGODAI_WINDOWS_CERT_SHA1", "OPENGODAI_WINDOWS_TIMESTAMP_URL"}, "linux": {}}
	vars, ok := required[platform]
	if !ok {
		return errors.New("unsupported signing platform")
	}
	var missing []string
	for _, k := range vars {
		if os.Getenv(k) == "" {
			missing = append(missing, k)
		}
	}
	if len(missing) > 0 {
		return fmt.Errorf("formal signing configuration missing: %s", strings.Join(missing, ", "))
	}
	if platform == "darwin" {
		b, e := output(root, "security", "find-identity", "-v", "-p", "codesigning")
		if e != nil {
			return e
		}
		if !strings.Contains(string(b), os.Getenv("OPENGODAI_MAC_SIGNING_IDENTITY")) || !strings.Contains(string(b), "Developer ID Application") {
			return errors.New("valid Developer ID Application identity not found")
		}
	}
	if platform == "android" {
		if _, e := os.Stat(os.Getenv("OPENGODAI_ANDROID_KEYSTORE")); e != nil {
			return errors.New("Android distribution keystore is unavailable")
		}
		b, e := output(root, "keytool", "-list", "-v", "-keystore", os.Getenv("OPENGODAI_ANDROID_KEYSTORE"), "-alias", os.Getenv("OPENGODAI_ANDROID_KEY_ALIAS"), "-storepass:env", "OPENGODAI_ANDROID_STORE_PASSWORD")
		if e != nil || strings.Contains(strings.ToLower(string(b)), "cn=android debug") {
			return errors.New("formal Android signing requires a valid distribution alias, not an Android debug certificate")
		}
	}
	if platform == "windows" && runtime.GOOS != "windows" {
		return errors.New("formal Windows signing requires the Windows signing builder")
	}
	return nil
}
func digest(path string) (string, int64, error) {
	f, e := os.Open(path)
	if e != nil {
		return "", 0, e
	}
	defer f.Close()
	h := sha256.New()
	n, e := io.Copy(h, f)
	return hex.EncodeToString(h.Sum(nil)), n, e
}
func safeArtifact(dir, name string) (string, error) {
	if filepath.Base(name) != name || name == "." || strings.ContainsAny(name, "/\\") {
		return "", errors.New("artifact path must be a filename")
	}
	p := filepath.Join(dir, name)
	s, e := os.Lstat(p)
	if e != nil {
		return "", e
	}
	if !s.Mode().IsRegular() {
		return "", errors.New("artifact must be a regular file, not a symlink")
	}
	return p, nil
}
func verify(dir string, m Manifest) error {
	if m.SchemaVersion != 1 || m.BuildID == "" || !regexp.MustCompile(`^[a-f0-9]{40}$`).MatchString(m.Commit) || len(m.Artifacts) == 0 {
		return errors.New("invalid provenance manifest")
	}
	seen := map[string]bool{}
	for _, a := range m.Artifacts {
		if m.Profile == "formal" && !allowedReleaseFile(a.File, m.Version) {
			return fmt.Errorf("unexpected formal payload: %s", a.File)
		}
		if seen[a.File] {
			return errors.New("duplicate artifact")
		}
		seen[a.File] = true
		p, e := safeArtifact(dir, a.File)
		if e != nil {
			return e
		}
		h, n, e := digest(p)
		if e != nil {
			return e
		}
		if n != a.Size || h != a.SHA256 || a.BuildID != m.BuildID {
			return fmt.Errorf("artifact mismatch: %s", a.File)
		}
	}
	return nil
}
func delivery(ctx context.Context, root, action string, args []string) error {
	f := flag.NewFlagSet(action, flag.ContinueOnError)
	dir := f.String("dir", "", "staged delivery directory")
	profile := f.String("profile", "development", "formal/development")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *dir == "" {
		return errors.New("-dir is required")
	}
	if !filepath.IsAbs(*dir) {
		*dir = filepath.Join(root, *dir)
	}
	path := filepath.Join(*dir, "provenance.json")
	var m Manifest
	if action == "manifest" {
		i, e := identity(root)
		if e != nil {
			return e
		}
		if *profile == "formal" && i.Dirty {
			return errors.New("formal manifests require clean source")
		}
		m = Manifest{SchemaVersion: 1, Identity: i, Profile: *profile}
		entries, e := os.ReadDir(*dir)
		if e != nil {
			return e
		}
		for _, entry := range entries {
			if !entry.Type().IsRegular() || entry.Name() == "provenance.json" || strings.HasPrefix(entry.Name(), "SHA256SUMS") || strings.HasSuffix(entry.Name(), ".asc") && entry.Name() != "release-key.asc" {
				continue
			}
			if *profile == "formal" && !allowedReleaseFile(entry.Name(), i.Version) {
				return fmt.Errorf("unexpected release payload: %s", entry.Name())
			}
			p, e := safeArtifact(*dir, entry.Name())
			if e != nil {
				return e
			}
			h, n, e := digest(p)
			if e != nil {
				return e
			}
			m.Artifacts = append(m.Artifacts, Artifact{File: entry.Name(), Size: n, SHA256: h, BuildID: i.BuildID})
		}
		if e = verify(*dir, m); e != nil {
			return e
		}
		if m.Profile == "formal" {
			if e = formalRecords(*dir, m); e != nil {
				return e
			}
		}
		if e = writeJSON(path, m); e != nil {
			return e
		}
	} else {
		b, e := read(path)
		if e != nil {
			return e
		}
		if e = json.Unmarshal(b, &m); e != nil {
			return e
		}
		if e = verify(*dir, m); e != nil {
			return e
		}
	}
	if m.Profile == "formal" {
		if e := formalRecords(*dir, m); e != nil {
			return e
		}
	}
	if action != "publish" {
		if e := verifySignedIfPresent(ctx, root, *dir); e != nil {
			return e
		}
		fmt.Printf("Verified %d artifacts for %s\n", len(m.Artifacts), m.BuildID)
		return nil
	}
	if m.Profile != "formal" || m.Dirty {
		return errors.New("publish refuses development or dirty-source artifacts")
	}
	i, e := identity(root)
	if e != nil {
		return e
	}
	if i.Dirty || i.Commit != m.Commit || i.BuildID != m.BuildID || i.Version != m.Version {
		return errors.New("publication source differs from artifact provenance")
	}
	// Publication requires a signed manifest, successful checks and an immutable tag match.
	keyDir, e := os.MkdirTemp("", "opengodai-release-trust-")
	if e != nil {
		return e
	}
	defer os.RemoveAll(keyDir)
	keyring := filepath.Join(keyDir, "verification.gpg")
	if e = command(ctx, root, nil, "gpg", "--batch", "--dearmor", "--output", keyring, filepath.Join(root, "legal/signing/release-key.asc")); e != nil {
		return e
	}
	if e = command(ctx, root, nil, "gpgv", "--keyring", keyring, path+".asc", path); e != nil {
		return fmt.Errorf("signed provenance required: %w", e)
	}
	tag := "v" + m.Version
	b, e := output(root, "git", "rev-parse", tag+"^{commit}")
	if e != nil || strings.TrimSpace(string(b)) != m.Commit {
		return errors.New("version tag differs from provenance; existing tags are never moved by this tool")
	}
	if e = checks(ctx, root); e != nil {
		return e
	}
	if e = audit(ctx, root); e != nil {
		return e
	}
	var p struct{ Repository string }
	b, e = read(filepath.Join(root, "docs/product.json"))
	if e != nil {
		return e
	}
	if e = json.Unmarshal(b, &p); e != nil {
		return e
	}
	// Only a draft can receive uploads. Never overwrite published release assets.
	details, viewErr := output(root, "gh", "release", "view", tag, "--repo", p.Repository, "--json", "isDraft")
	if viewErr == nil {
		var status struct{ IsDraft bool }
		if e = json.Unmarshal(details, &status); e != nil {
			return e
		}
		if !status.IsDraft {
			return errors.New("published releases are immutable in the unified pipeline")
		}
	} else {
		if e = command(ctx, root, nil, "gh", "release", "create", tag, "--repo", p.Repository, "--draft", "--verify-tag", "--title", "OpenGodAI FreeVPN "+m.Version, "--notes-file", filepath.Join(*dir, "RELEASE-NOTES.md")); e != nil {
			return e
		}
	}
	upload := []string{"release", "upload", tag, "--repo", p.Repository, "--clobber", path, path + ".asc", filepath.Join(*dir, "SHA256SUMS.txt"), filepath.Join(*dir, "SHA256SUMS.txt.asc")}
	for _, a := range m.Artifacts {
		upload = append(upload, filepath.Join(*dir, a.File))
	}
	if e = command(ctx, root, nil, "gh", upload...); e != nil {
		return e
	}
	if e = verifyRemote(root, *dir, tag, p.Repository); e != nil {
		return e
	}
	return command(ctx, root, nil, "gh", "release", "edit", tag, "--repo", p.Repository, "--draft=false", "--latest")
}
