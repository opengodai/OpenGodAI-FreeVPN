//! Location hints from structured node names such as `NZL-AKL-A1`.
//!
//! The name is a label chosen by whoever issued the node. It selects a flag and an approximate
//! map position; it never proves where traffic leaves the network.

/// ISO 3166-1 alpha-3 to alpha-2. A prefix missing here stays unknown: an alpha-3 code is never
/// shortened by guesswork or shown as if it were alpha-2.
pub const COUNTRIES: &[(&str, &str)] = &[
    ("ARE", "AE"),
    ("ARG", "AR"),
    ("ARM", "AM"),
    ("AUS", "AU"),
    ("AUT", "AT"),
    ("AZE", "AZ"),
    ("BEL", "BE"),
    ("BGD", "BD"),
    ("BGR", "BG"),
    ("BHR", "BH"),
    ("BRA", "BR"),
    ("CAN", "CA"),
    ("CHE", "CH"),
    ("CHL", "CL"),
    ("CHN", "CN"),
    ("COL", "CO"),
    ("CRI", "CR"),
    ("CYP", "CY"),
    ("CZE", "CZ"),
    ("DEU", "DE"),
    ("DNK", "DK"),
    ("EGY", "EG"),
    ("ESP", "ES"),
    ("EST", "EE"),
    ("FIN", "FI"),
    ("FRA", "FR"),
    ("GBR", "GB"),
    ("GEO", "GE"),
    ("GRC", "GR"),
    ("HKG", "HK"),
    ("HRV", "HR"),
    ("HUN", "HU"),
    ("IDN", "ID"),
    ("IND", "IN"),
    ("IRL", "IE"),
    ("ISL", "IS"),
    ("ISR", "IL"),
    ("ITA", "IT"),
    ("JPN", "JP"),
    ("KAZ", "KZ"),
    ("KEN", "KE"),
    ("KHM", "KH"),
    ("KOR", "KR"),
    ("KWT", "KW"),
    ("LTU", "LT"),
    ("LUX", "LU"),
    ("LVA", "LV"),
    ("MAC", "MO"),
    ("MAR", "MA"),
    ("MDA", "MD"),
    ("MEX", "MX"),
    ("MNG", "MN"),
    ("MYS", "MY"),
    ("NGA", "NG"),
    ("NLD", "NL"),
    ("NOR", "NO"),
    ("NZL", "NZ"),
    ("OMN", "OM"),
    ("PAK", "PK"),
    ("PAN", "PA"),
    ("PER", "PE"),
    ("PHL", "PH"),
    ("POL", "PL"),
    ("PRT", "PT"),
    ("QAT", "QA"),
    ("ROU", "RO"),
    ("RUS", "RU"),
    ("SAU", "SA"),
    ("SGP", "SG"),
    ("SRB", "RS"),
    ("SVK", "SK"),
    ("SVN", "SI"),
    ("SWE", "SE"),
    ("THA", "TH"),
    ("TUR", "TR"),
    ("TWN", "TW"),
    ("UKR", "UA"),
    ("URY", "UY"),
    ("USA", "US"),
    ("UZB", "UZ"),
    ("VNM", "VN"),
    ("ZAF", "ZA"),
];

/// Site codes this application can name. The zh-CN city is the translation catalog key and is
/// also understood by the map, so the flag, the label and the pin always agree.
pub const SITES: &[(&str, &str)] = &[
    ("AKL", "奥克兰"),
    ("AMS", "阿姆斯特丹"),
    ("BKK", "曼谷"),
    ("BOM", "孟买"),
    ("CDG", "巴黎"),
    ("DFW", "达拉斯"),
    ("DXB", "迪拜"),
    ("FRA", "法兰克福"),
    ("HEL", "赫尔辛基"),
    ("HKG", "香港"),
    ("IAD", "阿什本"),
    ("ICN", "首尔"),
    ("KIX", "大阪"),
    ("LAX", "洛杉矶"),
    ("LHR", "伦敦"),
    ("MEL", "墨尔本"),
    ("NRT", "东京"),
    ("NYC", "纽约"),
    ("ORD", "芝加哥"),
    ("PER", "珀斯"),
    ("SEA", "西雅图"),
    ("SFO", "旧金山"),
    ("SIN", "新加坡"),
    ("SJC", "圣何塞"),
    ("SYD", "悉尼"),
    ("TPE", "台北"),
    ("TYO", "东京"),
    ("YVR", "温哥华"),
    ("YYZ", "多伦多"),
    ("ZRH", "苏黎世"),
];

/// A `COUNTRY-SITE-UNIT` code found at the start of a node name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeCode<'a> {
    /// The code alone, without a `tcp-` prefix or a trailing label.
    pub code: &'a str,
    /// Alpha-2 country when the alpha-3 prefix is listed.
    pub country: Option<&'static str>,
    /// Three-character site, usually an IATA city or airport code.
    pub site: &'a str,
    /// The issuer marked this entry as the plain TCP path of the same node.
    pub tcp_path: bool,
}

