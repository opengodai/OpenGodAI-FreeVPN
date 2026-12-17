package engineering

import (
	"archive/tar"
	"bytes"
	"context"
	"crypto/sha256"
	"debug/elf"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path"
	"path/filepath"
	"strings"
)

// Inspect the actual installer streams without installing them on the builder.
// Both formats must carry the exact binary checked by verifyEmbeddedIdentity.
const linuxResources = "usr/lib/OpenGodAI FreeVPN/"

func linuxTargets(arch string) (string, elf.Machine, error) {
	switch arch {
	case "arm64":
		return "aarch64", elf.EM_AARCH64, nil
	case "amd64":
		return "x86_64", elf.EM_X86_64, nil
	}
	return "", 0, errors.New("unsupported Linux package architecture")
}

// Tauri 2.12.4 marks the package format in the installed copy only.
// Compute the expected digest from the build output without changing either file.
func packagedDigest(binary []byte, format string) (string, error) {
	const marker = "__TAURI_BUNDLE_TYPE_VAR_UNK"
	if (format != "deb" && format != "rpm") || bytes.Count(binary, []byte(marker)) != 1 {
		return "", errors.New("unexpected Tauri package format or bundle marker")
	}
	prefix, suffix, _ := bytes.Cut(binary, []byte(marker))
	hash := sha256.New()
	hash.Write(prefix)
	io.WriteString(hash, "__TAURI_BUNDLE_TYPE_VAR_"+strings.ToUpper(format))
	hash.Write(suffix)
	return fmt.Sprintf("%x", hash.Sum(nil)), nil
}

func linuxPayload(root, arch, format string) (map[string]string, error) {
	target, machine, err := linuxTargets(arch)
	if err != nil {
		return nil, err
	}
	var pins struct {
		Version        string
		Cores          map[string]string
		GeoIP, GeoSite string
	}
	b, err := read(filepath.Join(root, "upstream/core-pins.json"))
	if err != nil {
		return nil, err
	}
	if err = json.Unmarshal(b, &pins); err != nil {
		return nil, err
	}
	var manifest struct{ Platform, Arch, Version, SHA256 string }
	b, err = read(filepath.Join(root, "artifacts/core/manifest.json"))
	if err != nil {
		return nil, err
	}
	if json.Unmarshal(b, &manifest) != nil || manifest.Platform != "linux" || manifest.Arch != arch ||
		manifest.Version != pins.Version || manifest.SHA256 != pins.Cores["linux/"+target] {
		return nil, errors.New("Linux core manifest does not match the pinned platform and version")
	}
	binary := filepath.Join(root, "target/release/ai-free-vpn")
	header, err := elf.Open(binary)
	if err != nil {
		return nil, err
	}
	defer header.Close()
	if header.Machine != machine || header.Class != elf.ELFCLASS64 {
		return nil, errors.New("Linux application binary has the wrong architecture")
	}
	raw, err := read(binary)
	if err != nil {
		return nil, err
	}
	appHash, err := packagedDigest(raw, format)
	if err != nil {
		return nil, err
	}
	want := map[string]string{
		"usr/bin/ai-free-vpn":               appHash,
		linuxResources + "xray/xray":        pins.Cores["linux/"+target],
		linuxResources + "xray/geoip.dat":   pins.GeoIP,
		linuxResources + "xray/geosite.dat": pins.GeoSite,
	}
	files := map[string]string{
		"usr/share/icons/hicolor/32x32/apps/ai-free-vpn.png":     "src-tauri/icons/32x32.png",
		"usr/share/icons/hicolor/128x128/apps/ai-free-vpn.png":   "src-tauri/icons/128x128.png",
		"usr/share/icons/hicolor/256x256@2/apps/ai-free-vpn.png": "src-tauri/icons/128x128@2x.png",
		"usr/share/icons/hicolor/512x512/apps/ai-free-vpn.png":   "src-tauri/icons/icon.png",
		linuxResources + "legal/geography-NOTICE.txt":            "design/geography/NOTICE.txt",
		linuxResources + "xray/LICENSE":                          "native/licenses/Xray-core-MPL-2.0.txt",
		linuxResources + "xray/manifest.json":                    "artifacts/core/manifest.json",
	}
	for _, file := range []string{"LICENSE", "NOTICE", "COPYRIGHT", "PRIVACY.md", "TERMS.md", "SECURITY.md", "AUTHORS.md"} {
		files[linuxResources+"legal/"+file] = file
	}
	// Only tracked notices and public verification material belong here.
	for dir, subdir := range map[string]string{"legal/": "notices/", "native/licenses/": "native/", "src-tauri/licenses/": "templates/"} {
		list, err := output(root, "git", "ls-files", "-z", "--", dir)
		if err != nil || len(list) == 0 {
			return nil, fmt.Errorf("missing tracked notices in %s", dir)
		}
		for src := range strings.SplitSeq(strings.TrimSuffix(string(list), "\x00"), "\x00") {
			files[linuxResources+"legal/"+subdir+strings.TrimPrefix(src, dir)] = src
		}
	}
	for dest, source := range files {
		sum, _, err := digest(filepath.Join(root, source))
		if err != nil {
			return nil, err
		}
		want[dest] = sum
	}
	return want, nil
}

