# Lancé par nixos-test-driver --test-script. start_all et machine sont injectés.
start_all()
machine.wait_for_unit("multi-user.target")
machine.wait_until_succeeds(
    "test -e /run/user/1000/wayland-1 || test -e /run/user/1000/wayland-0",
    timeout=300,
)
machine.succeed("su - tester -c 'greninja-test > /tmp/greninja.log 2>&1 &'")
machine.wait_until_succeeds("test -S /run/user/1000/greninja/control.sock", timeout=30)
print("Milotic est lancé. Ctrl-C dans ce terminal arrête la VM.")
machine.sleep(3600)
