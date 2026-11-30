import unittest
import contextlib
import io
from unittest.mock import patch

from tests.utils import TempEnv
from zekniri.state.uninstall import uninstall_zekniri


class UninstallTest(unittest.TestCase):
    def _deploy(self, t):
        from zekniri.deploy.deploy import deploy_selected_configs
        src = t.home / "configs" / "app"
        src.mkdir(parents=True)
        (src / "conf").write_text("x", encoding="utf-8")
        deploy_selected_configs(items_to_deploy=["app"])

    def test_keep_data_removes_config_only(self):
        with TempEnv() as t:
            self._deploy(t)
            (t.env.nyx_dir / "backups").mkdir(parents=True, exist_ok=True)
            (t.env.nyx_dir / "marker").write_text("keep", encoding="utf-8")
            self.assertTrue(uninstall_zekniri("keep-data"))
            self.assertFalse((t.home / ".config" / "app").exists())
            self.assertTrue((t.env.nyx_dir / "marker").is_file())

    def test_purge_removes_tool_data(self):
        with TempEnv() as t:
            self._deploy(t)
            (t.env.nyx_dir / "backups").mkdir(parents=True, exist_ok=True)
            t.env.state_dir.mkdir(parents=True, exist_ok=True)
            self.assertTrue(uninstall_zekniri("purge"))
            self.assertFalse((t.home / ".config" / "app").exists())
            self.assertFalse(t.env.nyx_dir.exists())

    def test_nothing_installed(self):
        with TempEnv() as t:
            (t.home / "configs").mkdir(exist_ok=True)
            self.assertTrue(uninstall_zekniri(""))

    def test_config_delete_failure_keeps_backups_and_reports_failure(self):
        for mode in ('keep-data', 'purge'):
            with self.subTest(mode=mode), TempEnv() as t:
                self._deploy(t)
                backup = t.env.nyx_dir / 'backups/keep'
                backup.parent.mkdir(parents=True); backup.write_text('backup')
                output, errors = io.StringIO(), io.StringIO()
                with patch('zekniri.state.uninstall.shutil.rmtree', side_effect=PermissionError('denied')), \
                     contextlib.redirect_stdout(output), contextlib.redirect_stderr(errors):
                    self.assertFalse(uninstall_zekniri(mode))
                self.assertTrue((t.env.config_dir/'app/conf').exists())
                self.assertEqual(backup.read_text(), 'backup')
                self.assertTrue(t.env.state_dir.exists())
                self.assertNotIn('[✓]', output.getvalue())
                self.assertIn(str(t.env.config_dir/'app'), errors.getvalue())

    def test_tool_data_delete_failure_does_not_remove_state(self):
        with TempEnv() as t:
            t.env.nyx_dir.mkdir(parents=True, exist_ok=True)
            (t.env.nyx_dir/'backup').write_text('keep')
            with patch('zekniri.state.uninstall.shutil.rmtree', side_effect=PermissionError('denied')):
                self.assertFalse(uninstall_zekniri('purge'))
            self.assertTrue((t.env.nyx_dir/'backup').exists())
            self.assertTrue(t.env.state_dir.exists())

    def test_package_delete_failure_preserves_data(self):
        with TempEnv() as t:
            package=t.env.data_home/'ZEKniri/zekniri';package.mkdir(parents=True)
            (package/'module.py').write_text('keep')
            with patch('zekniri.state.uninstall.shutil.rmtree', side_effect=PermissionError('denied')):
                self.assertFalse(uninstall_zekniri('purge'))
            self.assertTrue(package.exists())
            self.assertTrue(t.env.state_dir.exists())

    def test_symlink_removal_does_not_delete_target(self):
        from zekniri.state.uninstall import _remove_checked
        with TempEnv() as t:
            target=t.home/'keep';target.mkdir();(target/'data').write_text('safe')
            link=t.home/'link';link.symlink_to(target)
            self.assertTrue(_remove_checked(link))
            self.assertFalse(link.is_symlink())
            self.assertEqual((target/'data').read_text(),'safe')
            link.symlink_to(t.home/'missing')
            self.assertTrue(_remove_checked(link))
            self.assertFalse(link.is_symlink())


if __name__ == "__main__":
    unittest.main()
