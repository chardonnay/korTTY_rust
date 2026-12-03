#!/bin/bash
set -euo pipefail
umask 077
test -f /run/.containerenv
test "$(id -u)" = 0
test ! -e /fixtures
export XDG_CONFIG_HOME=/profiles XDG_CACHE_HOME=/profiles/cache
export XDG_DATA_HOME=/profiles/data XDG_STATE_HOME=/profiles/state
export TMPDIR=/profiles/tmp TMP=/profiles/tmp TEMP=/profiles/tmp SHELL=/bin/sh
mkdir -p -m 700 /profiles/tmp /profiles/keys /fixtures /run/sshd
chmod 0755 /fixtures
printf 'isolated-v1\n' > /fixtures/.kortty-privileged-upload-fixture
ssh-keygen -q -t ed25519 -N '' -f /profiles/keys/host
ssh-keygen -q -t ed25519 -N '' -f /profiles/keys/client
for account in fixtureplain fixturevault; do
    useradd -m -s /bin/bash "$account"
    printf '%s:%s\n' "$account" kortty-file-fixture | chpasswd
    install -d -m 0700 -o "$account" -g "$account" "/home/$account/.ssh"
    install -m 0600 -o "$account" -g "$account" /profiles/keys/client.pub "/home/$account/.ssh/authorized_keys"
done
install -d -m 0700 -o fixtureplain -g fixtureplain /fixtures/.receipt-events
install -d -m 0755 /usr/libexec/kortty
install -m 0755 /fixture-input/helper /usr/libexec/kortty/kortty-server-archive
install -d -m 0755 /usr/local/libexec
install -m 0755 /fixture-input/reply-cut.py /usr/local/libexec/kortty-reply-cut.py
cat >/usr/local/bin/kortty-fixture-login <<'LOGIN'
#!/bin/bash
set -eu
if [[ "${1:-}" == -c && "${2:-}" == 'exec /usr/bin/sudo -k -n -u root -- /usr/libexec/kortty/kortty-server-archive --privileged-tree-merge-v1' ]]; then
    for reply in quarantined applied; do
        if [[ -e "/fixtures/.drop-$reply-reply" ]]; then
            exec /usr/bin/python3 /usr/local/libexec/kortty-reply-cut.py "$reply"
        fi
    done
fi
exec /bin/bash "$@"
LOGIN
chmod 0755 /usr/local/bin/kortty-fixture-login
usermod -s /usr/local/bin/kortty-fixture-login fixtureplain
printf '%s\n' 'fixtureplain ALL=(root) NOPASSWD: /usr/libexec/kortty/kortty-server-archive --privileged-tree-merge-v1' > /etc/sudoers.d/kortty-fixture
chmod 0440 /etc/sudoers.d/kortty-fixture
visudo -c
install -d -m 0755 /etc/kortty
printf '{"version":1,"accounts":[{"uid":%s,"gid":%s,"destination_roots":["/fixtures"],"replace_roots":["/fixtures"]}]}\n' "$(id -u fixtureplain)" "$(id -g fixtureplain)" > /etc/kortty/privileged-rsync.json
chmod 0600 /etc/kortty/privileged-rsync.json
cat > /profiles/sshd.conf <<'SSH'
Port 19022
ListenAddress 127.0.0.1
HostKey /profiles/keys/host
AuthorizedKeysFile .ssh/authorized_keys
PubkeyAuthentication yes
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
AllowUsers fixtureplain fixturevault
UsePAM no
PidFile /profiles/sshd.pid
Subsystem sftp internal-sftp
LogLevel VERBOSE
SSH
/usr/sbin/sshd -D -e -f /profiles/sshd.conf >/profiles/sshd.log 2>&1 &
sshd=$!
finish() {
    local rc=$?
    trap - EXIT
    kill "$sshd" 2>/dev/null || true
    wait "$sshd" 2>/dev/null || true
    if (( rc != 0 )); then
        for event in /fixtures/.receipt-events/*.json; do
            if [[ -f $event ]]; then
                printf 'DIAGNOSTIC_REPLY '
                cat "$event"
                printf '\n'
            fi
        done
        if [[ -d /fixtures/uncertain-protected-folder ]]; then
            find /fixtures/uncertain-protected-folder -maxdepth 2 -type f -printf '%i %m %p\n'
        fi
    fi
    cat /profiles/sshd.log
    exit "$rc"
}
trap finish EXIT
printf 'Private loopback sshd process: %s\n' "$sshd"
for ((i=0;i<100;i++)); do
    if grep -Fq 'Server listening on 127.0.0.1 port 19022.' /profiles/sshd.log; then break; fi
    kill -0 "$sshd"
    sleep .05
done
grep -Fq 'Server listening on 127.0.0.1 port 19022.' /profiles/sshd.log
export KORTTY_SSH_EXEC_ADDRESS=127.0.0.1:19022
export KORTTY_SSH_EXEC_USER=fixturevault
export KORTTY_SSH_EXEC_PRIVATE_KEY=/profiles/keys/client
export KORTTY_SSH_EXEC_HOST_KEY="$(cut -d' ' -f1-2 /profiles/keys/host.pub)"
export KORTTY_SSH_PRIVILEGED_UPLOAD_FIXTURE=isolated-v1
export KORTTY_SSH_PRIVILEGED_PASSWORDLESS_USER=fixtureplain
sha256sum /fixture-input/helper /fixture-input/test-bin
/fixture-input/test-bin --ignored --exact job_executor::tests::openssh_script::privileged_file_replace::openssh_recurring_protected_folder_requires_review_after_lost_publication_replies --nocapture
python3 - <<'PY'
import json
from pathlib import Path
p=Path('/fixtures/.receipt-events')
before=json.loads((p/'quarantined.json').read_text())
after=json.loads((p/'applied.json').read_text())
assert before['status']=='quarantined'
assert before['subsequent']==[{"status":"failed","outcome_unknown":False,"recovery":None}],before
assert after['status']=='applied'
assert [frame['status'] for frame in after['subsequent']]==['complete'],after
assert any(after['subsequent'][0]['receiver']),after
for frame in (before,after):
    print("REPLY_CUT "+json.dumps(frame,separators=(',',':'),sort_keys=True))
PY
