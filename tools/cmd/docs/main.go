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

type Locale struct{ Code, Name, Author, Intro, Private, Download, Platform, Architecture, Package, Status, Mac, Android, Windows, Linux, Compatibility, Install, MacInstall, AndroidInstall, WindowsInstall, LinuxInstall, Usage, UsageText, Screenshots, ScreenshotNote, Privacy, PrivacyText, Retention, External, Security, SignatureText, Helper, Trust, Source, LicenseText, Help, HelpText, Technical, Changelog, ReleaseUpdate string }
type View struct {
	Locale
	Root, Langbar, Release, SourceURL string
}

const guide = `<p align="center"><img src="{{.Root}}docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

{{.Langbar}}

{{.Author}}

{{.Intro}}

**0.1.13** · [{{.Download}}](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

{{.Private}}

## {{.Download}}

| {{.Platform}} | {{.Architecture}} | {{.Package}} | {{.Status}} |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG]({{.Release}}OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP]({{.Release}}OpenGodAI-FreeVPN-macOS-M5-Max.zip) | {{.Mac}} |
| Android | ARM64 / arm64-v8a | [APK]({{.Release}}OpenGodAI-FreeVPN-Android-arm64.apk) | {{.Android}} |
| Windows | x64 / x86_64 | [EXE]({{.Release}}OpenGodAI-FreeVPN-Windows-x64-setup.exe) | {{.Windows}} |
| Windows | ARM64 / aarch64 | [EXE]({{.Release}}OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | {{.Windows}} |
| Linux | x64 / amd64 / x86_64 | [DEB]({{.Release}}OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM]({{.Release}}OpenGodAI-FreeVPN-Linux-x64.rpm) | {{.Linux}} |
| Linux | ARM64 / aarch64 | [DEB]({{.Release}}OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM]({{.Release}}OpenGodAI-FreeVPN-Linux-arm64.rpm) | {{.Linux}} |

{{.Compatibility}}

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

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

![Linux ARM64]({{.Root}}docs/images/linux-arm64-home.png)

<p><img src="{{.Root}}docs/images/android-nodes.png" width="300" alt="{{.Screenshots}} · Android"> <img src="{{.Root}}docs/images/android-updates.png" width="300" alt="{{.Screenshots}} · Android"></p>

## {{.Privacy}}

{{.PrivacyText}}

{{.Retention}}

{{.External}}

[{{.Privacy}}]({{.Root}}docs/i18n/{{.Code}}/PRIVACY.md)

## {{.Security}}

{{.SignatureText}}

{{.Trust}}

[{{.Security}}]({{.Root}}docs/i18n/{{.Code}}/SECURITY.md)

## {{.Source}}

{{.LicenseText}}

[AGPL-3.0-only]({{.Root}}LICENSE) · [NOTICE]({{.Root}}NOTICE) · [{{.Source}}]({{.SourceURL}}) · [{{.Changelog}}]({{.Root}}docs/i18n/{{.Code}}/CHANGELOG.md)

## {{.Help}}

{{.HelpText}}

[{{.Technical}}]({{.Root}}docs/DEVELOPMENT.md)
`
const privacy = `# {{.Privacy}}

{{.Langbar}}

{{.Author}}

**OpenGodAI FreeVPN 0.1.12+** · [{{.Download}}](README.md)

{{.PrivacyText}}

{{.Retention}}

{{.External}}

{{.HelpText}}

[{{.Security}}](SECURITY.md) · [{{.Source}}]({{.Root}}LICENSE)
`
const security = `# {{.Security}}

{{.Langbar}}

{{.Author}}

{{.SignatureText}}

` + "```text\n29B7C42691EC31F7B444B386FE6CE9E95925240A\n```\n\n```sh\ngpg --import release-key.asc\ngpg --fingerprint 29B7C42691EC31F7B444B386FE6CE9E95925240A\ngpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt\ngpg --verify SHA256SUMS-platforms.txt.asc SHA256SUMS-platforms.txt\nsha256sum --check SHA256SUMS.txt\nsha256sum --check SHA256SUMS-platforms.txt\n# macOS\nshasum -a 256 --check SHA256SUMS.txt\nshasum -a 256 --check SHA256SUMS-platforms.txt\n\n# RPM\nsudo rpm --import release-key.asc\nrpm -Kv OpenGodAI-FreeVPN-Linux-arm64.rpm\nrpm -Kv OpenGodAI-FreeVPN-Linux-x64.rpm\n```\n" + `
{{.Trust}}

{{.Helper}}

` + "```text\n/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app\n/private/etc/sudoers.d/opengodai-freevpn\n```\n" + `
{{.HelpText}}

[{{.Privacy}}](PRIVACY.md) · [{{.Download}}](README.md)
`

