package engineering

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestAuditProjectionKeepsVendoredPackagesVisibleToFutureAdvisories(t *testing.T) {
	input := []byte("version = 4\n\n[[package]]\nname = \"glib\"\nversion = \"0.18.5\"\ndependencies = [\"glib-macros\"]\n")
	original := string(input)
	record := vendorRecord{Package: "glib-0.18.5", RegistryArchiveSHA256: strings.Repeat("a", 64)}
	projected, e := projectedAuditLock(input, []vendorRecord{record})
	if e != nil {
		t.Fatal(e)
	}
	if string(input) != original || !strings.Contains(string(projected), "source = \"registry+") || !strings.Contains(string(projected), "checksum = \""+record.RegistryArchiveSHA256+"\"") {
		t.Fatal("scan-only original identity missing or build lock mutated")
	}
	if _, e = projectedAuditLock(projected, []vendorRecord{record}); e == nil {
		t.Fatal("nonlocal package accepted as a patched build")
	}
	if _, e = projectedAuditLock(input, []vendorRecord{{Package: "other-1.0.0"}}); e == nil {
		t.Fatal("unresolved patch silently omitted")
	}
}

func TestVendorDigestRejectsTamperingAndSymlinks(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "source.rs")
	os.WriteFile(path, []byte("fixed"), 0600)
	first, e := vendorDigest(dir)
	if e != nil {
		t.Fatal(e)
	}
	os.WriteFile(path, []byte("unfixed"), 0600)
	second, e := vendorDigest(dir)
	if e != nil || first == second {
		t.Fatal("source change was not detected")
	}
	os.Symlink(path, filepath.Join(dir, "redirect"))
	if _, e = vendorDigest(dir); e == nil {
		t.Fatal("vendor symlink accepted")
	}
}

func TestOptionalAuditAssessmentFollowsEveryWorkspaceAndTargetEdge(t *testing.T) {
	for _, active := range []bool{false, true} {
		deps := []map[string]string{}
		if active {
			deps = append(deps, map[string]string{"pkg": "chrono-id"})
		}
		data, _ := json.Marshal(map[string]any{"workspace_members": []string{"desktop", "mobile"}, "packages": []any{map[string]string{"id": "chrono-id", "name": "chrono", "version": "0.4.45"}}, "resolve": map[string]any{"nodes": []any{
			map[string]any{"id": "desktop", "deps": []map[string]string{{"pkg": "bridge"}}},
			map[string]any{"id": "bridge", "deps": deps},
			map[string]any{"id": "mobile", "deps": []any{}},
		}}})
		inactive, e := inactiveInMetadata(data, "chrono", "0.4.45")
		if e != nil || inactive == active {
			t.Fatalf("active=%v inactive=%v error=%v", active, inactive, e)
		}
	}
	if _, e := inactiveInMetadata([]byte(`{}`), "chrono", "0.4.45"); e == nil {
		t.Fatal("missing package accepted as resolved")
	}
}

func TestWeakOptionalFeaturesCannotHideAnEnabledDependency(t *testing.T) {
	for _, capability := range []string{"chrono_0_4?/std", "dep:chrono_0_4"} {
		data, _ := json.Marshal(map[string]any{
			"workspace_members": []string{"root"},
			"packages": []any{
				map[string]any{"id": "root", "name": "root"},
				map[string]any{"id": "bridge", "name": "bridge", "dependencies": []any{map[string]any{"name": "chrono", "rename": "chrono_0_4", "optional": true}}, "features": map[string]any{"std": []string{capability}}},
				map[string]string{"id": "chrono-id", "name": "chrono", "version": "0.4.45"},
			},
			"resolve": map[string]any{"nodes": []any{
				map[string]any{"id": "root", "deps": []any{map[string]string{"name": "bridge", "pkg": "bridge"}}},
				map[string]any{"id": "bridge", "features": []string{"std"}, "deps": []any{map[string]string{"name": "chrono_0_4", "pkg": "chrono-id"}}},
				map[string]any{"id": "chrono-id", "deps": []any{}},
			}},
		})
		inactive, e := inactiveInMetadata(data, "chrono", "0.4.45")
		if e != nil || inactive != (capability == "chrono_0_4?/std") {
			t.Fatalf("%s: inactive=%v error=%v", capability, inactive, e)
		}
	}
}
