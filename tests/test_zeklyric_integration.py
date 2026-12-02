"""The host delegates to the companion without importing its implementation."""
import contextlib
import io
import subprocess
import sys
import unittest
from unittest import mock

from tests.utils import TempEnv
from zekniri import cli
from zekniri.deploy import tools


class LyricsIntegrationTests(unittest.TestCase):
    def test_delegates_to_standalone_installer(self):
        with TempEnv() as env:
            source = env.home / 'ZEK-lyric'
            source.mkdir()
            (source / 'install.py').write_text('')
            self.assertTrue(tools.zeklyric_present())
            with mock.patch.object(tools.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0)) as run:
                self.assertTrue(tools.deploy_zeklyric())
                run.assert_called_once_with([sys.executable, str(source / 'install.py')], cwd=source, check=False)
            with mock.patch.object(tools.subprocess, 'run', return_value=subprocess.CompletedProcess([], 1)):
                self.assertFalse(tools.deploy_zeklyric())
            with mock.patch.object(tools.subprocess, 'run', side_effect=OSError('failed')):
                self.assertFalse(tools.deploy_zeklyric())

    def test_detects_only_expected_installed_plugin(self):
        with TempEnv() as env:
            target = env.home / '.local/share/noctalia/plugins/ZEK-lyric/plugin.toml'
            self.assertFalse(tools.zeklyric_installed())
            target.parent.mkdir(parents=True)
            for contents, expected in [('id="zek/zek-lyric"', True), ('id="other/plugin"', False), ('invalid', False)]:
                target.write_text(contents)
                self.assertEqual(tools.zeklyric_installed(), expected)

    def test_menu_exposes_independent_unchecked_option(self):
        with TempEnv(), mock.patch.object(cli, 'discover_config_items', return_value=[]), \
                mock.patch.object(cli, 'assets_present', return_value=False), \
                mock.patch.object(cli, 'zeklive_present', return_value=False), \
                mock.patch.object(cli, 'zeklyric_present', return_value=True), \
                mock.patch.object(cli, 'CheckboxList') as menu:
            menu.return_value.run.return_value = ['tool_zeklyric']
            selected = cli.run_master_component_menu()
            self.assertTrue(selected['zeklyric'])
            self.assertEqual(selected['configs'], [])
            entry = next(e for e in menu.call_args.args[1] if e.key == 'tool_zeklyric')
            self.assertFalse(entry.checked)

    def _workflow(self, *, upgrade=False, enabled=True, installed=True, success=True, mode='full'):
        stack = contextlib.ExitStack()
        self.addCleanup(stack.close)
        stack.enter_context(TempEnv())
        stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
        stack.enter_context(contextlib.redirect_stderr(io.StringIO()))
        stack.enter_context(mock.patch.object(cli.sys.stdin, 'isatty', return_value=True))
        selected = dict(configs=[], assets=False, zeklive=False, backup=False, zeklyric=enabled)
        results = dict(deploy_runtime_conf=None, run_master_component_menu=selected,
                       get_missing_deps=['python'], zeklyric_missing_deps=['python', 'cava'],
                       install_selected_deps=True, deploy_selected_configs=[],
                       deploy_assets=None, _service_setup_available=False,
                       _apply_native_bar_policy=None, render_completion_screen=None,
                       deploy_zeklyric=success, discover_config_items=[],
                       zeklyric_present=True, zeklyric_installed=installed)
        hooks = {name: stack.enter_context(mock.patch.object(cli, name, return_value=value))
                 for name, value in results.items()}
        result = cli.offer_overwrite_upgrade('--force') if upgrade else cli.install_configs_workflow(mode)
        return result, hooks

    def test_lyrics_only_installs_dependencies_and_delegates(self):
        result, hooks = self._workflow()
        self.assertTrue(result)
        hooks['install_selected_deps'].assert_called_once_with(['python', 'cava'])
        hooks['deploy_selected_configs'].assert_not_called()
        hooks['deploy_zeklyric'].assert_called_once_with()
        self.assertTrue(hooks['render_completion_screen'].call_args.kwargs['zeklyric'])

    def test_config_mode_does_not_install_dependencies(self):
        result, hooks = self._workflow(mode='config')
        self.assertTrue(result)
        hooks['install_selected_deps'].assert_not_called()
        hooks['deploy_zeklyric'].assert_called_once_with()

    def test_unselected_plugin_is_untouched(self):
        result, hooks = self._workflow(enabled=False)
        self.assertTrue(result)
        hooks['deploy_zeklyric'].assert_not_called()
        hooks['zeklyric_missing_deps'].assert_not_called()

    def test_install_failure_has_no_success_screen(self):
        result, hooks = self._workflow(success=False)
        self.assertFalse(result)
        hooks['render_completion_screen'].assert_not_called()

    def test_upgrade_updates_only_existing_plugin(self):
        result, hooks = self._workflow(upgrade=True)
        self.assertTrue(result)
        hooks['deploy_zeklyric'].assert_called_once_with()

    def test_upgrade_does_not_introduce_plugin(self):
        result, hooks = self._workflow(upgrade=True, installed=False)
        self.assertTrue(result)
        hooks['deploy_zeklyric'].assert_not_called()

    def test_upgrade_reports_plugin_failure(self):
        result, hooks = self._workflow(upgrade=True, success=False)
        self.assertFalse(result)
        hooks['render_completion_screen'].assert_not_called()
