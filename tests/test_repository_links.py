"""Repository URLs follow the renamed GitHub account, in every localized page.

The rename to `Malone-Dev-X` updated 35 files, but the four `docs/*/license.md` pages kept links
to the previous account's repository. GitHub redirects those URLs, so no check failed and the
changelog's claim that all repository URLs point to the new account was false. This test derives
the forbidden shapes from the old owner/domain and checks every tracked text file, so another
missed mirror reddens the suite instead of silently relying on a redirect. Author names and
copyright lines still say `MuLong` by decision; only URLs are constrained.
"""

from __future__ import annotations

import re
import subprocess
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
# Built from fragments so the forbidden literal does not appear in this file and match itself.
OLD_ACCOUNT = "".join(("Mu", "Long"))
OLD_REPO_URL = re.compile(r"github\.com/" + OLD_ACCOUNT + r"/pyrs-yaml(?:/|\b)", re.IGNORECASE)
OLD_DOCS_URL = re.compile(OLD_ACCOUNT + r"\.github\.io/pyrs-yaml(?:/|\b)", re.IGNORECASE)
CANONICAL_REPO = "https://github.com/Malone-Dev-X/pyrs-yaml"
LICENSE_PAGES = [REPO_ROOT / "docs" / lang / "license.md" for lang in ("en", "zh", "ja", "ko")]


def _tracked_text_files() -> list[Path]:
    """Every git-tracked file, read as text; falls back to a tree walk outside a checkout."""
    proc = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=REPO_ROOT,
        capture_output=True,
        check=False,
    )
    if proc.returncode == 0:
        paths = [REPO_ROOT / name for name in proc.stdout.decode("utf-8", "replace").split("\0") if name]
    else:
        skip = {".git", "target", ".venv", "__pycache__", "Reference", "node_modules"}
        paths = [p for p in REPO_ROOT.rglob("*") if p.is_file() and not (skip & set(p.parts))]
    return [p for p in paths if b"\0" not in p.read_bytes()]


def test_no_old_repository_or_docs_urls():
    stale = []
    for path in _tracked_text_files():
        text = path.read_text(encoding="utf-8", errors="replace")
        for pattern in (OLD_REPO_URL, OLD_DOCS_URL):
            if pattern.search(text):
                stale.append(f"{path.relative_to(REPO_ROOT)}: {pattern.pattern}")
    assert not stale, "old account URLs still present: " + ", ".join(sorted(stale))


def test_localized_license_pages_link_to_canonical_repo():
    for page in LICENSE_PAGES:
        text = page.read_text(encoding="utf-8")
        assert text.count(f"{CANONICAL_REPO}/blob/main/LICENSE-MIT") == 1, page
        assert text.count(f"{CANONICAL_REPO}/blob/main/LICENSE-APACHE") == 1, page
