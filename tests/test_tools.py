import subprocess
import unittest
from unittest import mock

from tests.utils import TempEnv
from zekniri.deploy.tools import deploy_zeklive, enable_waybar_service, zeklive_present


class ToolsTest(unittest.TestCase):
    def _seed(self, t):
        d = t.home / "ZEKlive"
        (d / "scirpt").mkdir(parents=True)
        (d / "ZEK-blv").write_text("#!/usr/bin/env python3\n", encoding="utf-8")
        (d / "ZEK-danmaku").write_text("#!/usr/bin/env python3\n", encoding="utf-8")
        (d / "scirpt" / "bilibili_live_stream-1").write_text("# dep\n", encoding="utf-8")
        return d

    def test_deploy_zeklive(self):
        with TempEnv() as t:
            self._seed(t)
            self.assertTrue(zeklive_present())
            result = deploy_zeklive()
            self.assertEqual(result.copied, 3)
            blv = t.home / ".local" / "bin" / "ZEK-blv"
            self.assertTrue(blv.is_file())
            self.assertTrue(blv.stat().st_mode & 0o111)
            self.assertTrue((t.home / ".local" / "bin" / "ZEK-danmaku").is_file())
            self.assertTrue(
                (t.home / ".local" / "share" / "ZEK-blv" / "bilibili_live_stream").is_file()
            )

    def test_absent_is_noop(self):
        with TempEnv() as t:
            self.assertFalse(zeklive_present())
            result = deploy_zeklive()
            self.assertEqual(result.copied, 0)

    def test_enable_waybar_service_skips_in_temp_tree(self):
        with TempEnv():
            self.assertFalse(enable_waybar_service())

    def test_enable_waybar_service_resets_failed_and_verifies(self):
        with TempEnv() as t:
            (t.home / "install.sh").touch()
            calls = []

            def fake_run(args, **kwargs):
                calls.append(args)
                return subprocess.CompletedProcess(args, 0)

            with mock.patch("zekniri.deploy.tools.shutil.which", return_value="/usr/bin/systemctl"), \
                    mock.patch("zekniri.deploy.tools.subprocess.run", side_effect=fake_run):
                self.assertTrue(enable_waybar_service())

            self.assertIn(["systemctl", "--user", "reset-failed", "waybar.service"], calls)
            self.assertIn(["systemctl", "--user", "restart", "waybar.service"], calls)
            self.assertIn(["systemctl", "--user", "is-active", "--quiet", "waybar.service"], calls)

    def test_reinstall_reuses_existing_helper_without_copying_to_itself(self):
        with TempEnv() as t:
            source=self._seed(t)
            (source/'scirpt/bilibili_live_stream-1').unlink()
            helper=t.home/'.local/share/ZEK-blv/bilibili_live_stream'
            helper.parent.mkdir(parents=True);helper.write_text('existing')
            result=deploy_zeklive()
            self.assertEqual(result.copied,2)
            self.assertEqual(helper.read_text(),'existing')

    def test_helper_alias_to_destination_is_not_copied(self):
        for kind in ('symlink','hardlink'):
            with self.subTest(kind=kind), TempEnv() as t:
                source=self._seed(t)
                helper=t.home/'.local/share/ZEK-blv/bilibili_live_stream'
                helper.parent.mkdir(parents=True);helper.write_text('existing')
                alias=t.home/'helper-alias'
                if kind=='symlink':alias.symlink_to(helper)
                else:alias.hardlink_to(helper)
                with mock.patch.dict('os.environ',{'BILI_LIVE_STREAM_SRC':str(alias)}):
                    result=deploy_zeklive()
                self.assertEqual(result.copied,2)
                self.assertEqual(helper.read_text(),'existing')


if __name__ == "__main__":
    unittest.main()
