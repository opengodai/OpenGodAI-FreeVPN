package engineering

import (
	"context"
	"os"
	"path/filepath"
	"testing"
)

func TestSignaturesRequiredAndPaired(t *testing.T) {
	ctx, dir := context.Background(), t.TempDir()
	if err := verifySignatures(ctx, dir, dir, false); err != nil {
		t.Fatal(err)
	}
	if verifySignatures(ctx, dir, dir, true) == nil {
		t.Fatal("publication accepted unsigned payload")
	}
	for _, name := range []string{"SHA256SUMS.txt.asc", "provenance.json.asc"} {
		partial := t.TempDir()
		if err := os.WriteFile(filepath.Join(partial, name), []byte("fixture"), 0600); err != nil {
			t.Fatal(err)
		}
		if verifySignatures(ctx, partial, partial, false) == nil {
			t.Fatal("accepted a partial signature set")
		}
	}
}

func TestDeveloperIdentityRequiresExactMatchOnSameLine(t *testing.T) {
	const list = `  1) AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA "Apple Development: Sample"
  2) BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB "Developer ID Application: Example (TEAM)"
     2 valid identities found`
	for id, want := range map[string]bool{
		"Apple Development: Sample": false, "Developer ID Application": false,
		"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA": false, "": false,
		"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb": true,
		"Developer ID Application: Example (TEAM)": true,
	} {
		if validDeveloperIdentity(list, id) != want {
			t.Fatal(id)
		}
	}
}

func TestManifestLeavesEarlierSignaturesIntact(t *testing.T) {
	root, _ := fixtureRepository(t)
	for _, name := range []string{"provenance.json.asc", "SHA256SUMS.txt.asc"} {
		dir, _ := fixtureManifest(t)
		manifest := filepath.Join(dir, "provenance.json")
		for _, p := range []string{manifest, filepath.Join(dir, name)} {
			if err := os.WriteFile(p, []byte("original"), 0600); err != nil {
				t.Fatal(err)
			}
		}
		if err := Run(root, []string{"manifest", "-dir", dir}); err == nil {
			t.Fatal("overwrote a delivery with existing signatures")
		}
		b, err := read(manifest)
		if err != nil || string(b) != "original" {
			t.Fatal("changed manifest before rejecting the signature set")
		}
	}
}
