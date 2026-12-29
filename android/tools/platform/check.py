import os
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

OLDEST = 31
OURS = "dev/getkrad/"
PLATFORM = ("java/", "android/")
CLASS = re.compile(r"Class descriptor\s*: 'L(.*);'")
CALL = re.compile(r"invoke-\S+ .*?, L([^;]+);\.([^:]+):(\S+)")


def level(text):
    return int(text.split(".")[0])


def newest(folder, name):
    found = Path(folder).glob(f"*/{name}")
    return max(found, key=lambda path: [int(part) for part in re.findall(r"\d+", str(path.relative_to(folder)))])


def platform(sdk):
    classes = {}
    for node in ET.parse(newest(f"{sdk}/platforms", "data/api-versions.xml")).getroot().iter("class"):
        since = node.get("since", "1")
        methods = {method.get("name"): level(method.get("since", since)) for method in node.findall("method")}
        parents = [parent.get("name") for tag in ("extends", "implements") for parent in node.findall(tag)]
        classes[node.get("name")] = (level(since), methods, parents)
    return classes


def added(classes, owner, method):
    if owner not in classes:
        return None
    since, methods, parents = classes[owner]
    if method in methods:
        return max(since, methods[method])
    inherited = [found for parent in parents if (found := added(classes, parent, method)) is not None]
    return min(inherited, default=None)


def calls(sdk, apk):
    dump = subprocess.run(
        [newest(f"{sdk}/build-tools", "dexdump"), "-d", apk],
        capture_output=True, text=True, errors="replace", check=True
    )
    caller = ""
    for line in dump.stdout.splitlines():
        if entered := CLASS.search(line):
            caller = entered[1]
        elif caller.startswith(OURS) and (call := CALL.search(line)) and call[1].startswith(PLATFORM):
            yield caller, call[1], call[2], call[2] + call[3]


def main(apk):
    sdk = os.environ["ANDROID_HOME"]
    classes = platform(sdk)
    seen = set(calls(sdk, apk))
    missing = sorted(
        f"{caller} calls {owner}.{name}, added in API {since}"
        for caller, owner, name, method in seen
        if (since := added(classes, owner, method)) and since > OLDEST
    )
    print(f"{len(seen)} platform calls, {len(missing)} newer than API {OLDEST}", *missing, sep="\n")
    sys.exit(bool(missing))


main(*sys.argv[1:])
