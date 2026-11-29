"""Verify the routes and retained sources in the built GraphArch publication."""

import json
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1] / "output" / "grapharch"
SITE = ROOT / "site"
GUIDES = {
    "installation/",
    "usage/",
    "library-usage/",
    "file-layering/",
    "key-management/",
    "CONTRIBUTING/",
    "npm/",
    "npm/nextjs/",
    "python/",
}


class GraphArchPublicationTests(unittest.TestCase):
    def test_user_guides_have_searchable_routes(self) -> None:
        index = json.loads((SITE / "search-index.json").read_text(encoding="utf-8"))
        routes = {entry["route"] for entry in index}
        self.assertLessEqual(GUIDES, routes)
        for route in GUIDES:
            with self.subTest(route=route):
                self.assertTrue((SITE / route / "index.html").is_file())

    def test_home_links_to_split_guides(self) -> None:
        home = (SITE / "index.html").read_text(encoding="utf-8")
        article = home.split("<article>", 1)[1].split("</article>", 1)[0]
        for route in GUIDES:
            with self.subTest(route=route):
                self.assertIn(f'href="{route}"', article)

    def test_graph_retains_document_identities_and_checkout_provenance(self) -> None:
        graph = (ROOT / "documentation.nq").read_text(encoding="utf-8")
        for identity in ("installation", "usage", "library-usage", "file-layering",
                         "key-management", "contributing", "nextjs"):
            with self.subTest(identity=identity):
                self.assertTrue(f"<urn:dotenvage:docs:{identity}>" in graph)
        self.assertIn("<https://ekgf.org/ontology/grapharch#SourceCheckout>", graph)
        self.assertNotIn("CLAUDE.md", graph)
        self.assertNotIn("NPM_PUBLISH_STATUS.md", graph)
