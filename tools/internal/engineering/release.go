package engineering

import (
	"archive/zip"
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strings"
)

type Receipt struct {
	Identity
	Profile   string            `json:"profile"`
	Platform  string            `json:"platform"`
	Arch      string            `json:"architecture"`
	Artifacts []Artifact        `json:"artifacts"`
	Paths     map[string]string `json:"paths,omitempty"`
}

func recordBuild(ctx context.Context, root string, i Identity, platform, arch, profile string) error {
	paths := map[string]string{}
	name := func(osName, label, ext string) string { return "OpenGodAI-FreeVPN-" + osName + "-" + label + ext }
	label := arch
	if arch == "amd64" {
		label = "x64"
	}
	switch platform {
	case "android":
		paths[name("Android", "arm64", ".apk")] = filepath.Join(root, "src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release.apk")
	case "windows":
		target := "x86_64-pc-windows-msvc"
		if arch == "arm64" {
			target = "aarch64-pc-windows-msvc"
		}
		paths[name("Windows", label, "-setup.exe")] = filepath.Join(root, "target", target, "release/bundle/nsis", fmt.Sprintf("OpenGodAI FreeVPN_%s_%s-setup.exe", i.Version, label))
	case "linux":
		debArch, rpmArch := "amd64", "x86_64"
		if arch == "arm64" {
			debArch, rpmArch = "arm64", "aarch64"
		}
		paths[name("Linux", label, ".deb")] = filepath.Join(root, "target/release/bundle/deb", fmt.Sprintf("OpenGodAI FreeVPN_%s_%s.deb", i.Version, debArch))
		paths[name("Linux", label, ".rpm")] = filepath.Join(root, "target/release/bundle/rpm", fmt.Sprintf("OpenGodAI FreeVPN-%s-1.%s.rpm", i.Version, rpmArch))
	case "darwin":
		dir := filepath.Join(root, "target/engineering", i.BuildID)
		if e := os.MkdirAll(dir, 0700); e != nil {
			return e
		}
		app := filepath.Join(root, "target/aarch64-apple-darwin/release/bundle/macos/OpenGodAI FreeVPN.app")
		zip := filepath.Join(dir, name("macOS", "arm64", ".zip"))
		if e := command(ctx, root, nil, "ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", app, zip); e != nil {
			return e
		}
		stage, e := os.MkdirTemp("", "opengodai-dmg-")
		if e != nil {
			return e
		}
		defer os.RemoveAll(stage)
		if e = command(ctx, root, nil, "ditto", app, filepath.Join(stage, "OpenGodAI FreeVPN.app")); e != nil {
			return e
		}
		if e = os.Symlink("/Applications", filepath.Join(stage, "Applications")); e != nil {
			return e
		}
		dmg := filepath.Join(dir, name("macOS", "arm64", ".dmg"))
		if e = command(ctx, root, nil, "hdiutil", "create", "-volname", "OpenGodAI FreeVPN", "-srcfolder", stage, "-fs", "HFS+", "-format", "UDZO", "-ov", dmg); e != nil {
			return e
		}
		if profile == "formal" {
			id, notary := os.Getenv("OPENGODAI_MAC_SIGNING_IDENTITY"), os.Getenv("OPENGODAI_NOTARY_PROFILE")
			for _, s := range []struct {
				bin  string
				args []string
			}{{"codesign", []string{"--force", "--timestamp", "--sign", id, dmg}}, {"xcrun", []string{"notarytool", "submit", dmg, "--keychain-profile", notary, "--wait"}}, {"xcrun", []string{"stapler", "staple", dmg}}} {
				if e = command(ctx, root, nil, s.bin, s.args...); e != nil {
					return e
				}
			}
		}
		paths[filepath.Base(zip)] = zip
		paths[filepath.Base(dmg)] = dmg
	}
	now, e := identity(root)
	if e != nil {
		return e
	}
	if now.BuildID != i.BuildID {
		return errors.New("source changed during build; discard the mixed build and rebuild")
	}
	if platform == "android" && profile == "formal" {
		apk := paths["OpenGodAI-FreeVPN-Android-arm64.apk"]
		if e = androidSign(ctx, root, []string{"-apk", apk, "-out", apk}); e != nil {
			return e
		}
	}
	if e = verifyEmbeddedIdentity(root, platform, arch, i); e != nil {
		return e
	}
	if platform == "linux" {
		for name, file := range paths {
			want, err := linuxPayload(root, arch, strings.TrimPrefix(filepath.Ext(file), "."))
			if err != nil {
				return err
			}
			if err := inspectLinuxInstaller(ctx, root, file, i.Version, arch, want); err != nil {
				return fmt.Errorf("cannot issue receipt for %s: %w", name, err)
			}
		}
	}
	receipt := Receipt{Identity: i, Profile: profile, Platform: platform, Arch: arch, Paths: paths}
	var names []string
	for n := range paths {
		names = append(names, n)
	}
	sort.Strings(names)
	for _, n := range names {
		path := paths[n]
		if platform == "windows" && profile == "formal" {
			for _, a := range [][]string{{"sign", "/sha1", os.Getenv("OPENGODAI_WINDOWS_CERT_SHA1"), "/fd", "SHA256", "/tr", os.Getenv("OPENGODAI_WINDOWS_TIMESTAMP_URL"), "/td", "SHA256", path}, {"verify", "/pa", "/all", path}} {
				if e := command(ctx, root, nil, "signtool", a...); e != nil {
					return e
				}
			}
		}
		if platform == "android" {
			sdk := os.Getenv("ANDROID_HOME")
			if sdk == "" {
				return errors.New("ANDROID_HOME required for APK signature verification")
			}
			buildTools := filepath.Join(sdk, "build-tools", androidBuildToolsVersion)
			if e := command(ctx, root, nil, filepath.Join(buildTools, "apksigner"), "verify", "--verbose", path); e != nil {
				return e
			}
			if profile == "formal" {
				if e := verifyAndroidSigner(ctx, root, buildTools, path); e != nil {
					return e
				}
			}
		}
		hash, size, e := digest(path)
		if e != nil {
			return e
		}
		receipt.Artifacts = append(receipt.Artifacts, Artifact{File: n, Platform: platform, Arch: arch, Size: size, SHA256: hash, BuildID: i.BuildID})
	}
	if len(receipt.Artifacts) == 0 {
		return errors.New("build produced no installer artifacts")
	}
	return writeJSON(filepath.Join(root, "audit/engineering/builds", i.BuildID, platform+"-"+arch+".json"), receipt)
}
func copyFile(source, target string) error {
	in, e := os.Open(source)
	if e != nil {
		return e
	}
	defer in.Close()
	out, e := os.OpenFile(target, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0644)
	if e != nil {
		return e
	}
	_, copyErr := io.Copy(out, in)
	closeErr := out.Close()
	if copyErr != nil {
		return copyErr
	}
	return closeErr
}
func stage(ctx context.Context, root string, args []string) error {
	f := flag.NewFlagSet("stage", flag.ContinueOnError)
	dir := f.String("dir", "", "empty staging directory")
	profile := f.String("profile", "formal", "formal/development")
	platform := f.String("platform", "all", "all, or a single development platform")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *dir == "" {
		return errors.New("-dir required")
	}
	if !filepath.IsAbs(*dir) {
		*dir = filepath.Join(root, *dir)
	}
	i, e := identity(root)
	if e != nil {
		return e
	}
	if i.Dirty {
		return errors.New("source staging requires committed clean source")
	}
	if *profile == "formal" && *platform != "all" {
		return errors.New("formal delivery requires all supported installer targets")
	}
	if entries, e := os.ReadDir(*dir); e == nil && len(entries) > 0 {
		return errors.New("staging directory must be empty")
	}
	if e = os.MkdirAll(*dir, 0700); e != nil {
		return e
	}
	receipts, e := filepath.Glob(filepath.Join(root, "audit/engineering/builds", i.BuildID, "*.json"))
	if e != nil {
		return e
	}
	var records []Receipt
	count := 0
	for _, path := range receipts {
		b, e := read(path)
		if e != nil {
			return e
		}
		var r Receipt
		if e = json.Unmarshal(b, &r); e != nil {
			return e
		}
		if *platform != "all" && *platform != r.Platform {
			continue
		}
		if r.Commit != i.Commit || r.BuildID != i.BuildID || r.Profile != *profile || r.Dirty {
			return errors.New("stale or differently profiled build receipt")
		}
		for _, a := range r.Artifacts {
			hash, n, e := digest(r.Paths[a.File])
			if e != nil {
				return e
			}
			if hash != a.SHA256 || n != a.Size {
				return fmt.Errorf("build output changed: %s", a.File)
			}
			if e = copyFile(r.Paths[a.File], filepath.Join(*dir, a.File)); e != nil {
				return e
			}
			count++
		}
		r.Paths = nil
		records = append(records, r)
	}
	if count == 0 || (*profile == "formal" && count != 9) {
		return fmt.Errorf("incomplete build set: %d installers", count)
	}
	for _, name := range []string{"LICENSE", "NOTICE", "COPYRIGHT", "AUTHORS.md", "TERMS.md", "PRIVACY.md", "SECURITY.md", "README.md", "CHANGELOG.md"} {
		if strings.HasSuffix(name, ".md") {
			data, err := releaseMarkdown(root, name, i.Commit)
			if err != nil {
				return err
			}
			if err = os.WriteFile(filepath.Join(*dir, name), data, 0644); err != nil {
				return err
			}
		} else if e = copyFile(filepath.Join(root, name), filepath.Join(*dir, name)); e != nil {
			return e
		}
	}
	for _, name := range []string{"release-key.asc", "windows-certificate.pem", "android-release.pem", "android-certificates.json"} {
		if _, err := os.Stat(filepath.Join(root, "legal/signing", name)); os.IsNotExist(err) {
			continue
		}
		if e = copyFile(filepath.Join(root, "legal/signing", name), filepath.Join(*dir, name)); e != nil {
			return e
		}
	}
	sourceName := "OpenGodAI-FreeVPN-Source-" + i.Version + ".tar.gz"
	if e = command(ctx, root, nil, "git", "archive", "--format=tar.gz", "--prefix=OpenGodAI-FreeVPN-Source-"+i.Version+"/", "--output="+filepath.Join(*dir, sourceName), i.Commit); e != nil {
		return e
	}
	if e = writeJSON(filepath.Join(*dir, "build-records.json"), records); e != nil {
		return e
	}
	notes, err := releaseMarkdown(root, "CHANGELOG.md", i.Commit)
	if err != nil {
		return err
	}
	notes = regexp.MustCompile(`(docs/i18n/[^/]+/)CHANGELOG\.md`).ReplaceAll(notes, []byte(`${1}README.md`))
	if err = os.WriteFile(filepath.Join(*dir, "RELEASE-NOTES.md"), notes, 0644); err != nil {
		return err
	}
	if e = delivery(ctx, root, "manifest", []string{"-dir", *dir, "-profile", *profile}); e != nil {
		return e
	}
	return checksums(*dir)
}
func checksumContents(dir string) ([]byte, error) {
	entries, e := os.ReadDir(dir)
	if e != nil {
		return nil, e
	}
	var lines []string
	for _, entry := range entries {
		n := entry.Name()
		if entry.IsDir() || strings.HasPrefix(n, "SHA256SUMS") || strings.HasSuffix(n, ".asc") && n != "release-key.asc" {
			continue
		}
		p, e := safeArtifact(dir, n)
		if e != nil {
			return nil, e
		}
		h, _, e := digest(p)
		if e != nil {
			return nil, e
		}
		lines = append(lines, h+"  "+n)
	}
	sort.Strings(lines)
	return []byte(strings.Join(lines, "\n") + "\n"), nil
}

