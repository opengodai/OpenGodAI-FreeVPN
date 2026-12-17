package engineering

import (
	"archive/tar"
	"bytes"
	"context"
	"crypto/sha256"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
)

func TestLinuxPayloadRejectsBrokenInstallers(t *testing.T) {
	const launcher = "usr/share/applications/OpenGodAI FreeVPN.desktop"
	const program = "usr/bin/ai-free-vpn"
	const xray = linuxResources + "xray/xray"
	want := map[string]string{program: fmt.Sprintf("%x", sha256.Sum256([]byte("app"))), xray: fmt.Sprintf("%x", sha256.Sum256([]byte("official")))}
	type item struct {
		name, data string
		mode       int64
	}
	valid := []item{{program, "app", 0755}, {xray, "official", 0755}, {launcher, "[Desktop Entry]\nExec=ai-free-vpn\nIcon=ai-free-vpn\nType=Application\n", 0644}}
	for _, tc := range []struct {
		name   string
		change func([]item) []item
	}{
		{"valid", func(list []item) []item { return list }},
		{"missing core", func(list []item) []item { return []item{list[0], list[2]} }},
		{"wrong core", func(list []item) []item { list[1].data = "other"; return list }},
		{"old app", func(list []item) []item { list[0].data = "old"; return list }},
		{"missing launcher", func(list []item) []item { return list[:2] }},
		{"broken launcher", func(list []item) []item { list[2].data = "Exec=wrong"; return list }},
		{"duplicate", func(list []item) []item { return append(list, list[0]) }},
		{"not executable", func(list []item) []item { list[1].mode = 0644; return list }},
		{"group writable", func(list []item) []item { list[0].mode = 0775; return list }},
		{"world writable", func(list []item) []item { list[1].mode = 0777; return list }},
		{"unexpected file", func(list []item) []item { return append(list, item{linuxResources + "xray/config.json", "data", 0644}) }},
		{"invalid path", func(list []item) []item { return append(list, item{"usr/../etc/config", "data", 0644}) }},
	} {
		t.Run(tc.name, func(t *testing.T) {
			var data bytes.Buffer
			w := tar.NewWriter(&data)
			for _, f := range tc.change(append([]item(nil), valid...)) {
				if err := w.WriteHeader(&tar.Header{Name: "./" + f.name, Size: int64(len(f.data)), Mode: f.mode}); err != nil {
					t.Fatal(err)
				}
				if _, err := w.Write([]byte(f.data)); err != nil {
					t.Fatal(err)
				}
			}
			if err := w.Close(); err != nil {
				t.Fatal(err)
			}
			if err := inspectLinuxTar(&data, want); (err == nil) != (tc.name == "valid") {
				t.Fatalf("unexpected verdict: %v", err)
			}
		})
	}
}

func TestBuiltLinuxInstallers(t *testing.T) {
	root := os.Getenv("OPENGODAI_LINUX_PACKAGE_ROOT")
	if root == "" {
		t.Skip("requires a local Linux build")
	}
	arch := runtime.GOARCH
	i, err := identity(root)
	if err != nil {
		t.Fatal(err)
	}
	if err = verifyEmbeddedIdentity(root, "linux", arch, i); err != nil {
		t.Fatal(err)
	}
	for _, format := range []string{"deb", "rpm"} {
		want, err := linuxPayload(root, arch, format)
		if err != nil {
			t.Fatal(err)
		}
		files, err := filepath.Glob(filepath.Join(root, "target/release/bundle", format, "*."+format))
		if err != nil || len(files) != 1 {
			t.Fatalf("expected one %s, got %v: %v", format, files, err)
		}
		if err = inspectLinuxInstaller(context.Background(), root, files[0], i.Version, arch, want); err != nil {
			t.Fatalf("%s: %v", format, err)
		}
		t.Logf("%s %s %s matched %d pinned files and desktop launcher", i.BuildID, arch, format, len(want))
	}
}

func TestLinuxBundleMarker(t *testing.T) {
	raw := []byte("start__TAURI_BUNDLE_TYPE_VAR_UNKend")
	for _, format := range []string{"deb", "rpm"} {
		expected := sha256.Sum256([]byte("start__TAURI_BUNDLE_TYPE_VAR_" + strings.ToUpper(format) + "end"))
		got, err := packagedDigest(raw, format)
		if err != nil || got != fmt.Sprintf("%x", expected) {
			t.Fatal(got, err)
		}
	}
	if _, err := packagedDigest([]byte("unrelated"), "rpm"); err == nil {
		t.Fatal("missing marker accepted")
	}
	if _, err := packagedDigest(bytes.Repeat(raw, 2), "rpm"); err == nil {
		t.Fatal("ambiguous marker accepted")
	}
}
func TestLinuxControlRejectsMaintainerScripts(t *testing.T) {
	for _, tc := range []struct {
		name    string
		members map[string]string
	}{
		{"valid", map[string]string{"control": "Package: fixture\n", "md5sums": ""}},
		{"unexpected postinst", map[string]string{"control": "Package: fixture\n", "md5sums": "", "postinst": "#!/bin/sh\n"}},
		{"unexpected prerm", map[string]string{"control": "Package: fixture\n", "md5sums": "", "prerm": "#!/bin/sh\n"}},
		{"missing md5sums", map[string]string{"control": "Package: fixture\n"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			var data bytes.Buffer
			w := tar.NewWriter(&data)
			for name, body := range tc.members {
				if err := w.WriteHeader(&tar.Header{Name: "./" + name, Mode: 0644, Size: int64(len(body))}); err != nil {
					t.Fatal(err)
				}
				if _, err := w.Write([]byte(body)); err != nil {
					t.Fatal(err)
				}
			}
			if err := w.Close(); err != nil {
				t.Fatal(err)
			}
			if err := inspectLinuxControl(&data); (err == nil) != (tc.name == "valid") {
				t.Fatalf("unexpected verdict: %v", err)
			}
		})
	}
}
