//! The terminal's look: the banner at the start, and each log line with its label set apart, warnings and errors in
//! colour, addresses and files as links (OSC 8: a click opens them where the terminal supports it; elsewhere the
//! sequence is ignored). Plain text when stderr is no terminal, with NO_COLOR or TERM=dumb.

use std::io::IsTerminal;
use std::path::Path;
use std::sync::OnceLock;

use log::Level;

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const UNDERLINE: &str = "\x1b[4m";
/// A lantern's light.
const AMBER: &str = "\x1b[38;5;214m";
const YELLOW: &str = "\x1b[33m";
const RED: &str = "\x1b[31m";
const CYAN: &str = "\x1b[36m";

/// A label this long at most is set apart ("control: …", "VIDEO: …").
const LABEL: usize = 10;
/// Labels end in this column, the text starts two after it.
const COLUMN: usize = 10;

/// stderr shows colours and links.
pub fn styled() -> bool {
    static STYLED: OnceLock<bool> = OnceLock::new();
    *STYLED.get_or_init(|| {
        std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none() && std::env::var("TERM").map_or(true, |t| t != "dumb")
    })
}

/// The lantern and the name, the version and the show: printed once, before the show starts.
pub fn banner(show: &Path) {
    let (a, d, b, r) = if styled() { (AMBER, DIM, BOLD, RESET) } else { ("", "", "", "") };
    let version = env!("CARGO_PKG_VERSION");
    eprintln!(
        "
    {d} ┌─┐{r}
    {d}╭┴─┴╮{r}   {b}╻  ┏━┓╺┳╸┏━╸┏━┓┏┓╻┏━┓{r}
    {d}│{r} {a}✦{r} {d}│{r}   {b}┃  ┣━┫ ┃ ┣╸ ┣┳┛┃┗┫┣━┫{r}  {a}live{r}
    {d}╰┬─┬╯{r}   {b}┗━╸╹ ╹ ╹ ┗━╸╹┗╸╹ ╹╹ ╹{r}  {d}{version}{r}
    {d} └─┘{r}    {d}{show}{r}
",
        show = show.display()
    );
}

/// A log line for the terminal.
pub fn line(level: Level, text: &str) -> String {
    let marked = match level {
        Level::Error => format!("error: {}", text),
        Level::Warn => format!("warning: {}", text),
        _ => text.to_string(),
    };
    if !styled() {
        return marked;
    }
    let colour = match level {
        Level::Error => RED,
        Level::Warn => YELLOW,
        _ => "",
    };
    let (label, rest) = match marked.split_once(": ") {
        Some((label, rest)) if label.len() <= LABEL && !label.contains('/') => (Some(label), rest),
        _ => (None, marked.as_str()),
    };
    let body = links(rest);
    match label {
        Some(label) if colour.is_empty() => format!("{AMBER}{BOLD}{label:>COLUMN$}{RESET}  {body}"),
        Some(label) => format!("{colour}{BOLD}{label:>COLUMN$}{RESET}  {colour}{body}{RESET}"),
        None => format!("{:COLUMN$}  {colour}{body}{RESET}", ""),
    }
}

/// `text` with each web address and each absolute path of a file that exists as a link.
fn links(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let target = if word.starts_with("http://") || word.starts_with("https://") {
                Some(word.to_string())
            } else if word.starts_with('/') && Path::new(word).exists() {
                Some(format!("file://{}", word))
            } else {
                None
            };
            match target {
                Some(target) => format!("\x1b]8;;{target}\x1b\\{UNDERLINE}{CYAN}{word}{RESET}\x1b]8;;\x1b\\"),
                None => word.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_its_target_and_shows_the_address() {
        let linked = links("control: http://10.0.0.2:8600/?pin=12 (iPad)");
        assert!(linked.starts_with("control: \x1b]8;;http://10.0.0.2:8600/?pin=12\x1b\\"));
        assert!(linked.ends_with("\x1b]8;;\x1b\\ (iPad)"));
        assert_eq!(links("loaded video/a (33 ms)"), "loaded video/a (33 ms)");
    }
}