func checksums(dir string) error {
	data, err := checksumContents(dir)
	if err != nil {
		return err
	}
	return os.WriteFile(filepath.Join(dir, "SHA256SUMS.txt"), data, 0644)
}
func signDelivery(ctx context.Context, root string, args []string) error {
	f := flag.NewFlagSet("sign", flag.ContinueOnError)
	dir := f.String("dir", "", "staged delivery directory")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *dir == "" {
		return errors.New("-dir required")
	}
	if !filepath.IsAbs(*dir) {
		*dir = filepath.Join(root, *dir)
	}
	if e := delivery(ctx, root, "verify", []string{"-dir", *dir}); e != nil {
		return e
	}
	if runtime.GOOS != "darwin" {
		return errors.New("protected release signer currently requires the configured macOS Keychain")
	}
	if e := checksums(*dir); e != nil {
		return e
	}
	for _, n := range []string{"provenance.json", "SHA256SUMS.txt"} {
		if e := command(ctx, root, nil, "swift", "scripts/release/sign.swift", "manifest", filepath.Join(*dir, n)); e != nil {
			return e
		}
	}
	return nil
}
func formalRecords(dir string, m Manifest) error {
	b, e := read(filepath.Join(dir, "build-records.json"))
	if e != nil {
		return e
	}
	var records []Receipt
	if e = json.Unmarshal(b, &records); e != nil {
		return e
	}
	allowed := map[string]Artifact{}
	for _, r := range records {
		if r.Profile != "formal" || r.Dirty || r.BuildID != m.BuildID || r.Commit != m.Commit {
			return errors.New("formal build receipt identity mismatch")
		}
		for _, a := range r.Artifacts {
			if a.BuildID != m.BuildID {
				return errors.New("artifact receipt identity mismatch")
			}
			if _, exists := allowed[a.File]; exists {
				return errors.New("duplicate installer receipt")
			}
			allowed[a.File] = a
		}
	}
	if len(allowed) != 9 {
		return errors.New("formal publish requires nine verified installer receipts")
	}
	for _, name := range installerNames() {
		if _, ok := allowed[name]; !ok {
			return fmt.Errorf("required installer receipt missing: %s", name)
		}
	}
	for _, a := range m.Artifacts {
		if record, ok := allowed[a.File]; ok {
			if record.SHA256 != a.SHA256 || record.Size != a.Size {
				return errors.New("formal installer receipt digest mismatch")
			}
			delete(allowed, a.File)
		}
	}
	if len(allowed) != 0 {
		return errors.New("installer receipt not included in manifest")
	}
	return nil
}

