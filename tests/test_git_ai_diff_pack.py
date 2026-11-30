"""Diff packing for the Git AI drafts: exclusions, caps, and real repositories."""

from __future__ import annotations

from git_helpers import run_git

from drover.git_ai import diff_pack as dp


def _chunk(name: str, body: str = "+x\n") -> tuple[str, str]:
    return name, f"diff --git a/{name} b/{name}\n--- a/{name}\n+++ b/{name}\n{body}"


def test_excluded_names():
    for name in ("package-lock.json", "a/b/uv.lock", ".env", "cfg/.env.local", "k/server.pem", "id_rsa", "x/id_ed25519.pub"):
        assert dp.is_excluded(name), name
    for name in (".env.example", "src/app.py", "docs/environment.md", "lock.txt"):
        assert not dp.is_excluded(name), name


def test_split_diff_names_each_file():
    text = _chunk("a.py")[1] + _chunk("dir/b.py")[1]
    assert [n for n, _ in dp.split_diff(text)] == ["a.py", "dir/b.py"]


def test_pack_leaves_out_secrets_and_names_them():
    out = dp.pack([_chunk("a.py"), _chunk(".env", "+KEY=hunter2\n")])
    assert "a.py" in out.text and "hunter2" not in out.text
    assert ".env" in out.omitted and "Not shown" in out.text


def test_pack_cuts_long_files_and_caps_total():
    out = dp.pack([_chunk("big.py", "+" + "x" * 500 + "\n")], per_file=100)
    assert out.truncated and "cut" in out.text
    out = dp.pack([_chunk("a.py", "+" + "x" * 80 + "\n"), _chunk("b.py", "+" + "y" * 80 + "\n")], max_total=200)
    assert out.truncated and "b.py" in out.omitted


async def test_commit_changes_has_tracked_and_new_files_but_not_secrets(git_repo):
    (git_repo / "README.md").write_text("hello\nworld\n", encoding="utf-8")
    (git_repo / "new.py").write_text("print('hi')\n", encoding="utf-8")
    (git_repo / ".env").write_text("TOKEN=abc123\n", encoding="utf-8")
    (git_repo / "blob.bin").write_bytes(b"\0\1\2")
    out = await dp.commit_changes(str(git_repo))
    assert "+world" in out.text and "+print('hi')" in out.text
    assert "abc123" not in out.text and ".env" in out.omitted
    assert "binary" in out.text


async def test_commit_changes_empty_when_clean(git_repo):
    assert (await dp.commit_changes(str(git_repo))).text.strip() == ""


async def test_commit_changes_works_before_the_first_commit(tmp_path):
    run_git(tmp_path, "init", "-b", "main")
    (tmp_path / "a.txt").write_text("one\n", encoding="utf-8")
    assert "+one" in (await dp.commit_changes(str(tmp_path))).text


async def test_branch_changes_and_log_against_base(git_repo):
    run_git(git_repo, "checkout", "-b", "dr/task")
    (git_repo / "f.py").write_text("a = 1\n", encoding="utf-8")
    run_git(git_repo, "add", "-A")
    run_git(git_repo, "commit", "-m", "feat: add f")
    assert "+a = 1" in (await dp.branch_changes(str(git_repo), "main")).text
    assert await dp.branch_log(str(git_repo), "main") == ["feat: add f"]
    assert (await dp.recent_subjects(str(git_repo)))[0] == "feat: add f"
