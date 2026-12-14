#!/usr/bin/env python3
"""Select a stable upstream release without skipping unpublished versions."""
import json
import os
import re
import tomllib


def version(tag):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        return None
    return tuple(map(int, tag[1:].split(".")))


def select_release(upstream, fork, baseline, requested="", publish=False):
    base = version("v" + baseline)
    if base is None:
        raise ValueError("XP baseline version is not a stable semantic version")
    stable = {r["tag_name"]: version(r["tag_name"]) for r in upstream
              if not r["draft"] and not r["prerelease"] and version(r["tag_name"]) is not None}
    existing = {r["tag_name"] for r in fork}
    if requested:
        if requested not in stable or stable[requested] < base:
            raise ValueError("Requested tag is not an eligible upstream stable release")
        return "" if publish and requested in existing else requested
    candidates = [(v, tag) for tag, v in stable.items()
                  if v >= base and (not publish or tag not in existing)]
    if not candidates:
        return ""
    return (min(candidates) if publish else max(candidates))[1]


def read_pages(path):
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def main():
    with open("Cargo.toml", "rb") as f:
        baseline = tomllib.load(f)["workspace"]["package"]["version"]
    publish = os.environ["EVENT_NAME"] == "schedule" or os.environ["INPUT_PUBLISH"] == "true"
    print(select_release(read_pages("upstream-releases.jsonl"), read_pages("fork-releases.jsonl"),
                         baseline, os.environ["INPUT_TAG"], publish))


if __name__ == "__main__":
    main()
