//go:build darwin

// android-udp-carrier is an emulator acceptance tool, never part of the VPN application.
// It preserves QUIC/TLS bytes and binds only its outgoing UDP sockets to the physical NIC.
package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"net"
	"net/netip"
	"os"
	"os/signal"
	"strings"
	"sync"
	"syscall"
	"time"
)

type outbound struct {
	Tag      string `json:"tag"`
	Settings struct {
		Vnext []struct {
			Address string `json:"address"`
			Port    int    `json:"port"`
		} `json:"vnext"`
	} `json:"settings"`
}
type input struct {
	Outbounds []outbound `json:"outbounds"`
}
type relay struct {
	listener *net.UDPConn
	target   string
	index    int
	mu       sync.Mutex
	peers    map[string]*net.UDPConn
}

func (r *relay) serve(ctx context.Context) {
	buffer := make([]byte, 65535)
	for {
		n, client, err := r.listener.ReadFromUDP(buffer)
		if err != nil {
			return
		}
		r.mu.Lock()
		peer := r.peers[client.String()]
		if peer == nil && len(r.peers) < 32 {
			dialer := net.Dialer{Timeout: 5 * time.Second, Control: func(_, _ string, raw syscall.RawConn) error {
				var binding error
				if err := raw.Control(func(fd uintptr) {
					binding = syscall.SetsockoptInt(int(fd), syscall.IPPROTO_IP, syscall.IP_BOUND_IF, r.index)
				}); err != nil {
					return err
				}
				return binding
			}}
			socket, err := dialer.DialContext(ctx, "udp4", r.target)
			if err == nil {
				peer = socket.(*net.UDPConn)
				fmt.Println("UDP carrier opened", r.target)
				r.peers[client.String()] = peer
				go func(peer *net.UDPConn, client *net.UDPAddr) {
					defer func() { r.mu.Lock(); delete(r.peers, client.String()); r.mu.Unlock(); peer.Close() }()
					response := make([]byte, 65535)
					first := true
					for {
						peer.SetReadDeadline(time.Now().Add(90 * time.Second))
						size, err := peer.Read(response)
						if err != nil {
							return
						}
						if first {
							fmt.Println("UDP carrier received upstream datagrams", r.target)
							first = false
						}
						if _, err = r.listener.WriteToUDP(response[:size], client); err != nil {
							return
						}
					}
				}(peer, client)
			}
		}
		r.mu.Unlock()
		if peer != nil {
			_, _ = peer.Write(buffer[:n])
		}
	}
}
func run() error {
	path := flag.String("nodes", "", "Private acceptance node source")
	ready := flag.String("ready", "", "Private carrier endpoint manifest")
	nic := flag.String("interface", "en0", "Physical macOS interface")
	flag.Parse()
	if *path == "" || *ready == "" {
		return errors.New("nodes and ready paths are required")
	}
	device, err := net.InterfaceByName(*nic)
	if err != nil {
		return errors.New("physical interface unavailable")
	}
	data, err := os.ReadFile(*path)
	if err != nil {
		return errors.New("private node source unavailable")
	}
	var source input
	if json.Unmarshal(data, &source) != nil || len(source.Outbounds) != 2 {
		return errors.New("expected exactly two acceptance nodes")
	}
	ctx, cancel := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer cancel()
	endpoints := map[string]int{}
	var relays []*relay
	for _, out := range source.Outbounds {
		code := ""
		if strings.Contains(out.Tag, "AKL") {
			code = "AKL"
		} else if strings.Contains(out.Tag, "IAD") {
			code = "IAD"
		}
		if code == "" || len(out.Settings.Vnext) != 1 {
			return errors.New("only AKL and IAD may be tested")
		}
		endpoint := out.Settings.Vnext[0]
		address, err := netip.ParseAddr(endpoint.Address)
		if err != nil || !address.Is4() || endpoint.Port != 443 {
			return errors.New("expected pinned IPv4 QUIC endpoint")
		}
		listener, err := net.ListenUDP("udp4", &net.UDPAddr{IP: net.IPv4(127, 0, 0, 1), Port: 0})
		if err != nil {
			return err
		}
		r := &relay{listener: listener, target: net.JoinHostPort(address.String(), "443"), index: device.Index, peers: map[string]*net.UDPConn{}}
		relays = append(relays, r)
		endpoints[code] = listener.LocalAddr().(*net.UDPAddr).Port
		go r.serve(ctx)
	}
	defer func() {
		for _, r := range relays {
			r.listener.Close()
			r.mu.Lock()
			for _, p := range r.peers {
				p.Close()
			}
			r.mu.Unlock()
		}
	}()
	probe, err := net.ListenUDP("udp4", &net.UDPAddr{IP: net.IPv4(127, 0, 0, 1)})
	if err != nil {
		return err
	}
	defer probe.Close()
	go func() {
		buffer := make([]byte, 128)
		for {
			n, peer, err := probe.ReadFromUDP(buffer)
			if err != nil {
				return
			}
			_, _ = probe.WriteToUDP(buffer[:n], peer)
		}
	}()
	manifest, _ := json.Marshal(map[string]any{"pid": os.Getpid(), "probePort": probe.LocalAddr().(*net.UDPAddr).Port, "ports": endpoints, "interface": *nic, "scope": "emulator-only physical UDP carrier; original QUIC and TLS unchanged"})
	if err = os.WriteFile(*ready, manifest, 0600); err != nil {
		return err
	}
	fmt.Println(string(manifest))
	<-ctx.Done()
	return nil
}
func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