func verifyRemote(root, dir, tag, repo string) error {
	b, e := output(root, "gh", "release", "view", tag, "--repo", repo, "--json", "assets")
	if e != nil {
		return e
	}
	var response struct {
		Assets []struct {
			Name, State, Digest string
			Size                int64
		}
	}
	if e = json.Unmarshal(b, &response); e != nil {
		return e
	}
	var m Manifest
	b, e = read(filepath.Join(dir, "provenance.json"))
	if e != nil {
		return e
	}
	if e = json.Unmarshal(b, &m); e != nil {
		return e
	}
	expected := map[string]bool{"provenance.json": true, "provenance.json.asc": true, "SHA256SUMS.txt": true, "SHA256SUMS.txt.asc": true}
	for _, a := range m.Artifacts {
		expected[a.File] = true
	}
	if len(response.Assets) != len(expected) {
		return errors.New("remote draft asset count mismatch")
	}
	for _, a := range response.Assets {
		if !expected[a.Name] || a.State != "uploaded" {
			return errors.New("unexpected/incomplete remote draft asset")
		}
		h, n, e := digest(filepath.Join(dir, a.Name))
		if e != nil {
			return e
		}
		if "sha256:"+h != a.Digest || n != a.Size {
			return fmt.Errorf("remote digest mismatch: %s", a.Name)
		}
		delete(expected, a.Name)
	}
	if len(expected) != 0 {
		return errors.New("remote draft assets missing")
	}
	return nil
}

