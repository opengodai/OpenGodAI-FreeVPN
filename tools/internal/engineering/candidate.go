package engineering

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"slices"
)

type builder struct{ platform, arch string }

var targets = map[builder][]string{
	{"darwin", "arm64"}:  {"OpenGodAI-FreeVPN-macOS-arm64.dmg", "OpenGodAI-FreeVPN-macOS-arm64.zip"},
	{"android", "arm64"}: {"OpenGodAI-FreeVPN-Android-arm64.apk"},
	{"windows", "amd64"}: {"OpenGodAI-FreeVPN-Windows-x64-setup.exe"},
	{"windows", "arm64"}: {"OpenGodAI-FreeVPN-Windows-arm64-setup.exe"},
	{"linux", "amd64"}:   {"OpenGodAI-FreeVPN-Linux-x64.deb", "OpenGodAI-FreeVPN-Linux-x64.rpm"},
	{"linux", "arm64"}:   {"OpenGodAI-FreeVPN-Linux-arm64.deb", "OpenGodAI-FreeVPN-Linux-arm64.rpm"},
}

var releaseDocuments = []string{"RELEASE-NOTES.md", "LICENSE", "NOTICE", "COPYRIGHT", "AUTHORS.md", "TERMS.md", "PRIVACY.md", "SECURITY.md", "README.md", "CHANGELOG.md"}
var verificationFiles = []string{"release-key.asc", "windows-certificate.pem", "android-release.pem", "android-certificates.json"}
var deliveryMetadata = []string{"provenance.json", "provenance.json.asc", "SHA256SUMS.txt", "SHA256SUMS.txt.asc"}
var releaseEpoch = regexp.MustCompile(`^[1-9][0-9]*$`)
var sha256Pattern = regexp.MustCompile(`^[a-f0-9]{64}$`)

func formalFiles(version string) []string {
	files := []string{"build-records.json", "OpenGodAI-FreeVPN-Source-" + version + ".tar.gz"}
	files = append(files, releaseDocuments...)
	files = append(files, verificationFiles...)
	for _, names := range targets {
		files = append(files, names...)
	}
	return files
}

func allowedReleaseFile(name, version string) bool {
	return slices.Contains(formalFiles(version), name)
}

// Validate metadata before using any field as a filename or accepting a transfer.
func validateReceipt(r Receipt, i Identity, profile string, portable bool) error {
	names, ok := targets[builder{r.Platform, r.Arch}]
	if !ok || len(names) != len(r.Artifacts) {
		return errors.New("invalid builder or incomplete installer set")
	}
	if r.Identity != i || r.Dirty || r.Profile != profile || (profile != "development" && profile != "formal") {
		return errors.New("build receipt source or profile mismatch")
	}
	if portable && len(r.Paths) > 0 {
		return errors.New("portable receipt contains builder paths")
	}
	if !portable && len(r.Paths) != len(names) {
		return errors.New("incomplete builder paths")
	}
	seen := map[string]bool{}
	for _, a := range r.Artifacts {
		if !slices.Contains(names, a.File) || seen[a.File] || a.Platform != r.Platform || a.Arch != r.Arch || a.BuildID != i.BuildID || a.Size <= 0 || !sha256Pattern.MatchString(a.SHA256) {
			return fmt.Errorf("invalid installer receipt for %s/%s", r.Platform, r.Arch)
		}
		if !portable && !filepath.IsAbs(r.Paths[a.File]) {
			return errors.New("installer path must be absolute")
		}
		seen[a.File] = true
	}
	return nil
}

func (r Receipt) filename() string { return r.Platform + "-" + r.Arch + ".json" }

