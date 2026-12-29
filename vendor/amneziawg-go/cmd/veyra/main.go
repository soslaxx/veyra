// Veyra adapter. The device and the TCP/IP stack are provided by amneziawg-go.
// One ephemeral authenticated listener per profile, owned by the stdin pipe.
package main

import (
	"bufio"
	"bytes"
	"context"
	"crypto/rand"
	"crypto/subtle"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"github.com/amnezia-vpn/amneziawg-go/v3/conn"
	"github.com/amnezia-vpn/amneziawg-go/v3/device"
	"github.com/amnezia-vpn/amneziawg-go/v3/tun/netstack"
	"io"
	"net"
	"net/netip"
	"os"
	"runtime"
	"strconv"
	"strings"
	"time"
)

type Config struct {
	Addresses, DNS, Peers []string
	MTU                   int
	Device                string
}

func main() {
	runtime.GOMAXPROCS(2)
	if len(os.Args) > 1 && os.Args[1] == "--gvisor" {
		runGVisor()
		return
	}
	input := bufio.NewReader(os.Stdin)
	line, err := input.ReadBytes('\n')
	var cfg Config
	if err != nil || json.Unmarshal(line, &cfg) != nil {
		return
	}
	go func() { input.ReadByte(); os.Exit(0) }()
	var ips, dns []netip.Addr
	for _, s := range cfg.Addresses {
		ip, e := netip.ParseAddr(s)
		if e != nil {
			return
		}
		ips = append(ips, ip)
	}
	for _, s := range cfg.DNS {
		ip, e := netip.ParseAddr(s)
		if e != nil {
			return
		}
		dns = append(dns, ip)
	}
	if len(dns) == 0 {
		dns = append(dns, netip.MustParseAddr("1.1.1.1"))
	}
	var uplink *net.Interface
	settings := cfg.Device + "replace_peers=true\n"
	for _, peer := range cfg.Peers {
		for _, l := range strings.Split(peer, "\n") {
			if l == "" {
				continue
			}
			if strings.HasPrefix(l, "endpoint=") {
				addr, e := net.ResolveUDPAddr("udp", strings.TrimPrefix(l, "endpoint="))
				if e != nil {
					fmt.Println("ERR resolve")
					return
				}
				l = "endpoint=" + addr.String()
				if runtime.GOOS != "android" && uplink == nil {
					sock, e := net.DialUDP("udp", nil, addr)
					if e != nil {
						fmt.Println("ERR interface")
						return
					}
					local := sock.LocalAddr().(*net.UDPAddr).IP
					sock.Close()
					interfaces, _ := net.Interfaces()
					for i, iface := range interfaces {
						addrs, _ := iface.Addrs()
						for _, a := range addrs {
							ip, _, _ := net.ParseCIDR(a.String())
							if local.Equal(ip) {
								uplink = &interfaces[i]
							}
						}
					}
					if uplink == nil {
						fmt.Println("ERR interface")
						return
					}
				}
			}
			settings += l + "\n"
		}
	}
	bind := conn.NewStdNetBind()
	if uplink != nil {
		conn.VeyraInterface = uplink.Name
	}
	tun, stack, e := netstack.CreateNetTUN(ips, dns, cfg.MTU)
	if e != nil {
		fmt.Println("ERR device")
		return
	}
	d := device.NewDevice(tun, bind, device.NewLogger(device.LogLevelSilent, ""))
	defer d.Close()
	if d.IpcSet(settings) != nil {
		fmt.Println("ERR config")
		return
	}
	if d.Up() != nil {
		fmt.Println("ERR bind")
		return
	}
	if b, ok := bind.(conn.BindSocketToInterface); ok && uplink != nil {
		err4 := b.BindSocketToInterface4(uint32(uplink.Index), false)
		err6 := b.BindSocketToInterface6(uint32(uplink.Index), false)
		if err4 != nil && err6 != nil {
			fmt.Println("ERR bind")
			return
		}
	}
	listener, e := net.Listen("tcp4", "127.0.0.1:0")
	if e != nil {
		fmt.Println("ERR local")
		return
	}
	defer listener.Close()
	token := make([]byte, 24)
	if _, e = rand.Read(token); e != nil {
		return
	}
	secret := hex.EncodeToString(token)
	fmt.Println(listener.Addr().(*net.TCPAddr).Port, secret)
	gate := make(chan struct{}, 256)
	for {
		s, e := listener.Accept()
		if e != nil {
			return
		}
		select {
		case gate <- struct{}{}:
			go func() { defer func() { <-gate }(); handle(s, secret, stack) }()
		default:
			s.Close()
		}
	}
}
func take(r io.Reader, n int) []byte {
	b := make([]byte, n)
	if _, e := io.ReadFull(r, b); e != nil {
		return nil
	}
	return b
}
func ident(r io.Reader) []byte {
	n := take(r, 1)
	if n == nil {
		return nil
	}
	return take(r, int(n[0]))
}
func destination(r io.Reader) string {
	tag := take(r, 1)
	if tag == nil {
		return ""
	}
	var name string
	switch tag[0] {
	case 1, 4:
		n := 4
		if tag[0] == 4 {
			n = 16
		}
		ip := take(r, n)
		if ip == nil {
			return ""
		}
		name = net.IP(ip).String()
	case 3:
		name = string(ident(r))
	default:
		return ""
	}
	port := take(r, 2)
	if port == nil || name == "" {
		return ""
	}
	return net.JoinHostPort(name, strconv.Itoa(int(binary.BigEndian.Uint16(port))))
}
func handle(s net.Conn, secret string, stack *netstack.Net) {
	defer s.Close()
	s.SetDeadline(time.Now().Add(15 * time.Second))
	if !bytes.Equal(take(s, 1), []byte{5}) || !bytes.Contains(ident(s), []byte{2}) {
		return
	}
	s.Write([]byte{5, 2})
	if !bytes.Equal(take(s, 1), []byte{1}) || string(ident(s)) != "veyra" || subtle.ConstantTimeCompare(ident(s), []byte(secret)) != 1 {
		return
	}
	s.Write([]byte{1, 0})
	h := take(s, 3)
	if h == nil || h[0] != 5 {
		return
	}
	addr := destination(s)
	if addr == "" {
		return
	}
	if h[1] == 3 {
		udp(s, stack)
		return
	}
	if h[1] != 1 {
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), 12*time.Second)
	defer cancel()
	remote, e := stack.DialContext(ctx, "tcp", addr)
	if e != nil {
		s.Write([]byte{5, 4, 0, 1, 0, 0, 0, 0, 0, 0})
		return
	}
	defer remote.Close()
	s.Write([]byte{5, 0, 0, 1, 127, 0, 0, 1, 0, 0})
	s.SetDeadline(time.Time{})
	go func() {
		io.Copy(remote, s)
		if c, ok := remote.(interface{ CloseWrite() error }); ok {
			c.CloseWrite()
		} else {
			remote.Close()
		}
	}()
	io.Copy(s, remote)
}
func udp(ctrl net.Conn, stack *netstack.Net) {
	u, e := net.ListenUDP("udp4", &net.UDPAddr{IP: net.IPv4(127, 0, 0, 1)})
	if e != nil {
		return
	}
	defer u.Close()
	port := u.LocalAddr().(*net.UDPAddr).Port
	ctrl.Write([]byte{5, 0, 0, 1, 127, 0, 0, 1, byte(port >> 8), byte(port)})
	ctrl.SetDeadline(time.Time{})
	go func() { io.Copy(io.Discard, ctrl); u.Close() }()
	peers := map[string]net.Conn{}
	defer func() {
		for _, c := range peers {
			c.Close()
		}
	}()
	expired := make(chan string, 64)
	var client *net.UDPAddr
	buf := make([]byte, 65535)
	for {
		n, from, e := u.ReadFromUDP(buf)
		if e != nil {
			return
		}
		if !from.IP.IsLoopback() || n < 8 || !bytes.Equal(buf[:3], []byte{0, 0, 0}) {
			continue
		}
		if client == nil {
			client = from
		}
		if from.Port != client.Port {
			continue
		}
		r := bytes.NewReader(buf[3:n])
		dst := destination(r)
		if dst == "" {
			continue
		}
		for len(expired) > 0 {
			delete(peers, <-expired)
		}
		c := peers[dst]
		if c == nil {
			if len(peers) >= 64 {
				continue
			}
			c, e = stack.Dial("udp", dst)
			if e != nil {
				continue
			}
			peers[dst] = c
			header := bytes.Clone(buf[:n-r.Len()])
			go func() {
				defer func() { c.Close(); expired <- dst }()
				b := make([]byte, 65535)
				copy(b, header)
				for {
					c.SetReadDeadline(time.Now().Add(90 * time.Second))
					m, e := c.Read(b[len(header):])
					if e != nil {
						return
					}
					if _, e = u.WriteToUDP(b[:len(header)+m], from); e != nil {
						return
					}
				}
			}()
		}
		c.Write(buf[n-r.Len() : n])
	}
}