func installerNames() []string {
	return []string{"OpenGodAI-FreeVPN-macOS-arm64.dmg", "OpenGodAI-FreeVPN-macOS-arm64.zip", "OpenGodAI-FreeVPN-Android-arm64.apk", "OpenGodAI-FreeVPN-Windows-x64-setup.exe", "OpenGodAI-FreeVPN-Windows-arm64-setup.exe", "OpenGodAI-FreeVPN-Linux-x64.deb", "OpenGodAI-FreeVPN-Linux-x64.rpm", "OpenGodAI-FreeVPN-Linux-arm64.deb", "OpenGodAI-FreeVPN-Linux-arm64.rpm"}
}
func allowedReleaseFile(name, version string) bool {
	for _, n := range append(installerNames(), "LICENSE", "NOTICE", "COPYRIGHT", "AUTHORS.md", "TERMS.md", "PRIVACY.md", "SECURITY.md", "README.md", "CHANGELOG.md", "RELEASE-NOTES.md", "release-key.asc", "windows-certificate.pem", "android-release.pem", "android-certificates.json", "build-records.json", "OpenGodAI-FreeVPN-Source-"+version+".tar.gz") {
		if name == n {
			return true
		}
	}
	return false
}

func releaseMarkdown(root, name, commit string) ([]byte, error) {
	b, e := read(filepath.Join(root, name))
	if e != nil {
		return nil, e
	}
	var p struct{ Repository string }
	data, e := read(filepath.Join(root, "docs/product.json"))
	if e != nil {
		return nil, e
	}
	if e = json.Unmarshal(data, &p); e != nil {
		return nil, e
	}
	prefix := "https://github.com/" + p.Repository + "/blob/" + commit + "/"
	re := regexp.MustCompile(`\]\(([^)]+)\)`)
	text := re.ReplaceAllStringFunc(string(b), func(link string) string {
		target := link[2 : len(link)-1]
		if strings.Contains(target, ":") || strings.HasPrefix(target, "#") {
			return link
		}
		return "](" + prefix + target + ")"
	})
	text = strings.ReplaceAll(text, `src="docs/images/`, `src="https://raw.githubusercontent.com/`+p.Repository+`/`+commit+`/docs/images/`)
	return []byte(text), nil
}

