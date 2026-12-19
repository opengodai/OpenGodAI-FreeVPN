package engineering

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"regexp"
	"strings"
	"sync"
	"time"
)

// Cargo audit can exit zero after failing some yank lookups. Those diagnostic
// lines lack package names, so recheck the entire projected crates.io lock.
func indexPath(name string) string {
	n := strings.ToLower(name)
	switch len(n) {
	case 1, 2:
		return fmt.Sprintf("%d/%s", len(n), n)
	case 3:
		return "3/" + n[:1] + "/" + n
	default:
		return n[:2] + "/" + n[2:4] + "/" + n
	}
}

type registryCrate struct {
	name     string
	versions map[string]string
}

func registryEntries(lock []byte) ([]registryCrate, error) {
	parts := strings.Split(string(lock), "[[package]]\n")
	attr := func(key, pattern string) *regexp.Regexp {
		return regexp.MustCompile(`(?m)^` + key + ` = "(` + pattern + `)"$`)
	}
	name := attr("name", "[a-zA-Z0-9_-]+")
	version := attr("version", `[^"]+`)
	checksum := attr("checksum", "[a-f0-9]{64}")
	crates := map[string]map[string]string{}
	for _, part := range parts[1:] {
		if !strings.Contains(part, "\nsource = ") {
			continue
		}
		if !strings.Contains(part, "\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n") {
			return nil, errors.New("unexpected dependency registry")
		}
		n, v, sum := name.FindStringSubmatch(part), version.FindStringSubmatch(part), checksum.FindStringSubmatch(part)
		if len(n) != 2 || len(v) != 2 || len(sum) != 2 {
			return nil, errors.New("incomplete registry entry")
		}
		if crates[n[1]] == nil {
			crates[n[1]] = map[string]string{}
		}
		if _, ok := crates[n[1]][v[1]]; ok {
			return nil, errors.New("duplicate registry entry")
		}
		crates[n[1]][v[1]] = sum[1]
	}
	if len(crates) == 0 {
		return nil, errors.New("missing registry entries")
	}
	var result []registryCrate
	for n, v := range crates {
		result = append(result, registryCrate{n, v})
	}
	return result, nil
}

func (c registryCrate) verify(data []byte) error {
	found := map[string]bool{}
	for line := range bytes.Lines(data) {
		var item struct {
			Name, Vers, Cksum string
			Yanked            *bool
		}
		if json.Unmarshal(line, &item) != nil || item.Name != c.name {
			return fmt.Errorf("invalid registry response for %s", c.name)
		}
		if want, ok := c.versions[item.Vers]; ok {
			if found[item.Vers] || item.Cksum != want || item.Yanked == nil || *item.Yanked {
				return fmt.Errorf("withdrawn, duplicate or invalid %s@%s", item.Name, item.Vers)
			}
			found[item.Vers] = true
		}
	}
	if len(found) != len(c.versions) {
		return fmt.Errorf("missing locked release for %s", c.name)
	}
	return nil
}

func (c registryCrate) fetch(ctx context.Context, client *http.Client, endpoint string) ([]byte, error) {
	req, err := http.NewRequestWithContext(ctx, "GET", endpoint, nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("User-Agent", "OpenGodAI-FreeVPN dependency verification (https://github.com/opengodai/OpenGodAI-FreeVPN)")
	response, err := client.Do(req)
	if err != nil {
		return nil, err
	}
	defer response.Body.Close()
	if response.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("%s returned %d", c.name, response.StatusCode)
	}
	const limit = 16 << 20
	data, err := io.ReadAll(io.LimitReader(response.Body, limit+1))
	if err != nil {
		return nil, fmt.Errorf("reading %s: %w", c.name, err)
	}
	if len(data) > limit {
		return nil, fmt.Errorf("cannot read registry entry for %s", c.name)
	}
	return data, nil
}

// Very large sparse-index entries can time out. Only transport failures
// may fall back to the official per-version API. A bad index record is final.
func (c registryCrate) verifyVersion(data []byte, version string) error {
	var response struct {
		Version struct {
			Crate, Num, Checksum string
			Yanked               *bool
		}
	}
	if err := json.Unmarshal(data, &response); err != nil {
		return err
	}
	v := response.Version
	if v.Crate != c.name || v.Num != version || v.Yanked == nil || *v.Yanked || v.Checksum == "" || v.Checksum != c.versions[version] {
		return fmt.Errorf("invalid or withdrawn release %s@%s", c.name, version)
	}
	return nil
}

func verifyRegistry(ctx context.Context, lock []byte) (int, error) {
	crates, err := registryEntries(lock)
	if err != nil {
		return 0, err
	}
	client := &http.Client{Timeout: 40 * time.Second, CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	var wg sync.WaitGroup
	jobs := make(chan registryCrate)
	var first error
	var once sync.Once
	// Serialize crates.io API lookups and allow at most one per second.
	api := time.NewTicker(time.Second)
	defer api.Stop()
	var apiLock sync.Mutex
	fallback := func(c registryCrate) error {
		apiLock.Lock()
		defer apiLock.Unlock()
		for version := range c.versions {
			select {
			case <-ctx.Done():
				return ctx.Err()
			case <-api.C:
			}
			api.Reset(time.Second)
			data, err := c.fetch(ctx, client, "https://crates.io/api/v1/crates/"+c.name+"/"+url.PathEscape(version))
			if err != nil {
				return err
			}
			if err := c.verifyVersion(data, version); err != nil {
				return err
			}
		}
		return nil
	}
	for range 6 {
		wg.Go(func() {
			for c := range jobs {
				var data []byte
				var err error
				for attempt := range 2 {
					if ctx.Err() != nil {
						return
					}
					data, err = c.fetch(ctx, client, "https://index.crates.io/"+indexPath(c.name))
					if err == nil {
						break
					}
					time.Sleep(time.Duration(attempt+1) * time.Second)
				}
				if err == nil {
					err = c.verify(data)
				} else {
					fmt.Fprintf(os.Stderr, "Sparse index unavailable for %s, checking locked versions at crates.io\n", c.name)
					err = fallback(c)
				}
				if err != nil {
					once.Do(func() { first = err; cancel() })
					return
				}
			}
		})
	}
	count := 0
send:
	for _, c := range crates {
		select {
		case jobs <- c:
			count += len(c.versions)
		case <-ctx.Done():
			break send
		}
	}
	close(jobs)
	wg.Wait()
	if first != nil {
		return 0, first
	}
	if ctx.Err() != nil {
		return 0, ctx.Err()
	}
	return count, nil
}

func onlyYankErrors(log []byte) bool {
	found := false
	for line := range bytes.Lines(log) {
		if !bytes.Contains(line, []byte("error:")) {
			continue
		}
		if !bytes.HasPrefix(line, []byte("error: couldn't check if the package is yanked: registry: ")) || bytes.Count(line, []byte("error:")) != 1 {
			return false
		}
		found = true
	}
	return found
}
