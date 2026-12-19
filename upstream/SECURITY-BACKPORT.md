# Xray-core v26.11.9 dependency security backport

2026-12-17 · authorized by the project owner for release 0.1.18

## Why

The latest XTLS Xray-core and libXray releases remain v26.11.9 (2026-11-09). The official
desktop binaries embed Go 1.27.3 and still report 15 govulncheck advisory matches; the
official Android library reports 8. Upstream main 8822721 has the x/net 0.65.0,
x/crypto 0.61.0 and compress 1.20.4 bumps and a closed-but-unmerged pion/dtls 3.1.16
PR (#7616), but no newer official release exists. On 2026-12-17 the owner authorized
releasing a source-rebuilt security update instead of keeping the pinned release at 0.1.17.

## Input and change

- Base: XTLS/Xray-core tag v26.11.9, commit 676eaf66f8f05d4d558ee7a74b4736623d3feeb9.
- Build toolchain: go1.27.5. Language directive remains go 1.27.
- Dependencies changed only: golang.org/x/net 0.65.0, golang.org/x/crypto 0.61.0,
  github.com/klauspost/compress 1.20.4, github.com/pion/dtls/v3 3.1.16 (adds
  github.com/pion/transport/v5 5.0.0), plus go mod tidy's transitive updates
  (x/sync 0.25.0, x/sys 0.51.0, x/text 0.45.0, x/tools 0.53.0).
- No protocol or application source was changed in the core.
- Build flags follow the upstream release workflow: CGO_ENABLED=0, -trimpath,
  -buildvcs=false, -gcflags=all=-l=4, -s -w -buildid= and core.build=v26.11.9-security-backport;
  GOAMD64=v2 for darwin/amd64 and windows/amd64; GOARM64=v8.4 for darwin/arm64 and
  GOARM64=v8.2 for windows/arm64.
- Android: XTLS/libXray main 69def19be2028c4f7f2b638dc46c359808bae525 built with the same
  local Xray-core through its documented `build/main.py android local` path, Go 1.27.5,
  Android NDK 30.0.16248370, LIBXRAY_ANDROID_API=26. The zip contains the rebuilt AAR.

## Evidence

Evidence lives in the ignored tree audit/release-0.1.18/ (source-scan backport, six binary
scans, Android libgojni scan, build logs). All scans use govulncheck v1.9.0 and database
2026-12-16T21:59:06Z and report zero findings for all five desktop targets and libgojni.so.
Six desktop hashes replace upstream/core-pins.json; Android archive hash is in
native/toolchain-lock.json and scripts/native/fetch_libxray.sh.

That is a local-source security backport, not an upstream-signed official artifact. The
normal formal delivery gate still requires platform signing, physical-device acceptance
and review; 0.1.18 is labeled local distribution like 0.1.17. Replace this backport with
the next official XTLS release after it is verified and fix both pin files again.