func verifyEmbeddedIdentity(root, platform, arch string, i Identity) error {
	var binary []byte
	var e error
	switch platform {
	case "android":
		z, e := zip.OpenReader(filepath.Join(root, "src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release.apk"))
		if e != nil {
			return e
		}
		defer z.Close()
		for _, f := range z.File {
			if f.Name == "lib/arm64-v8a/libai_free_vpn_lib.so" {
				reader, e := f.Open()
				if e != nil {
					return e
				}
				binary, e = io.ReadAll(io.LimitReader(reader, 128<<20))
				reader.Close()
				if e != nil {
					return e
				}
				break
			}
		}
	case "darwin":
		binary, e = read(filepath.Join(root, "target/aarch64-apple-darwin/release/bundle/macos/OpenGodAI FreeVPN.app/Contents/MacOS/ai-free-vpn"))
	case "linux":
		binary, e = read(filepath.Join(root, "target/release/ai-free-vpn"))
	case "windows":
		target := "x86_64-pc-windows-msvc"
		if arch == "arm64" {
			target = "aarch64-pc-windows-msvc"
		}
		binary, e = read(filepath.Join(root, "target", target, "release/ai-free-vpn.exe"))
	}
	if e != nil {
		return e
	}
	if !bytes.Contains(binary, []byte(i.BuildID)) || !bytes.Contains(binary, []byte(i.Commit)) {
		return errors.New("native binary build identity does not match source receipt")
	}
	return nil
}

