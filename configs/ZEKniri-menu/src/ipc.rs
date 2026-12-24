use crate::config;
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        io::AsRawFd,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    time::Duration,
};
pub struct Instance {
    pub listener: UnixListener,
    path: PathBuf,
    inode: u64,
    _lock: File,
}
impl Drop for Instance {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.path).is_ok_and(|m| m.ino() == self.inode) {
            let _ = fs::remove_file(&self.path);
        }
    }
}
fn toggle(path: &PathBuf) -> bool {
    UnixStream::connect(path).is_ok_and(|mut s| {
        let _ = s.set_write_timeout(Some(Duration::from_millis(150)));
        s.write_all(b"toggle").is_ok()
    })
}
pub fn acquire() -> io::Result<Option<Instance>> {
    let path = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("zekniri-menu.sock"))
        .unwrap_or_else(|| config::xdg("XDG_STATE_HOME", ".local/state").join("ZEKniri/menu.sock"));
    acquire_at(path)
}
fn acquire_at(path: PathBuf) -> io::Result<Option<Instance>> {
    fs::create_dir_all(path.parent().unwrap())?;
    // Same socket protocol as the Python backup, allowing a clean handover.
    if toggle(&path) {
        return Ok(None);
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path.with_extension("lock"))?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::WouldBlock {
            return Err(error);
        }
        for _ in 0..8 {
            if toggle(&path) {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "单实例锁已被占用，但无法向已有菜单发送关闭请求",
        ));
    }
    if toggle(&path) {
        return Ok(None);
    }
    match fs::symlink_metadata(&path) {
        Ok(m) if m.file_type().is_socket() && m.uid() == unsafe { libc::getuid() } => {
            fs::remove_file(&path)?
        }
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "菜单 socket 路径被其他文件占用",
            ))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let listener = UnixListener::bind(&path)?;
    let instance = Instance {
        inode: fs::symlink_metadata(&path)?.ino(),
        listener,
        path,
        _lock: lock,
    };
    fs::set_permissions(&instance.path, fs::Permissions::from_mode(0o600))?;
    instance.listener.set_nonblocking(true)?;
    Ok(Some(instance))
}
pub fn request(name: &str) -> Option<Value> {
    let mut s = UnixStream::connect(std::env::var_os("NIRI_SOCKET")?).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(350))).ok()?;
    s.set_write_timeout(Some(Duration::from_millis(350))).ok()?;
    writeln!(s, "\"{name}\"").ok()?;
    // Bounded response; do not wait for EOF on Niri's persistent IPC socket.
    let mut data = Vec::new();
    BufReader::new(s.take(4 * 1024 * 1024))
        .read_until(b'\n', &mut data)
        .ok()?;
    serde_json::from_slice(&data).ok()
}
fn container<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    if v.get(key).is_some() {
        return Some(v);
    }
    match v {
        Value::Object(m) => m.values().find_map(|v| container(v, key)),
        Value::Array(a) => a.iter().find_map(|v| container(v, key)),
        _ => None,
    }
}
pub fn bool_field(v: &Value, keys: &[&str]) -> Option<bool> {
    let mut found = None;
    if let Value::Object(map) = v {
        for key in keys {
            if let Some(b) = map.get(*key).and_then(Value::as_bool) {
                if b {
                    return Some(true);
                }
                found = Some(false);
            }
        }
        for value in map.values() {
            match bool_field(value, keys) {
                Some(true) => return Some(true),
                Some(false) => found = Some(false),
                _ => (),
            }
        }
    } else if let Value::Array(a) = v {
        for value in a {
            match bool_field(value, keys) {
                Some(true) => return Some(true),
                Some(false) => found = Some(false),
                _ => (),
            }
        }
    }
    found
}
pub fn blocked_reason(middle: bool) -> Option<&'static str> {
    let focused = request("FocusedWindow");
    if let Some(w) = focused.as_ref().and_then(|v| container(v, "layout")) {
        let explicit = bool_field(w, &["is_fullscreen", "is-fullscreen", "fullscreen"]);
        if explicit == Some(true) {
            return Some("焦点窗口处于全屏状态");
        }
        if explicit.is_none() {
            if let Some(o) = request("FocusedOutput")
                .as_ref()
                .and_then(|v| container(v, "logical"))
            {
                let width = o["logical"]["width"].as_f64().unwrap_or(-100.0);
                let height = o["logical"]["height"].as_f64().unwrap_or(-100.0);
                for key in ["tile_size", "window_size"] {
                    if let Some(a) = w["layout"][key].as_array() {
                        if a.len() == 2
                            && (a[0].as_f64().unwrap_or(0.0) - width).abs() <= 2.0
                            && (a[1].as_f64().unwrap_or(0.0) - height).abs() <= 2.0
                        {
                            return Some("焦点窗口尺寸匹配整个输出，被判定为全屏");
                        }
                    }
                }
            }
        }
    }
    if middle {
        let keys = [
            "is_under_cursor",
            "under_cursor",
            "is_under_pointer",
            "under_pointer",
            "pointer_over",
            "is_pointer_over",
        ];
        return request("Windows")
            .as_ref()
            .and_then(|v| bool_field(v, &keys))
            .or_else(|| focused.as_ref().and_then(|v| bool_field(v, &keys)))
            .unwrap_or(false)
            .then_some("鼠标位于窗口上，中键菜单仅在桌面空白处打开");
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_pointer_state() {
        let v =
            serde_json::json!({"Ok":{"Windows":[{"under_cursor":false},{"under_cursor":true}]}});
        assert_eq!(bool_field(&v, &["under_cursor"]), Some(true));
        assert_eq!(
            bool_field(&serde_json::json!({"id":1}), &["under_cursor"]),
            None
        );
    }
}

#[cfg(test)]
mod instance_tests {
    use super::*;
    #[test]
    #[ignore = "requires Unix socket permission; run with --ignored outside the sandbox"]
    fn toggle_cleanup_and_occupied_path() {
        let dir = std::env::temp_dir().join(format!("zek-menu-rust-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("menu.sock");
        let first = acquire_at(path.clone()).unwrap().unwrap();
        assert!(acquire_at(path.clone()).unwrap().is_none());
        let (mut client, _) = first.listener.accept().unwrap();
        let mut data = [0; 6];
        client.read_exact(&mut data).unwrap();
        assert_eq!(&data, b"toggle");
        drop(first);
        assert!(!path.exists());
        fs::write(&path, "keep").unwrap();
        assert!(acquire_at(path.clone()).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "keep");
        fs::remove_dir_all(dir).unwrap();
    }
}
