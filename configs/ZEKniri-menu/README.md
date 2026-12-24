# ZEK-menu（Rust）

这是 ZEKniri 中单独的菜单运行模块。安装器仍使用 Python，菜单运行不再导入 Python 模块。

## 构建与运行

Arch 构建依赖：`rust pkgconf gtk4 gtk4-layer-shell`。运行需要 GTK4、gtk4-layer-shell、Wayland 的 layer-shell 支持。备忘录需要 `nano` 和 `kitty` 或 `alacritty`。

```sh
cargo build --locked --release --manifest-path configs/ZEKniri-menu/Cargo.toml
configs/ZEKniri-menu/target/release/ZEK-menu --version
configs/ZEKniri-menu/target/release/ZEK-menu --middle
```

目录中的 `./ZEK-menu` 是源码开发启动器，会先编译再运行；正式安装部署编译后的二进制到 `~/.local/bin/ZEK-menu`，每次打开无需 Cargo。构建失败时保留已有程序，配置文件只在首次部署时创建。

菜单使用 GTK4 的 GSK 渲染按钮、文字和动画，由 Wayland 合成器合成透明表面。可通过 `GSK_RENDERER=gl` 或 `GSK_RENDERER=vulkan` 选择后端。如果 GTK 回退到了 Cairo 渲染器，菜单会报错退出。

## 行为

- 点击鼠标位置的放大镜，输入关键词后按回车，通过默认浏览器搜索。默认使用 Bing。可在用户配置中填写裸域名，例如 `search_engine = www.baidu.com`，下次打开菜单即生效。百度、DuckDuckGo、搜狗和 `search.yahoo.com` 使用各自的搜索路径，其他域名按 `/search?q=` 构造地址。留空或填写无效域名时使用 Bing。

- 保留现有 Niri 绑定：Ctrl+中键；`--middle` 检查指针命中状态，Esc 或菜单外点击关闭，再次触发关闭已有菜单。
- 菜单默认出现在鼠标右侧，空间不足时移到左侧。首行随菜单显示，其余按钮从上到下间隔 16ms 依次滑入，每行耗时 180ms。
- Material Design 3 浅色调色板，胶囊形图标按钮纵向排列；每页最多 6 项，滚轮上下翻页。完整名称通过悬停提示显示，不开启合成器背景模糊。
- 多个 `appimage_path` 独立启动；多个 `memo_path` 使用终端 nano 打开，目录交给 xdg-open。路径按参数传递，不经过 shell。
- 配置：`${XDG_CONFIG_HOME:-~/.config}/ZEKniri/ZEKniri-menu.conf`，支持引号、`~/` 和环境变量。
- 直接连接 `NIRI_SOCKET`，查询超时 350ms；全屏检测与旧版兼容。某些 Niri 版本不提供指针命中字段，缺失时仍允许打开，因此这些版本无法严格保证仅在空白区域触发。
- 单实例使用 Unix socket 与 flock。与旧版使用相同 toggle socket，第二次触发优先关闭菜单，再判断打开条件。

## 备份与回退

仓库 `backups/zekniri-menu-python-*.tar.gz` 保存重写前的配置目录、Python 菜单模块、相关测试和部署入口，并提供 SHA-256 校验文件。先解压到临时目录检查，需要回退时恢复对应文件；归档内的 `zekniri/deploy/tools.py` 是当时完整部署文件，应仅恢复菜单相关部分以免覆盖其他功能更新。

原 `zekniri/menu_*.py` 暂保留作兼容参考，当前启动器和部署过程不使用它们。

## 检查

```sh
cargo test --locked --manifest-path configs/ZEKniri-menu/Cargo.toml
cargo clippy --locked --manifest-path configs/ZEKniri-menu/Cargo.toml -- -D warnings
# 在允许创建 Unix socket 的本机会话中验证单实例切换：
cargo test --locked --manifest-path configs/ZEKniri-menu/Cargo.toml -- --ignored
```

界面通过 `src/ffi.rs` 中集中声明的 GTK4/GDK/layer-shell C ABI 调用本机库；所有界面操作留在 GTK 主线程，回调数据采用稳定堆地址。样式在 `src/style.css`。
