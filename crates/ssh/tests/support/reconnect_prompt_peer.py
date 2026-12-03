"""A private Paramiko peer for live password and keyboard-interactive reconnect tests."""

import argparse
import ipaddress
import json
from pathlib import Path
import selectors
import socket
import threading
import time

import paramiko


PASSWORD = "ssh reconnect fixture account password"
USERS = {"test-apple", "test-fedora", "test-windows"}
CODES = {1: "first-fixture-code", 3: "new-fixture-code"}
READY = "automatic-reconnect-ready"


class Journal:
    def __init__(self):
        self.lock = threading.Lock()
        self.attempts = {}

    def record(self, mode, user, event, attempt=None, **details):
        with self.lock:
            if attempt is None:
                key = mode, user
                attempt = self.attempts.get(key, 0) + 1
                self.attempts[key] = attempt
            item = {"mode": mode, "user": user, "attempt": attempt, "event": event}
            print(json.dumps({**item, **details}), flush=True)
            return attempt


class Peer(paramiko.ServerInterface):
    def __init__(self, mode, journal):
        self.mode = mode
        self.journal = journal
        self.user = None
        self.attempt = None
        self.shell = threading.Event()

    def get_allowed_auths(self, _username):
        if self.mode == "challenge" and self.attempt is not None:
            return "keyboard-interactive"
        return "password"

    def check_auth_password(self, username, password):
        if username not in USERS or password != PASSWORD or self.attempt is not None:
            return paramiko.AUTH_FAILED
        self.user = username
        self.attempt = self.journal.record(self.mode, username, "password")
        if self.mode == "challenge":
            return paramiko.AUTH_PARTIALLY_SUCCESSFUL
        return paramiko.AUTH_SUCCESSFUL

    def check_auth_interactive(self, username, submethods):
        if self.mode != "challenge" or self.attempt is None or username != self.user or submethods:
            return paramiko.AUTH_FAILED
        self.journal.record(self.mode, self.user, "challenge", self.attempt)
        return paramiko.InteractiveQuery(
            "Reconnect check", "Enter the code for this attempt.",
            (f"Fixture code {self.attempt}: ", False),
        )

    def check_auth_interactive_response(self, responses):
        code = CODES.get(self.attempt)
        accepted = code is not None and responses == [code]
        self.journal.record(self.mode, self.user, "response", self.attempt, accepted=accepted)
        return paramiko.AUTH_SUCCESSFUL if accepted else paramiko.AUTH_FAILED

    def check_channel_request(self, kind, _channel):
        if kind == "session":
            return paramiko.OPEN_SUCCEEDED
        return paramiko.OPEN_FAILED_ADMINISTRATIVELY_PROHIBITED

    def check_channel_pty_request(self, _channel, _term, _width, _height, _pixelwidth, _pixelheight, _modes):
        return True

    def check_channel_shell_request(self, _channel):
        self.shell.set()
        return True


def serve(connection, key, mode, journal):
    peer = Peer(mode, journal)
    with connection, paramiko.Transport(connection, strict_kex=True) as transport:
        transport.add_server_key(key)
        try:
            transport.start_server(server=peer)
            channel = transport.accept(20)
            if channel is None:
                return
            with channel:
                if not peer.shell.wait(5):
                    raise TimeoutError("fixture shell was not requested")
                channel.sendall(f"{READY}-{peer.attempt}\r\n".encode("ascii"))
                while transport.is_active() and not channel.closed:
                    time.sleep(0.05)
        except (EOFError, ConnectionResetError, BrokenPipeError):
            return


def listener(address):
    sock = socket.socket()
    sock.bind((address, 0))
    sock.listen()
    return sock


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("address", type=ipaddress.IPv4Address)
    parser.add_argument("key", type=Path)
    args = parser.parse_args()
    if not (args.address.is_private or args.address.is_loopback):
        parser.error("use a private or loopback address")
    address = str(args.address)
    key = paramiko.Ed25519Key.from_private_key_file(str(args.key))
    journal = Journal()
    with selectors.DefaultSelector() as selector, listener(address) as password, listener(address) as challenge:
        selector.register(password, selectors.EVENT_READ, "password")
        selector.register(challenge, selectors.EVENT_READ, "challenge")
        public_key = args.key.with_suffix(".pub").read_text().strip()
        print(json.dumps({
            "address": address,
            "host_key": public_key,
            "password_port": password.getsockname()[1],
            "challenge_port": challenge.getsockname()[1],
        }), flush=True)
        while True:
            for event, _ in selector.select():
                connection, _ = event.fileobj.accept()
                threading.Thread(
                    target=serve, args=(connection, key, event.data, journal), daemon=True,
                ).start()


if __name__ == "__main__":
    main()
