import unittest
from select_upstream_release import select_release


def release(tag, draft=False, prerelease=False):
    return {"tag_name": tag, "draft": draft, "prerelease": prerelease}


class SelectReleaseTests(unittest.TestCase):
    def setUp(self):
        self.upstream = [release("v6.5.0"), release("v6.2.0"), release("v6.3.0"),
                         release("v6.4.0"), release("v6.6.0", prerelease=True)]

    def test_scheduled_selects_oldest_missing_at_or_after_baseline(self):
        self.assertEqual(select_release(self.upstream, [], "6.3.0", publish=True), "v6.3.0")
        self.assertEqual(select_release(self.upstream, [release("v6.3.0")], "6.3.0", publish=True), "v6.4.0")
        self.assertEqual(select_release(self.upstream, [release("v6.3.0"), release("v6.4.0"), release("v6.5.0")], "6.3.0", publish=True), "")

    def test_dry_run_uses_latest_even_if_already_published(self):
        self.assertEqual(select_release(self.upstream, [release("v6.5.0")], "6.3.0"), "v6.5.0")

    def test_rejects_invalid_prerelease_or_older_requested_tag(self):
        for tag in ["v6.6.0", "v6.2.0", "v6.4.0;echo bad"]:
            with self.assertRaises(ValueError):
                select_release(self.upstream, [], "6.3.0", tag, True)
        self.assertEqual(select_release(self.upstream, [release("v6.4.0")], "6.3.0", "v6.4.0", True), "")


if __name__ == "__main__":
    unittest.main()