func main() {
	root := flag.String("root", "..", "repository root")
	check := flag.Bool("check", false, "validate generated files without writing")
	flag.Parse()
	b, e := os.ReadFile(filepath.Join(*root, "docs/i18n/catalog.json"))
	if e != nil {
		panic(e)
	}
	var locales []Locale
	if e = json.Unmarshal(b, &locales); e != nil {
		panic(e)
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
		raw, _ := json.Marshal(l)
		var fields map[string]string
		json.Unmarshal(raw, &fields)
		for k, v := range fields {
			if strings.TrimSpace(v) == "" {
				panic("missing translation: " + l.Code + "/" + k)
			}
		}
		for _, kind := range []string{"README", "PRIVACY", "SECURITY", "CHANGELOG"} {
			base := "../../../"
			var links []string
			for _, other := range locales {
				links = append(links, fmt.Sprintf("[%s](%sdocs/i18n/%s/%s.md)", other.Name, base, other.Code, kind))
			}
			v := View{l, base, strings.Join(links, " · "), "https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/", "https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz"}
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
			if kind == "README" && l.Code == "zh-CN" {
				v.Root = ""
				links = nil
				for _, other := range locales {
					links = append(links, fmt.Sprintf("[%s](docs/i18n/%s/README.md)", other.Name, other.Code))
				}
				v.Langbar = strings.Join(links, " · ")
				render(filepath.Join(*root, "README.md"), v)
			}
		}
	}
	if *check {
		for _, name := range []string{"logo.png", "linux-arm64-home.png", "android-nodes.png", "android-updates.png"} {
			b, err := os.ReadFile(filepath.Join(*root, "docs/images", name))
			if err != nil {
				panic(err)
			}
			if _, err = png.DecodeConfig(bytes.NewReader(b)); err != nil {
				panic(err)
			}
		}
	}
	fmt.Println("Nine UI-aligned languages validated; README, privacy, security and changelog guides synchronized.")
}

func validateLinks(path string, body []byte) {
	patterns := []string{`\]\(([^)]+)\)`, `src="([^"]+)"`}
	for _, pattern := range patterns {
		for _, match := range regexp.MustCompile(pattern).FindAllSubmatch(body, -1) {
			target := string(match[1])
			if strings.Contains(target, "://") || strings.HasPrefix(target, "#") {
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

## 0.1.13 · 2026-11-20

{{.ReleaseUpdate}}

| {{.Platform}} | {{.Package}} | {{.Status}} |
| --- | --- | --- |
| Windows ARM64 | [EXE]({{.Release}}OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | {{.Windows}} |
| Linux ARM64 | [RPM]({{.Release}}OpenGodAI-FreeVPN-Linux-arm64.rpm) | {{.Linux}} |
| Linux x64 | [RPM]({{.Release}}OpenGodAI-FreeVPN-Linux-x64.rpm) | {{.Linux}} |

{{.Compatibility}}

{{.SignatureText}}

[{{.Download}}](README.md) · [{{.Privacy}}](PRIVACY.md) · [{{.Security}}](SECURITY.md) · [{{.Source}}]({{.SourceURL}})
`
