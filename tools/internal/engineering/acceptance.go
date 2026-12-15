package engineering

import (
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
)

// Private review material is never part of the public delivery directory.
// The release signer attests to a human review of these exact report digests.
type deviceReview struct {
	Platform     string          `json:"platform"`
	Architecture string          `json:"architecture"`
	SHA256       string          `json:"packageSHA256"`
	OSVersion    string          `json:"osVersion"`
	DeviceType   string          `json:"deviceType"`
	TestedAt     time.Time       `json:"testedAt"`
	Checks       map[string]bool `json:"checks"`
	ReportSHA256 string          `json:"reportSHA256"`
}
type releaseReview struct {
	SchemaVersion    int                     `json:"schemaVersion"`
	Commit           string                  `json:"sourceCommit"`
	BuildID          string                  `json:"buildId"`
	ProvenanceSHA256 string                  `json:"provenanceSHA256"`
	Repository       string                  `json:"repository"`
	Tag              string                  `json:"tag"`
	Installers       map[string]deviceReview `json:"installers"`
	Reviewer         string                  `json:"reviewer"`
	ApprovedAt       time.Time               `json:"approvedAt"`
	Approved         bool                    `json:"approvedForPublication"`
}

const releaseRepo = "opengodai/OpenGodAI-FreeVPN"

func requiredChecks(platform string) []string {
	common := []string{
		"freshInstall", "encryptedUpgrade", "encryptedRecovery", "signedUpdate", "nodeImport", "subscriptions",
		"connect", "switch", "failure", "cancel", "reconnect", "networkChange", "sleepWake", "dns", "dualStack", "networkRestored", "uninstall", "rollback",
		"startup", "memory", "cpu", "energy", "keyboardOrTouch", "nineLanguages", "privacy",
	}
	switch platform {
	case "darwin":
		return append(common, "developerId", "notarization", "separateTestMac")
	case "windows":
		return append(common, "trustedAuthenticode", "service", "elevatedRecovery")
	case "android":
		return append(common, "distributionCertificate", "vpnConsent", "background")
	case "linux":
		return append(common, "keyring", "privileges", "cleanup")
	}
	return nil
}

func reviewTemplate(dir string, m Manifest) (releaseReview, error) {
	var result releaseReview
	if m.Profile != "formal" || m.Dirty {
		return result, errors.New("review requires a formal clean candidate")
	}
	h, _, err := digest(filepath.Join(dir, "provenance.json"))
	if err != nil {
		return result, err
	}
	result = releaseReview{SchemaVersion: 1, Commit: m.Commit, BuildID: m.BuildID, ProvenanceSHA256: h, Repository: releaseRepo, Tag: "v" + m.Version, Installers: map[string]deviceReview{}}
	for key, names := range targets {
		for _, name := range names {
			checks := map[string]bool{}
			for _, check := range requiredChecks(key.platform) {
				checks[check] = false
			}
			for _, a := range m.Artifacts {
				if a.File == name {
					result.Installers[name] = deviceReview{Platform: key.platform, Architecture: key.arch, SHA256: a.SHA256, Checks: checks}
					break
				}
			}
			if _, ok := result.Installers[name]; !ok {
				return releaseReview{}, fmt.Errorf("missing installer for review: %s", name)
			}
		}
	}
	return result, nil
}

func reviewDirectory(root string, m Manifest) string {
	return filepath.Join(root, "audit/engineering/reviews", m.BuildID)
}

func validateReview(root, dir string, m Manifest, now time.Time) (string, error) {
	expected, err := reviewTemplate(dir, m)
	if err != nil {
		return "", err
	}
	private := reviewDirectory(root, m)
	file, err := safeArtifact(private, "review.json")
	if err != nil {
		return "", fmt.Errorf("private release review required: %w", err)
	}
	b, err := read(file)
	if err != nil {
		return "", err
	}
	var actual releaseReview
	if err = json.Unmarshal(b, &actual); err != nil {
		return "", err
	}
	if actual.SchemaVersion != 1 || actual.Commit != expected.Commit || actual.BuildID != expected.BuildID || actual.ProvenanceSHA256 != expected.ProvenanceSHA256 || actual.Repository != expected.Repository || actual.Tag != expected.Tag || len(actual.Installers) != len(expected.Installers) {
		return "", errors.New("release review does not match this exact candidate and destination")
	}
	epoch, err := strconv.ParseInt(m.SourceEpoch, 10, 64)
	if err != nil {
		return "", err
	}
	var problems []error
	for name, want := range expected.Installers {
		got, ok := actual.Installers[name]
		if !ok || got.Platform != want.Platform || got.Architecture != want.Architecture || got.SHA256 != want.SHA256 {
			return "", fmt.Errorf("wrong installer in review: %s", name)
		}
		if got.DeviceType != "physical" || strings.TrimSpace(got.OSVersion) == "" || got.TestedAt.Unix() < epoch || got.TestedAt.After(now) || got.TestedAt.After(actual.ApprovedAt) {
			problems = append(problems, fmt.Errorf("physical OS and test date required for %s", name))
			continue
		}
		if len(got.Checks) != len(want.Checks) {
			return "", fmt.Errorf("invalid device checklist for %s", name)
		}
		for check := range want.Checks {
			if !got.Checks[check] {
				problems = append(problems, fmt.Errorf("%s has no passing result for %s", name, check))
			}
		}
		reportPath, err := safeArtifact(private, name+".report")
		if err != nil {
			return "", err
		}
		h, size, err := digest(reportPath)
		if err != nil || size == 0 || h != got.ReportSHA256 {
			return "", fmt.Errorf("missing or changed device evidence for %s", name)
		}
	}
	if !actual.Approved || strings.TrimSpace(actual.Reviewer) == "" || actual.ApprovedAt.IsZero() || actual.ApprovedAt.After(now) {
		problems = append(problems, errors.New("explicit release approval with reviewer and date is required"))
	}
	if len(problems) > 0 {
		return "", errors.Join(problems...)
	}
	return file, nil
}

// Never rewrite prior approvals or infer passes from build and emulator results.
func reviewCommand(root, action string, args []string) error {
	f := flag.NewFlagSet(action, flag.ContinueOnError)
	dir := f.String("dir", "", "staged delivery directory")
	if err := f.Parse(args); err != nil {
		return err
	}
	if *dir == "" {
		return errors.New("-dir required")
	}
	if !filepath.IsAbs(*dir) {
		*dir = filepath.Join(root, *dir)
	}
	m, err := readDelivery(*dir)
	if err != nil {
		return err
	}
	if err = currentFormalSource(root, m); err != nil {
		return err
	}
	if action == "review-template" {
		template, err := reviewTemplate(*dir, m)
		if err != nil {
			return err
		}
		b, err := json.MarshalIndent(template, "", "  ")
		if err != nil {
			return err
		}
		private := reviewDirectory(root, m)
		if err = os.MkdirAll(private, 0700); err != nil {
			return err
		}
		path := filepath.Join(private, "review.json")
		out, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
		if err != nil {
			return err
		}
		_, err = out.Write(append(b, '\n'))
		if err = errors.Join(err, out.Close()); err != nil {
			return err
		}
		fmt.Printf("Created incomplete review template at %s. All results require operator evidence.\n", path)
		return nil
	}
	path, err := validateReview(root, *dir, m, time.Now())
	if err != nil {
		return err
	}
	fmt.Printf("Review metadata and evidence digests match %s. Signing and publication checks remain separate.\n", path)
	return nil
}
