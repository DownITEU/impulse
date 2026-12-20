//! A table file as Cheat Engine gets it from us.

use anyhow::{Context, Result, bail};

/// The newest version CE reads for more than a message box: older tables wait on the threads they start.
const OLD: u32 = 30;

/// A table CE may load: made only by `for_ce`.
pub struct ForCe {
    text: String,
    entries: usize,
    script: bool,
}

impl ForCe {
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The `CheatEntry` elements in it, groups and children too.
    pub fn entries(&self) -> usize {
        self.entries
    }

    /// The file has a start script, kept or not.
    pub fn script(&self) -> bool {
        self.script
    }
}

/// The table without a version CE would answer with a message box no one sees on its desktop (newer than CE, or no
/// number), nor its signature, which CE refuses (always under Wine) and our cuts void; without its start script, which
/// CE runs as it loads it, unless `script`; the rest byte for byte but a leading BOM.
pub fn for_ce(xml: &str, script: bool) -> Result<ForCe> {
    let xml = xml.strip_prefix('\u{feff}').unwrap_or(xml);
    let document = roxmltree::Document::parse(xml).context("read the table")?;
    let root = document.root_element();
    if !root.has_tag_name("CheatTable") {
        bail!("not a Cheat Engine table");
    }
    let entries = root.descendants().filter(|node| node.has_tag_name("CheatEntry")).count();
    let version = root.attributes().filter(|attribute| {
        attribute.name() == "CheatEngineTableVersion" && !attribute.value().parse::<u32>().is_ok_and(|version| version <= OLD)
    });
    let start = |node: &roxmltree::Node| node.has_tag_name("LuaScript");
    let has_script = root.children().filter(start).any(|node| node.text().is_some_and(|text| !text.trim().is_empty()));
    let parts = root.children().filter(|node| node.has_tag_name("Signature") || !script && start(node));
    // Shown in binary, CE would read our decimal value as bits; it shows nothing hidden.
    let binary = root.descendants().filter(|node| node.has_tag_name("ShowAsBinary"));
    let mut cuts: Vec<_> = version.map(|attribute| attribute.range()).chain(parts.chain(binary).map(|node| node.range())).collect();
    cuts.sort_by_key(|range| range.start);
    let mut staged = xml.to_owned();
    for range in cuts.into_iter().rev() {
        staged.replace_range(range, "");
    }
    Ok(ForCe { text: staged, entries, script: has_script })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tables_own_script_goes() {
        let table = "\u{feff}<CheatTable CheatEngineTableVersion=\"30\"><CheatEntries><CheatEntry><LuaScript>kept</LuaScript>\
                     </CheatEntry></CheatEntries><LuaScript>os.execute('x')</LuaScript></CheatTable>";
        let expected = "<CheatTable CheatEngineTableVersion=\"30\"><CheatEntries><CheatEntry><LuaScript>kept</LuaScript></CheatEntry>\
                        </CheatEntries></CheatTable>";
        assert_eq!(for_ce(table, false).unwrap().text, expected);
    }

    #[test]
    fn a_binary_record_is_read_in_decimal() {
        let table = "<CheatTable><CheatEntries><CheatEntry><ShowAsBinary>1</ShowAsBinary><ID>1</ID></CheatEntry></CheatEntries>\
                     <LuaScript>x</LuaScript></CheatTable>";
        let expected = "<CheatTable><CheatEntries><CheatEntry><ID>1</ID></CheatEntry></CheatEntries></CheatTable>";
        assert_eq!(for_ce(table, false).unwrap().text, expected);
    }

    #[test]
    fn a_trusted_table_keeps_its_start_script_and_either_says_it_has_one() {
        let table = "<CheatTable><CheatEntries/><LuaScript>x</LuaScript></CheatTable>";
        let kept = for_ce(table, true).unwrap();
        assert_eq!((kept.text.as_str(), kept.script()), (table, true));
        assert!(for_ce(table, false).unwrap().script());
        assert!(!for_ce("<CheatTable><LuaScript> </LuaScript></CheatTable>", true).unwrap().script(), "a blank one is none");
    }

    #[test]
    fn a_table_without_a_script_is_unchanged() {
        let table = r#"<?xml version="1.0" encoding="utf-8"?>
<CheatTable CheatEngineTableVersion="12"><CheatEntries/></CheatTable>"#;
        assert_eq!(for_ce(table, false).unwrap().text, table);
        assert_eq!(for_ce("<CheatTable/>", false).unwrap().text, "<CheatTable/>");
    }

    #[test]
    fn a_version_ce_would_answer_with_a_message_box_goes() {
        let table = |version| format!("<CheatTable Other=\"1\" CheatEngineTableVersion=\"{version}\"><CheatEntries/></CheatTable>");
        let expected = "<CheatTable Other=\"1\" ><CheatEntries/></CheatTable>";
        assert_eq!([for_ce(&table("46"), false).unwrap().text, for_ce(&table("x"), false).unwrap().text], [expected; 2]);
    }

    #[test]
    fn the_signature_goes_with_the_script() {
        let table = "<CheatTable><CheatEntries/><LuaScript>x</LuaScript><Signature><SignedHash>h</SignedHash>\
                     <PublicKey>k</PublicKey></Signature></CheatTable>";
        assert_eq!(for_ce(table, false).unwrap().text, "<CheatTable><CheatEntries/></CheatTable>");
    }

    #[test]
    fn the_entries_of_groups_and_children_are_counted() {
        let table = "<CheatTable><CheatEntries><CheatEntry><CheatEntries><CheatEntry/><CheatEntry/></CheatEntries></CheatEntry>                     </CheatEntries></CheatTable>";
        assert_eq!(for_ce(table, false).unwrap().entries(), 3);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(for_ce("<html/>", false).is_err());
        assert!(for_ce("<CheatTable CheatEngineTableVersion=\"46\">", false).is_err(), "not well formed");
    }
}
