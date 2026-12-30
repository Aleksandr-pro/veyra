import hashlib
import tempfile
import unittest
from pathlib import Path
from make_update_manifest import make, CERT, PACKAGE, BASE

class ManifestTests(unittest.TestCase):
    def test_manifest_matches_apk_and_release_version(self):
        with tempfile.TemporaryDirectory() as d:
            apk=Path(d)/"VEYRA-arm64.apk"; apk.write_bytes(b"example-test-bytes")
            root=Path(d)/"AndroidManifest.xml"
            root.write_text('<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="kz.veyra.drive" android:versionName="0.8.9" android:versionCode="37"/>')
            m=make(root,apk,CERT)
            self.assertEqual(m["versionCode"],37)
            self.assertEqual(m["packageName"],PACKAGE)
            self.assertEqual(m["sha256"],hashlib.sha256(apk.read_bytes()).hexdigest())
            self.assertEqual(m["bytes"],apk.stat().st_size)
            self.assertEqual(m["url"],BASE+"veyra-v0.8.9/VEYRA-arm64.apk")
            with self.assertRaises(ValueError): make(root,apk,"0"*64)
            root.write_text(root.read_text().replace("kz.veyra.drive","kz.veyra.drive.preview"))
            with self.assertRaises(ValueError): make(root,apk,CERT)

if __name__ == "__main__": unittest.main()
