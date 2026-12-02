import unittest
import subprocess
from unittest import mock
from pathlib import Path

from tests.utils import TempEnv
from zekniri.network import _build_pull_cmd, safe_git_pull


class NetworkTest(unittest.TestCase):
    def test_pull_cmd_shape_quiet(self):
        cmd = _build_pull_cmd(Path("/tmp/repo"), quiet=True)
        self.assertEqual(cmd[0], "git")
        self.assertIn("-C", cmd)
        self.assertIn("/tmp/repo", cmd)
        self.assertIn("pull", cmd)
        self.assertIn("--ff-only", cmd)
        self.assertIn("--quiet", cmd)
        self.assertIn("http.connectTimeout=10", cmd)

    def test_pull_cmd_shape_loud_has_no_quiet(self):
        cmd = _build_pull_cmd(Path("/tmp/repo"), quiet=False)
        self.assertNotIn("--quiet", cmd)

    def test_submodule_update_failure_propagates(self):
        for code, expected in ((0, True), (1, False)):
            with self.subTest(code=code), TempEnv() as env:
                (env.home / '.git').mkdir()
                (env.home / '.gitmodules').write_text('[submodule "ZEK-lyric"]')
                with mock.patch('zekniri.network._run_git_pull', return_value=0), \
                        mock.patch('zekniri.network.timed_run', return_value=subprocess.CompletedProcess([], code)) as run:
                    self.assertEqual(safe_git_pull(env.home), expected)
                    self.assertEqual(run.call_args.args[0][-5:], ['submodule', 'update', '--init', '--', 'ZEK-lyric'])

    def test_safe_git_pull_system_mode_is_noop(self):
        with TempEnv() as t:
            t.env.run_mode = "system"
            self.assertIsNone(safe_git_pull(t.env.repo_dir))

    def test_safe_git_pull_non_git_returns_false(self):
        with TempEnv() as t:
            t.env.run_mode = "repo"
            self.assertFalse(safe_git_pull(t.home / "not-a-repo"))


if __name__ == "__main__":
    unittest.main()
