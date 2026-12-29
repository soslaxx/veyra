package main

import (
	"context"
	"crypto/rand"
	"encoding/binary"
	"fmt"
	"io"
	"net"
	"os"
	"strconv"
	"time"

	"gvisor.dev/gvisor/pkg/buffer"
	"gvisor.dev/gvisor/pkg/tcpip"
	"gvisor.dev/gvisor/pkg/tcpip/adapters/gonet"
	"gvisor.dev/gvisor/pkg/tcpip/header"
	"gvisor.dev/gvisor/pkg/tcpip/link/channel"
	"gvisor.dev/gvisor/pkg/tcpip/network/ipv4"
	"gvisor.dev/gvisor/pkg/tcpip/network/ipv6"
	"gvisor.dev/gvisor/pkg/tcpip/stack"
	"gvisor.dev/gvisor/pkg/tcpip/transport/tcp"
	"gvisor.dev/gvisor/pkg/waiter"
)

// Only TCP packets cross the pipe. Accepted streams go back to the
// existing routing engine, including DNS and process-based rules.
func runGVisor() {
	if len(os.Args) != 4 {
		return
	}
	port, err := strconv.ParseUint(os.Args[2], 10, 16)
	if err != nil || port == 0 {
		return
	}
	mtu, err := strconv.ParseUint(os.Args[3], 10, 16)
	if err != nil || mtu < 576 {
		return
	}
	address := fmt.Sprintf("127.0.0.1:%d", port)
	var token [32]byte
	if _, err := rand.Read(token[:]); err != nil {
		return
	}
	ep := channel.New(1024, uint32(mtu), "")
	s := stack.New(stack.Options{
		NetworkProtocols:   []stack.NetworkProtocolFactory{ipv4.NewProtocol, ipv6.NewProtocol},
		TransportProtocols: []stack.TransportProtocolFactory{tcp.NewProtocol},
	})
	if s.CreateNIC(1, ep) != nil || s.SetPromiscuousMode(1, true) != nil || s.SetSpoofing(1, true) != nil {
		return
	}
	s.SetRouteTable([]tcpip.Route{{Destination: header.IPv4EmptySubnet, NIC: 1}, {Destination: header.IPv6EmptySubnet, NIC: 1}})
	fw := tcp.NewForwarder(s, 0, 1024, func(r *tcp.ForwarderRequest) {
		id := r.ID()
		var q waiter.Queue
		end, e := r.CreateEndpoint(&q)
		r.Complete(e != nil)
		if e != nil {
			return
		}
		incoming := gonet.NewTCPConn(&q, end)
		defer incoming.Close()
		stream, err := net.DialTimeout("tcp4", address, 3*time.Second)
		if err != nil {
			return
		}
		defer stream.Close()
		out := stream.(*net.TCPConn)
		src := net.JoinHostPort(id.RemoteAddress.String(), strconv.Itoa(int(id.RemotePort)))
		dst := net.JoinHostPort(id.LocalAddress.String(), strconv.Itoa(int(id.LocalPort)))
		if _, err := fmt.Fprintf(out, "%s%s %s\n", token[:], src, dst); err != nil {
			return
		}
		done := make(chan struct{})
		go func() { io.Copy(out, incoming); out.CloseWrite(); close(done) }()
		io.Copy(incoming, out)
		incoming.CloseWrite()
		select {
		case <-done:
		case <-time.After(30 * time.Second):
		}
	})
	s.SetTransportProtocolHandler(tcp.ProtocolNumber, fw.HandlePacket)
	if _, err := os.Stdout.Write(token[:]); err != nil {
		return
	}
	go func() {
		for {
			pkt := ep.ReadContext(context.Background())
			if pkt == nil {
				return
			}
			view := pkt.ToView()
			data := view.AsSlice()
			frame := make([]byte, len(data)+4)
			binary.BigEndian.PutUint32(frame, uint32(len(data)))
			copy(frame[4:], data)
			view.Release()
			pkt.DecRef()
			if _, err := os.Stdout.Write(frame); err != nil {
				os.Exit(1)
			}
		}
	}()
	for {
		var n uint32
		if binary.Read(os.Stdin, binary.BigEndian, &n) != nil || n < 20 || n > 65535 {
			return
		}
		data := make([]byte, n)
		if _, err := io.ReadFull(os.Stdin, data); err != nil {
			return
		}
		protocol := ipv4.ProtocolNumber
		if data[0]>>4 == 6 {
			protocol = ipv6.ProtocolNumber
		}
		pkt := stack.NewPacketBuffer(stack.PacketBufferOptions{Payload: buffer.MakeWithData(data)})
		ep.InjectInbound(protocol, pkt)
		pkt.DecRef()
	}
}
