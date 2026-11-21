package engineering

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
)

type vendorRecord struct {
	Package               string `json:"package"`
	RegistryArchiveSHA256 string `json:"registryArchiveSHA256"`
	Path                  string `json:"path"`
	TreeSHA256            string `json:"treeSHA256"`
}

// Cargo audit normally omits path dependencies. Use original package identities
// in a separate scan-only lockfile so vendoring cannot hide future advisories.
// This projection is never used for compilation and never alters Cargo.lock.
func projectedAuditLock(input []byte, records []vendorRecord) ([]byte, error) {
	versions := map[string]vendorRecord{}
	for _, r := range records {
		at := strings.LastIndex(r.Package, "-")
		if at < 1 {
			return nil, errors.New("invalid upstream package identity")
		}
		versions[r.Package[:at]+"@"+r.Package[at+1:]] = r
	}
	parts := strings.Split(string(input), "[[package]]\n")
	namePattern := regexp.MustCompile(`(?m)^name = "([^"]+)"$`)
	versionPattern := regexp.MustCompile(`(?m)^version = "([^"]+)"$`)
	seen := map[string]bool{}
	for index := 1; index < len(parts); index++ {
		name := namePattern.FindStringSubmatch(parts[index])
		version := versionPattern.FindStringSubmatch(parts[index])
		if len(name) != 2 || len(version) != 2 {
			return nil, errors.New("invalid lockfile package")
		}
		id := name[1] + "@" + version[1]
		r, patched := versions[id]
		if !patched {
			continue
		}
		if seen[id] || strings.Contains(parts[index], "\nsource = ") {
			return nil, errors.New("patched package is not a unique local lock entry")
		}
		seen[id] = true
		original := versionPattern.FindString(parts[index])
		projected := original + "\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"" + r.RegistryArchiveSHA256 + "\""
		parts[index] = strings.Replace(parts[index], original, projected, 1)
	}
	if len(seen) != len(records) {
		return nil, errors.New("resolved lockfile does not contain every reviewed patch")
	}
	return []byte(strings.Join(parts, "[[package]]\n")), nil
}

func writeAuditLock(root, dir string) (string, error) {
	records, e := verifyVendor(root)
	if e != nil {
		return "", e
	}
	input, e := read(filepath.Join(root, "Cargo.lock"))
	if e != nil {
		return "", e
	}
	projected, e := projectedAuditLock(input, records)
	if e != nil {
		return "", e
	}
	path := filepath.Join(dir, "rust-upstream-identities.lock")
	return path, os.WriteFile(path, projected, 0600)
}

// Hash paths and bytes, including licenses and manifests. Symlinks cannot redirect a patch.
func vendorDigest(dir string) (string, error) {
	var paths []string
	err := filepath.WalkDir(dir, func(path string, d fs.DirEntry, e error) error {
		if e != nil {
			return e
		}
		if d.IsDir() {
			return nil
		}
		if !d.Type().IsRegular() {
			return fmt.Errorf("nonregular vendor file: %s", path)
		}
		paths = append(paths, path)
		return nil
	})
	if err != nil {
		return "", err
	}
	sort.Strings(paths)
	h := sha256.New()
	for _, path := range paths {
		rel, _ := filepath.Rel(dir, path)
		b, e := os.ReadFile(path)
		if e != nil {
			return "", e
		}
		fmt.Fprintf(h, "%s\x00%d\x00", filepath.ToSlash(rel), len(b))
		h.Write(b)
	}
	return hex.EncodeToString(h.Sum(nil)), nil
}

