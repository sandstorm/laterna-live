//! A device spec: "<name>[:<channels>]", a case-insensitive part of the device name (or "default"), and the
//! channels to mix, 1-based: "1", "1,2" or "3-4"; without them all channels are averaged.

/// "name[:channels]" -> (name, 0-based channels; empty = all)
pub(super) fn parse_spec(spec: &str) -> Result<(String, Vec<usize>), String> {
    let is_channel_list = |c: &str| !c.is_empty() && c.chars().all(|x| x.is_ascii_digit() || x == ',' || x == '-');
    let (name, channel_list) = match spec.rsplit_once(':') {
        Some((name, list)) if is_channel_list(list) => (name, list),
        _ => (spec, ""),
    };
    let mut channels = vec![];
    for part in channel_list.split(',').filter(|p| !p.is_empty()) {
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        let number = |s: &str| s.parse::<usize>().map_err(|_| format!("bad channel: {}", part));
        let (first, last) = (number(first)?, number(last)?);
        if first == 0 || last < first {
            return Err(format!("bad channel range {} (channels count from 1)", part));
        }
        channels.extend((first..=last).map(|c| c - 1));
    }
    Ok((name.trim().to_string(), channels))
}

/// The system's input rather than a named one.
pub(super) fn is_default(name: &str) -> bool {
    name.is_empty() || name.eq_ignore_ascii_case("default")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_specs() {
        assert_eq!(parse_spec("Scarlett 2i2:1-2").unwrap(), ("Scarlett 2i2".to_string(), vec![0, 1]));
        assert_eq!(parse_spec("default").unwrap(), ("default".to_string(), vec![]));
        assert_eq!(parse_spec("Dev:3,1").unwrap(), ("Dev".to_string(), vec![2, 0]));
        assert!(parse_spec("Dev:0").is_err());
    }
}
