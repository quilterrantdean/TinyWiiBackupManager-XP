#!/usr/bin/env python3
"""Verify the exact contents and SHA-256 of the XP portable release ZIP."""
import hashlib
import sys
import zipfile

EXE = "TinyWiiBackupManager-portable.exe"
CHECKSUM = "SHA256SUMS.txt"


def verify(path):
    with zipfile.ZipFile(path) as archive:
        if sorted(archive.namelist()) != sorted([EXE, CHECKSUM]):
            raise ValueError("ZIP must contain exactly the portable EXE and SHA256SUMS.txt")
        if archive.getinfo(CHECKSUM).file_size > 256:
            raise ValueError("Checksum file is unexpectedly large")
        expected = archive.read(CHECKSUM).decode("ascii").rstrip("\r\n")
        digest = hashlib.sha256()
        with archive.open(EXE) as executable:
            while chunk := executable.read(1024 * 1024):
                digest.update(chunk)
        if expected != f"{digest.hexdigest()}  {EXE}":
            raise ValueError("Executable SHA-256 does not match the bundled checksum")


if __name__ == "__main__":
    verify(sys.argv[1])
    print("XP portable ZIP and SHA-256 verified")