func inspectLinuxTar(r io.Reader, want map[string]string) error {
	tr := tar.NewReader(r)
	seen := map[string]bool{}
	const desktop = "usr/share/applications/OpenGodAI FreeVPN.desktop"
	for {
		h, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return err
		}
		name := strings.TrimPrefix(h.Name, "./")
		if h.Typeflag == tar.TypeDir {
			dir := strings.TrimSuffix(name, "/")
			if dir == "" || dir == "." {
				continue
			}
			if path.Clean(dir) != dir || (dir != "usr" && !strings.HasPrefix(dir, "usr/")) || h.Mode&06022 != 0 || h.Uid != 0 || h.Gid != 0 {
				return fmt.Errorf("invalid Linux package directory %q", name)
			}
			continue
		}
		if h.Typeflag != tar.TypeReg || path.Clean(name) != name || !strings.HasPrefix(name, "usr/") || seen[name] {
			return fmt.Errorf("invalid or duplicate Linux package entry %q", name)
		}
		seen[name] = true
		if h.Uid != 0 || h.Gid != 0 || h.Mode&06022 != 0 || h.Mode&0444 != 0444 {
			return fmt.Errorf("unsafe or unreadable Linux package file %q (%o)", name, h.Mode)
		}
		if (name == "usr/bin/ai-free-vpn" || name == linuxResources+"xray/xray") && h.Mode&0111 != 0111 {
			return fmt.Errorf("non-executable Linux package entry %q", name)
		}
		if name == desktop {
			b, err := io.ReadAll(io.LimitReader(tr, 65537))
			if err != nil || len(b) > 65536 {
				return errors.New("invalid Linux desktop entry")
			}
			lines := "\n" + string(b) + "\n"
			for _, entry := range []string{"Exec=ai-free-vpn", "Icon=ai-free-vpn", "Type=Application"} {
				if !strings.Contains(lines, "\n"+entry+"\n") || strings.Count(lines, "\n"+strings.SplitN(entry, "=", 2)[0]+"=") != 1 {
					return fmt.Errorf("missing desktop entry %s", entry)
				}
			}
		}
		if expected, ok := want[name]; ok {
			hash := sha256.New()
			if _, err := io.Copy(hash, tr); err != nil {
				return err
			}
			if fmt.Sprintf("%x", hash.Sum(nil)) != expected {
				return fmt.Errorf("Linux package digest mismatch for %q", name)
			}
		} else if name != desktop {
			return fmt.Errorf("unexpected Linux package file %q", name)
		}
	}
	if !seen[desktop] {
		return errors.New("Linux desktop launcher missing")
	}
	for name := range want {
		if !seen[name] {
			return fmt.Errorf("Linux package missing %q", name)
		}
	}
	return nil
}

