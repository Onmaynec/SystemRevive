"""Интеграционные проверки CLI без подключения к реальным целям."""
import json
import os
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/systemrevive"
MOCK = r'''#!/usr/bin/env python3
import base64, json, os, sys
args = sys.argv[1:]
assert "-T" in args and "StrictHostKeyChecking=yes" in args and "BatchMode=yes" in args
assert "UpdateHostKeys=no" in args and "PermitLocalCommand=no" in args
assert args[-3] == "--"
host, cmd = args[-2:]
if os.environ.get("SR_FAIL") == "hostkey":
    print("Host key verification failed.", file=sys.stderr)
    sys.exit(255)
if host == "win":
    assert cmd.startswith("powershell.exe -NoProfile -NonInteractive -EncodedCommand ")
    ps = base64.b64decode(cmd.split()[-1], validate=True).decode("utf-16le")
    if "OSVersion.Platform" in ps:
        print("Win32NT")
    elif "Win32_OperatingSystem" in ps:
        print(json.dumps({"version":"10.0","build":"26100","total_kib":100,"free_kib":4}))
    elif "Win32_LogicalDisk" in ps:
        print(json.dumps({"drive":"C:","total_bytes":100,"free_bytes":5}))
    elif "Get-Service" in ps:
        print(json.dumps([{"name":"BITS","status":"Stopped","start_type":"Manual"}]))
    elif "RebootPending" in ps:
        print(json.dumps({"cbs":False,"update":True}))
    elif "Get-WinEvent" in ps:
        print("[]")
    else:
        sys.exit(23)
elif host == "lin":
    values = {
      "uname -s":"Linux", "uname -r":"6.8.0",
      "cat /etc/os-release":"ID=ubuntu", "LC_ALL=C df -Pk /":"/dev/a 100 95 5 95% /",
      "LC_ALL=C df -Pi /":"/dev/a 100 20 80 20% /",
      "cat /proc/uptime":"100.0 20.0", "cat /proc/meminfo":"MemTotal: 100 kB\nMemAvailable: 4 kB",
      "cat /proc/loadavg":"0.1 0.2 0.3 1/100 10",
      "cat /proc/net/dev":"Inter-| Receive | Transmit\nface | counters\nlo: " + "0 "*16,
      "cat /proc/1/comm":"systemd",
      "LC_ALL=C SYSTEMD_COLORS=0 systemctl list-units --state=failed --no-legend --no-pager --plain":"example.service loaded failed failed example",
    }
    if cmd.startswith("LC_ALL=C journalctl "):
        print(json.dumps({"PRIORITY":"3","__REALTIME_TIMESTAMP":"123","_SYSTEMD_UNIT":"example.service","MESSAGE":"private fixture"}))
    elif cmd.startswith("for x in dpkg "):
        print("dpkg\napt-get")
    elif cmd in values:
        print("malformed" if os.environ.get("SR_FAIL") == "memory" and cmd == "cat /proc/meminfo" else values[cmd])
    else:
        sys.exit(24)
else:
    sys.exit(25)
'''
with tempfile.TemporaryDirectory() as tmp:
    path = pathlib.Path(tmp)
    ssh = path / "ssh"
    ssh.write_text(MOCK, encoding="utf-8")
    ssh.chmod(0o700)
    config = path / "devices.toml"
    config.write_text("[devices.win]\ntransport='ssh'\nplatform='windows'\nhost='win'\nuser='operator'\n[devices.lin]\ntransport='ssh'\nplatform='linux'\nhost='lin'\nuser='operator'\n")
    env = dict(os.environ, PATH=tmp + os.pathsep + os.environ["PATH"])
    def run(*args, expected=0, fail=""):
        proc = subprocess.run([str(BIN), "--config", str(config), "--json", *args], env=dict(env, SR_FAIL=fail), text=True, capture_output=True, timeout=30)
        assert proc.returncode == expected, (args, proc.returncode, proc.stdout, proc.stderr)
        return json.loads(proc.stdout)
    for target, expected_ids in [
        ("win", {"SR-WIN-DISK-HIGH", "SR-WIN-MEM-HIGH", "SR-WIN-REBOOT-PENDING"}),
        ("lin", {"SR-LINUX-DISK-HIGH", "SR-LINUX-MEM-HIGH", "SR-LINUX-UNIT-FAILED"}),
    ]:
        result = run("diagnose", target)
        assert result["assessment"]["coverage"]["complete"]
        assert {f["id"] for f in result["findings"]} == expected_ids
        assert run("plan", target)["plan"]["executable"] is False
        failure = run("diagnose", target, expected=2, fail="hostkey")
        assert len(failure["probes"]) == 1
        assert failure["probes"][0]["error_code"] == "SR-HOST-KEY"
        assert not failure["assessment"]["coverage"]["complete"]
    partial = run("diagnose", "lin", expected=2, fail="memory")
    assert "linux.memory" in partial["assessment"]["coverage"]["unavailable"]
    assert "SR-LINUX-MEM-HIGH" not in {f["id"] for f in partial["findings"]}
    assert "private fixture" not in json.dumps(run("linux-events", "lin"))
    assert json.loads(run("windows-events", "win")["probes"][-1]["evidence"]) == []
    assert json.loads(run("linux-packages", "lin")["probes"][-1]["evidence"])["tools"] == ["dpkg", "apt-get"]
print("Mock SSH Windows/Linux: PASS")
