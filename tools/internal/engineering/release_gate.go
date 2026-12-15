package engineering

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"time"
)

func checkPortfolio(ctx context.Context, root string, m Manifest, existingTag bool) error {
	args := []string{"release", "check", "--project", root, "--tag", "v" + m.Version, "--json"}
	if existingTag {
		args = append(args, "--allow-existing-tag")
	}
	cmd := exec.CommandContext(ctx, "agentctl", args...)
	cmd.Dir = root
	data, err := cmd.Output()
	return portfolioResult(data, err, m)
}

func portfolioResult(data []byte, err error, m Manifest) error {
	var gate struct {
		Head, Tag, Status, Remote string
		CI                        []struct{ Status, Conclusion, WorkflowName string }
		Failures                  []string
	}
	if json.Unmarshal(data, &gate) != nil {
		if err != nil {
			return fmt.Errorf("portfolio release check unavailable: %w", err)
		}
		return errors.New("invalid portfolio response")
	}
	if err != nil || gate.Status != "pass" || len(gate.Failures) > 0 || gate.Head != m.Commit || gate.Tag != "v"+m.Version || len(gate.CI) == 0 {
		return fmt.Errorf("portfolio release check failed for %s: %s", m.BuildID, strings.Join(gate.Failures, ", "))
	}
	switch gate.Remote {
	case "https://github.com/" + releaseRepo, "https://github.com/" + releaseRepo + ".git", "git@github.com:" + releaseRepo + ".git", "ssh://git@github.com/" + releaseRepo + ".git":
	default:
		return errors.New("release origin differs from the approved repository")
	}
	for _, run := range gate.CI {
		if run.Status != "completed" || run.Conclusion != "success" {
			return fmt.Errorf("release workflow incomplete: %s", run.WorkflowName)
		}
	}
	return nil
}

// ls-remote lists a second, peeled object for annotated tags. Compare the
// underlying commit, never the tag object's own digest.
func remoteTagCommit(output []byte, ref string) (string, error) {
	objectID := regexp.MustCompile(`^[0-9a-f]{40}$`)
	var direct, peeled string
	for line := range strings.Lines(string(output)) {
		fields := strings.Fields(line)
		if len(fields) != 2 || !objectID.MatchString(fields[0]) {
			return "", errors.New("invalid remote tag response")
		}
		switch {
		case fields[1] == ref && direct == "":
			direct = fields[0]
		case fields[1] == ref+"^{}" && peeled == "":
			peeled = fields[0]
		default:
			return "", errors.New("ambiguous remote tag response")
		}
	}
	if direct == "" {
		return "", errors.New("remote release tag missing")
	}
	if peeled != "" {
		return peeled, nil
	}
	return direct, nil
}

func verifyTag(root string, m Manifest) error {
	ref := "refs/tags/v" + m.Version
	b, err := output(root, "git", "rev-parse", "--verify", ref+"^{commit}")
	if err != nil || strings.TrimSpace(string(b)) != m.Commit {
		return errors.New("local release tag differs from provenance")
	}
	b, err = output(root, "git", "ls-remote", "--tags", "origin", ref, ref+"^{}")
	if err != nil {
		return err
	}
	commit, err := remoteTagCommit(b, ref)
	if err != nil {
		return err
	}
	if commit != m.Commit {
		return errors.New("remote release tag differs from provenance")
	}
	return nil
}

