package engineering

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"time"
)

type Distribution struct {
	Median  float64   `json:"median"`
	P95     float64   `json:"p95"`
	Min     float64   `json:"min"`
	Max     float64   `json:"max"`
	Samples []float64 `json:"samples"`
}

func distribution(v []float64) Distribution {
	copyV := append([]float64{}, v...)
	sort.Float64s(copyV)
	n := len(copyV)
	if n == 0 {
		return Distribution{}
	}
	return Distribution{Median: copyV[n/2], P95: copyV[(95*n+99)/100-1], Min: copyV[0], Max: copyV[n-1], Samples: v}
}
func socks(address string) error {
	c, e := net.DialTimeout("tcp", address, 300*time.Millisecond)
	if e != nil {
		return e
	}
	defer c.Close()
	c.SetDeadline(time.Now().Add(time.Second))
	if _, e = c.Write([]byte{5, 1, 0}); e != nil {
		return e
	}
	var b [2]byte
	if _, e = io.ReadFull(c, b[:]); e != nil {
		return e
	}
	if b != [2]byte{5, 0} {
		return errors.New("unexpected SOCKS handshake")
	}
	return nil
}
func bench(ctx context.Context, root string, args []string) error {
	f := flag.NewFlagSet("bench", flag.ContinueOnError)
	count := f.Int("samples", 10, "isolated startup samples")
	out := f.String("out", "audit/engineering/baseline.json", "report path")
	core := f.String("core", "artifacts/core/xray", "official local core")
	ui := f.Bool("ui", false, "also measure offline shared-UI startup in isolated Chromium")
	baseline := f.String("baseline", "", "optional same-host reference JSON")
	regression := f.Float64("max-regression-percent", 25, "maximum median regression against an explicit reference")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *count < 3 || *count > 100 {
		return errors.New("samples must be 3..100")
	}
	if *regression < 0 || *regression > 100 {
		return errors.New("regression threshold must be 0..100 percent")
	}
	if !filepath.IsAbs(*core) {
		*core = filepath.Join(root, *core)
	}
	if !filepath.IsAbs(*out) {
		*out = filepath.Join(root, *out)
	}
	fixture, e := os.MkdirTemp("", "opengodai-benchmark-")
	if e != nil {
		return e
	}
	defer os.RemoveAll(fixture)
	var startup, connect, rss, cpu []float64
	for n := 0; n < *count; n++ {
		listener, e := net.Listen("tcp", "127.0.0.1:0")
		if e != nil {
			return e
		}
		addr := listener.Addr().String()
		port := listener.Addr().(*net.TCPAddr).Port
		listener.Close()
		path := filepath.Join(fixture, fmt.Sprintf("config-%d.json", n))
		config := map[string]any{"log": map[string]any{"loglevel": "none"}, "inbounds": []any{map[string]any{"listen": "127.0.0.1", "port": port, "protocol": "socks", "settings": map[string]any{"auth": "noauth"}}}, "outbounds": []any{map[string]any{"protocol": "blackhole"}}}
		if e = writeJSON(path, config); e != nil {
			return e
		}
		start := time.Now()
		process := exec.CommandContext(ctx, *core, "run", "-c", path)
		process.Stdout = io.Discard
		process.Stderr = io.Discard
		if e = process.Start(); e != nil {
			return e
		}
		ready := false
		for time.Since(start) < 5*time.Second {
			if socks(addr) == nil {
				ready = true
				break
			}
			time.Sleep(2 * time.Millisecond)
		}
		if !ready {
			process.Process.Kill()
			process.Wait()
			return errors.New("isolated core did not become ready")
		}
		startup = append(startup, float64(time.Since(start).Microseconds())/1000)
		for j := 0; j < 20; j++ {
			s := time.Now()
			if e = socks(addr); e != nil {
				process.Process.Kill()
				process.Wait()
				return e
			}
			connect = append(connect, float64(time.Since(s).Microseconds())/1000)
		}
		if runtime.GOOS != "windows" {
			b, e := output(root, "ps", "-o", "rss=", "-p", strconv.Itoa(process.Process.Pid))
			if e == nil {
				v, e := strconv.ParseFloat(strings.TrimSpace(string(b)), 64)
				if e == nil {
					rss = append(rss, v/1024)
				}
			}
		}
		process.Process.Kill()
		process.Wait()
		cpu = append(cpu, process.ProcessState.UserTime().Seconds()+process.ProcessState.SystemTime().Seconds())
	}
	i, e := identity(root)
	if e != nil {
		return e
	}
	report := map[string]any{"schemaVersion": 1, "identity": i, "createdAt": time.Now().UTC(), "host": map[string]any{"os": runtime.GOOS, "arch": runtime.GOARCH, "logicalCpus": runtime.NumCPU()}, "scope": "isolated official core, loopback SOCKS only; no TUN, external nodes or live app changes", "coreStartupMs": distribution(startup), "loopbackSocksHandshakeMs": distribution(connect), "coreRssMiB": distribution(rss), "coreCpuSecondsPerSample": distribution(cpu), "energy": map[string]any{"status": "not_measured", "reason": "use the explicit energy command; CPU time is not energy consumption"}}
	if len(rss) == 0 {
		report["coreRssMiB"] = nil
		report["memoryStatus"] = "unavailable: no process RSS collector"
	}
	if *ui {
		uiOut := filepath.Join(fixture, "ui.json")
		env := []string{"OPENGODAI_UI_BENCHMARK_ONLY=1", "OPENGODAI_BENCHMARK_OUTPUT=" + uiOut}
		if e = command(ctx, root, env, "cargo", "test", "--locked", "-p", "ai-free-vpn", "--lib", "built_ui_all_panels_and_languages_offline", "--", "--ignored"); e != nil {
			return e
		}
		b, e := read(uiOut)
		if e != nil {
			return fmt.Errorf("shared UI benchmark did not emit a result: %w", e)
		}
		var result any
		if e = json.Unmarshal(b, &result); e != nil {
			return e
		}
		report["sharedUi"] = result
	}
	if e = writeJSON(*out, report); e != nil {
		return e
	}
	if *baseline != "" {
		if !filepath.IsAbs(*baseline) {
			*baseline = filepath.Join(root, *baseline)
		}
		data, e := read(*baseline)
		if e != nil {
			return e
		}
		var previous map[string]any
		if e = json.Unmarshal(data, &previous); e != nil {
			return e
		}
		data, _ = json.Marshal(report)
		var current map[string]any
		json.Unmarshal(data, &current)
		if e = compareBenchmark(previous, current, *regression); e != nil {
			return e
		}
	}
	fmt.Printf("Core startup median %.2f ms; SOCKS handshake median %.3f ms; RSS median %.2f MiB. Report: %s\n", distribution(startup).Median, distribution(connect).Median, distribution(rss).Median, *out)
	return nil
}

