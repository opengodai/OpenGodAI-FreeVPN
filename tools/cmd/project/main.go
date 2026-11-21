// Unified engineering entry; never changes an installed app or a live VPN.
package main

import (
	"ai.opengod.freevpn/tools/internal/engineering"
	"flag"
	"fmt"
	"os"
)

func main() {
	root := flag.String("root", "..", "repository root")
	flag.Parse()
	if e := engineering.Run(*root, flag.Args()); e != nil {
		fmt.Fprintln(os.Stderr, e)
		os.Exit(1)
	}
}
