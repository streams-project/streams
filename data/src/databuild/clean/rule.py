"""What the catalogue may show (S133). The judge decided it with the build date, and its answer is a
column, so a built view never moves.

Two views read the same table. `catalog` is what a row may hold. `catalog_search` is what else can
be found by name: titles nobody vouches for yet, and titles that are not out yet. Each view adds
`title_id`, the public id. The packed `id` stays the internal key.
"""

from __future__ import annotations

import sqlite3

from .proof import BROWSE, SEARCH, SOON

BASE = "NOT (adult = 1 OR poster_path IS NULL OR poster_path = '' OR overview IS NULL"
# Open sources hold no votes, so the open sample keeps every title with a picture and a story.
OPEN_BASE = f"{BASE} OR length(overview) < 60)"
BROWSE_SQL = f"{BASE} OR overview = '') AND shelf = '{BROWSE}'"
SEARCH_SQL = f"adult = 0 AND shelf IN ('{SOON}', '{SEARCH}')"


def rule_sql() -> str:
    """The WHERE clause of what a row may hold."""
    return BROWSE_SQL


def make_catalog_view(db: sqlite3.Connection) -> None:
    """(Re)creates the views `catalog` and `catalog_search`."""
    for name, where in (("catalog", BROWSE_SQL), ("catalog_search", SEARCH_SQL)):
        db.execute(f"DROP VIEW IF EXISTS {name}")
        db.execute(f"CREATE VIEW {name} AS SELECT *, tmdb_id AS title_id FROM titles WHERE {where}")
    db.commit()