func compareBenchmark(previous, current map[string]any, percent float64) error {
	before, ok := previous["host"].(map[string]any)
	if !ok {
		return errors.New("baseline host missing")
	}
	after, ok := current["host"].(map[string]any)
	if !ok {
		return errors.New("current host missing")
	}
	for _, key := range []string{"os", "arch", "logicalCpus"} {
		if fmt.Sprint(before[key]) != fmt.Sprint(after[key]) {
			return errors.New("refusing cross-host baseline comparison")
		}
	}
	for _, key := range []string{"coreStartupMs", "loopbackSocksHandshakeMs", "coreRssMiB", "coreCpuSecondsPerSample"} {
		a, ok := previous[key].(map[string]any)
		if !ok {
			return fmt.Errorf("baseline metric missing: %s", key)
		}
		b, ok := current[key].(map[string]any)
		if !ok {
			return fmt.Errorf("current metric missing: %s", key)
		}
		x, xok := a["median"].(float64)
		y, yok := b["median"].(float64)
		if !xok || !yok || x <= 0 {
			return fmt.Errorf("invalid baseline metric: %s", key)
		}
		if y > x*(1+percent/100) {
			return fmt.Errorf("%s median regressed %.1f%%; allowed %.1f%%", key, (y/x-1)*100, percent)
		}
	}
	return nil
}
func energy(ctx context.Context, root string, args []string) error {
	f := flag.NewFlagSet("energy", flag.ContinueOnError)
	seconds := f.Int("seconds", 30, "measurement window")
	out := f.String("out", "audit/engineering/energy.json", "report path")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *seconds < 1 || *seconds > 3600 {
		return errors.New("seconds must be 1..3600")
	}
	if !filepath.IsAbs(*out) {
		*out = filepath.Join(root, *out)
	}
	result := map[string]any{"schemaVersion": 1, "createdAt": time.Now().UTC(), "scope": "whole-system CPU package power, not per-app battery usage", "seconds": *seconds, "status": "unavailable"}
	if runtime.GOOS != "darwin" {
		result["reason"] = "this collector currently requires macOS powermetrics"
		writeJSON(*out, result)
		return errors.New("energy measurement unavailable on this host")
	}
	// Do not request privileges or passwords. Run from a separately authorized root session when needed.
	c := exec.CommandContext(ctx, "/usr/bin/powermetrics", "--samplers", "cpu_power", "-n", strconv.Itoa(*seconds), "-i", "1000")
	b, e := c.CombinedOutput()
	if e != nil {
		result["reason"] = "powermetrics requires a separately authorized session and supported hardware"
		writeJSON(*out, result)
		return errors.New("energy unavailable; report records the missing permission/hardware condition")
	}
	re := regexp.MustCompile(`CPU Power:\s*([0-9.]+)\s*mW`)
	var samples []float64
	scanner := bufio.NewScanner(strings.NewReader(string(b)))
	for scanner.Scan() {
		if m := re.FindStringSubmatch(scanner.Text()); m != nil {
			v, e := strconv.ParseFloat(m[1], 64)
			if e == nil {
				samples = append(samples, v)
			}
		}
	}
	if len(samples) == 0 {
		result["reason"] = "powermetrics returned no recognized CPU power samples"
		writeJSON(*out, result)
		return errors.New("unrecognized energy output; no measurement invented")
	}
	sum := 0.0
	for _, v := range samples {
		sum += v
	}
	result["status"] = "measured"
	result["cpuPackagePowerMilliwatts"] = distribution(samples)
	result["estimatedCpuPackageJoulesAt1sIntervals"] = sum / 1000
	return writeJSON(*out, result)
}