func exchangeBuilds(root, action string, args []string) error {
	f := flag.NewFlagSet(action, flag.ContinueOnError)
	dir := f.String("dir", "", "builder export or downloaded artifact directory")
	platform := f.String("platform", runtime.GOOS, "builder platform")
	arch := f.String("arch", runtime.GOARCH, "builder architecture")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *dir == "" {
		return errors.New("-dir required")
	}
	if !filepath.IsAbs(*dir) {
		*dir = filepath.Join(root, *dir)
	}
	i, e := identity(root)
	if e != nil {
		return e
	}
	if i.Dirty {
		return errors.New("build exchange requires committed clean source")
	}
	if action == "export" {
		b, e := read(filepath.Join(root, "audit/engineering/builds", i.BuildID, *platform+"-"+*arch+".json"))
		if e != nil {
			return e
		}
		var r Receipt
		if e = json.Unmarshal(b, &r); e != nil {
			return e
		}
		if r.BuildID != i.BuildID || r.Commit != i.Commit {
			return errors.New("export receipt source mismatch")
		}
		if e = os.MkdirAll(*dir, 0700); e != nil {
			return e
		}
		for _, a := range r.Artifacts {
			path, e := safeArtifact(filepath.Dir(r.Paths[a.File]), filepath.Base(r.Paths[a.File]))
			if e != nil {
				return e
			}
			h, n, e := digest(path)
			if e != nil {
				return e
			}
			if h != a.SHA256 || n != a.Size {
				return errors.New("export output differs from receipt")
			}
			if e = copyFile(path, filepath.Join(*dir, a.File)); e != nil {
				return e
			}
		}
		r.Paths = nil
		return writeJSON(filepath.Join(*dir, *platform+"-"+*arch+".json"), r)
	}
	count := 0
	seen := map[string]bool{}
	e = filepath.WalkDir(*dir, func(path string, d os.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() || !strings.HasSuffix(d.Name(), ".json") {
			return nil
		}
		b, err := read(path)
		if err != nil {
			return err
		}
		var r Receipt
		if json.Unmarshal(b, &r) != nil || r.Platform == "" || len(r.Artifacts) == 0 {
			return nil
		}
		if r.Commit != i.Commit || r.BuildID != i.BuildID || r.Dirty {
			return errors.New("downloaded build source mismatch")
		}
		key := r.Platform + "-" + r.Arch
		if seen[key] {
			return errors.New("duplicate builder receipt")
		}
		seen[key] = true
		r.Paths = map[string]string{}
		for _, a := range r.Artifacts {
			p, err := safeArtifact(filepath.Dir(path), a.File)
			if err != nil {
				return err
			}
			h, n, err := digest(p)
			if err != nil {
				return err
			}
			if h != a.SHA256 || n != a.Size || a.BuildID != i.BuildID {
				return errors.New("downloaded artifact differs from receipt")
			}
			r.Paths[a.File] = p
		}
		if err = writeJSON(filepath.Join(root, "audit/engineering/builds", i.BuildID, key+".json"), r); err != nil {
			return err
		}
		count++
		return nil
	})
	if e != nil {
		return e
	}
	if count == 0 {
		return errors.New("no matching build receipts found")
	}
	fmt.Printf("Imported %d builder receipts for %s\n", count, i.BuildID)
	return nil
}

func verifySignatures(ctx context.Context, root, dir string, required bool) error {
	_, provenanceErr := os.Lstat(filepath.Join(dir, "provenance.json.asc"))
	_, sumsErr := os.Lstat(filepath.Join(dir, "SHA256SUMS.txt.asc"))
	if !required && os.IsNotExist(provenanceErr) && os.IsNotExist(sumsErr) {
		fmt.Println("Payload hashes verified. Provenance is not signed yet.")
		return nil
	}
	for _, name := range []string{"provenance.json", "provenance.json.asc", "SHA256SUMS.txt", "SHA256SUMS.txt.asc"} {
		if _, e := safeArtifact(dir, name); e != nil {
			return fmt.Errorf("missing or invalid signed release file %s: %w", name, e)
		}
	}
	temp, e := os.MkdirTemp("", "opengodai-verify-")
	if e != nil {
		return e
	}
	defer os.RemoveAll(temp)
	keyring := filepath.Join(temp, "keyring.gpg")
	if e = command(ctx, root, nil, "gpg", "--batch", "--dearmor", "--output", keyring, filepath.Join(root, "legal/signing/release-key.asc")); e != nil {
		return e
	}
	for _, name := range []string{"provenance.json", "SHA256SUMS.txt"} {
		if e = command(ctx, root, nil, "gpgv", "--keyring", keyring, filepath.Join(dir, name+".asc"), filepath.Join(dir, name)); e != nil {
			return fmt.Errorf("invalid release signature for %s: %w", name, e)
		}
	}
	want, err := checksumContents(dir)
	if err != nil {
		return err
	}
	got, err := read(filepath.Join(dir, "SHA256SUMS.txt"))
	if err != nil || !bytes.Equal(got, want) {
		return errors.New("signed checksums do not describe the staged payload")
	}
	return nil
}
