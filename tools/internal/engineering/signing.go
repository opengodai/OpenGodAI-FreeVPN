package engineering

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strings"
)

type localSigningConfig struct {
	SchemaVersion       int               `json:"schemaVersion"`
	Environment         map[string]string `json:"environment"`
	KeychainService     string            `json:"keychainService"`
	SecretAccounts      map[string]string `json:"secretAccounts"`
	AndroidCertificates map[string]string `json:"androidCertificatesSHA256"`
}

const androidBuildToolsVersion = "37.0.0"

var signingEnvironment = map[string]bool{"OPENGODAI_ANDROID_KEYSTORE": true, "OPENGODAI_ANDROID_KEY_ALIAS": true, "OPENGODAI_MAC_SIGNING_IDENTITY": true, "OPENGODAI_NOTARY_PROFILE": true, "OPENGODAI_WINDOWS_CERT_SHA1": true, "OPENGODAI_WINDOWS_TIMESTAMP_URL": true}
var signingSecrets = map[string]bool{"OPENGODAI_ANDROID_STORE_PASSWORD": true, "OPENGODAI_ANDROID_KEY_PASSWORD": true}

func loadSigningConfig(platform string) error {
	if runtime.GOOS != "darwin" {
		return nil
	}
	home, e := os.UserHomeDir()
	if e != nil {
		return e
	}
	path := filepath.Join(home, "Library/Application Support/OpenGodAI Release Signing/signing-config.json")
	s, e := os.Lstat(path)
	if os.IsNotExist(e) {
		return nil
	}
	if e != nil {
		return e
	}
	if !s.Mode().IsRegular() || s.Mode().Perm()&0077 != 0 {
		return errors.New("local signing configuration must be a private regular file")
	}
	b, e := read(path)
	if e != nil {
		return e
	}
	var c localSigningConfig
	if e = json.Unmarshal(b, &c); e != nil {
		return e
	}
	if c.SchemaVersion != 1 {
		return errors.New("unsupported signing configuration schema")
	}
	for k, v := range c.Environment {
		if !signingEnvironment[k] {
			return fmt.Errorf("unrecognized signing environment name: %s", k)
		}
		if os.Getenv(k) == "" {
			os.Setenv(k, v)
		}
	}
	if platform != "android" {
		return nil
	}
	if c.KeychainService != "ai.opengod.freevpn.android-signing" {
		return errors.New("unexpected Android credential service")
	}
	for name, account := range c.SecretAccounts {
		if !signingSecrets[name] || account != "release-password" {
			return errors.New("unexpected signing credential mapping")
		}
		if os.Getenv(name) != "" {
			continue
		}
		secret, e := exec.Command("security", "find-generic-password", "-s", c.KeychainService, "-a", account, "-w").Output()
		if e != nil {
			return errors.New("Android signing credential unavailable in Keychain")
		}
		os.Setenv(name, strings.TrimSuffix(string(secret), "\n"))
		for i := range secret {
			secret[i] = 0
		}
	}
	return nil
}

// Match the designated identity on one valid security(1) output line.
// Another certificate on the machine cannot qualify an unrelated identity.
func validDeveloperIdentity(list, identity string) bool {
	pattern := regexp.MustCompile(`(?m)^\s*\d+\)\s+([[:xdigit:]]{40})\s+"(Developer ID Application: [^"\n]+)"\s*$`)
	for _, match := range pattern.FindAllStringSubmatch(list, -1) {
		if strings.EqualFold(match[1], identity) || match[2] == identity {
			return true
		}
	}
	return false
}

func verifyAndroidSigner(ctx context.Context, root, buildTools, apk string) error {
	return command(ctx, root, nil, "java", "-cp", filepath.Join(buildTools, "lib", "apksigner.jar"), filepath.Join(root, "scripts/release/VerifyAndroid.java"), apk, filepath.Join(root, "legal/signing/android-certificates.json"))
}

func androidSign(ctx context.Context, root string, args []string) error {
	f := flag.NewFlagSet("sign-android", flag.ContinueOnError)
	apk := f.String("apk", "", "input APK")
	out := f.String("out", "", "signed output APK")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *apk == "" || *out == "" {
		return errors.New("-apk and -out required")
	}
	if e := loadSigningConfig("android"); e != nil {
		return e
	}
	if e := signingDoctor(root, "android"); e != nil {
		return e
	}
	if !filepath.IsAbs(*apk) {
		*apk = filepath.Join(root, *apk)
	}
	if !filepath.IsAbs(*out) {
		*out = filepath.Join(root, *out)
	}
	if e := os.MkdirAll(filepath.Dir(*out), 0700); e != nil {
		return e
	}
	sdk := os.Getenv("ANDROID_HOME")
	if sdk == "" {
		return errors.New("ANDROID_HOME required")
	}
	buildTools := filepath.Join(sdk, "build-tools", androidBuildToolsVersion)
	signer := filepath.Join(buildTools, "apksigner")
	temporary := *out + ".signed.tmp"
	defer os.Remove(temporary)
	arguments := []string{"sign", "--in", *apk, "--out", temporary, "--ks", os.Getenv("OPENGODAI_ANDROID_KEYSTORE"), "--ks-key-alias", os.Getenv("OPENGODAI_ANDROID_KEY_ALIAS"), "--ks-pass", "env:OPENGODAI_ANDROID_STORE_PASSWORD", "--key-pass", "env:OPENGODAI_ANDROID_KEY_PASSWORD", "--v1-signing-enabled", "false", "--v4-signing-enabled", "false"}
	if e := command(ctx, root, nil, signer, arguments...); e != nil {
		return e
	}
	if e := command(ctx, root, nil, signer, "verify", "--verbose", "--print-certs", temporary); e != nil {
		return e
	}
	if e := verifyAndroidSigner(ctx, root, buildTools, temporary); e != nil {
		return e
	}
	return os.Rename(temporary, *out)
}
