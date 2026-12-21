//! Every USB ID that the user documentation promises must exist in the source.
//! A documented ID is accepted when the device registry lists it, or when a reader in `src/`
//! or `vendor/` names it, either as one value (`0x373B1040`) or as a vendor and product pair.
use std::{fs, path::Path};

const DOCS: &[&str] = &["docs/device-support.md", "docs/earbud-support.md"];

/// IDs served by the bundled HeadsetControl executable, whose source is not in this tree.
const HEADSETCONTROL: &[&str] = &[
    "1532:1014", // Razer BlackShark V2 Pro (PlayStation)
];

fn is_hex4(text: &str) -> bool {
    text.len() == 4 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Collects `VVVV:PPPP` IDs written in backticks.
fn documented_ids(text: &str) -> Vec<(String, String)> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|code| code.split_once(':'))
        .filter(|(vid, pid)| is_hex4(vid) && is_hex4(pid))
        .map(|(vid, pid)| (vid.to_ascii_uppercase(), pid.to_ascii_uppercase()))
        .collect()
}

fn source_files(dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            source_files(&path, out);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext, "rs" | "cpp" | "h" | "hpp" | "c" | "json"))
        {
            if let Ok(text) = fs::read_to_string(&path) {
                out.push(text.to_ascii_uppercase());
            }
        }
    }
}

/// True when `text` has `0x<value>` not followed by another hex digit.
fn has_hex_literal(text: &str, value: &str) -> bool {
    let needle = format!("0X{value}");
    text.match_indices(&needle).any(|(at, _)| {
        !text[at + needle.len()..]
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_hexdigit())
    })
}

#[test]
fn every_documented_usb_id_is_known_to_a_reader_or_the_registry() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let catalog = fs::read_to_string(root.join("assets/devices/catalog.json"))
        .unwrap()
        .to_ascii_uppercase();
    let mut sources = Vec::new();
    source_files(&root.join("src"), &mut sources);
    source_files(&root.join("vendor"), &mut sources);
    assert!(!sources.is_empty());

    let mut checked = 0;
    let mut missing = Vec::new();
    for doc in DOCS {
        let text = fs::read_to_string(root.join(doc)).unwrap();
        for (vid, pid) in documented_ids(&text) {
            checked += 1;
            let id = format!("{vid}:{pid}");
            let in_registry = catalog.contains(&format!("\"{id}\""));
            let in_headsetcontrol = HEADSETCONTROL.contains(&id.as_str());
            let combined = format!("{vid}{pid}");
            let in_reader = sources.iter().any(|source| {
                has_hex_literal(source, &combined)
                    || (has_hex_literal(source, &vid) && has_hex_literal(source, &pid))
            });
            if !in_registry && !in_reader && !in_headsetcontrol {
                missing.push(format!("{doc}: {vid}:{pid}"));
            }
        }
    }
    assert!(checked > 50, "found only {checked} documented IDs");
    assert!(
        missing.is_empty(),
        "documented IDs with no reader or registry entry:\n{}",
        missing.join("\n")
    );
}

#[test]
fn id_parser_reads_only_backticked_ids() {
    let ids = documented_ids("Receiver `373B:1040`, cable `373b:103f`, plain 1532:0555, `G435`.");
    assert_eq!(
        ids,
        [
            ("373B".to_owned(), "1040".to_owned()),
            ("373B".to_owned(), "103F".to_owned())
        ]
    );
    assert!(has_hex_literal("{ 0X373B, 0X1040 }", "1040"));
    assert!(!has_hex_literal("0X10400", "1040"));
}
