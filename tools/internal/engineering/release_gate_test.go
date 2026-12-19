package engineering

import (
	"encoding/json"
	"errors"
	"slices"
	"strings"
	"testing"
)

func TestRemoteTagIdentity(t *testing.T) {
	const ref = "refs/tags/v0.1.18"
	head := strings.Repeat("a", 40)
	tag := strings.Repeat("b", 40)
	direct := head + "\t" + ref + "\n"
	annotated := tag + "\t" + ref + "\n" + head + "\t" + ref + "^{}\n"
	for _, data := range []string{direct, annotated} {
		if got, err := remoteTagCommit([]byte(data), ref); err != nil || got != head {
			t.Fatalf("resolved %q: %v", got, err)
		}
	}
	for _, data := range []string{"", direct + direct, annotated + direct, head + "\t" + ref + "^{}\n", "a\t" + ref + "\n", direct + "garbage\n", strings.ReplaceAll(direct, ref, ref+"0")} {
		if _, err := remoteTagCommit([]byte(data), ref); err == nil {
			t.Fatalf("unexpected tag accepted: %q", data)
		}
	}
}

func TestPortfolioReleaseCheckIsBoundToSource(t *testing.T) {
	m := Manifest{Identity: Identity{Commit: strings.Repeat("a", 40), Version: "0.1.18"}}
	valid := `{"status":"pass","remote":"https://github.com/opengodai/OpenGodAI-FreeVPN.git","tag":"v0.1.18","head":"` + m.Commit + `","ci":[{"workflowName":"CI","status":"completed","conclusion":"success"}],"failures":[]}`
	if err := portfolioResult([]byte(valid), nil, m); err != nil {
		t.Fatal(err)
	}
	if portfolioResult([]byte(valid), errors.New("command failed"), m) == nil {
		t.Fatal("ignored exit status")
	}
	for _, data := range []string{"invalid", strings.Replace(valid, m.Commit, "unrelated", 1), strings.Replace(valid, "v0.1.18", "v0.1.19", 1), strings.Replace(valid, "opengodai/", "other/", 1), strings.Replace(valid, "success", "cancelled", 1), strings.Replace(valid, "completed", "queued", 1), strings.Replace(valid, "pass", "fail", 1), strings.Replace(valid, "[]", `["blocked"]`, 1), strings.Replace(valid, `"ci":`, `"omitted":`, 1)} {
		if portfolioResult([]byte(data), nil, m) == nil {
			t.Fatal("accepted incomplete or mismatched project check")
		}
	}
}

func TestDraftResumePreservesRemoteAssets(t *testing.T) {
	files := map[string]Artifact{"installer": {Size: 6, SHA256: strings.Repeat("a", 64)}, "notes": {Size: 9, SHA256: strings.Repeat("b", 64)}}
	const tag = "v0.1.18"
	const notes = "Reviewed\nnotes"
	first := map[string]any{"name": "installer", "state": "uploaded", "digest": "sha256:" + files["installer"].SHA256, "size": 6}
	second := map[string]any{"name": "notes", "state": "uploaded", "digest": "sha256:" + files["notes"].SHA256, "size": 9}
	for _, mode := range []string{"empty", "partial", "complete", "published", "wrong-tag", "changed-body", "changed-digest", "missing-digest", "changed-size", "unexpected", "duplicate", "incomplete"} {
		t.Run(mode, func(t *testing.T) {
			draft := map[string]any{"isDraft": true, "body": "Reviewed\r\nnotes\n", "tagName": tag, "assets": []any{first, second}}
			bad := map[string]any{}
			for k, v := range first {
				bad[k] = v
			}
			var want []string
			switch mode {
			case "empty":
				draft["assets"] = []any{}
				want = []string{"installer", "notes"}
			case "partial":
				draft["assets"] = []any{first}
				want = []string{"notes"}
			case "published":
				draft["isDraft"] = false
			case "wrong-tag":
				draft["tagName"] = "v0.1.17"
			case "changed-body":
				draft["body"] = "other"
			case "duplicate":
				draft["assets"] = []any{first, first}
			case "complete":
			default:
				draft["assets"] = []any{bad}
				switch mode {
				case "changed-digest":
					bad["digest"] = "other"
				case "missing-digest":
					delete(bad, "digest")
				case "changed-size":
					bad["size"] = 0
				case "unexpected":
					bad["name"] = "extra"
				case "incomplete":
					bad["state"] = "starter"
				}
			}
			data, err := json.Marshal(draft)
			if err != nil {
				t.Fatal(err)
			}
			missing, err := missingAssets(data, tag, notes, files)
			if (err == nil) != (mode == "empty" || mode == "partial" || mode == "complete") || !slices.Equal(missing, want) {
				t.Fatalf("draft verdict: %v %v", missing, err)
			}
		})
	}
}

func TestReleaseListing(t *testing.T) {
	for _, tc := range []struct {
		data          string
		exists, valid bool
	}{
		{`[[]]`, false, true},
		{`[[{"tag_name":"v1","draft":false}],[{"tag_name":"v2","draft":true}]]`, true, true},
		{`[[{"tag_name":"v2","draft":false}]]`, false, false},
		{`[[{"tag_name":"v2","draft":true},{"tag_name":"v2","draft":true}]]`, false, false},
		{`[null]`, false, false}, {`[[{}]]`, false, false}, {`[]`, false, false}, {`{}`, false, false}, {"", false, false},
	} {
		found, err := hasDraft([]byte(tc.data), "v2")
		if found != tc.exists || (err == nil) != tc.valid {
			t.Fatalf("listing %s: found=%t err=%v", tc.data, found, err)
		}
	}
}
