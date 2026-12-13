//! Domain logic of yetinanny, free of UI: validate what the admin types, keep the sorted
//! blocklist, read and write the blocklist file, and read which domains `/etc/hosts` blocks now.
//!
//! The validation is a port of mintnanny 1.6.2 (`mintnanny.py`, `add_domain` and
//! `is_valid_domain`). Its one intentional difference is documented on [`is_valid_domain`].

/// The file the app edits and `nixos-module.nix` turns into `/etc/hosts` lines.
pub const DEFAULT_PATH: &str = "/var/lib/yetinanny/blocked-domains";

/// Comment that `nixos-module.nix` puts after each `/etc/hosts` line it writes.
pub const HOSTS_MARKER: &str = "# yetinanny";

/// mintnanny's `is_valid_domain`: starts with an ASCII letter or digit, then only ASCII letters,
/// digits, `-` and `.`; at least 2 characters and one dot; every label at most 63 characters;
/// does not end with `-` or `.`; at most 255 characters. Like upstream, empty labels (`a..b`) and
/// all-digit names (`1.2.3.4`) pass.
///
/// Intentional fix: upstream's regex ends in `$`, which in Python also matches before a final
/// `\n`, so `is_valid_domain("ab.c\n")` was true (and `"www.\n"` too: the `\n` also hid the final
/// `.` from the end check). Here any `\n` fails. The app never reaches that
/// case, because [`expand`] strips whitespace first, as upstream's `add_domain` did.
pub fn is_valid_domain(domain: &str) -> bool {
    let bytes = domain.as_bytes();
    bytes.len() >= 2
        && bytes.len() <= 255
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && domain.contains('.')
        && domain.split('.').all(|label| label.len() <= 63)
        && !domain.ends_with(['-', '.'])
}

/// Python's `\s` in a `str` regex: Unicode `White_Space` plus the separators U+001C..U+001F.
fn is_python_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// mintnanny's `add_domain` without the dialogs: the domains to block for what the admin typed.
///
/// Removes every whitespace character, drops one leading `www.`, validates, and for a
/// `name.ext` domain also returns `www.name.ext`. Empty input gives no domains, like upstream.
/// `Err` holds the cleaned-up text, which upstream showed in its "not a valid domain" dialog.
pub fn expand(input: &str) -> Result<Vec<String>, String> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    let cleaned: String = input.chars().filter(|&c| !is_python_space(c)).collect();
    let domain = cleaned.strip_prefix("www.").unwrap_or(&cleaned);
    if !is_valid_domain(domain) {
        return Err(domain.to_owned());
    }
    let mut domains = vec![domain.to_owned()];
    if domain.split('.').count() == 2 {
        domains.push(format!("www.{domain}"));
    }
    Ok(domains)
}

/// Domains in a blocklist file: one per line, sorted, without duplicates. Blank lines, `#`
/// comments and lines that are not valid domains are skipped.
pub fn parse(text: &str) -> Vec<String> {
    let mut domains: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| is_valid_domain(line))
        .map(str::to_owned)
        .collect();
    // Sort once after filling, not per insert: this was mintnanny's slowness on long lists.
    domains.sort_unstable();
    domains.dedup();
    domains
}

/// Text of the blocklist file for a sorted list.
pub fn render(domains: &[String]) -> String {
    let mut text = String::with_capacity(80 + domains.iter().map(|d| d.len() + 1).sum::<usize>());
    text.push_str("# Dominios bloqueados por yetinanny. Uno por línea.\n");
    for domain in domains {
        text.push_str(domain);
        text.push('\n');
    }
    text
}

/// Inserts `domain` into the sorted list; its index, or `None` when it was already there.
pub fn insert(domains: &mut Vec<String>, domain: String) -> Option<usize> {
    let index = domains.binary_search(&domain).err()?;
    domains.insert(index, domain);
    Some(index)
}

/// Domains that `/etc/hosts` blocks for yetinanny now (lines carrying [`HOSTS_MARKER`]), sorted.
/// Lines of other programs, `0.0.0.0` or not, are ignored.
pub fn hosts_domains(hosts: &str) -> Vec<String> {
    let mut domains: Vec<String> = hosts
        .lines()
        .filter(|line| line.trim_end().ends_with(HOSTS_MARKER))
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(str::to_owned)
        .collect();
    domains.sort_unstable();
    domains.dedup();
    domains
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_like_mintnanny() {
        for ok in [
            "a.b",
            "my.number1domain.com",
            "a..b",
            "1.2.3.4",
            "Example.COM",
        ] {
            assert!(is_valid_domain(ok), "{ok:?}");
        }
        let long_label = format!("{}.com", "a".repeat(64));
        let long_name = format!("{}.b", "a.".repeat(127));
        for bad in [
            "",
            "a",
            "ab",
            ".a.b",
            "-a.b",
            "a.b-",
            "a.b.",
            "a_b.c",
            "a b.c",
            "ñ.com",
            "ab.c\n",
            &long_label,
            &long_name,
        ] {
            assert!(!is_valid_domain(bad), "{bad:?}");
        }
        assert!(is_valid_domain(&format!("{}.com", "a".repeat(63))));
    }

    #[test]
    fn expands_like_mintnanny() {
        let ok = |s: &str| expand(s).unwrap();
        assert_eq!(ok(""), Vec::<String>::new());
        assert_eq!(ok("www.google.com"), ["google.com", "www.google.com"]);
        assert_eq!(ok(" face book.com\t"), ["facebook.com", "www.facebook.com"]);
        assert_eq!(ok("\u{a0}a.com\u{1c}"), ["a.com", "www.a.com"]);
        assert_eq!(ok("mail.google.com"), ["mail.google.com"]);
        assert_eq!(ok("www.www.a.com"), ["www.a.com"]); // one www. dropped, 3 labels
        assert_eq!(expand("www."), Err(String::new()));
        assert_eq!(expand("  "), Err(String::new()));
        assert_eq!(expand("-bad.com"), Err("-bad.com".into()));
    }

    #[test]
    fn parses_and_renders_the_blocklist() {
        let list = parse("# comment\n\nb.com\n a.com \nb.com\nnot valid\n0.0.0.0 x.com\n");
        assert_eq!(list, ["a.com", "b.com"]);
        assert_eq!(parse(&render(&list)), list);
        assert_eq!(parse(""), Vec::<String>::new());
    }

    #[test]
    fn inserts_sorted_once() {
        let mut list = vec!["a.com".to_owned(), "c.com".to_owned()];
        assert_eq!(insert(&mut list, "b.com".into()), Some(1));
        assert_eq!(insert(&mut list, "b.com".into()), None);
        assert_eq!(insert(&mut list, "d.com".into()), Some(3));
        assert_eq!(list, ["a.com", "b.com", "c.com", "d.com"]);
    }

    #[test]
    fn reads_only_its_own_hosts_lines() {
        let hosts = "127.0.0.1 localhost\n0.0.0.0 ads.example # other blocker\n\
                     0.0.0.0 b.com # yetinanny\n:: b.com # yetinanny\n0.0.0.0 a.com # yetinanny\n";
        assert_eq!(hosts_domains(hosts), ["a.com", "b.com"]);
    }
}
