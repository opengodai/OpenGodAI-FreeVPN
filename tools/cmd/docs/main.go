// Generates the nine customer guides from one structure and an explicit translation catalog.
package main

import (
	"bytes"
	"encoding/json"
	"flag"
	"fmt"
	"image/png"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"text/template"
)

type Locale struct{ Code, Name, Author, Intro, Private, Download, Platform, Architecture, Package, Acceptance, Connection, Workbench, Settings, Install, MacInstall, AndroidInstall, WindowsInstall, LinuxInstall, Usage, UsageText, Screenshots, ScreenshotNote, Privacy, PrivacyText, Retention, External, Security, Source, LicenseText, Help, HelpText, Changelog, ReleaseUpdate, Contact, DeveloperStatement, Features, FeaturesText, DevelopmentNote, MacArchitecture, Terms, EffectiveDate, VersionLabel string }
type Legal struct {
	LocaleCode                                       string `json:"code"`
	PrivacyBody, SecurityBody, AuthorBody, TermsBody string
}
type View struct {
	Locale
	Legal
	Root, Langbar, Release, SourceURL, Version               string
	MacVersion, WindowsVersion, LinuxVersion, AndroidVersion string
	MacRelease, WindowsRelease, LinuxRelease, AndroidRelease string
	ContactEmail, CopyrightLine                              string
	ReleaseDate, PolicyDate                                  string
}

const guide = `<p align="center"><img src="{{.Root}}docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

{{.Langbar}}

{{.Author}}

{{.Intro}}

**{{.Version}}** · [{{.Download}}](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

{{.Private}}

## {{.Features}}

{{.DevelopmentNote}}

{{.FeaturesText}}

## {{.Download}}

| {{.Platform}} | {{.Architecture}} | {{.VersionLabel}} | {{.Package}} |
| --- | --- | --- | --- |
| macOS | {{.MacArchitecture}} | {{.MacVersion}} | [DMG]({{.MacRelease}}OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP]({{.MacRelease}}OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | {{.AndroidVersion}} | [APK]({{.AndroidRelease}}OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | {{.WindowsVersion}} | [EXE]({{.WindowsRelease}}OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | {{.WindowsVersion}} | [EXE]({{.WindowsRelease}}OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | {{.LinuxVersion}} | [DEB]({{.LinuxRelease}}OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM]({{.LinuxRelease}}OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | {{.LinuxVersion}} | [DEB]({{.LinuxRelease}}OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM]({{.LinuxRelease}}OpenGodAI-FreeVPN-Linux-arm64.rpm) |

{{.Acceptance}}

## {{.Install}}

**macOS:** {{.MacInstall}}

**Android:** {{.AndroidInstall}}

**Windows:** {{.WindowsInstall}}

**Linux:** {{.LinuxInstall}}

` + "```sh\n# x64\nsudo apt install ./OpenGodAI-FreeVPN-Linux-x64.deb\n# ARM64\nsudo apt install ./OpenGodAI-FreeVPN-Linux-arm64.deb\n\n# RPM: x64\nsudo dnf install ./OpenGodAI-FreeVPN-Linux-x64.rpm\n# RPM: ARM64\nsudo dnf install ./OpenGodAI-FreeVPN-Linux-arm64.rpm\n```\n" + `
## {{.Usage}}

{{.UsageText}}

## {{.Screenshots}}

{{.ScreenshotNote}}

<table><tr><th>{{.Connection}}</th><th>{{.Workbench}}</th><th>{{.Settings}}</th></tr><tr><td><img src="{{.Root}}docs/images/connection.png" width="260" alt="{{.Connection}}"></td><td><img src="{{.Root}}docs/images/workbench.png" width="260" alt="{{.Workbench}}"></td><td><img src="{{.Root}}docs/images/settings.png" width="260" alt="{{.Settings}}"></td></tr></table>

## {{.Privacy}}

{{.PrivacyText}}

{{.Retention}}

{{.External}}

[{{.Privacy}}]({{.Root}}docs/i18n/{{.Code}}/PRIVACY.md)

## {{.Source}}

{{.LicenseText}}

[AGPL-3.0-only]({{.Root}}LICENSE) · [NOTICE]({{.Root}}NOTICE) · [{{.Source}}]({{.SourceURL}}) · [{{.Changelog}}]({{.Root}}docs/i18n/{{.Code}}/CHANGELOG.md)

## {{.Help}}

{{.HelpText}}

{{.Contact}}: [{{.ContactEmail}}](mailto:{{.ContactEmail}})

{{.CopyrightLine}} · [{{.DeveloperStatement}}]({{.Root}}docs/i18n/{{.Code}}/AUTHORS.md) · [{{.Terms}}]({{.Root}}docs/i18n/{{.Code}}/TERMS.md)
`
const privacy = `# {{.Privacy}}

{{.Langbar}}

{{.Author}}

**OpenGodAI FreeVPN {{.Version}}** · [{{.Download}}](README.md)

{{.EffectiveDate}}: {{.PolicyDate}}

{{.PrivacyBody}}

{{.Contact}}: [{{.ContactEmail}}](mailto:{{.ContactEmail}})

{{.CopyrightLine}}

[{{.Security}}](SECURITY.md) · [{{.Terms}}](TERMS.md) · [{{.DeveloperStatement}}](AUTHORS.md)
`
const security = `# {{.Security}}

{{.Langbar}}

{{.Author}}

{{.EffectiveDate}}: {{.PolicyDate}}

{{.SecurityBody}}

{{.Contact}}: [{{.ContactEmail}}](mailto:{{.ContactEmail}})

{{.CopyrightLine}}

[{{.Privacy}}](PRIVACY.md) · [{{.Download}}](README.md)
`

