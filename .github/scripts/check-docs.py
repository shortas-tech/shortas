#!/usr/bin/env python3
"""Checks the Markdown files of the repository.

    check-docs.py [directory]        # the repository by default

Refuses links to files or headings that don't exist, links that start with "/"
(they work on a website, but not on GitHub), and diagrams drawn with text
characters: use an image, see docs/README.md.

openspec/ and .claude/ are left out: they hold records and tool files.
"""
import os
import re
import subprocess
import sys
from urllib.parse import unquote

# The guide and the policies are pages of websites, and link to their addresses.
SKIP = ("openspec/", ".claude/", "ui/docs/src/content/", "ui/landing/legal/")

FENCE = re.compile(r"^\s*(`{3,}|~{3,})\s*([\w-]*)")
# Boxes, lines and arrows. Languages with a name are code, where "->" and
# "|" are ordinary, so only blocks without one (or "text") are looked at.
DRAWING = re.compile(r"\+-{2,}|-{2,}>|<-{2,}|[\u2500-\u257f\u25b2\u25bc\u25b6\u25c0]|^\s*[|v^](\s+[|v^])*\s*$")
INLINE = re.compile(r"!?\[(?:[^\[\]]|\[[^\]]*\]|!\[[^\]]*\]\([^)]*\))*\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)")
REFERENCE = re.compile(r"^\s*\[[^\]]+\]:\s+(\S+)")
HTML = re.compile(r"<(?:img|a|source)\b[^>]*?\b(?:src|href|srcset)=\"([^\"]+)\"")


def parse(path):
    """Returns the prose lines, the unnamed code blocks and the headings."""
    prose, blocks, slugs, seen = [], [], set(), {}
    fence = block = None
    with open(path, encoding="utf-8") as file:
        for number, line in enumerate(file, 1):
            match = FENCE.match(line)
            if fence:
                if match and match[1].startswith(fence) and not match[2]:
                    fence = None
                elif block is not None:
                    block.append(line.rstrip("\n"))
                continue
            if match:
                fence = match[1]
                block = None
                if match[2] in ("", "text", "txt"):
                    block = []
                    blocks.append((number, block))
                continue
            heading = re.match(r"^#{1,6}\s+(.+?)\s*#*$", line)
            if heading:
                text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", heading[1]).lower()
                slug = re.sub(r"[^\w\- ]", "", text).replace(" ", "-")
                count = seen.get(slug, 0)
                seen[slug] = count + 1
                slugs.add(f"{slug}-{count}" if count else slug)
            slugs.update(re.findall(r"<a (?:id|name)=\"([^\"]+)\"", line))
            prose.append((number, re.sub(r"(`+).+?\1", "", line)))
    return prose, blocks, slugs


def links(line):
    for pattern in (INLINE, REFERENCE, HTML):
        for match in pattern.finditer(line):
            yield match[1]
            # An image inside a link has an address of its own.
            if pattern is INLINE:
                text = match[0][: match.start(1) - match.start(0)]
                yield from (inner[1] for inner in INLINE.finditer(text[1:]))


def check(root):
    listed = subprocess.run(
        ["git", "-C", root, "ls-files", "--cached", "--others", "--exclude-standard", "*.md"],
        check=True, capture_output=True, text=True,
    ).stdout.splitlines()
    files = [f for f in listed if not f.startswith(SKIP) and os.path.exists(os.path.join(root, f))]
    parsed, problems = {}, []

    def of(path):
        if path not in parsed:
            parsed[path] = parse(os.path.join(root, path))
        return parsed[path]

    for name in sorted(set(files)):
        prose, blocks, _ = of(name)
        for number, line in prose:
            for link in links(line):
                if re.match(r"[a-zA-Z][\w+.-]*:", link) or link.startswith("//"):
                    continue
                if link.startswith("/"):
                    problems.append(f"{name}:{number}: {link} starts with \"/\", which leads nowhere on GitHub")
                    continue
                path, _, heading = link.partition("#")
                target = os.path.normpath(os.path.join(os.path.dirname(name), unquote(path))) if path else name
                if target.startswith("..") or not os.path.exists(os.path.join(root, target)):
                    problems.append(f"{name}:{number}: {link} doesn't exist")
                elif heading and target.endswith(".md") and unquote(heading) not in of(target)[2]:
                    problems.append(f"{name}:{number}: {link}: no such heading in {target}")
        for number, block in blocks:
            if any(DRAWING.search(line) for line in block):
                problems.append(f"{name}:{number}: diagram made of text, use an image instead")
    return len(set(files)), problems


if __name__ == "__main__":
    count, found = check(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "../.."))
    for problem in found:
        print(problem)
    print(f"{count} files, {len(found)} problems")
    sys.exit(1 if found else 0)
