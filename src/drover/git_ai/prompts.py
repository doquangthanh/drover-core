"""Prompt text for drafting, and parsing of what comes back."""

from __future__ import annotations

import re

from drover.git_ai.diff_pack import Packed
from drover.git_ai.runner import DraftError

_FENCE = re.compile(r"^```[a-zA-Z]*\n(.*?)\n?```$", re.DOTALL)


def _style(subjects: list[str]) -> str:
    if not subjects:
        return "Use conventional commits (feat:, fix:, docs:, refactor:, test:, chore:)."
    return ("Match the style of the recent commit subjects of this repository:\n"
            + "\n".join(f"- {s}" for s in subjects[:20]))


def _note(diff: Packed) -> str:
    return "\nThe diff was shortened; do not guess about the parts you cannot see.\n" if diff.truncated else ""


def commit_prompt(diff: Packed, subjects: list[str]) -> str:
    return (
        "Write a git commit message for the changes below.\n"
        "Rules: subject line in the imperative mood, at most 72 characters; then, only if useful, a blank line and a short "
        "body that says why. Do not mention AI or assistants. Output the message only, no quotes, no code fences.\n"
        f"{_style(subjects)}\n{_note(diff)}\n--- DIFF START ---\n{diff.text}\n--- DIFF END ---\n"
    )


def pr_prompt(diff: Packed, commits: list[str], subjects: list[str]) -> str:
    listed = "\n".join(f"- {c}" for c in commits) or "(no commits listed)"
    return (
        "Write a pull request title and description for the branch below.\n"
        "Output format: first line is the title (at most 72 characters, no prefix like 'Title:'); then a blank line; then a "
        "markdown body with a '## Summary' section (bullets) and a '## Test plan' section (bullets). "
        "Do not mention AI or assistants. No code fences around the whole answer.\n"
        f"{_style(subjects)}\n{_note(diff)}\nCommits on this branch:\n{listed}\n\n"
        f"--- DIFF START ---\n{diff.text}\n--- DIFF END ---\n"
    )


def _clean(raw: str) -> str:
    text = raw.strip()
    if m := _FENCE.match(text):
        text = m.group(1).strip()
    return text


def parse_commit(raw: str) -> str:
    text = _clean(raw)
    if len(text) > 1 and text[0] == text[-1] and text[0] in "\"'":
        text = text[1:-1].strip()
    if not text:
        raise DraftError("empty", "The model returned no message")
    return text


def parse_pr(raw: str) -> tuple[str, str]:
    text = _clean(raw)
    lines = text.splitlines()
    while lines and not lines[0].strip():
        lines.pop(0)
    if not lines:
        raise DraftError("empty", "The model returned no text")
    title = re.sub(r"^(#+\s*|title:\s*)", "", lines[0].strip(), flags=re.IGNORECASE).strip("`\"' ")
    return title, "\n".join(lines[1:]).strip()
