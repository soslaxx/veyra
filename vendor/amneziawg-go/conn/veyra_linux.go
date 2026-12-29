//go:build linux && !android

package conn

import (
	"golang.org/x/sys/unix"
	"syscall"
)

func init() {
	controlFns = append(controlFns, func(_, _ string, c syscall.RawConn) error {
		if VeyraInterface == "" {
			return nil
		}
		var err error
		if e := c.Control(func(fd uintptr) {
			err = unix.SetsockoptString(int(fd), unix.SOL_SOCKET, unix.SO_BINDTODEVICE, VeyraInterface)
		}); e != nil {
			return e
		}
		return err
	})
}
