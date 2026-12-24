// Checks repository presentation against the current product and published downloads.
package main

import (
	"encoding/json"
	"flag"
	"fmt"
	"image/png"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
)

type Product struct {
	Name, Version, Repository, Description, Homepage string
	Developer, ContactEmail, Copyright               string
	PolicyDate                                       string
	Platforms, Screenshots, Topics                   []string
}
type Repo struct {
	Description, Homepage string
	Private               bool
	Topics                []string
}
type Asset struct{ Name string }
type Release struct {
	TagName, Body string
	IsLatest      bool
	Assets        []Asset
}

func must(e error) {
	if e != nil {
		panic(e)
	}
}
func read(p string) []byte     { b, e := os.ReadFile(p); must(e); return b }
func decode(b []byte, out any) { must(json.Unmarshal(b, out)) }
func gh(args ...string) []byte { b, e := exec.Command("gh", args...).Output(); must(e); return b }
func require(ok bool, message string) {
	if !ok {
		panic(message)
	}
}

// Runtime implementation details stay out of customer release text. Signing
// trust, checksum verification and untested-device limits inform installation
// decisions and must remain visible, including in locally signed releases.
var internal = regexp.MustCompile(`(?i)\b(Rust|Tauri|Leptos|WebAssembly|Xray|Wintun|Ed25519)\b|正在构建|权限助手`)

