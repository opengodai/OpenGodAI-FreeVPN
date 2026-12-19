package engineering

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"path/filepath"
	"sort"
	"strings"
)

type draftRelease struct {
	IsDraft       bool
	TagName, Body string
	Assets        []struct {
		Name, State, Digest string
		Size                int64
	}
}

func releaseFiles(dir string, m Manifest) (map[string]Artifact, error) {
	files := map[string]Artifact{}
	for _, a := range m.Artifacts {
		files[a.File] = a
	}
	for _, name := range deliveryMetadata {
		path, err := safeArtifact(dir, name)
		if err != nil {
			return nil, err
		}
		h, size, err := digest(path)
		if err != nil {
			return nil, err
		}
		files[name] = Artifact{File: name, SHA256: h, Size: size}
	}
	return files, nil
}

// Draft retries may fill a missing file. They cannot replace an existing
// asset, change release notes, or silently publish an unrelated draft.
func missingAssets(data []byte, tag, notes string, expected map[string]Artifact) ([]string, error) {
	var draft draftRelease
	if err := json.Unmarshal(data, &draft); err != nil {
		return nil, err
	}
	normalize := func(s string) string { return strings.TrimSpace(strings.ReplaceAll(s, "\r\n", "\n")) }
	if !draft.IsDraft || draft.TagName != tag || normalize(draft.Body) != normalize(notes) {
		return nil, errors.New("remote release is not the expected draft with the reviewed notes")
	}
	seen := map[string]bool{}
	for _, item := range draft.Assets {
		want, ok := expected[item.Name]
		if !ok || seen[item.Name] || item.State != "uploaded" || item.Size != want.Size || item.Digest != "sha256:"+want.SHA256 {
			return nil, fmt.Errorf("unexpected, incomplete or changed draft asset: %s", item.Name)
		}
		seen[item.Name] = true
	}
	var missing []string
	for name := range expected {
		if !seen[name] {
			missing = append(missing, name)
		}
	}
	sort.Strings(missing)
	return missing, nil
}

// A failed lookup is not evidence that a release does not exist. Only a
// successful, complete listing may authorize the creation of a new draft.
func hasDraft(data []byte, tag string) (bool, error) {
	var pages [][]struct {
		Tag   string `json:"tag_name"`
		Draft bool   `json:"draft"`
	}
	if err := json.Unmarshal(data, &pages); err != nil {
		return false, err
	}
	if len(pages) == 0 {
		return false, errors.New("missing release list")
	}
	found := false
	for _, page := range pages {
		if page == nil {
			return false, errors.New("invalid release page")
		}
		for _, release := range page {
			if release.Tag == "" {
				return false, errors.New("invalid release tag")
			}
			if release.Tag != tag {
				continue
			}
			if found || !release.Draft {
				return false, errors.New("published or ambiguous release cannot be changed")
			}
			found = true
		}
	}
	return found, nil
}

func publishDraft(ctx context.Context, root, dir string, m Manifest) error {
	files, err := releaseFiles(dir, m)
	if err != nil {
		return err
	}
	notesFile := filepath.Join(dir, "RELEASE-NOTES.md")
	notes, err := read(notesFile)
	if err != nil {
		return err
	}
	tag := "v" + m.Version
	view := func() ([]byte, error) {
		return output(root, "gh", "release", "view", tag, "--repo", "github.com/"+releaseRepo, "--json", "isDraft,tagName,body,assets")
	}
	listing, err := output(root, "gh", "api", "--hostname", "github.com", "--paginate", "--slurp", "repos/"+releaseRepo+"/releases?per_page=100")
	if err != nil {
		return err
	}
	exists, err := hasDraft(listing, tag)
	if err != nil {
		return err
	}
	if !exists {
		if err = command(ctx, root, nil, "gh", "release", "create", tag, "--repo", "github.com/"+releaseRepo, "--draft", "--verify-tag", "--title", "OpenGodAI FreeVPN "+m.Version, "--notes-file", notesFile); err != nil {
			return err
		}
	}
	data, err := view()
	if err != nil {
		return err
	}
	missing, err := missingAssets(data, tag, string(notes), files)
	if err != nil {
		return err
	}
	if len(missing) > 0 {
		upload := []string{"release", "upload", tag, "--repo", "github.com/" + releaseRepo}
		for _, name := range missing {
			upload = append(upload, filepath.Join(dir, name))
		}
		if err = command(ctx, root, nil, "gh", upload...); err != nil {
			return err
		}
	}
	data, err = view()
	if err != nil {
		return err
	}
	missing, err = missingAssets(data, tag, string(notes), files)
	if err != nil {
		return err
	}
	if len(missing) > 0 {
		return errors.New("remote draft assets missing")
	}
	if err = verifyTag(root, m); err != nil {
		return err
	}
	return command(ctx, root, nil, "gh", "release", "edit", tag, "--repo", "github.com/"+releaseRepo, "--draft=false", "--latest")
}
