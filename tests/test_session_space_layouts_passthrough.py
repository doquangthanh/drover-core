"""The Python daemon does not understand `space_layouts` (outer tab-group tree of the Rust daemon) but must keep it."""

from __future__ import annotations

from pathlib import Path

from drover.core.event_hub import EventHub
from drover.core.session_manager import SessionManager
from drover.core.session_persistence import SessionPersistence
from drover.core.state_store import StateStore

LAYOUT = {"v": 1, "focused": "g7", "items": {},
          "root": {"group": "g7", "tabs": ["t3"], "active": "t3"}}


def _persistence(path: Path) -> SessionPersistence:
    manager = SessionManager(settings=None, hub=EventHub(), rule_sets={})  # type: ignore[arg-type]
    return SessionPersistence(manager, StateStore(path))


def _space_and_tab(p: SessionPersistence, cwd: Path) -> str:
    space = p.manager.add_space(str(cwd))
    p.manager.create_tab(space.id, "a")
    return space.id


def test_layouts_survive_a_load_and_save_cycle(tmp_path: Path):
    first = _persistence(tmp_path / "session.json")
    sid = _space_and_tab(first, tmp_path)
    first.manager.space_layouts_raw = {sid: LAYOUT}
    first.save_now()

    second = _persistence(tmp_path / "session.json")
    second.load_previous()
    assert second.manager.space_layouts_raw == {sid: LAYOUT}
    assert second.serialize()["space_layouts"] == {sid: LAYOUT}


def test_entry_of_a_space_that_is_gone_is_not_written(tmp_path: Path):
    p = _persistence(tmp_path / "session.json")
    sid = _space_and_tab(p, tmp_path)
    p.manager.space_layouts_raw = {sid: LAYOUT, "s_gone": LAYOUT}
    assert list(p.serialize()["space_layouts"]) == [sid]


def test_old_session_without_the_key_and_a_junk_key_load_fine(tmp_path: Path):
    p = _persistence(tmp_path / "session.json")
    sid = _space_and_tab(p, tmp_path)
    p.save_now()
    data = p.store.load()
    data.pop("space_layouts")
    p.store.save(data)
    q = _persistence(tmp_path / "session.json")
    q.load_previous()
    assert q.manager.space_layouts_raw == {}
    data["space_layouts"] = ["not", "a", "dict"]
    p.store.save(data)
    r = _persistence(tmp_path / "session.json")
    r.load_previous()
    assert r.manager.space_layouts_raw == {} and sid in r.manager.spaces
