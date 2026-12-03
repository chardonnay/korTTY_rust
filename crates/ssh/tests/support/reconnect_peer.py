"""Run two private OpenSSH fixtures for the forwarded transport-loss test.

Use --prepare-client-keys on a Unix test host to prepare both plain and
protected keys. Send only the .pub files to the OpenSSH peer. Keep the
private keys with the client fixture. The OpenSSH peer prints the route
JSON when both listeners are ready and runs until its caller stops it.
"""

import argparse
import getpass
import ipaddress
import json
from pathlib import Path
import selectors
import shutil
import signal
import socket
import subprocess


def listener(address):
    sock = socket.socket()
    sock.bind((address, 0))
    sock.listen()
    return sock


def endpoint(sock, address, username):
    return {"host": address, "port": sock.getsockname()[1], "username": username}


def stop(_signal, _frame):
    raise KeyboardInterrupt


def prepare_client_keys(directory):
    roles = ("target", "jump")
    for role in roles:
        for suffix in ("client", "client.pub", "protected"):
            path = directory / f"{role}-{suffix}"
            if path.exists() or path.is_symlink():
                raise FileExistsError(path)
    for role in roles:
        key = directory / f"{role}-client"
        protected = directory / f"{role}-protected"
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key], check=True)
        shutil.copy(key, protected)
        subprocess.run(
            ["ssh-keygen", "-q", "-p", "-P", "", "-N", f"ssh reconnect fixture {role} key",
             "-f", protected],
            check=True,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("listen_address", type=ipaddress.IPv4Address, nargs="?")
    parser.add_argument("--prepare-client-keys", action="store_true")
    args = parser.parse_args()
    directory = args.directory.resolve(strict=True)
    if not directory.is_dir() or directory.stat().st_mode & 0o077:
        raise ValueError("use a private fixture directory")
    if args.prepare_client_keys:
        if args.listen_address is not None:
            parser.error("--prepare-client-keys does not listen for SSH connections")
        prepare_client_keys(directory)
        return
    if args.listen_address is None:
        parser.error("supply the private SSH listen address")
    if not directory.is_relative_to(Path.home().resolve()):
        raise ValueError("use a private directory under the fixture user's home")
    if not (args.listen_address.is_private or args.listen_address.is_loopback):
        raise ValueError("use a private or loopback address")
    username = getpass.getuser()
    address = str(args.listen_address)
    server = "/usr/sbin/sshd"
    children = []
    signal.signal(signal.SIGTERM, stop)
    with selectors.DefaultSelector() as selector, listener("127.0.0.1") as target, listener(address) as jump:
        shell = directory / "fixture-shell"
        shell.write_text("printf 'automatic-reconnect-ready\\n'\nIFS= read -r line\n")
        target_endpoint = endpoint(target, "127.0.0.1", username)
        roles = [
            ("target", target, target_endpoint,
             f'AllowTcpForwarding no\nForceCommand /bin/sh "{shell}"\n'),
            ("jump", jump, endpoint(jump, address, username),
             f"AllowTcpForwarding local\nPermitOpen 127.0.0.1:{target_endpoint['port']}\n"
             "MaxSessions 0\n"),
        ]
        route = {}
        for role, sock, login, config in roles:
            key = directory / f"{role}-host"
            authorized = directory / f"{role}-client.pub"
            if not authorized.is_file():
                raise FileNotFoundError(authorized)
            subprocess.run(
                ["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key],
                check=True,
            )
            config_file = directory / f"{role}.conf"
            config_file.write_text(
                config
                + f'HostKey "{key}"\nAuthorizedKeysFile "{authorized}"\nAllowUsers {username}\n'
                + "PasswordAuthentication no\nKbdInteractiveAuthentication no\nPubkeyAuthentication yes\n"
                + "UsePAM no\nStrictModes yes\nPermitUserRC no\nAllowAgentForwarding no\n"
                + "X11Forwarding no\nGatewayPorts no\nPrintMotd no\nPrintLastLog no\n"
            )
            selector.register(sock, selectors.EVENT_READ, (role, config_file))
            route[role] = {"endpoint": login, "host_key": key.with_suffix(".pub").read_text().strip()}

        print(json.dumps(route), flush=True)
        try:
            while True:
                for event, _ in selector.select():
                    stream, _ = event.fileobj.accept()
                    role, config_file = event.data
                    with stream, (directory / f"{role}.log").open("ab") as log:
                        children = [child for child in children if child.poll() is None]
                        children.append(subprocess.Popen(
                            [server, "-ie", "-f", config_file],
                            stdin=stream, stdout=stream, stderr=log,
                        ))
        except KeyboardInterrupt:
            pass
        finally:
            for child in children:
                if child.poll() is None:
                    child.terminate()
            for child in children:
                try:
                    child.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()


if __name__ == "__main__":
    main()