const authors = `# {{.DeveloperStatement}}

{{.Langbar}}

{{.Author}}

{{.CopyrightLine}}

{{.EffectiveDate}}: {{.PolicyDate}}

{{.AuthorBody}}

{{.Contact}}: [{{.ContactEmail}}](mailto:{{.ContactEmail}})

{{.LicenseText}}

[AGPL-3.0-only]({{.Root}}LICENSE) · [NOTICE]({{.Root}}NOTICE) · [COPYRIGHT]({{.Root}}COPYRIGHT) · [{{.Terms}}](TERMS.md) · [{{.Download}}](README.md)
`
const terms = `# {{.Terms}}

{{.Langbar}}

{{.Author}}

{{.EffectiveDate}}: {{.PolicyDate}}

{{.TermsBody}}

{{.Contact}}: [{{.ContactEmail}}](mailto:{{.ContactEmail}})

{{.CopyrightLine}} · [{{.Privacy}}](PRIVACY.md) · [{{.DeveloperStatement}}](AUTHORS.md) · [AGPL-3.0-only]({{.Root}}LICENSE)
`

func main() {
	root := flag.String("root", "..", "repository root")
	check := flag.Bool("check", false, "validate generated files without writing")
	flag.Parse()
	var product struct {
		Version, Repository, SourceArchive, Developer, ContactEmail, Copyright, ReleaseDate, PolicyDate string
		PlatformVersions                                                                                map[string]string
	}
	productData, err := os.ReadFile(filepath.Join(*root, "docs/product.json"))
	if err != nil {
		panic(err)
	}
	if err = json.Unmarshal(productData, &product); err != nil {
		panic(err)
	}
	if product.Version == "" || product.Repository == "" || product.SourceArchive == "" || product.Developer == "" || product.ContactEmail == "" || product.Copyright == "" {
		panic("incomplete product metadata")
	}
	b, e := os.ReadFile(filepath.Join(*root, "docs/i18n/catalog.json"))
	if e != nil {
		panic(e)
	}
	var locales []Locale
	if e = json.Unmarshal(b, &locales); e != nil {
		panic(e)
	}
	b, e = os.ReadFile(filepath.Join(*root, "docs/i18n/legal.json"))
	if e != nil {
		panic(e)
	}
	var legal []Legal
	if e = json.Unmarshal(b, &legal); e != nil {
		panic(e)
	}
	if len(legal) != 9 {
		panic("Expected nine legal translations")
	}
	policies := map[string]Legal{}
	for _, l := range legal {
		if l.PrivacyBody == "" || l.SecurityBody == "" || l.AuthorBody == "" || l.TermsBody == "" {
			panic("Incomplete legal translation: " + l.LocaleCode)
		}
		policies[l.LocaleCode] = l
	}
	if len(policies) != len(locales) {
		panic("Duplicate legal locale")
	}
	src, e := os.ReadFile(filepath.Join(*root, "crates/ui/src/i18n.rs"))
	if e != nil {
		panic(e)
	}
	part := strings.Split(strings.Split(string(src), "pub fn code(self)")[1], "pub fn web_locale")[0]
	codes := regexp.MustCompile(`Self::\w+\s*=>\s*"([^"]+)"`).FindAllStringSubmatch(part, -1)
	if len(codes) != 9 || len(locales) != 9 {
		panic("language count differs from UI")
	}
	for i, l := range locales {
		if l.Code != codes[i][1] {
			panic("locale order differs from UI")
		}
	}
	for _, l := range locales {
		if _, ok := policies[l.Code]; !ok {
			panic("Missing legal locale: " + l.Code)
		}
		raw, _ := json.Marshal(l)
		var fields map[string]string
		json.Unmarshal(raw, &fields)
		for k, v := range fields {
			if strings.TrimSpace(v) == "" {
				panic("missing translation: " + l.Code + "/" + k)
			}
		}
		for _, kind := range []string{"README", "PRIVACY", "SECURITY", "CHANGELOG", "AUTHORS", "TERMS"} {
			base := "../../../"
			var links []string
			for _, other := range locales {
				links = append(links, fmt.Sprintf("[%s](%sdocs/i18n/%s/%s.md)", other.Name, base, other.Code, kind))
			}
			release := "https://github.com/" + product.Repository + "/releases/download/v" + product.Version + "/"
			v := View{Locale: l, Legal: policies[l.Code], Root: base, Langbar: strings.Join(links, " · "), Release: release, SourceURL: "https://github.com/" + product.Repository + "/tree/main", Version: product.Version, ContactEmail: product.ContactEmail, CopyrightLine: product.Copyright, ReleaseDate: product.ReleaseDate, PolicyDate: product.PolicyDate}
			platformRelease := func(platform string) string {
				version := product.PlatformVersions[platform]
				if version == "" {
					version = product.Version
				}
				return "https://github.com/" + product.Repository + "/releases/download/v" + version + "/"
			}
			v.MacVersion = product.PlatformVersions["macOS"]
			v.WindowsVersion = product.PlatformVersions["Windows"]
			v.LinuxVersion = product.PlatformVersions["Linux"]
			v.AndroidVersion = product.PlatformVersions["Android"]
			v.MacRelease = platformRelease("macOS")
			v.WindowsRelease = platformRelease("Windows")
			v.LinuxRelease = platformRelease("Linux")
			v.AndroidRelease = platformRelease("Android")
			body := guide
			if kind == "PRIVACY" {
				body = privacy
			}
			if kind == "SECURITY" {
				body = security
			}
			if kind == "CHANGELOG" {
				body = changelog
			}
			if kind == "AUTHORS" {
				body = authors
			}
			if kind == "TERMS" {
				body = terms
			}
			render := func(path string, data View) {
				var out bytes.Buffer
				t := template.Must(template.New(kind).Parse(body))
				if e = t.Execute(&out, data); e != nil {
					panic(e)
				}
				if *check {
					existing, err := os.ReadFile(path)
					if err != nil || !bytes.Equal(existing, out.Bytes()) {
						panic("outdated generated guide: " + path)
					}
					validateLinks(path, existing)
				} else {
					os.MkdirAll(filepath.Dir(path), 0755)
					if e = os.WriteFile(path, out.Bytes(), 0644); e != nil {
						panic(e)
					}
				}
			}
			render(filepath.Join(*root, "docs/i18n", l.Code, kind+".md"), v)
			if l.Code == "zh-CN" {
				v.Root = ""
				links = nil
				for _, other := range locales {
					links = append(links, fmt.Sprintf("[%s](docs/i18n/%s/%s.md)", other.Name, other.Code, kind))
				}
				v.Langbar = strings.Join(links, " · ")
				render(filepath.Join(*root, kind+".md"), v)
			}
		}
	}
	if *check {
		for _, name := range []string{"logo.png", "connection.png", "workbench.png", "settings.png"} {
			b, err := os.ReadFile(filepath.Join(*root, "docs/images", name))
			if err != nil {
				panic(err)
			}
			if _, err = png.DecodeConfig(bytes.NewReader(b)); err != nil {
				panic(err)
			}
		}
	}
	fmt.Println("Nine UI-aligned languages validated; README, privacy, security, changelog and developer statements synchronized.")
}

