"""Prompt building and answer parsing for the Git AI drafts."""

from __future__ import annotations

import pytest

from drover.git_ai import prompts
from drover.git_ai.diff_pack import Packed
from drover.git_ai.runner import DraftError


def test_commit_prompt_carries_diff_and_repo_style():
    text = prompts.commit_prompt(Packed(text="DIFFBODY"), ["fix: a", "feat: b"])
    assert "DIFFBODY" in text and "- fix: a" in text and "72" in text


def test_commit_prompt_defaults_to_conventional_commits_and_warns_when_cut():
    text = prompts.commit_prompt(Packed(text="d", truncated=True), [])
    assert "conventional commits" in text and "shortened" in text


def test_pr_prompt_lists_commits():
    text = prompts.pr_prompt(Packed(text="D"), ["feat: x"], [])
    assert "- feat: x" in text and "## Test plan" in text


def test_parse_commit_strips_fences_and_quotes():
    assert prompts.parse_commit("```\nfix: a bug\n\nwhy\n```") == "fix: a bug\n\nwhy"
    assert prompts.parse_commit('"fix: a bug"\n') == "fix: a bug"
    with pytest.raises(DraftError):
        prompts.parse_commit("  \n")


def test_parse_pr_splits_title_and_body():
    title, body = prompts.parse_pr("Title: Add drafts\n\n## Summary\n- x\n")
    assert title == "Add drafts" and body.startswith("## Summary")
    assert prompts.parse_pr("# Only title")[0] == "Only title"
    with pytest.raises(DraftError):
        prompts.parse_pr("")