func verifyVendor(root string) ([]vendorRecord, error) {
	b, e := read(filepath.Join(root, "third_party/rust/upstream.json"))
	if e != nil {
		return nil, e
	}
	var records []vendorRecord
	if e = json.Unmarshal(b, &records); e != nil {
		return nil, e
	}
	if len(records) == 0 {
		return nil, errors.New("empty vendor provenance")
	}
	seen := map[string]bool{}
	for _, r := range records {
		if r.Package == "" || strings.ContainsAny(r.Package, "/\\") || r.Path != "third_party/rust/"+r.Package || seen[r.Package] {
			return nil, errors.New("invalid vendor provenance path")
		}
		seen[r.Package] = true
		for _, s := range []string{r.RegistryArchiveSHA256, r.TreeSHA256} {
			if b, e := hex.DecodeString(s); e != nil || len(b) != 32 {
				return nil, errors.New("invalid vendor digest")
			}
		}
		got, e := vendorDigest(filepath.Join(root, r.Path))
		if e != nil {
			return nil, e
		}
		if got != r.TreeSHA256 {
			return nil, fmt.Errorf("vendor patch changed without provenance review: %s", r.Package)
		}
	}
	manifest, e := read(filepath.Join(root, "Cargo.toml"))
	if e != nil {
		return nil, e
	}
	paths := regexp.MustCompile(`path\s*=\s*"third_party/rust/([^"/]+)"`).FindAllSubmatch(manifest, -1)
	if len(paths) != len(records) {
		return nil, errors.New("vendor provenance does not cover the workspace patches")
	}
	for _, path := range paths {
		if !seen[string(path[1])] {
			return nil, errors.New("unrecorded workspace patch")
		}
	}
	return records, nil
}

// Cargo.lock may retain an optional package that is absent from every active
// edge. Check the full all-platform workspace graph, never just the host target.
func inactiveLockedPackage(ctx context.Context, root, name, version string) (bool, error) {
	b, e := output(root, "cargo", "metadata", "--locked", "--format-version", "1")
	if e != nil {
		return false, e
	}
	inactive, e := inactiveInMetadata(b, name, version)
	if e != nil || !inactive {
		return inactive, e
	}
	c := exec.CommandContext(ctx, "cargo", "tree", "--locked", "--target", "all", "--all-features", "--invert", name+"@"+version, "--prefix", "none")
	c.Dir = root
	tree, e := c.Output()
	if e != nil {
		return false, e
	}
	return len(strings.TrimSpace(string(tree))) == 0, nil
}

func inactiveInMetadata(b []byte, name, version string) (bool, error) {
	var m struct {
		WorkspaceMembers []string `json:"workspace_members"`
		Packages         []struct {
			ID, Name, Version string
			Dependencies      []struct {
				Name, Rename string
				Optional     bool
			}
			Features map[string][]string
		}
		Resolve struct {
			Nodes []struct {
				ID       string
				Features []string
				Deps     []struct{ Name, Pkg string }
			}
		}
	}
	if e := json.Unmarshal(b, &m); e != nil {
		return false, e
	}
	if len(m.WorkspaceMembers) == 0 || len(m.Resolve.Nodes) == 0 {
		return false, errors.New("incomplete resolved workspace graph")
	}
	edges := map[string][]string{}
	targets := map[string]bool{}
	for _, p := range m.Packages {
		if p.Name == name && p.Version == version {
			targets[p.ID] = true
		}
	}
	if len(targets) == 0 {
		return false, errors.New("advisory package missing from Cargo metadata")
	}
	for _, n := range m.Resolve.Nodes {
		if _, ok := edges[n.ID]; !ok {
			edges[n.ID] = nil
		}
		optional := map[string]bool{}
		enabled := map[string]bool{}
		for _, feature := range n.Features {
			enabled[feature] = true
		}
		for _, p := range m.Packages {
			if p.ID == n.ID {
				for _, dep := range p.Dependencies {
					name := dep.Rename
					if name == "" {
						name = dep.Name
					}
					name = strings.ReplaceAll(name, "-", "_")
					previous, seen := optional[name]
					optional[name] = dep.Optional && (!seen || previous)
				}
				for _, feature := range n.Features {
					for _, capability := range p.Features[feature] {
						capability = strings.TrimPrefix(capability, "dep:")
						name, _, _ := strings.Cut(capability, "/")
						if !strings.HasSuffix(name, "?") {
							enabled[strings.ReplaceAll(name, "-", "_")] = true
						}
					}
				}
			}
		}
		for _, d := range n.Deps {
			if optional[d.Name] && !enabled[d.Name] {
				continue
			}
			edges[n.ID] = append(edges[n.ID], d.Pkg)
		}
	}
	for _, id := range m.WorkspaceMembers {
		if _, ok := edges[id]; !ok {
			return false, errors.New("workspace member missing from resolved graph")
		}
	}
	queue := append([]string{}, m.WorkspaceMembers...)
	seen := map[string]bool{}
	for len(queue) > 0 {
		id := queue[0]
		queue = queue[1:]
		if seen[id] {
			continue
		}
		seen[id] = true
		if targets[id] {
			return false, nil
		}
		queue = append(queue, edges[id]...)
	}
	return true, nil
}