func validateLinks(path string, body []byte) {
	patterns := []string{`\]\(([^)]+)\)`, `src="([^"]+)"`}
	for _, pattern := range patterns {
		for _, match := range regexp.MustCompile(pattern).FindAllSubmatch(body, -1) {
			target := string(match[1])
			if strings.Contains(target, "://") || strings.HasPrefix(target, "#") || strings.HasPrefix(target, "mailto:") {
				continue
			}
			target = strings.Split(target, "#")[0]
			if _, err := os.Stat(filepath.Join(filepath.Dir(path), target)); err != nil {
				panic(fmt.Sprintf("broken link in %s: %s", path, target))
			}
		}
	}
}

const changelog = `# {{.Changelog}}

{{.Langbar}}

{{.Author}}

{{.CopyrightLine}} · {{.Contact}}: [{{.ContactEmail}}](mailto:{{.ContactEmail}})

## {{.Features}}

{{.DevelopmentNote}}

{{.FeaturesText}}

## {{.Version}} · {{.ReleaseDate}}

{{.ReleaseUpdate}}

| {{.Platform}} | {{.Package}} |
| --- | --- |
| macOS ARM64 | [DMG]({{.MacRelease}}OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP]({{.MacRelease}}OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK]({{.AndroidRelease}}OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE]({{.WindowsRelease}}OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE]({{.WindowsRelease}}OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB]({{.LinuxRelease}}OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM]({{.LinuxRelease}}OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB]({{.LinuxRelease}}OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM]({{.LinuxRelease}}OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[{{.Download}}](README.md) · [{{.Privacy}}](PRIVACY.md) · [{{.Security}}](SECURITY.md) · [{{.Source}}]({{.SourceURL}})
`
