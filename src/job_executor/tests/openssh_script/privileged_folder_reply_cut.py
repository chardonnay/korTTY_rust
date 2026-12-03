"""Withhold one real helper reply inside the disposable Fedora test container."""
import json
import os
from pathlib import Path
import selectors
import subprocess
import sys

greeting = b"kortty-privileged-tree-merge-v1\n"
limit = 128 * 1024
drop = sys.argv[1]
assert drop in {"quarantined", "applied"}
assert Path("/run/.containerenv").is_file()
events = Path("/fixtures/.receipt-events")
match = events / (drop + ".json")
assert not match.exists()
command = ["/usr/bin/sudo", "-k", "-n", "-u", "root", "--",
           "/usr/libexec/kortty/kortty-server-archive", "--privileged-tree-merge-v1"]

def frame(buffer):
    if len(buffer) < 4:
        return None
    size = int.from_bytes(buffer[:4], "big")
    if not 0 < size <= limit:
        raise RuntimeError("Unexpected protected merge reply size")
    end = 4 + size
    if len(buffer) < end:
        return None
    packet = bytes(buffer[:end])
    del buffer[:end]
    return packet, json.loads(packet[4:])

with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as helper:
    stream = sys.stdout.buffer
    reader = selectors.DefaultSelector()
    reader.register(sys.stdin.buffer, selectors.EVENT_READ, "input")
    reader.register(helper.stdout, selectors.EVENT_READ, "reply")
    buffer = bytearray()
    saw_greeting = False
    try:
        while reader.get_map():
            ready = reader.select(timeout=15)
            if not ready:
                raise TimeoutError("The fixed helper became idle before the planned interruption")
            for event, _ in ready:
                chunk = os.read(event.fd, 65536)
                if event.data == "input":
                    if chunk:
                        pending = memoryview(chunk)
                        while pending:
                            pending = pending[os.write(helper.stdin.fileno(), pending):]
                    else:
                        reader.unregister(event.fileobj)
                        helper.stdin.close()
                    continue
                if not chunk:
                    raise RuntimeError(f"The native helper ended before its {drop} reply")
                buffer.extend(chunk)
                if not saw_greeting:
                    if len(buffer) < len(greeting):
                        continue
                    if buffer[:len(greeting)] != greeting:
                        raise RuntimeError("The fixed helper greeting did not match")
                    del buffer[:len(greeting)]
                    stream.write(greeting)
                    stream.flush()
                    saw_greeting = True
                while (reply := frame(buffer)) is not None:
                    packet, contents = reply
                    if contents["status"] != drop:
                        stream.write(packet)
                        stream.flush()
                        continue
                    helper.stdin.close()
                    helper.stdin = None
                    tail, _ = helper.communicate(timeout=12)
                    buffer.extend(tail)
                    subsequent = []
                    while (reply := frame(buffer)) is not None:
                        subsequent.append(reply[1])
                    if buffer or helper.returncode != 0:
                        raise RuntimeError("The native helper did not finalize after the cut")
                    with match.open("x") as record:
                        json.dump({**contents, "subsequent": subsequent}, record)
                    raise SystemExit(0)
    finally:
        reader.close()
        if helper.poll() is None:
            helper.kill()
            helper.wait()