/// Recognise `AAA-BBB-U1`, optionally after `tcp-` and before `-label`. Anything else,
/// including lower-case look-alikes, is an ordinary name and returns `None`.
pub fn parse(name: &str) -> Option<NodeCode<'_>> {
    let name = name.trim();
    let (tcp_path, rest) = match name.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("tcp-") => (true, &name[4..]),
        _ => (false, name),
    };
    let bytes = rest.as_bytes();
    if bytes.len() < 10
        || !bytes[..3].iter().all(u8::is_ascii_uppercase)
        || bytes[3] != b'-'
        || !bytes[4..7]
            .iter()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        || bytes[7] != b'-'
        || !bytes[8].is_ascii_uppercase()
    {
        return None;
    }
    let digits = bytes[9..]
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let end = 9 + digits;
    if !(1..=4).contains(&digits) || bytes.get(end).is_some_and(u8::is_ascii_alphanumeric) {
        return None;
    }
    let prefix = &rest[..3];
    Some(NodeCode {
        code: &rest[..end],
        country: COUNTRIES
            .iter()
            .find(|(alpha3, _)| *alpha3 == prefix)
            .map(|(_, alpha2)| *alpha2),
        site: &rest[4..7],
        tcp_path,
    })
}

/// The zh-CN city for a listed site code.
pub fn city(site: &str) -> Option<&'static str> {
    SITES
        .iter()
        .find(|(code, _)| *code == site)
        .map(|(_, city)| *city)
}

/// City label and alpha-2 country for a coded name whose country prefix is listed.
/// An unlisted site keeps its own code as the label instead of a guessed city.
pub fn locate(name: &str) -> Option<(&str, &'static str)> {
    let code = parse(name)?;
    Some((city(code.site).unwrap_or(code.site), code.country?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coded_names_yield_country_site_and_path() {
        let node = parse("NZL-AKL-A1").unwrap();
        assert_eq!(
            (node.code, node.country, node.site, node.tcp_path),
            ("NZL-AKL-A1", Some("NZ"), "AKL", false)
        );
        let fallback = parse(" tcp-USA-IAD-A12-Example ").unwrap();
        assert_eq!(
            (fallback.code, fallback.country, fallback.tcp_path),
            ("USA-IAD-A12", Some("US"), true)
        );
        assert_eq!(parse("JPN-NRT-B2 东京").unwrap().site, "NRT");
        assert_eq!(parse("USA-IAD-A1节点").unwrap().code, "USA-IAD-A1");
    }

    #[test]
    fn ordinary_names_are_not_codes() {
        for name in [
            "",
            "AKL",
            "NZL-AKL",
            "NZL-AKL-A",
            "NZL-AKL-1",
            "NZL-AKL-A1x",
            "NZL-AKL-A12345",
            "NZLX-AKL-A1",
            "nzl-akl-a1",
            "My NZL-AKL-A1",
            "自定义节点",
            "tcp-",
            "東京-AKL-A1",
        ] {
            assert_eq!(parse(name), None, "{name}");
        }
    }

    #[test]
    fn unknown_parts_are_never_guessed() {
        assert_eq!(locate("AUS-SYD-A1"), Some(("悉尼", "AU")));
        assert_eq!(locate("FRA-CDG-A2-Paris"), Some(("巴黎", "FR")));
        assert_eq!(locate("tcp-GBR-LHR-A1"), Some(("伦敦", "GB")));
        // A listed country with an unlisted site keeps the site code as written.
        assert_eq!(locate("DEU-XYZ-A1"), Some(("XYZ", "DE")));
        // An unlisted alpha-3 prefix is not shortened into a made-up alpha-2 code.
        assert_eq!(parse("XXX-SYD-A1").unwrap().country, None);
        assert_eq!(locate("XXX-SYD-A1"), None);
        assert_eq!(locate("Sydney"), None);
    }

    #[test]
    fn tables_are_well_formed_and_unambiguous() {
        for (index, (alpha3, alpha2)) in COUNTRIES.iter().enumerate() {
            assert!(alpha3.len() == 3 && alpha3.bytes().all(|b| b.is_ascii_uppercase()));
            assert!(alpha2.len() == 2 && alpha2.bytes().all(|b| b.is_ascii_uppercase()));
            assert!(
                COUNTRIES[..index]
                    .iter()
                    .all(|(a, b)| a != alpha3 && b != alpha2)
            );
        }
        for (index, (site, city)) in SITES.iter().enumerate() {
            assert!(
                site.len() == 3
                    && site
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            );
            assert!(!city.is_empty() && !city.is_ascii());
            assert!(SITES[..index].iter().all(|(code, _)| code != site));
        }
    }
}
