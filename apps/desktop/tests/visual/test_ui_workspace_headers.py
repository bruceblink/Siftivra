import unittest

from validate import status_notice_geometry, workspace_header_geometry


class WorkspaceHeaderGeometryTests(unittest.TestCase):
    def headers(self):
        return {
            "sidebar-brand-row": {"rect": [12.0, 36.0, 276.0, 46.0]},
            "workspace-heading": {"rect": [304.0, 36.0, 610.0, 46.0]},
            "article-detail-header": {"rect": [930.0, 36.0, 974.0, 46.0]},
        }

    def test_wide_sidebar_list_and_article_headers_share_the_toolbar_edge(self):
        headers = workspace_header_geometry(self.headers(), (1920, 1080), "history")
        self.assertEqual(set(headers), {
            "sidebar-brand-row", "workspace-heading", "article-detail-header"
        })

    def test_wide_rejects_the_article_header_from_the_old_inset_layout(self):
        headers = self.headers()
        headers["article-detail-header"]["rect"][1] = 52.0
        with self.assertRaisesRegex(ValueError, "article-detail-header header top"):
            workspace_header_geometry(headers, (1920, 1080), "history")

    def test_compact_layout_keeps_the_article_header_below_the_feed(self):
        headers = self.headers()
        headers["article-detail-header"]["rect"][1] = 800.0
        result = workspace_header_geometry(headers, (960, 640), "history")
        self.assertEqual(set(result), {"sidebar-brand-row", "workspace-heading"})

    def test_long_status_text_stays_inside_the_notice_surface(self):
        by_key = {
            "status-notice": {"rect": [300.0, 160.0, 625.0, 74.0]},
            "status-notice-message": {"rect": [310.0, 170.0, 605.0, 54.0]},
        }
        self.assertIsNotNone(status_notice_geometry(by_key, "history"))

    def test_long_status_text_rejects_its_former_intrinsic_width(self):
        by_key = {
            "status-notice": {"rect": [300.0, 160.0, 625.0, 74.0]},
            "status-notice-message": {"rect": [310.0, 170.0, 862.0, 54.0]},
        }
        with self.assertRaisesRegex(ValueError, "exceeds its available width"):
            status_notice_geometry(by_key, "history")


if __name__ == "__main__":
    unittest.main()