func inspectLinuxControl(r io.Reader) error {
	tr := tar.NewReader(r)
	seen := map[string]bool{}
	for {
		h, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return err
		}
		name := strings.TrimPrefix(h.Name, "./")
		if h.Typeflag == tar.TypeDir && (name == "" || name == ".") {
			continue
		}
		if h.Typeflag != tar.TypeReg || (name != "control" && name != "md5sums") || seen[name] {
			return fmt.Errorf("unexpected DEB control member %q", name)
		}
		seen[name] = true
		if name == "control" {
			b, err := io.ReadAll(io.LimitReader(tr, 65537))
			if err != nil || len(b) > 65536 || !bytes.Contains(b, []byte("\n")) {
				return errors.New("invalid DEB control file")
			}
		}
	}
	if !seen["control"] || !seen["md5sums"] {
		return errors.New("DEB control archive is incomplete")
	}
	return nil
}
func inspectLinuxInstaller(ctx context.Context, root, file, version, arch string, want map[string]string) error {
	target, _, err := linuxTargets(arch)
	if err != nil {
		return err
	}
	var cmd *exec.Cmd
	switch filepath.Ext(file) {
	case ".deb":
		for field, expected := range map[string]string{"Architecture": arch, "Version": version} {
			actual, err := output(root, "dpkg-deb", "-f", file, field)
			if err != nil || strings.TrimSpace(string(actual)) != expected {
				return fmt.Errorf("invalid DEB %s", field)
			}
		}
		control, err := output(root, "dpkg-deb", "--ctrl-tarfile", file)
		if err != nil {
			return fmt.Errorf("cannot read DEB control archive: %w", err)
		}
		if err = inspectLinuxControl(bytes.NewReader(control)); err != nil {
			return err
		}
		cmd = exec.CommandContext(ctx, "dpkg-deb", "--fsys-tarfile", file)
	case ".rpm":
		actual, err := output(root, "rpm", "-qp", "--queryformat", "%{ARCH} %{VERSION}-%{RELEASE}", file)
		if err != nil || strings.TrimSpace(string(actual)) != target+" "+version+"-1" {
			return errors.New("invalid RPM architecture or version")
		}
		script, err := read(filepath.Join(root, "src-tauri/rpm-post-remove.sh"))
		if err != nil {
			return err
		}
		post, err := output(root, "rpm", "-qp", "--queryformat", "%{POSTUN}", file)
		if err != nil || !bytes.Equal(bytes.TrimSpace(post), bytes.TrimSpace(script)) {
			return errors.New("unexpected RPM uninstall script")
		}
		empty := func(field string) error {
			value, err := output(root, "rpm", "-qp", "--queryformat", "%{"+field+"}", file)
			if err != nil {
				return fmt.Errorf("cannot query RPM %s field: %w", field, err)
			}
			value = bytes.TrimSpace(value)
			if len(value) != 0 && string(value) != "(none)" {
				return fmt.Errorf("unexpected RPM %s field", field)
			}
			return nil
		}
		for _, tag := range []string{"PREIN", "POSTIN", "PREUN", "PRETRANS", "POSTTRANS", "PREUNTRANS", "POSTUNTRANS", "VERIFYSCRIPT", "TRIGGERSCRIPTS", "FILETRIGGERSCRIPTS", "TRANSFILETRIGGERSCRIPTS"} {
			if err := empty(tag); err != nil {
				return err
			}
			// An RPM scriptlet can have an interpreter program with an empty body.
			if err := empty(tag + "PROG"); err != nil {
				return err
			}
		}
		if err := empty("POSTUNPROG"); err != nil {
			return err
		}
		input, err := os.Open(file)
		if err != nil {
			return err
		}
		defer input.Close()
		cmd = exec.CommandContext(ctx, "rpm2archive", "-n", "-")
		cmd.Stdin = input
	default:
		return errors.New("unexpected Linux installer format")
	}
	cmd.Dir = root
	var diagnostics bytes.Buffer
	cmd.Stderr = &diagnostics
	stream, err := cmd.StdoutPipe()
	if err != nil {
		return err
	}
	if err = cmd.Start(); err != nil {
		return err
	}
	parseErr := inspectLinuxTar(stream, want)
	// Drain archive padding before waiting for the converter to exit.
	_, drainErr := io.Copy(io.Discard, stream)
	if err = cmd.Wait(); err != nil {
		return fmt.Errorf("cannot inspect installer: %w (%s)", err, strings.TrimSpace(diagnostics.String()))
	}
	return errors.Join(parseErr, drainErr)
}