// verify has already checked all payload bytes. Check the complete set in
// both directions so an unlisted file cannot be included by a later signer.
func formalRecords(dir string, m Manifest) error {
	if m.Profile != "formal" || m.Dirty || len(m.Commit) != 40 || m.BuildID != m.Version+"+"+m.Commit[:12] || !releaseEpoch.MatchString(m.SourceEpoch) {
		return errors.New("invalid formal source identity")
	}
	payload := make(map[string]Artifact)
	for _, a := range m.Artifacts {
		payload[a.File] = a
	}
	required := formalFiles(m.Version)
	if len(required) != len(payload) {
		return errors.New("formal payload must include every installer, source, record, document and verification file")
	}
	for _, name := range required {
		if payload[name].Size <= 0 {
			return fmt.Errorf("missing or empty formal artifact: %s", name)
		}
	}
	entries, err := os.ReadDir(dir)
	if err != nil {
		return err
	}
	for _, entry := range entries {
		if !entry.Type().IsRegular() || (payload[entry.Name()].File == "" && !slices.Contains(deliveryMetadata, entry.Name())) {
			return fmt.Errorf("unexpected delivery entry: %s", entry.Name())
		}
	}
	b, err := read(filepath.Join(dir, "build-records.json"))
	if err != nil {
		return err
	}
	var records []Receipt
	if err = json.Unmarshal(b, &records); err != nil {
		return err
	}
	if len(records) != len(targets) {
		return errors.New("formal delivery requires exactly one receipt per builder")
	}
	seen := map[builder]bool{}
	for _, r := range records {
		if err = validateReceipt(r, m.Identity, "formal", true); err != nil {
			return err
		}
		key := builder{r.Platform, r.Arch}
		if seen[key] {
			return fmt.Errorf("duplicate builder: %s", r.filename())
		}
		seen[key] = true
		for _, a := range r.Artifacts {
			actual := payload[a.File]
			if a.SHA256 != actual.SHA256 || a.Size != actual.Size || (actual.Platform != "" && actual.Platform != a.Platform) || (actual.Arch != "" && actual.Arch != a.Arch) {
				return fmt.Errorf("formal installer receipt mismatch: %s", a.File)
			}
		}
	}
	return nil
}

func loadReceipt(path string, i Identity, profile string, portable bool) (Receipt, error) {
	var r Receipt
	if _, err := safeArtifact(filepath.Dir(path), filepath.Base(path)); err != nil {
		return r, err
	}
	b, err := read(path)
	if err != nil {
		return r, err
	}
	if err = json.Unmarshal(b, &r); err != nil {
		return r, err
	}
	if profile == "" {
		profile = r.Profile
	}
	if err = validateReceipt(r, i, profile, portable); err != nil {
		return r, err
	}
	if filepath.Base(path) != r.filename() {
		return r, errors.New("receipt filename does not match builder")
	}
	return r, nil
}

func knownReceipt(name string) bool {
	for key := range targets {
		if name == key.platform+"-"+key.arch+".json" {
			return true
		}
	}
	return false
}

func readDelivery(dir string) (Manifest, error) {
	var m Manifest
	path, err := safeArtifact(dir, "provenance.json")
	if err != nil {
		return m, err
	}
	b, err := read(path)
	if err != nil {
		return m, err
	}
	if err = json.Unmarshal(b, &m); err != nil {
		return m, err
	}
	if err = verify(dir, m); err != nil {
		return m, err
	}
	if m.Profile == "formal" {
		err = formalRecords(dir, m)
	}
	return m, err
}

func currentFormalSource(root string, m Manifest) error {
	if m.Profile != "formal" || m.Dirty {
		return errors.New("formal release requires clean formal artifacts")
	}
	i, err := identity(root)
	if err != nil {
		return err
	}
	if i != m.Identity {
		return errors.New("publication source differs from artifact provenance")
	}
	b, err := read(filepath.Join(root, "docs/product.json"))
	if err != nil {
		return err
	}
	var product struct{ Repository string }
	if json.Unmarshal(b, &product) != nil || product.Repository != releaseRepo {
		return errors.New("unexpected publication repository")
	}
	return nil
}
