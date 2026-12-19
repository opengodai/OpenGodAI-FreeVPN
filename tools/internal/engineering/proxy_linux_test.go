package engineering

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"testing"
	"time"
)

// Only run inside a disposable guest with a verified package installed.
// All connections end at SOCKS method negotiation on the loopback interface.
func TestInstalledLinuxProxy(t *testing.T) {
	if os.Getenv("OPENGODAI_PACKAGE_FIXTURE") != "isolated" {
		t.Skip("requires an isolated Linux package fixture")
	}
	if os.Geteuid() == 0 || os.Getpid() < 2 {
		t.Fatal("requires a non-root test process with a parent")
	}
	for _, mode := range []string{"cancel", "crash", "parent", "stop"} {
		if !t.Run(mode, func(t *testing.T) {
			count := 1
			if mode == "stop" {
				count = 100
			}
			for i := 1; i <= count; i++ {
				checkLocalSession(t, mode)
				if i%25 == 0 {
					t.Logf("%d clean starts, SOCKS handshakes and stops", i)
				}
			}
		}) {
			return
		}
	}
}

func checkLocalSession(t *testing.T, mode string) {
	t.Helper()
	const app = "/usr/bin/ai-free-vpn"
	const core = "/usr/lib/OpenGodAI FreeVPN/xray/xray"
	dir := t.TempDir()
	listener, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	address := listener.Addr().String()
	port := listener.Addr().(*net.TCPAddr).Port
	listener.Close()
	config := fmt.Sprintf(`{"log":{"loglevel":"none"},"inbounds":[{"listen":"127.0.0.1","port":%d,"protocol":"socks","settings":{"auth":"noauth"}}],"outbounds":[{"protocol":"blackhole"}]}`, port)
	touch := func(name string) {
		if err := os.WriteFile(filepath.Join(dir, name), nil, 0600); err != nil {
			t.Fatal(err)
		}
	}
	if mode == "cancel" {
		touch("stop")
	}
	ctx, cancel := context.WithTimeout(t.Context(), 20*time.Second)
	defer cancel()
	cmd := exec.CommandContext(ctx, app, "--proxy-helper", dir, core, strconv.Itoa(os.Getpid()))
	if mode == "parent" {
		// Keep a real intermediate parent alive until the successful handshake.
		cmd = exec.CommandContext(ctx, "sh", "-c", `exec 3<&0
  "$1" --proxy-helper "$2" "$3" "$$" <&3 &
  while [ ! -e "$2/leave" ]; do sleep .05; done`, "sh", app, dir, core)
	}
	cmd.Stdin = strings.NewReader(config)
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	defer func() {
		if cmd.ProcessState == nil {
			touch("stop")
			touch("leave")
			cmd.Wait()
		}
	}()
	type proxyStatus struct {
		Ready        bool
		State, Error string
		CorePid      int
	}
	var status proxyStatus
	await := func(state string) {
		for {
			data, err := os.ReadFile(filepath.Join(dir, "ready.json"))
			var clearStatus proxyStatus
			if err == nil && json.Unmarshal(data, &clearStatus) == nil {
				status = clearStatus
				if status.State == state && status.Ready == (state == "connected") {
					return
				}
				if status.State == "error" {
					t.Fatalf("%s while waiting for %s", status.Error, state)
				}
			}
			if ctx.Err() != nil {
				t.Fatalf("timeout waiting for %s", state)
			}
			time.Sleep(25 * time.Millisecond)
		}
	}
	pid := 0
	if mode != "cancel" {
		await("connected")
		pid = status.CorePid
		if pid < 2 {
			t.Fatal("missing core PID")
		}
		if err := socks(address); err != nil {
			t.Fatal("reported ready before SOCKS handshake succeeded", err)
		}
		switch mode {
		case "crash":
			process, err := os.FindProcess(pid)
			if err != nil {
				t.Fatal(err)
			}
			defer process.Release()
			exe, err := os.Readlink(fmt.Sprintf("/proc/%d/exe", pid))
			procStatus, readErr := os.ReadFile(fmt.Sprintf("/proc/%d/status", pid))
			args, argsErr := os.ReadFile(fmt.Sprintf("/proc/%d/cmdline", pid))
			// Under Rosetta the kernel exposes the interpreter as the executable.
			if err != nil || readErr != nil || argsErr != nil || (exe != core && exe != "/mnt/lima-rosetta/rosetta") ||
				string(args) != core+"\x00run\x00-config\x00stdin:\x00" || !strings.Contains(string(procStatus), fmt.Sprintf("\nPPid:\t%d\n", cmd.Process.Pid)) {
				t.Fatal("refusing to signal an unverified child")
			}
			if err := process.Signal(syscall.SIGTERM); err != nil {
				t.Fatal(err)
			}
		case "parent":
			touch("leave")
		default:
			touch("stop")
		}
	}
	err = cmd.Wait()
	if mode == "crash" {
		var failure *exec.ExitError
		if !errors.As(err, &failure) || failure.ExitCode() != 1 {
			t.Fatalf("unexpected crash status: %v", err)
		}
		await("error")
		if status.Error != "E_CORE_EXIT" {
			t.Fatal("missing core error")
		}
	} else {
		if err != nil {
			t.Fatal(err)
		}
		await("disconnected")
	}
	if pid != 0 {
		if _, err := os.Stat(fmt.Sprintf("/proc/%d", pid)); !os.IsNotExist(err) {
			t.Fatal("core still present")
		}
	}
	if socks(address) == nil {
		t.Fatal("proxy still accepting connections")
	}
}
