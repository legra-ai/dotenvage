"""Verify the routes and retained sources in the built GraphArch publication."""

import json
from pathlib import Path
import unittest


REPOSITORY = Path(__file__).resolve().parents[1]
ROOT = REPOSITORY / "output" / "grapharch"
SITE = ROOT / "site"
GUIDES = {
    "installation/",
    "usage/",
    "library-usage/",
    "file-layering/",
    "key-management/",
    "npm/",
    "npm/nextjs/",
    "python/",
}


class GraphArchWorkflowTests(unittest.TestCase):
    def test_generator_uses_the_latest_shared_action(self) -> None:
        workflow = (REPOSITORY / ".github/workflows/grapharch.yml").read_text()
        self.assertIn("uses: EKGF/grapharch/.github/actions/grapharch@latest", workflow)
        self.assertIn("grapharch --version", workflow)
        self.assertNotIn("uses: EKGF/grapharch@", workflow)

    def test_docs_refresh_without_a_product_commit_or_release(self) -> None:
        workflow = (REPOSITORY / ".github/workflows/grapharch.yml").read_text()
        self.assertIn("workflow_dispatch:", workflow)
        self.assertIn("schedule:", workflow)
        self.assertIn("cron:", workflow)
        self.assertNotIn("needs: version-check", workflow)
        self.assertNotIn("cargo publish", workflow)
        self.assertNotIn("npm publish", workflow)
        self.assertNotIn("maturin publish", workflow)

    def test_only_main_non_pr_runs_deploy(self) -> None:
        workflow = (REPOSITORY / ".github/workflows/grapharch.yml").read_text()
        gate = "github.event_name != 'pull_request' && github.ref == 'refs/heads/main'"
        self.assertEqual(workflow.count(f"if: {gate}"), 2)


class GraphArchPublicationTests(unittest.TestCase):
    def test_pages_deploys_only_the_verified_main_site(self) -> None:
        workflow = (
            REPOSITORY / ".github" / "workflows" / "grapharch.yml"
        ).read_text(encoding="utf-8")
        main_push = "github.event_name != 'pull_request' && github.ref == 'refs/heads/main'"
        build, deployment = workflow.split("  deploy:\n", 1)
        self.assertLess(
            build.index("Verify documentation"), build.index("upload-pages-artifact")
        )
        self.assertIn(f"if: {main_push}", build)
        self.assertIn(
            "grapharch build --offline --strict . --output output/grapharch\n", build
        )
        self.assertIn("path: output/grapharch/site/", build)
        self.assertIn(f"if: {main_push}", deployment)
        self.assertIn("needs: documentation", deployment)
        self.assertIn("name: github-pages", deployment)
        self.assertIn("pages: write", deployment)
        self.assertIn("id-token: write", deployment)
        self.assertIn("uses: actions/deploy-pages@", deployment)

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

    def test_repository_navigation_has_four_canonical_pages(self) -> None:
        home = (SITE / "index.html").read_text(encoding="utf-8")
        self.assertIn('href="repository/"', home)
        self.assertNotIn('class="project-facts"', home)
        repository = SITE / "repository"
        hub = (repository / "index.html").read_text(encoding="utf-8")
        for topic in ("releases", "packages", "licensing", "contributing"):
            with self.subTest(topic=topic):
                self.assertIn(f'href="../repository/{topic}/"', hub)
                self.assertTrue((repository / topic / "index.html").is_file())
        contributing = (
            SITE / "repository" / "contributing" / "index.html"
        ).read_text(encoding="utf-8")
        self.assertIn('id="development-setup"', contributing)

    def test_graph_retains_document_identities_and_checkout_provenance(self) -> None:
        graph = (ROOT / "documentation.nq").read_text(encoding="utf-8")
        for identity in ("installation", "usage", "library-usage", "file-layering",
                         "key-management", "contributing", "nextjs"):
            with self.subTest(identity=identity):
                self.assertTrue(f"<urn:dotenvage:docs:{identity}>" in graph)
        self.assertIn("<https://ekgf.org/ontology/grapharch#SourceCheckout>", graph)
        self.assertNotIn("CLAUDE.md", graph)
        self.assertNotIn("NPM_PUBLISH_STATUS.md", graph)
