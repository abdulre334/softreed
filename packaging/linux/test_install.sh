#!/bin/sh
# Tests the packages for Linux on a system that is thrown away: a container, a chroot, or CI.
#   sudo sh test_install.sh FOLDER-WITH-THE-RELEASE [older .tar.gz]
# It makes a user `reedtest`, installs and removes SoftReed, and says what failed.
set -u
release=$(cd "$1" && pwd); older=${2:-}
arch=$(uname -m); bad=0
ok() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; bad=$((bad + 1)); fi; }
as() { su -l reedtest -c "$1"; }
useradd -m -s /bin/sh reedtest || exit 1
trap 'userdel -r reedtest 2>/dev/null' EXIT
as '. /etc/profile; printf "# mine\n" > .profile.mine; cp .profile .profile.before 2>/dev/null || : > .profile.before'
work='new app && cd app && reed run && reed test'

if command -v dpkg >/dev/null; then
  file=$(ls "$release"/*-linux-"$arch".deb); install="dpkg -i $file"; remove="dpkg -P softreed"
else
  file=$(ls "$release"/*-linux-"$arch".rpm); install="rpm -U --force $file"; remove="rpm -e softreed"
  # Since RPM 6 a system can refuse what is not signed. Then the way of the guide must work.
  if rpm -U --test --force "$file" 2>&1 | grep -q "no signature"; then
    echo "      this system refuses packages without a signature"
    install="rpm -U --force --nosignature $file"
    ok "package: the command of the guide for such a system" "dnf -y --disablerepo='*' install --nogpgcheck $file >/tmp/reed.log 2>&1 && reed version && $remove || { cat /tmp/reed.log; false; }"
  fi
fi
ok "package: installs" "$install >/tmp/reed.log 2>&1 || { cat /tmp/reed.log; false; }"
ok "package: every user finds reed" "as 'reed version'"
ok "package: a project" "as 'reed $work' | grep -q '1 passed, 0 failed'"
ok "package: the doctor" "as 'reed doctor' > /tmp/reed.log; grep -q 'installed by the system' /tmp/reed.log && ! grep -q FAILED /tmp/reed.log"
ok "package: reed upgrade sends you to the system" "as 'reed upgrade /tmp --yes' 2>&1 | grep -q 'belongs to your system'"
ok "package: again, as an upgrade" "$install >/dev/null 2>&1"
ok "package: removed" "$remove >/dev/null 2>&1 && ! test -e /usr/bin/reed && ! test -e /usr/share/doc/softreed"
ok "package: the project is still there" "test -f /home/reedtest/app/src/main.reed"
as 'rm -rf app'

unpack() { as "rm -rf $2; mkdir $2; tar xzf $1 -C $2 --strip-components=1"; }
cp "$release"/softreed-*-linux-"$arch".tar.gz /tmp/reed-new.tgz; chmod 644 /tmp/reed-new.tgz
unpack /tmp/reed-new.tgz new
now=$(as 'new/reed version')
ok "portable: works without installing" "as 'cd new && ./reed new x && cd x && ../reed run' | grep -q 'Hello, world!'"
if [ -n "$older" ]; then
  cp "$older" /tmp/reed-old.tgz; chmod 644 /tmp/reed-old.tgz
  unpack /tmp/reed-old.tgz old
  # That one may need a newer system; then there is nothing to upgrade from.
  if as 'old/reed version' >/dev/null 2>&1; then
    was=$(as 'old/reed version'); as 'cd old && ./install.sh' >/dev/null
    ok "upgrade: $was is there" "test \"\$(as '.local/bin/reed version')\" = \"$was\""
  else was=; echo "      the older version does not start on this system"; fi
fi
ok "archive: installs" "as 'cd new && ./install.sh --add-path' >/tmp/reed.log || { cat /tmp/reed.log; false; }"
ok "archive: a new login finds reed" "test \"\$(as 'reed version')\" = \"$now\""
ok "archive: a project" "as 'reed $work' | grep -q '1 passed, 0 failed'"
ok "archive: the doctor" "as 'reed doctor' > /tmp/reed.log; grep -q 'is the one that was installed' /tmp/reed.log && ! grep -qE 'FAILED|reedtest' /tmp/reed.log || { cat /tmp/reed.log; false; }"
if [ -n "${was:-}" ]; then
  ok "upgrade: and back to $was" "as 'reed upgrade --back' && test \"\$(as 'reed version')\" = \"$was\""
  ok "upgrade: and forward" "as 'cd new && ./install.sh' >/dev/null && test \"\$(as 'reed version')\" = \"$now\""
fi
ok "archive: removed" "as 'cd new && ./install.sh remove' >/dev/null && ! test -e /home/reedtest/.local/bin/reed && ! test -e /home/reedtest/.local/share/softreed"
ok "archive: .profile is as before" "test \"\$(cat /home/reedtest/.profile)\" = \"\$(cat /home/reedtest/.profile.before)\""
ok "archive: the project is still there" "test -f /home/reedtest/app/src/main.reed"
echo "$bad failed"
exit "$bad"
