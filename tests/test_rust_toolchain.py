import subprocess
import unittest
from unittest.mock import patch

from zekniri import deps


class RustToolchainTests(unittest.TestCase):
    def test_missing_list_uses_build_result_not_package_name(self):
        with patch.object(deps, "_aggregate_required_packages", return_value=["rust"]), \
             patch.object(deps, "_get_pacman_installed", side_effect=AssertionError), \
             patch.object(deps.shutil, "which", return_value="/bin/cargo"), \
             patch.object(deps, "timed_run") as build:
            for result, expected in [(subprocess.CompletedProcess([], 0), []),
                                     (subprocess.CompletedProcess([], 1), ["rust"]),
                                     (None, ["rust"])]:
                with self.subTest(result=result):
                    build.return_value = result
                    self.assertEqual(deps.get_missing_deps(), expected)
                    self.assertIn("--frozen", build.call_args.args[0])

    def test_missing_cargo_does_not_launch_a_build(self):
        with patch.object(deps.shutil, "which", return_value=None), \
             patch.object(deps, "timed_run") as build:
            self.assertFalse(deps.is_dep_installed("rust"))
            build.assert_not_called()
