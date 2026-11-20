#!/bin/sh
# Explicit emulator fixture: terminate only the fixture UI and verify the separate tunnel.
set -eu
test "${OPENGODAI_ANDROID_LIFECYCLE_FIXTURE:-}" = isolated || exit 2
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
adb_bin=${ADB:-${ANDROID_HOME:?Set ANDROID_HOME}/platform-tools/adb}
serial=${ANDROID_SERIAL:-emulator-5554}
test "$("$adb_bin" -s "$serial" shell getprop ro.kernel.qemu | tr -d '\r')" = 1
"$adb_bin" -s "$serial" emu avd name | tr -d '\r' | grep -Fx AI_Free_VPN_Android17_ARM64 >/dev/null
cd "$project_root"
result_dir=$(mktemp -d)
forward_port=
trap 'if [ -n "$forward_port" ]; then "$adb_bin" -s "$serial" forward --remove "tcp:$forward_port"; fi; rm -rf "$result_dir"' EXIT HUP INT TERM
run_case() {
  "$adb_bin" -s "$serial" shell am instrument -w -r -e class "ai.opengod.freevpn.AndroidAcceptanceTest#$1" ai.opengod.freevpn.test/androidx.test.runner.AndroidJUnitRunner > "$result_dir/$1.txt"
  cat "$result_dir/$1.txt"
  tr -d '\r' < "$result_dir/$1.txt" | grep -Fx 'OK (1 test)' >/dev/null
}
run_case releasePrepareUiExitFixture
"$adb_bin" -s "$serial" pull /sdcard/Android/data/ai.opengod.freevpn/files/ui-exit-fixture.json "$result_dir/marker.json" >/dev/null
field() { perl -MJSON::PP -0777 -ne 'print decode_json($_)->{$ARGV[0]}; exit' "$result_dir/marker.json" "$1"; }
socks_port=$(field port)
snapshot() {
  for snapshot_attempt in 1 2 3; do
    if "$adb_bin" -s "$serial" shell uiautomator dump /sdcard/opengodai-ui-exit.xml >/dev/null &&
       "$adb_bin" -s "$serial" pull /sdcard/opengodai-ui-exit.xml "$result_dir/window.xml" >/dev/null; then
      return 0
    fi
    sleep 1
  done
  return 1
}
# Instrumentation can stop its target package. Perform the actual lifecycle check
# after it exits, with an ordinary uninstrumented Activity and real UI interaction.
"$adb_bin" -s "$serial" shell am start -n ai.opengod.freevpn/.MainActivity >/dev/null
sleep 3
coordinates=
for count in 1 2 3 4 5 6 7 8 9 10; do
  snapshot
  coordinates=$(perl -0777 -ne 'if(/<node[^>]*(?:content-desc|text)="连接 VPN"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/){print int(($1+$3)/2)," ",int(($2+$4)/2)}' "$result_dir/window.xml")
  if [ -n "$coordinates" ]; then break; fi
  sleep 1
done
test -n "$coordinates"
"$adb_bin" -s "$serial" shell input tap $coordinates
sleep 3
engine_pid=$("$adb_bin" -s "$serial" shell pidof ai.opengod.freevpn:vpn_engine | tr -d '\r')
ui_pid=$("$adb_bin" -s "$serial" shell pidof ai.opengod.freevpn | tr -d '\r')
test -n "$engine_pid"
test -n "$ui_pid"
"$adb_bin" -s "$serial" shell input keyevent KEYCODE_HOME
sleep 2
"$adb_bin" -s "$serial" shell am kill --user 0 ai.opengod.freevpn
for count in 1 2 3 4 5 6 7 8 9 10; do
  if ! "$adb_bin" -s "$serial" shell pidof ai.opengod.freevpn >/dev/null; then break; fi
  sleep 1
done
test -z "$("$adb_bin" -s "$serial" shell pidof ai.opengod.freevpn | tr -d '\r')"
test "$("$adb_bin" -s "$serial" shell pidof ai.opengod.freevpn:vpn_engine | tr -d '\r')" = "$engine_pid"
forward_port=$("$adb_bin" -s "$serial" forward tcp:0 "tcp:$socks_port")
perl -MIO::Socket::INET -e '
  local $SIG{ALRM}=sub{die "Fixture SOCKS deadline\n"}; alarm 4;
  my $s=IO::Socket::INET->new(PeerAddr=>"127.0.0.1",PeerPort=>$ARGV[0],Proto=>"tcp",Timeout=>3) or die "Fixture core unavailable\n";
  print {$s} pack("C*",5,1,0); my $reply="";
  while(length($reply)<2){my $n=sysread($s,my $part,2-length($reply));die "Fixture core closed\n" unless $n;$reply.=$part}
  die "Invalid fixture SOCKS reply\n" unless $reply eq pack("C*",5,0); alarm 0;
' "$forward_port"
echo 'UI exited; the original engine process and local SOCKS endpoint remain alive.'
"$adb_bin" -s "$serial" shell am start -n ai.opengod.freevpn/.MainActivity >/dev/null
for count in 1 2 3 4 5; do
  sleep 2
  snapshot
  if grep -E '(content-desc|text)="断开或取消连接"' "$result_dir/window.xml" >/dev/null; then break; fi
done
grep -E '(content-desc|text)="断开或取消连接"' "$result_dir/window.xml" >/dev/null
test "$("$adb_bin" -s "$serial" shell pidof ai.opengod.freevpn:vpn_engine | tr -d '\r')" = "$engine_pid"
test "$("$adb_bin" -s "$serial" shell pidof ai.opengod.freevpn | tr -d '\r')" != "$ui_pid"
echo 'A fresh UI process restored the existing connected session.'
run_case releaseCleanupUiExitFixture
