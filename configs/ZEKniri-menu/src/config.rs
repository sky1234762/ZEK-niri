use std::{
    env,
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    App(PathBuf),
    Memo(PathBuf),
    None,
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub title: String,
    pub action: Action,
}
pub fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}
pub fn xdg(key: &str, fallback: &str) -> PathBuf {
    env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}
fn expand(raw: &str, home: &Path) -> PathBuf {
    let mut value = raw.trim();
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        value = &value[1..value.len() - 1];
    }
    let value = if value == "~" {
        home.to_string_lossy().into_owned()
    } else if let Some(rest) = value.strip_prefix("~/") {
        home.join(rest).to_string_lossy().into_owned()
    } else {
        value.to_string()
    };
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        let braced = chars.peek() == Some(&'{');
        if braced {
            chars.next();
        }
        let mut key = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                key.push(c);
                chars.next();
            } else {
                break;
            }
        }
        let closed = !braced || chars.peek() == Some(&'}');
        if braced && closed {
            chars.next();
        }
        let literal = if braced {
            format!("${{{key}{}", if closed { "}" } else { "" })
        } else {
            format!("${key}")
        };
        out.push_str(&if closed {
            env::var(&key).unwrap_or(literal)
        } else {
            literal
        });
    }
    PathBuf::from(out)
}
pub const DEFAULT_ENGINE: &str = "www.bing.com";

pub struct MenuConfig {
    pub entries: Vec<Entry>,
    pub search_engine: String,
}

fn valid_domain(host: &str) -> bool {
    host.len() <= 253
        && host.contains('.')
        && host
            .rsplit('.')
            .next()
            .is_some_and(|tld| tld.bytes().any(|b| b.is_ascii_alphabetic()))
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

pub fn parse(text: &str, home: &Path) -> MenuConfig {
    let mut apps = Vec::new();
    let mut memos = Vec::new();
    let mut search_engine = DEFAULT_ENGINE.to_owned();
    for line in text.lines().map(str::trim).filter(|s| !s.starts_with('#')) {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "search_engine" {
            let host = value.trim();
            search_engine = if valid_domain(host) {
                host.to_ascii_lowercase()
            } else {
                DEFAULT_ENGINE.to_owned()
            };
            continue;
        }
        if value.trim().is_empty() {
            continue;
        }
        let path = expand(value, home);
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        match key.trim() {
            "appimage_path" => apps.push(Entry {
                title: name,
                action: Action::App(path),
            }),
            "memo_path" => memos.push(Entry {
                title: format!("打开 {name}"),
                action: Action::Memo(path),
            }),
            _ => (),
        }
    }
    apps.extend(memos);
    MenuConfig {
        entries: apps,
        search_engine,
    }
}
pub fn read() -> MenuConfig {
    let path = xdg("XDG_CONFIG_HOME", ".config").join("ZEKniri/ZEKniri-menu.conf");
    let mut config = parse(&std::fs::read_to_string(path).unwrap_or_default(), &home());
    if config.entries.is_empty() {
        config.entries.push(Entry {
            title: "请配置 ZEKniri-menu.conf".into(),
            action: Action::None,
        });
    }
    config
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_paths_and_quotes() {
        let e=parse("# ignored\nmemo_path = '~/notes a'\nappimage_path=~/A.AppImage\nappimage_path=/tmp/B.AppImage\nappimage_path=\n",Path::new("/home/test"));
        let e = e.entries;
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].action, Action::App("/home/test/A.AppImage".into()));
        assert_eq!(e[2].action, Action::Memo("/home/test/notes a".into()));
    }
    #[test]
    fn engine_requires_a_bare_domain() {
        for value in [
            "",
            "https://example.com",
            "example.com/path",
            "user@example.com",
            "example.com:443",
            "-bad.test",
        ] {
            let config = parse(&format!("search_engine = {value}"), Path::new("/tmp"));
            assert_eq!(config.search_engine, DEFAULT_ENGINE);
        }
        let config = parse(
            "# search_engine = invalid\nsearch_engine = WWW.BAIDU.COM",
            Path::new("/tmp"),
        );
        assert_eq!(config.search_engine, "www.baidu.com");
        assert!(config.entries.is_empty());
    }
}
