"""Turn a repository's changes into a size-capped diff text that is safe to put in a prompt.

Lockfiles, `.env*` and key files are never included (only named in a footer); long file diffs are cut; the whole
text is capped. Binary files appear as git's one-line "Binary files differ" note."""

from __future__ import annotations

import asyncio
import re
from dataclasses import dataclass, field
from pathlib import Path

from drover.git import worktree_service as wt

MAX_TOTAL = 60_000
MAX_PER_FILE = 8_000
MAX_UNTRACKED = 50
EMPTY_TREE = "4b825dc642cb6eb9a060e54bf8d69288fbee4904"

LOCK_NAMES = {"package-lock.json", "yarn.lock", "pnpm-lock.yaml", "Cargo.lock", "poetry.lock", "uv.lock",
              "Gemfile.lock", "composer.lock", "go.sum"}
SECRET_SUFFIXES = (".pem", ".key", ".p12", ".pfx")
ENV_TEMPLATES = (".env.example", ".env.sample", ".env.template")
_HEADER = re.compile(r"^diff --git a/(.+?) b/(.+)$")


@dataclass
class Packed:
    text: str = ""
    truncated: bool = False
    omitted: list[str] = field(default_factory=list)


def is_excluded(name: str) -> bool:
    base = name.replace("\\", "/").rsplit("/", 1)[-1]
    if base in LOCK_NAMES or base.endswith(SECRET_SUFFIXES) or base.startswith(("id_rsa", "id_ed25519")):
        return True
    return (base == ".env" or base.startswith(".env.")) and base not in ENV_TEMPLATES


def split_diff(text: str) -> list[tuple[str, str]]:
    """[(file name, that file's diff chunk)] in order."""
    out: list[tuple[str, list[str]]] = []
    for line in text.splitlines(keepends=True):
        m = _HEADER.match(line.rstrip("\r\n"))
        if m:
            out.append((m.group(2), [line]))
        elif out:
            out[-1][1].append(line)
    return [(name, "".join(lines)) for name, lines in out]


def pack(chunks: list[tuple[str, str]], max_total: int = MAX_TOTAL, per_file: int = MAX_PER_FILE) -> Packed:
    res, used, parts = Packed(), 0, []
    for name, chunk in chunks:
        if is_excluded(name):
            res.omitted.append(name)
            continue
        if len(chunk) > per_file:
            chunk, res.truncated = chunk[:per_file] + "\n[... diff of this file cut ...]\n", True
        if used + len(chunk) > max_total:
            res.omitted.append(name)
            res.truncated = True
            continue
        parts.append(chunk)
        used += len(chunk)
    if res.omitted:
        shown = ", ".join(res.omitted[:30]) + (f" and {len(res.omitted) - 30} more" if len(res.omitted) > 30 else "")
        parts.append(f"\n[Not shown (lockfile, secret or too large): {shown}]\n")
    res.text = "".join(parts)
    return res


def _read_new_file(root: str, name: str, limit: int) -> tuple[str, str] | None:
    try:
        raw = (Path(root) / name).read_bytes()[: limit + 1]
    except OSError:
        return None
    if b"\0" in raw:
        return name, f"diff --git a/{name} b/{name}\nnew file (binary)\n"
    body = raw[:limit].decode("utf-8", "replace")
    plus = "".join("+" + ln for ln in body.splitlines(keepends=True))
    return name, f"diff --git a/{name} b/{name}\nnew file\n{plus}\n"


async def commit_changes(path: str) -> Packed:
    """Everything `git.commit` would commit: tracked changes against HEAD plus untracked files."""
    has_head = (await wt.git(path, "rev-parse", "--verify", "-q", "HEAD", check=False)).strip()
    tracked = await wt.git(path, "diff", "--no-color", "--no-ext-diff", has_head and "HEAD" or EMPTY_TREE)
    chunks = split_diff(tracked)
    names = (await wt.git(path, "ls-files", "--others", "--exclude-standard", "-z")).split("\0")
    fresh = [n for n in names if n][:MAX_UNTRACKED]
    for name in fresh:
        if is_excluded(name):
            chunks.append((name, f"diff --git a/{name} b/{name}\n"))
        elif item := await asyncio.to_thread(_read_new_file, path, name, MAX_PER_FILE):
            chunks.append(item)
    return pack(chunks)


async def branch_changes(path: str, base: str) -> Packed:
    return pack(split_diff(await wt.git(path, "diff", "--no-color", "--no-ext-diff", f"{base}...HEAD")))


async def branch_log(path: str, base: str, limit: int = 30) -> list[str]:
    out = await wt.git(path, "log", f"-n{limit}", "--format=%s", f"{base}..HEAD", check=False)
    return [ln for ln in out.splitlines() if ln.strip()]


async def recent_subjects(path: str, limit: int = 20) -> list[str]:
    out = await wt.git(path, "log", f"-n{limit}", "--format=%s", check=False)
    return [ln for ln in out.splitlines() if ln.strip()]
