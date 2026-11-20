// Fetch official Tor Browser artifacts and stage verified resources for native builds.
package main

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"github.com/ProtonMail/go-crypto/openpgp"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"time"
)

const fingerprint = "EF6E286DDA85EA2A4BA7DE684E2C6E8793298290"

type release struct {
	Binary  string `json:"binary"`
	Sig     string `json:"sig"`
	Version string `json:"version"`
}

var client = &http.Client{Timeout: 20 * time.Minute}

func get(url string) ([]byte, error) {
	r, e := client.Get(url)
	if e != nil {
		return nil, e
	}
	defer r.Body.Close()
	if r.StatusCode != 200 {
		return nil, fmt.Errorf("official download returned %d: %s", r.StatusCode, url)
	}
	return io.ReadAll(io.LimitReader(r.Body, 8<<20))
}
func download(url, path string) error {
	if !strings.HasPrefix(url, "https://dist.torproject.org/torbrowser/") {
		return errors.New("unexpected official artifact URL")
	}
	r, e := client.Get(url)
	if e != nil {
		return e
	}
	defer r.Body.Close()
	if r.StatusCode != 200 {
		return fmt.Errorf("download returned %d", r.StatusCode)
	}
	f, e := os.Create(path + ".part")
	if e != nil {
		return e
	}
	_, e = io.Copy(f, io.LimitReader(r.Body, 1<<30))
	c := f.Close()
	if e != nil {
		return e
	}
	if c != nil {
		return c
	}
	return os.Rename(path+".part", path)
}
func run(name string, args ...string) error {
	c := exec.Command(name, args...)
	c.Stdout = os.Stdout
	c.Stderr = os.Stderr
	return c.Run()
}
func verify(path string, sig []byte) error {
	key, e := get("https://keys.openpgp.org/vks/v1/by-fingerprint/" + fingerprint)
	if e != nil {
		return e
	}
	ring, e := openpgp.ReadArmoredKeyRing(strings.NewReader(string(key)))
	if e != nil {
		return e
	}
	if len(ring) != 1 || strings.ToUpper(hex.EncodeToString(ring[0].PrimaryKey.Fingerprint)) != fingerprint {
		return errors.New("unexpected Tor Browser signing key")
	}
	f, e := os.Open(path)
	if e != nil {
		return e
	}
	defer f.Close()
	_, e = openpgp.CheckArmoredDetachedSignature(ring, f, strings.NewReader(string(sig)), nil)
	return e
}
func sum(path string) (string, error) {
	f, e := os.Open(path)
	if e != nil {
		return "", e
	}
	defer f.Close()
	h := sha256.New()
	_, e = io.Copy(h, f)
	return hex.EncodeToString(h.Sum(nil)), e
}
func main() {
	platform := flag.String("platform", "macos", "macos or android-aarch64")
	root := flag.String("root", "../..", "project root")
	flag.Parse()
	if e := stage(*root, *platform); e != nil {
		fmt.Fprintln(os.Stderr, e)
		os.Exit(1)
	}
}
func stage(root, platform string) error {
	if platform != "macos" && platform != "android-aarch64" && platform != "windows-x86_64" {
		return errors.New("unsupported Tor Browser platform")
	}
	root, _ = filepath.Abs(root)
	base := filepath.Join(root, "artifacts", "tor")
	cache := filepath.Join(base, "downloads")
	if e := os.MkdirAll(cache, 0755); e != nil {
		return e
	}
	meta, e := get("https://aus1.torproject.org/torbrowser/update_3/release/download-" + platform + ".json")
	if e != nil {
		return e
	}
	var r release
	if e = json.Unmarshal(meta, &r); e != nil {
		return e
	}
	if r.Version == "" {
		return errors.New("empty official version")
	}
	fmt.Printf("Official Tor Browser %s (%s)\n", r.Version, platform)
	dir := filepath.Join(base, "android", "tor")
	if platform == "macos" {
		dir = filepath.Join(base, "macos")
	}
	if platform == "windows-x86_64" {
		dir = filepath.Join(base, "windows-x64")
	}
	if e = os.MkdirAll(dir, 0755); e != nil {
		return e
	}
	manifest := map[string]any{"version": r.Version, "platform": platform, "source": r.Binary, "signingKey": fingerprint, "verifiedAt": time.Now().UTC().Format(time.RFC3339)}
	if platform == "macos" {
		// Reuse an already-installed, current official signed application without changing it.
		installed := "/Applications/Tor Browser.app"
		version, err := exec.Command("/usr/libexec/PlistBuddy", "-c", "Print CFBundleShortVersionString", filepath.Join(installed, "Contents/Info.plist")).Output()
		var source = installed
		requirement := `=anchor apple generic and identifier "org.torproject.torbrowser" and certificate leaf[subject.OU] = "MADPSAYN6T"`
		if err != nil || strings.TrimSpace(string(version)) != r.Version {
			file := filepath.Join(cache, filepath.Base(r.Binary))
			if e = download(r.Binary, file); e != nil {
				return e
			}
			sig, e := get(r.Sig)
			if e != nil {
				return e
			}
			if e = verify(file, sig); e != nil {
				return fmt.Errorf("official Tor signature: %w", e)
			}
			mount := filepath.Join(cache, "mounted-tor")
			if e = os.MkdirAll(mount, 0755); e != nil {
				return e
			}
			if e = run("/usr/bin/hdiutil", "attach", "-readonly", "-nobrowse", "-mountpoint", mount, file); e != nil {
				return e
			}
			defer run("/usr/bin/hdiutil", "detach", mount)
			source = filepath.Join(mount, "Tor Browser.app")
		}
		if e = run("/usr/bin/codesign", "--verify", "--deep", "--strict", "-R", requirement, source); e != nil {
			return e
		}
		target := filepath.Join(dir, "Tor Browser.app")
		if _, e = os.Stat(target); e == nil {
			if e = os.RemoveAll(target); e != nil {
				return e
			}
		}
		if e = run("/usr/bin/ditto", source, target); e != nil {
			return e
		}
		if e = run("/usr/bin/codesign", "--verify", "--deep", "--strict", "-R", requirement, target); e != nil {
			return e
		}
		manifest["verification"] = "Apple Developer ID: The Tor Project, Inc (MADPSAYN6T); official current version"
	} else if platform == "windows-x86_64" {
		file := filepath.Join(cache, filepath.Base(r.Binary))
		if _, err := os.Stat(file); err != nil {
			if e = download(r.Binary, file); e != nil {
				return e
			}
		}
		sig, err := get(r.Sig)
		if err != nil {
			return err
		}
		if e = verify(file, sig); e != nil {
			return fmt.Errorf("official Tor signature: %w", e)
		}
		extractor := "7zz"
		if _, err := exec.LookPath(extractor); err != nil {
			extractor = "7z"
		}
		if e = run(extractor, "x", "-y", "-o"+dir, file); e != nil {
			return e
		}
		manifest["sha256"], e = sum(file)
		if e != nil {
			return e
		}
		manifest["verification"] = "Tor Browser Developers OpenPGP signature; unmodified official portable files"
	} else {
		file := filepath.Join(cache, filepath.Base(r.Binary))
		if _, err := os.Stat(file); err != nil {
			if e = download(r.Binary, file); e != nil {
				return e
			}
		}
		sig, e := get(r.Sig)
		if e != nil {
			return e
		}
		if e = verify(file, sig); e != nil {
			return fmt.Errorf("official Tor signature: %w", e)
		}
		sdk := os.Getenv("ANDROID_HOME")
		if sdk == "" {
			sdk = "/private/tmp/ai-free-vpn-android-toolchain/sdk"
		}
		signers, e := filepath.Glob(filepath.Join(sdk, "build-tools", "*", "apksigner"))
		if e != nil || len(signers) == 0 {
			return errors.New("Android apksigner required")
		}
		c := exec.Command(signers[len(signers)-1], "verify", "--print-certs", file)
		if os.Getenv("JAVA_HOME") == "" {
			c.Env = append(os.Environ(), "JAVA_HOME=/private/tmp/ai-free-vpn-android-toolchain/jdk-27.0.1.0.2+1/Contents/Home")
		}
		out, e := c.CombinedOutput()
		if e != nil {
			return fmt.Errorf("APK signature verification failed: %s", out)
		}
		cert := regexp.MustCompile(`certificate SHA-256 digest: ([a-fA-F0-9]{64})`).FindSubmatch(out)
		if len(cert) != 2 {
			return errors.New("APK signer digest missing")
		}
		manifest["apkSignerSha256"] = strings.ToLower(string(cert[1]))
		digest, e := sum(file)
		if e != nil {
			return e
		}
		manifest["sha256"] = digest
		manifest["verification"] = "Tor Browser Developers OpenPGP signature and Android APK signing certificate"
		dst, e := os.Create(filepath.Join(dir, "tor-browser.apk"))
		if e != nil {
			return e
		}
		src, e := os.Open(file)
		if e != nil {
			dst.Close()
			return e
		}
		_, e = io.Copy(dst, src)
		src.Close()
		dst.Close()
		if e != nil {
			return e
		}
	}
	body, e := json.MarshalIndent(manifest, "", "  ")
	if e != nil {
		return e
	}
	return os.WriteFile(filepath.Join(dir, "manifest.json"), append(body, '\n'), 0644)
}
