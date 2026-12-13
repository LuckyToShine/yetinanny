//! Bloqueador de dominios de Yeti Linux: edits the blocklist file that `nixos-module.nix` turns
//! into `/etc/hosts` lines at the next `nixos-rebuild switch`.

mod blocklist;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::{env, fs, io};

use slint::{ModelRc, StandardListViewItem, VecModel};

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = env::args().collect();
    // Spanish unless --lang en, whatever the system locale says (like yetiwelcome).
    let english = arg_value(&args, "--lang") == Some("en");
    let path = PathBuf::from(arg_value(&args, "--file").unwrap_or(blocklist::DEFAULT_PATH));

    let ui = MainWindow::new()?;
    if let Err(e) = slint::select_bundled_translation(if english { "en" } else { "" }) {
        eprintln!("yetinanny: en: {e}");
    }

    let domains = match fs::read_to_string(&path) {
        Ok(text) => blocklist::parse(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            ui.set_save_error(format!("{}: {e}", path.display()).into());
            Vec::new()
        }
    };
    let rows = Rc::new(VecModel::from(
        domains.iter().map(|d| row(d)).collect::<Vec<_>>(),
    ));
    ui.set_domains(ModelRc::from(rows.clone()));
    let domains = Rc::new(RefCell::new(domains));
    refresh_pending(&ui, &domains.borrow());

    ui.on_add({
        let (ui, domains, rows, path) = (ui.as_weak(), domains.clone(), rows.clone(), path.clone());
        move |text| {
            let ui = ui.unwrap();
            let new = match blocklist::expand(&text) {
                Ok(new) => new,
                Err(cleaned) => {
                    ui.set_invalid(cleaned.into());
                    ui.set_show_invalid(true);
                    return -1;
                }
            };
            let mut list = domains.borrow_mut();
            let inserted: Vec<usize> = new
                .iter()
                .filter_map(|d| blocklist::insert(&mut list, d.clone()))
                .collect();
            if inserted.is_empty() {
                return -1; // already blocked
            }
            if !save(&ui, &path, &list) {
                // Undo in reverse so the screen stays in step with the file.
                for &i in inserted.iter().rev() {
                    list.remove(i);
                }
                return -1;
            }
            for &i in &inserted {
                rows.insert(i, row(&list[i]));
            }
            refresh_pending(&ui, &list);
            list.binary_search(&new[0]).map_or(-1, |i| i as i32)
        }
    });

    ui.on_remove({
        let (ui, domains, rows, path) = (ui.as_weak(), domains.clone(), rows.clone(), path.clone());
        move |index| {
            let ui = ui.unwrap();
            let Ok(index) = usize::try_from(index) else {
                return;
            };
            let mut list = domains.borrow_mut();
            if index >= list.len() {
                return;
            }
            let removed = list.remove(index);
            if save(&ui, &path, &list) {
                rows.remove(index);
                refresh_pending(&ui, &list);
            } else {
                list.insert(index, removed);
            }
        }
    });

    ui.on_apply({
        let (ui, path) = (ui.as_weak(), path.clone());
        move || {
            // doas asks for the admin's password, so the rebuild runs in a terminal they can see.
            let child = Command::new("konsole")
                .args(["--hold", "-e", "doas", "nixos-rebuild", "switch"])
                .spawn();
            match child {
                Ok(mut child) => {
                    ui.unwrap().set_apply_error("".into());
                    let (ui, path) = (ui.clone(), path.clone());
                    std::thread::spawn(move || {
                        let _ = child.wait();
                        // Konsole closed: compare the saved file with what /etc/hosts holds now.
                        let list = blocklist::parse(&fs::read_to_string(&path).unwrap_or_default());
                        let _ = ui.upgrade_in_event_loop(move |ui| refresh_pending(&ui, &list));
                    });
                }
                Err(e) => ui.unwrap().set_apply_error(e.to_string().into()),
            }
        }
    });

    ui.run()
}

/// The value after `flag`, if any.
fn arg_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let at = args.iter().position(|a| a == flag)?;
    args.get(at + 1).map(String::as_str)
}

fn row(domain: &str) -> StandardListViewItem {
    StandardListViewItem::from(domain)
}

/// Writes the list; shows the error and returns false when that fails.
fn save(ui: &MainWindow, path: &Path, list: &[String]) -> bool {
    // shortcut: rewrites in place (not temp file + rename) so the file keeps the root:wheel 0664
    // that nixos-module.nix gives it; a crash mid-write can truncate it. Fine for a short list.
    match fs::write(path, blocklist::render(list)) {
        Ok(()) => {
            ui.set_save_error("".into());
            true
        }
        Err(e) => {
            ui.set_save_error(format!("{}: {e}", path.display()).into());
            false
        }
    }
}

/// Shows the "apply" notice while the saved list differs from what /etc/hosts blocks.
fn refresh_pending(ui: &MainWindow, list: &[String]) {
    let hosts = fs::read_to_string("/etc/hosts").unwrap_or_default();
    ui.set_pending(blocklist::hosts_domains(&hosts) != list);
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    /// Every `@tr` string in the UI (the Spanish text) has a non-empty English entry, and the
    /// .po file holds no entry the UI no longer uses.
    #[test]
    fn every_string_has_spanish_and_english() {
        let unquote = |s: &str| s.trim().trim_matches('"').to_owned();
        let mut english = HashMap::new();
        let mut msgid = None;
        for line in include_str!("../lang/en/LC_MESSAGES/yetinanny.po").lines() {
            if let Some(s) = line.strip_prefix("msgid ") {
                msgid = Some(unquote(s));
            } else if let Some(s) = line.strip_prefix("msgstr ") {
                english.insert(msgid.take().unwrap(), unquote(s));
            }
        }
        english.remove(""); // the header

        let ui = include_str!("../ui/yetinanny.slint");
        let spanish: Vec<&str> = ui
            .split("@tr(\"")
            .skip(1)
            .map(|s| &s[..s.find('"').unwrap()])
            .collect();
        assert!(
            spanish.len() >= 15,
            "found only {} @tr strings",
            spanish.len()
        );
        for es in &spanish {
            let en = english
                .get(*es)
                .unwrap_or_else(|| panic!("no English for {es:?}"));
            assert!(!en.trim().is_empty(), "empty English for {es:?}");
            assert_eq!(es.matches("{}").count(), en.matches("{}").count(), "{es:?}");
        }
        for es in english.keys() {
            assert!(
                spanish.contains(&es.as_str()),
                "unused English entry {es:?}"
            );
        }
    }
}
