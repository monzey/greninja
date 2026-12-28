#!/usr/bin/env bash
# Run from the workspace root with Weston on PATH.
set -euo pipefail
XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR
unset DISPLAY WAYLAND_SOCKET
export WAYLAND_DISPLAY=host LIBGL_ALWAYS_SOFTWARE=1
cd "$XDG_RUNTIME_DIR"

cleanup() {
    for pid in ${flower:-} ${server:-} ${host:-}; do
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    done
    if [[ $1 != 0 ]]; then tail -n 15 ./*.log; fi
    rm -rf -- "${XDG_RUNTIME_DIR:?}"
}
trap 'cleanup $?' EXIT
wait_for() {
    for _ in {1..100}; do
        if "$@"; then return 0; fi
        sleep 0.05
    done
    return 1
}
frames() {
    grep -Ec 'wl_surface[#@][0-9]+[.]attach[(]wl_buffer' host-client.log
}

weston --backend=headless --socket=host --no-config --idle-time=0 2>weston.log &
host=$!
wait_for test -S host
WAYLAND_DEBUG=client "$OLDPWD/target/debug/greninja-compositor" >socket 2>host-client.log &
server=$!
wait_for grep -q "^WAYLAND_DISPLAY=greninja-$server$" socket
wait_for grep -q 'attach(wl_buffer' host-client.log
before=$(frames)
WAYLAND_DISPLAY="greninja-$server" WAYLAND_DEBUG=client weston-flower 2>flower.log &
flower=$!
wait_for grep -q 'ack_configure(' flower.log
wait_for grep -q 'attach(wl_buffer' flower.log
wait_for grep -Eq 'wl_callback[#@][0-9]+[.]done' flower.log
wait_for grep -q 'enter(wl_output' flower.log
sleep 1
after=$(frames)
test "$after" -gt "$((before + 1))"
sleep 0.5
kill -0 "$server" "$flower"
test "$(frames)" -eq "$after"
echo "$((after - before)) images à l’ouverture, aucune soumission pendant les 500 ms suivantes."
