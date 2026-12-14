import unittest
from upstream_release_notes import notes_bytes


class UpstreamReleaseNotesTests(unittest.TestCase):
    def test_preserves_utf8_line_endings_and_trailing_newlines(self):
        body = "# Olá\r\n\r\nÚltima linha\n\n"
        self.assertEqual(notes_bytes({"tag_name": "v1.2.3", "body": body}, "v1.2.3"), body.encode("utf-8"))

    def test_empty_notes_and_invalid_release(self):
        self.assertEqual(notes_bytes({"tag_name": "v1.2.3", "body": None}, "v1.2.3"), b"")
        for release in [{"tag_name": "v1.2.4"}, {"tag_name": "v1.2.3", "draft": True},
                        {"tag_name": "v1.2.3", "prerelease": True}, {"tag_name": "v1.2.3", "body": 4}]:
            with self.assertRaises(ValueError):
                notes_bytes(release, "v1.2.3")


if __name__ == "__main__":
    unittest.main()
