#!/usr/bin/env python3
"""Create the small immutable stable-channel manifest from the signed APK."""
import argparse
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from pathlib import Path

PACKAGE = "kz.veyra.drive"
CERT = "a56ec36775d0e9c9b3a51f86f19436740a7b45bfaab544e876e6a1b510814d0c"
NS = "{http://schemas.android.com/apk/res/android}"
BASE = "https://github.com/Aleksandr-pro/veyra/releases/download/"

def make(manifest: Path, apk: Path, cert: str):
    root = ET.parse(manifest).getroot()
    version, code = root.attrib[NS+"versionName"], int(root.attrib[NS+"versionCode"])
    size = apk.stat().st_size
    if root.attrib["package"] != PACKAGE or cert.lower() != CERT:
        raise ValueError("wrong stable application or certificate")
    if not re.fullmatch(r"[0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4}", version) or not (0 < code <= 2100000000):
        raise ValueError("invalid version")
    if not (0 < size <= 350*1024*1024) or apk.name != "VEYRA-arm64.apk":
        raise ValueError("invalid APK size/name")
    with apk.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    return {"schema":1,"packageName":PACKAGE,"versionName":version,"versionCode":code,
            "bytes":size,"sha256":digest,"signingCertSha256":CERT,
            "url":f"{BASE}veyra-v{version}/VEYRA-arm64.apk"}

if __name__ == "__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--manifest",type=Path,required=True)
    p.add_argument("--apk",type=Path,required=True)
    p.add_argument("--cert-sha256",required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    a.output.write_text(json.dumps(make(a.manifest,a.apk,a.cert_sha256),indent=2)+"\n")
