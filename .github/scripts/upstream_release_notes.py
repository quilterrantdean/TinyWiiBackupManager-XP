#!/usr/bin/env python3
"""Write upstream release notes without altering whitespace or line endings."""
import json
import os
from pathlib import Path


def notes_bytes(release, expected_tag):
    if release.get("tag_name") != expected_tag or release.get("draft") or release.get("prerelease"):
        raise ValueError("The upstream release does not match the requested stable tag")
    body = release.get("body")
    if body is None:
        return b""
    if not isinstance(body, str):
        raise ValueError("Invalid upstream release notes")
    return body.encode("utf-8")


def main():
    with open("upstream-release.json", encoding="utf-8") as f:
        release = json.load(f)
    Path("upstream-release-notes.md").write_bytes(notes_bytes(release, os.environ["TAG"]))


if __name__ == "__main__":
    main()
