import os
import sys
import tempfile

import pytest

# database.py runs init_db() on import, so the path must be set before the first import
os.environ["ANKIBASE_DB"] = os.path.join(tempfile.mkdtemp(), "test.db")
sys.path.insert(0, os.path.dirname(os.path.dirname(__file__)))


@pytest.fixture
def db(tmp_path, monkeypatch):
    import database
    monkeypatch.setattr(database, "GLOBAL_DB_PATH", str(tmp_path / "test.db"))
    database.init_db()
    return database