func links(path string, b []byte) {
	require(!regexp.MustCompile(`\[\]\(`).Match(b), "Empty link label: "+path)
	for _, pattern := range []string{`\]\(([^)]+)\)`, `src="([^"]+)"`} {
		for _, m := range regexp.MustCompile(pattern).FindAllSubmatch(b, -1) {
			target := string(m[1])
			if strings.Contains(target, "://") || strings.HasPrefix(target, "#") || strings.HasPrefix(target, "mailto:") {
				continue
			}
			target = strings.Split(target, "#")[0]
			_, e := os.Stat(filepath.Join(filepath.Dir(path), target))
			require(e == nil, "Broken link in "+path+": "+target)
		}
	}
}
func main() {
	root := flag.String("root", "..", "repository root")
	remote := flag.Bool("remote", false, "also verify GitHub metadata, releases and download links")
	flag.Parse()
	must(os.Chdir(*root))
	var p Product
	decode(read("docs/product.json"), &p)
	cargo := string(read("Cargo.toml"))
	require(strings.Contains(cargo, `version = "`+p.Version+`"`), "Product/Cargo version mismatch")
	var app struct {
		ProductName, Version string
		Bundle               struct{ ShortDescription string }
	}
	decode(read("src-tauri/tauri.conf.json"), &app)
	require(app.ProductName == p.Name && app.Version == p.Version, "Application/product identity mismatch")
	require(!internal.MatchString(app.Bundle.ShortDescription), "Bundle summary exposes internal terminology")
	require(p.Developer == "OpenGodAI" && p.ContactEmail == "OpenGodAI@gmail.com", "Developer/contact identity mismatch")
	require(strings.Contains(string(read("NOTICE")), p.ContactEmail), "NOTICE contact missing")
	require(strings.Contains(string(read("COPYRIGHT")), p.ContactEmail), "COPYRIGHT contact missing")
	customer := []string{"README.md", "PRIVACY.md", "SECURITY.md", "CHANGELOG.md", "AUTHORS.md", "TERMS.md"}
	pages := append([]string{}, customer...)
	var catalog []struct{ Code string }
	decode(read("docs/i18n/catalog.json"), &catalog)
	require(len(catalog) == 9, "Expected nine customer languages")
	var downloads []string
	for _, l := range catalog {
		for _, name := range customer {
			pages = append(pages, filepath.Join("docs/i18n", l.Code, name))
		}
	}
	for _, path := range pages {
		b := read(path)
		links(path, b)
		require(strings.Contains(string(b), p.ContactEmail), "Missing developer contact in "+path)
		require(strings.Contains(string(b), p.Copyright), "Missing project copyright in "+path)
		switch filepath.Base(path) {
		case "PRIVACY.md":
			require(strings.Count(string(b), "\n## ") == 9, "Privacy sections incomplete in "+path)
			require(strings.Contains(string(b), "proxycheck.io") && strings.Contains(string(b), "Cloudflare"), "Missing network recipients in "+path)
		case "TERMS.md":
			require(strings.Count(string(b), "\n## ") == 5, "Terms sections incomplete in "+path)
			require(strings.Contains(string(b), "AGPL-3.0-only"), "License boundary missing in "+path)
		case "AUTHORS.md", "SECURITY.md":
			require(strings.Count(string(b), "\n## ") == 4, "Statement sections incomplete in "+path)
		}
		if slices.Contains([]string{"PRIVACY.md", "TERMS.md", "AUTHORS.md", "SECURITY.md"}, filepath.Base(path)) {
			require(p.PolicyDate != "" && strings.Contains(string(b), p.PolicyDate), "Policy effective date missing in "+path)
		}
		require(!internal.Match(b), "Outdated/internal customer description in "+path)
		if filepath.Base(path) == "README.md" {
			text := string(b)
			for _, platform := range p.Platforms {
				require(strings.Contains(text, "| "+platform+" |"), "Missing platform in "+path+": "+platform)
			}
			prev := -1
			for _, name := range p.Screenshots {
				at := strings.Index(text, "docs/images/"+name)
				require(at > prev, "Screenshot order mismatch in "+path)
				prev = at
			}
			require(strings.Count(text, "<img ") == 4, "Expected logo and exactly three showcase images in "+path)
			for _, m := range regexp.MustCompile(`https://github.com/`+regexp.QuoteMeta(p.Repository)+`/releases/download/([^/]+)/([^\s)]+)`).FindAllStringSubmatch(text, -1) {
				downloads = append(downloads, m[1]+"/"+m[2])
			}
		}
	}
	width, height := 0, 0
	for _, name := range p.Screenshots {
		f, e := os.Open(filepath.Join("docs/images", name))
		must(e)
		cfg, e := png.DecodeConfig(f)
		f.Close()
		must(e)
		if width == 0 {
			width, height = cfg.Width, cfg.Height
		}
		require(cfg.Width == width && cfg.Height == height, "Screenshot dimensions differ")
	}
	for _, path := range []string{"docs/DEVELOPMENT.md", "docs/images/README.md", "native/README.md", "native/windows/README.md", "native/android/tests/README.md", "plugins/vpn/README.md"} {
		links(path, read(path))
	}
	fmt.Printf("Local presentation passed: %s %s, 9 languages, 4 platforms, 3 matching %dx%d screenshots, valid links.\n", p.Name, p.Version, width, height)
	if !*remote {
		return
	}
	var r Repo
	decode(gh("api", "repos/"+p.Repository), &r)
	require(!r.Private, "Repository visibility changed")
	require(r.Description == p.Description, "GitHub About description mismatch")
	require(r.Homepage == p.Homepage, "GitHub homepage mismatch")
	slices.Sort(r.Topics)
	slices.Sort(p.Topics)
	require(slices.Equal(r.Topics, p.Topics), "GitHub topic mismatch")
	var releases []Release
	decode(gh("release", "list", "--repo", p.Repository, "--json", "tagName,isLatest"), &releases)
	assets := map[string]bool{}
	latest := false
	for _, release := range releases {
		var details Release
		decode(gh("release", "view", release.TagName, "--repo", p.Repository, "--json", "body,assets"), &details)
		// Text of older releases stays as published.
		require(!release.IsLatest || !internal.MatchString(details.Body), "Internal release text: "+release.TagName)
		if release.IsLatest {
			require(release.TagName == "v"+p.Version, "Latest version mismatch")
			latest = true
			require(strings.Contains(details.Body, "docs/i18n/ko/README.md"), "Latest release lacks nine-language navigation")
		}
		for _, a := range details.Assets {
			assets[release.TagName+"/"+a.Name] = true
		}
	}
	require(latest, "Latest release missing")
	for _, d := range downloads {
		require(assets[d], "Download link has no release asset: "+d)
	}
	fmt.Printf("GitHub presentation passed: public repository, matching About/homepage/topics, %d release pages, every README download available.\n", len(releases))
}