// A valid manifest alone does not prove that the staged public keys, notices,
// or source archive were generated from the reviewed checkout.
func compareSourcePayload(ctx context.Context, root, dir string, m Manifest) error {
	for _, name := range releaseDocuments {
		data, err := documentBytes(root, name, m.Commit)
		if err != nil {
			return err
		}
		got, err := read(filepath.Join(dir, name))
		if err != nil || !bytes.Equal(got, data) {
			return fmt.Errorf("staged document differs from source: %s", name)
		}
	}
	for _, name := range verificationFiles {
		original, err := read(filepath.Join(root, "legal/signing", name))
		if err != nil {
			return err
		}
		staged, err := read(filepath.Join(dir, name))
		if err != nil || !bytes.Equal(original, staged) {
			return fmt.Errorf("public verification material differs from source: %s", name)
		}
	}
	tmp, err := os.MkdirTemp("", "opengodai-source-")
	if err != nil {
		return err
	}
	defer os.RemoveAll(tmp)
	name := "OpenGodAI-FreeVPN-Source-" + m.Version + ".tar.gz"
	if err = archiveSource(ctx, root, filepath.Join(tmp, name), m.Identity); err != nil {
		return err
	}
	h, _, err := digest(filepath.Join(tmp, name))
	if err != nil {
		return err
	}
	got, _, err := digest(filepath.Join(dir, name))
	if err != nil || h != got {
		return errors.New("source archive differs from the release commit")
	}
	return nil
}

func documentBytes(root, name, commit string) ([]byte, error) {
	if name == "RELEASE-NOTES.md" {
		text, err := releaseMarkdown(root, "CHANGELOG.md", commit)
		if err != nil {
			return nil, err
		}
		return regexp.MustCompile(`(docs/i18n/[^/]+/)CHANGELOG\.md`).ReplaceAll(text, []byte(`${1}README.md`)), nil
	}
	if strings.HasSuffix(name, ".md") {
		return releaseMarkdown(root, name, commit)
	}
	return read(filepath.Join(root, name))
}
func archiveSource(ctx context.Context, root, path string, i Identity) error {
	return command(ctx, root, nil, "git", "archive", "--format=tar.gz", "--prefix=OpenGodAI-FreeVPN-Source-"+i.Version+"/", "--output="+path, i.Commit)
}

// Recheck the exact reviewed inputs after long-running scans. The private
// review signature is never staged or uploaded.
func releaseGate(ctx context.Context, root, dir string, m Manifest, publishing bool) error {
	if err := currentFormalSource(root, m); err != nil {
		return err
	}
	review, err := validateReview(root, dir, m, time.Now())
	if err != nil {
		return err
	}
	// Bind both the exact manifest bytes and the operator's approval across
	// long-running checks. A different signed review must start a new check.
	observed := map[string]string{}
	for _, path := range []string{review, filepath.Join(dir, "provenance.json")} {
		hash, _, err := digest(path)
		if err != nil {
			return err
		}
		observed[path] = hash
	}
	if publishing {
		if err = verifySignatures(ctx, root, dir, true); err != nil {
			return err
		}
		if err = verifyDetached(ctx, root, filepath.Dir(review), []string{"review.json"}); err != nil {
			return err
		}
	}
	if err = checkPortfolio(ctx, root, m, publishing); err != nil {
		return err
	}
	if publishing {
		if err = verifyTag(root, m); err != nil {
			return err
		}
	}
	if err = compareSourcePayload(ctx, root, dir, m); err != nil {
		return err
	}
	if err = checks(ctx, root); err != nil {
		return err
	}
	if err = audit(ctx, root); err != nil {
		return err
	}
	if err = currentFormalSource(root, m); err != nil {
		return err
	}
	for path, want := range observed {
		hash, _, err := digest(path)
		if err != nil || hash != want {
			return errors.New("review or provenance changed during release checks")
		}
	}
	fresh, err := readDelivery(dir)
	if err != nil {
		return err
	}
	if fresh.Identity != m.Identity || fresh.Profile != m.Profile || !slices.Equal(fresh.Artifacts, m.Artifacts) {
		return errors.New("candidate changed during release checks")
	}
	if _, err = validateReview(root, dir, m, time.Now()); err != nil {
		return err
	}
	if publishing {
		if err = verifyDetached(ctx, root, filepath.Dir(review), []string{"review.json"}); err != nil {
			return err
		}
		return verifySignatures(ctx, root, dir, true)
	}
	return nil
}
