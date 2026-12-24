//! A skin is one text file: a size, some colours and a list of things to draw.
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Skin {
    #[serde(default)]
    pub name: String,
    pub width: f32,
    pub height: f32,
    /// Seconds between redraws.
    #[serde(default = "one")]
    pub every: f32,
    #[serde(default)]
    pub background: String,
    #[serde(default)]
    pub border: String,
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub colors: HashMap<String, String>,
    #[serde(default, rename = "item")]
    pub items: Vec<Item>,
}
fn one() -> f32 {
    1.0
}
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Item {
    pub r#type: Kind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub font: String,
    pub size: f32,
    pub color: String,
    pub align: Align,
    /// What a bar, ring or graph shows, such as "cpu".
    pub value: String,
    /// The value that fills it. 0 means 100, or the highest one seen for a graph.
    pub max: f32,
    pub track: String,
    pub thick: f32,
    pub radius: f32,
    /// What a list shows: servers, alerts, server.disks or disks.
    pub of: String,
    pub rows: usize,
    pub file: String,
    pub click: String,
}
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Text,
    Box,
    Bar,
    Ring,
    Graph,
    List,
    Image,
    Calendar,
}
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}
impl Skin {
    pub fn parse(text: &str) -> Result<Skin, String> {
        let s: Skin = toml::from_str(text).map_err(|e| e.to_string())?;
        if !(8.0..=4000.0).contains(&s.width) || !(8.0..=4000.0).contains(&s.height) {
            return Err("width and height must be between 8 and 4000".into());
        }
        for c in
            s.colors.values().chain([&s.background, &s.border]).chain(s.items.iter().flat_map(|i| [&i.color, &i.track]))
        {
            if !c.is_empty() && !s.colors.contains_key(c) && hex(c).is_none() && !DEFAULTS.iter().any(|d| d.0 == c) {
                return Err(format!("{c} is not a colour. Write #RRGGBB, #RRGGBBAA or a name from [colors]"));
            }
        }
        Ok(s)
    }
    pub fn color(&self, name: &str, fallback: &str) -> [u8; 4] {
        let n = if name.is_empty() { fallback } else { name };
        let v = self
            .colors
            .get(n)
            .map(String::as_str)
            .or_else(|| DEFAULTS.iter().find(|d| d.0 == n).map(|d| d.1))
            .unwrap_or(n);
        hex(v).unwrap_or([255, 255, 255, 255])
    }
}
const DEFAULTS: [(&str, &str); 6] = [
    ("text", "#F4F5F9"),
    ("muted", "#F4F5F9A8"),
    ("accent", "#E0A458"),
    ("track", "#FFFFFF26"),
    ("danger", "#FF7B72"),
    ("none", "#00000000"),
];
fn hex(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    if !h.is_ascii() || (h.len() != 6 && h.len() != 8) {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    Some([p(0)?, p(2)?, p(4)?, if h.len() == 8 { p(6)? } else { 255 }])
}

pub const BUILT_IN: [(&str, &str); 9] = [
    ("clock", include_str!("../skins/clock.toml")),
    ("dials", include_str!("../skins/dials.toml")),
    ("system", include_str!("../skins/system.toml")),
    ("network", include_str!("../skins/network.toml")),
    ("server", include_str!("../skins/server.toml")),
    ("servers", include_str!("../skins/servers.toml")),
    ("weather", include_str!("../skins/weather.toml")),
    ("calendar", include_str!("../skins/calendar.toml")),
    ("notes", include_str!("../skins/notes.toml")),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn built_in_skins_are_valid() {
        for (n, t) in BUILT_IN {
            let s = Skin::parse(t).unwrap_or_else(|e| panic!("{n}: {e}"));
            assert!(!s.name.is_empty() && !s.items.is_empty(), "{n}");
        }
    }
    #[test]
    fn mistakes_are_explained() {
        assert!(Skin::parse("width=100\nheight=50\nbackground='blue'").unwrap_err().contains("blue"));
        assert!(Skin::parse("width=100\nheight=50\n[[item]]\ncolour='#fff'").unwrap_err().contains("colour"));
        assert!(Skin::parse("width=1\nheight=50").is_err());
        assert_eq!(hex("#0A14FF80"), Some([10, 20, 255, 128]));
        assert_eq!(hex("#é12345"), None);
    }
}
