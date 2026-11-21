package engineering

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"
)

// This gate supplements runtime privacy tests. It blocks known advertising,
// tracking and crash-reporting SDKs from product dependencies and native code.
func checkPrivacy(root string) error {
	lock, err := os.ReadFile(filepath.Join(root, "Cargo.lock"))
	if err != nil {
		return err
	}
	packages := regexp.MustCompile(`(?m)^name = "(?:sentry(?:-[^"]+)?|posthog(?:-[^"]+)?|tauri-plugin-(?:log|analytics|sentry))"`)
	if packages.Match(lock) {
		return fmt.Errorf("privacy policy: advertising/reporting dependency is forbidden")
	}
	for _, dir := range []string{"native/android/src/main", "plugins/vpn/android/src/main", "native/templates/android"} {
		err = filepath.WalkDir(filepath.Join(root, dir), func(path string, entry os.DirEntry, walkErr error) error {
			if walkErr != nil {
				return walkErr
			}
			if entry.IsDir() {
				return nil
			}
			ext := filepath.Ext(path)
			if ext != ".kt" && ext != ".kts" && ext != ".xml" && ext != ".java" {
				return nil
			}
			data, err := os.ReadFile(path)
			if err != nil {
				return err
			}
			text := strings.ToLower(string(data))
			for _, forbidden := range []string{"com.google.firebase", "com.google.android.gms.ads", "com.facebook.appevents", "com.appsflyer", "com.adjust.sdk", "com.umeng", "com.tencent.bugly", "io.sentry", "com.mixpanel", "com.amplitude", "com.posthog"} {
				if strings.Contains(text, forbidden) {
					return fmt.Errorf("privacy policy: forbidden reporting/advertising SDK in %s", path)
				}
			}
			return nil
		})
		if err != nil {
			return err
		}
	}
	counters, err := os.ReadFile(filepath.Join(root, "src-tauri/src/traffic_stats.rs"))
	if err != nil {
		return err
	}
	for _, forbidden := range []string{"std::fs::write", "File::create", "OpenOptions", "reqwest::", "https://"} {
		if strings.Contains(string(counters), forbidden) {
			return fmt.Errorf("privacy policy: local counters must not persist or upload data")
		}
	}
	return nil
}
