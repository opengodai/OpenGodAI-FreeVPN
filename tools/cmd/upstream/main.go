// Fetches unmodified XTLS releases, checks GitHub's published SHA-256, and
// extracts only the expected executable, data and license files.
package main

import (
	"archive/zip"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"time"
)

type asset struct {
	Name   string `json:"name"`
	URL    string `json:"browser_download_url"`
	Digest string `json:"digest"`
}
type release struct {
	Tag        string  `json:"tag_name"`
	Prerelease bool    `json:"prerelease"`
	Draft      bool    `json:"draft"`
	Assets     []asset `json:"assets"`
}

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
func run() error {
	platform := flag.String("os", runtime.GOOS, "darwin, linux or windows")
	arch := flag.String("arch", runtime.GOARCH, "amd64 or arm64")
	version := flag.String("version", "v26.12.22", "explicit official release tag, or latest")
	destination := flag.String("out", "artifacts/core", "output directory")
	flag.Parse()
	assets := map[string]string{
		"darwin/amd64": "Xray-macos-64.zip", "darwin/arm64": "Xray-macos-arm64-v8a.zip",
		"linux/amd64": "Xray-linux-64.zip", "linux/arm64": "Xray-linux-arm64-v8a.zip",
		"windows/amd64": "Xray-windows-64.zip", "windows/arm64": "Xray-windows-arm64-v8a.zip",
	}
	name, ok := assets[*platform+"/"+*arch]
	if !ok {
		return errors.New("unsupported platform")
	}
	endpoint := "https://api.github.com/repos/XTLS/Xray-core/releases/"
	if *version == "latest" {
		endpoint += "latest"
	} else {
		if strings.ContainsAny(*version, "/\\?&#") {
			return errors.New("invalid release tag")
		}
		endpoint += "tags/" + *version
	}
	client := &http.Client{Timeout: 4 * time.Minute}
	response, err := request(client, endpoint)
	if err != nil {
		return err
	}
	var info release
	err = json.NewDecoder(io.LimitReader(response.Body, 4<<20)).Decode(&info)
	response.Body.Close()
	if err != nil {
		return err
	}
	if info.Prerelease || info.Draft {
		return errors.New("refusing prerelease or draft")
	}
	var selected *asset
	for _, item := range info.Assets {
		if item.Name == name {
			copy := item
			selected = &copy
			break
		}
	}
	if selected == nil {
		return errors.New("official architecture asset missing")
	}
	expected := strings.TrimPrefix(selected.Digest, "sha256:")
	if len(expected) != 64 {
		return errors.New("missing official SHA-256 digest; refusing unchecked download")
	}
	if err = os.MkdirAll(*destination, 0755); err != nil {
		return err
	}
	archive, err := os.CreateTemp("", "ai-free-vpn-xray-*.zip")
	if err != nil {
		return err
	}
	defer os.Remove(archive.Name())
	defer archive.Close()
	response, err = request(client, selected.URL)
	if err != nil {
		return err
	}
	hash := sha256.New()
	written, err := io.Copy(io.MultiWriter(archive, hash), io.LimitReader(response.Body, (256<<20)+1))
	response.Body.Close()
	if err != nil {
		return err
	}
	if written > 256<<20 {
		return errors.New("release asset too large")
	}
	if hex.EncodeToString(hash.Sum(nil)) != expected {
		return errors.New("official archive SHA-256 mismatch")
	}
	if err = archive.Close(); err != nil {
		return err
	}
	reader, err := zip.OpenReader(archive.Name())
	if err != nil {
		return err
	}
	defer reader.Close()
	allowed := map[string]bool{"xray": true, "xray.exe": true, "geoip.dat": true, "geosite.dat": true, "LICENSE": true, "LICENSE.txt": true, "wintun.dll": true, "LICENSE-Wintun": true}
	binaryName := "xray"
	if *platform == "windows" {
		binaryName = "xray.exe"
	}
	binaryHash := ""
	wintunHash := ""
	for _, file := range reader.File {
		if !allowed[file.Name] || filepath.Base(file.Name) != file.Name {
			continue
		}
		if file.FileInfo().Mode()&os.ModeSymlink != 0 || file.UncompressedSize64 > 256<<20 {
			return errors.New("unsafe archive entry")
		}
		source, err := file.Open()
		if err != nil {
			return err
		}
		temp, err := os.CreateTemp(*destination, ".xray-*")
		if err != nil {
			source.Close()
			return err
		}
		mode := os.FileMode(0644)
		if file.Name == binaryName {
			mode = 0755
		}
		fileHash := sha256.New()
		_, copyError := io.Copy(io.MultiWriter(temp, fileHash), io.LimitReader(source, 256<<20))
		source.Close()
		if copyError == nil {
			copyError = temp.Chmod(mode)
		}
		if copyError == nil {
			copyError = temp.Sync()
		}
		closeError := temp.Close()
		if copyError != nil {
			os.Remove(temp.Name())
			return copyError
		}
		if closeError != nil {
			return closeError
		}
		if err = os.Rename(temp.Name(), filepath.Join(*destination, file.Name)); err != nil {
			return err
		}
		if file.Name == binaryName {
			binaryHash = hex.EncodeToString(fileHash.Sum(nil))
		}
		if file.Name == "wintun.dll" {
			wintunHash = hex.EncodeToString(fileHash.Sum(nil))
		}
	}
	if binaryHash == "" {
		return errors.New("official executable absent")
	}
	manifest := map[string]string{"organization": "XTLS", "repository": "Xray-core", "version": strings.TrimPrefix(info.Tag, "v"), "platform": *platform, "arch": *arch, "asset": name, "archiveSha256": expected, "sha256": binaryHash, "source": endpoint}
	if wintunHash != "" {
		manifest["wintunSha256"] = wintunHash
	}
	encoded, err := json.MarshalIndent(manifest, "", "  ")
	if err != nil {
		return err
	}
	if err = os.WriteFile(filepath.Join(*destination, "manifest.json"), append(encoded, '\n'), 0644); err != nil {
		return err
	}
	fmt.Printf("XTLS/Xray-core %s %s/%s verified and extracted\n", info.Tag, *platform, *arch)
	return nil
}

// Without a sign-in GitHub's interface answers one address only 60 times an hour, and hosted
// runners share their addresses. The token goes to the interface alone, never to a download.
func authorize(req *http.Request, token string) {
	if token != "" && req.URL.Scheme == "https" && req.URL.Host == "api.github.com" {
		req.Header.Set("Authorization", "Bearer "+token)
	}
}
func request(client *http.Client, url string) (*http.Response, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 4*time.Minute)
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		cancel()
		return nil, err
	}
	req.Header.Set("User-Agent", "AI-Free-VPN-upstream-builder/0.1")
	authorize(req, os.Getenv("GITHUB_TOKEN"))
	response, err := client.Do(req)
	if err != nil {
		cancel()
		return nil, err
	}
	if response.StatusCode != http.StatusOK {
		response.Body.Close()
		cancel()
		if response.Header.Get("X-RateLimit-Remaining") == "0" {
			return nil, fmt.Errorf("GitHub answers no more requests from this address for now (HTTP %d); GITHUB_TOKEN raises the limit", response.StatusCode)
		}
		return nil, fmt.Errorf("official download returned HTTP %d", response.StatusCode)
	}
	response.Body = &cancelReader{ReadCloser: response.Body, cancel: cancel}
	return response, nil
}

type cancelReader struct {
	io.ReadCloser
	cancel context.CancelFunc
}

func (r *cancelReader) Close() error { defer r.cancel(); return r.ReadCloser.Close() }
