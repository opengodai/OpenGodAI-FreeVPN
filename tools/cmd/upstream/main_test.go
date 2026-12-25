package main

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestTokenGoesToTheInterfaceOnly(t *testing.T) {
	for url, want := range map[string]string{
		"https://api.github.com/repos/XTLS/Xray-core/releases/latest":  "Bearer secret",
		"http://api.github.com/repos/XTLS/Xray-core/releases/latest":   "",
		"https://github.com/XTLS/Xray-core/releases/download/v1/x.zip": "",
		"https://api.github.com.example.org/":                          "",
		"https://api.github.com:8443/":                                 "",
	} {
		req, err := http.NewRequest(http.MethodGet, url, nil)
		if err != nil {
			t.Fatal(err)
		}
		authorize(req, "")
		if got := req.Header.Get("Authorization"); got != "" {
			t.Fatalf("%s: %q without a token", url, got)
		}
		authorize(req, "secret")
		if got := req.Header.Get("Authorization"); got != want {
			t.Fatalf("%s: got %q, want %q", url, got, want)
		}
	}
}

func TestRefusalNamesTheLimit(t *testing.T) {
	for remaining, want := range map[string]string{"0": "GITHUB_TOKEN", "": "HTTP 403", "7": "HTTP 403"} {
		server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
			if remaining != "" {
				w.Header().Set("X-RateLimit-Remaining", remaining)
			}
			w.WriteHeader(http.StatusForbidden)
		}))
		_, err := request(server.Client(), server.URL)
		server.Close()
		if err == nil || !strings.Contains(err.Error(), want) || strings.Contains(err.Error(), "GITHUB_TOKEN") != (remaining == "0") {
			t.Fatalf("remaining %q: %v", remaining, err)
		}
	}
}