func observe(ctx context.Context, root string, args []string) error {
	f := flag.NewFlagSet("observe", flag.ContinueOnError)
	pid := f.Int("pid", 0, "existing process ID; read-only sampling")
	seconds := f.Int("seconds", 10, "sampling window")
	out := f.String("out", "audit/engineering/process-memory.json", "report path")
	if e := f.Parse(args); e != nil {
		return e
	}
	if *pid < 1 || *seconds < 1 || *seconds > 3600 {
		return errors.New("valid PID and 1..3600 seconds required")
	}
	if runtime.GOOS == "windows" {
		return errors.New("read-only ps sampler currently supports macOS and Linux")
	}
	if !filepath.IsAbs(*out) {
		*out = filepath.Join(root, *out)
	}
	var memory, cpu []float64
	for n := 0; n < *seconds; n++ {
		b, e := output(root, "ps", "-o", "rss=,pcpu=", "-p", strconv.Itoa(*pid))
		if e != nil {
			return errors.New("target process unavailable; no result invented")
		}
		fields := strings.Fields(string(b))
		if len(fields) != 2 {
			return errors.New("unrecognized ps output")
		}
		rss, e := strconv.ParseFloat(fields[0], 64)
		if e != nil {
			return e
		}
		usage, e := strconv.ParseFloat(fields[1], 64)
		if e != nil {
			return e
		}
		memory = append(memory, rss/1024)
		cpu = append(cpu, usage)
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(time.Second):
		}
	}
	return writeJSON(*out, map[string]any{"schemaVersion": 1, "createdAt": time.Now().UTC(), "pid": *pid, "scope": "existing main process RSS and ps CPU percent; excludes separate WebView/helper processes, not battery consumption", "readOnly": true, "rssMiB": distribution(memory), "cpuPercent": distribution(cpu)})
}
