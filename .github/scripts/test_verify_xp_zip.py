import hashlib
import tempfile
import unittest
import zipfile
from pathlib import Path
from verify_xp_zip import CHECKSUM, EXE, verify


class VerifyXpZipTests(unittest.TestCase):
    def make_zip(self, directory, checksum=None, extra=False):
        path = Path(directory) / "package.zip"
        data = b"test executable"
        correct = hashlib.sha256(data).hexdigest() + "  " + EXE + "\r\n"
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr(EXE, data)
            archive.writestr(CHECKSUM, correct if checksum is None else checksum)
            if extra:
                archive.writestr("extra.txt", b"unexpected")
        return path

    def test_accepts_exact_files_and_valid_checksum(self):
        with tempfile.TemporaryDirectory() as directory:
            verify(self.make_zip(directory))

    def test_rejects_invalid_checksum_or_extra_files(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(ValueError):
                verify(self.make_zip(directory, checksum="0" * 64 + "  " + EXE))
            with self.assertRaises(ValueError):
                verify(self.make_zip(directory, extra=True))


if __name__ == "__main__":
    unittest.main()
