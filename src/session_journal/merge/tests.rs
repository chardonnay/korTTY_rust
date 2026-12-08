use std::fs;

use super::*;

fn fixture(root: &Path, id: &str, minute: u8, closed: bool, log: bool) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("screenshots")).unwrap();
    let mut pixmap = tiny_skia::Pixmap::new(1, 1).unwrap();
    pixmap.fill(tiny_skia::Color::from_rgba8(minute, 20, 30, 255));
    let image = pixmap.encode_png().unwrap();
    fs::write(dir.join("screenshots/shot.png"), &image).unwrap();
    fs::write(dir.join("screenshots/shot.orig.png"), image).unwrap();
    let started = format!("2026-12-08T10:{minute:02}:00Z");
    let ended = if closed {
        tag("endedAt", "2026-12-08T11:00:00Z")
    } else {
        String::new()
    };
    let when = format!("2026-12-08T10:{:02}:45Z", 20 - minute);
    let doc = format!(
        r#"<session-journal formatVersion="1" id="{id}"><meta>
          <title>{id}</title><startedAt>{started}</startedAt>{ended}<logParts>1</logParts>
          <aiKeywords><keyword>review</keyword></aiKeywords>
        </meta><entries>
          <entry><id>same-picture</id><kind>SCREENSHOT</kind><createdAt>{when}</createdAt>
            <markerId>shared</markerId><screenshotFile>screenshots/shot.png</screenshotFile>
            <logPart>1</logPart><logStartSeq>2</logStartSeq><logEndSeq>2</logEndSeq>
            <annotations><annotation><kind>PEN</kind><color>#166bd0</color>
              <points><v>0</v><v>0</v><v>1</v><v>1</v></points>
            </annotation></annotations>
            <userNote>Note in {id}</userNote>
          </entry>
          <entry><id>same-chat</id><kind>AGENT</kind><createdAt>{when}</createdAt>
            <chatId>afd27c9e-4e8d-4c0f-b2de-24cc2414271c</chatId>
            <chatSnapshot><frozen>false</frozen><messages><message><role>assistant</role><content>Chat in {id}</content></message></messages></chatSnapshot>
          </entry>
          <entry><id>same-summary</id><kind>SESSION_SUMMARY</kind><state>SUMMARIZED</state>
            <logStartSeq>1</logStartSeq><logEndSeq>2</logEndSeq><text>Summary in {id}</text></entry>
        </entries><markerDefinitions>
          <marker><id>shared</id><name>{id} marker</name><color>#ac80c4</color></marker>
        </markerDefinitions></session-journal>"#,
    );
    fs::write(dir.join(DOCUMENT), doc).unwrap();
    if log {
        if minute == 1 {
            fs::write(dir.join("session-log.xml"), format!(
                "<session-log formatVersion=\"1\" journalId=\"{id}\" part=\"1\">\n<meta/>\n<out seq=\"1\" t=\"{started}\" source=\"Split A\">Output {id}</out>\n<screenshot seq=\"2\" t=\"{when}\" file=\"screenshots/shot.png\"/>\n</session-log>\n"
            )).unwrap();
        } else {
            fs::write(dir.join("session-log.json"), format!(
                "{{\"type\":\"meta\",\"formatVersion\":1,\"journalId\":\"{id}\",\"part\":1}}\n{{\"seq\":1,\"t\":\"{started}\",\"k\":\"out\",\"x\":\"Output {id}\"}}\n{{\"seq\":2,\"t\":\"{when}\",\"k\":\"screenshot\",\"file\":\"screenshots/shot.png\"}}\n{{\"type\":\"end\"}}\n"
            )).unwrap();
        }
    }
    dir
}

fn input(path: &Path) -> Input {
    Input::new(&super::super::read(path).unwrap().summary).unwrap()
}

#[test]
fn journal_merge_reopens_interleaved_timeline_and_remaps_references_in_the_export() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let one = fixture(&root, "First", 1, true, true);
    let two = fixture(&root, "Second", 2, true, true);
    let original_xml = fs::read(one.join(DOCUMENT)).unwrap();
    let input = [input(&two), input(&one)];
    let output = closed(&root, &input, "Combined", &|| false).unwrap();
    let journal = super::super::read(&output).unwrap();
    assert_eq!(journal.summary.title, "Combined");
    assert_eq!(journal.summary.log_parts, 2);
    assert_eq!(journal.summary.log_entry_count, 6);
    let screenshots: Vec<_> = journal
        .timeline
        .iter()
        .filter(|row| row.kind == "SCREENSHOT")
        .collect();
    assert_eq!(screenshots.len(), 2);
    assert_eq!(screenshots[0].note, "Note in Second");
    assert_eq!(screenshots[1].note, "Note in First");
    assert_ne!(screenshots[0].id, screenshots[1].id);
    assert_ne!(screenshots[0].marker_key, screenshots[1].marker_key);
    assert_eq!(screenshots[0].log_part, Some(2));
    assert_eq!(screenshots[0].log_start, Some(6));
    assert_eq!(screenshots[1].log_part, Some(1));
    assert_eq!(screenshots[1].log_start, Some(3));
    for (row, original) in screenshots.iter().zip([&two, &one]) {
        let image = row.screenshot.as_deref().unwrap();
        assert_eq!(
            fs::read(output.join(image)).unwrap(),
            fs::read(original.join("screenshots/shot.png")).unwrap()
        );
        let unannotated = format!("{}.orig.png", image.trim_end_matches(".png"));
        assert!(output.join(unannotated).is_file());
    }
    let xml = fs::read_to_string(output.join(DOCUMENT)).unwrap();
    assert_eq!(xml.matches("<frozen>true</frozen>").count(), 2);
    let document = super::super::parse_document(&xml).unwrap();
    for row in &screenshots {
        let entry = super::super::entry_edit::find_entry(&document, &row.id).unwrap();
        let annotations = super::super::annotation::read(entry).unwrap();
        assert_eq!(annotations[0].points, [[0.0, 0.0], [1.0, 1.0]]);
    }
    assert_eq!(fs::read(one.join(DOCUMENT)).unwrap(), original_xml);
    assert!(two.join(DOCUMENT).is_file());
    let overview = journal
        .timeline
        .iter()
        .find(|row| row.title == "Merged session overview")
        .unwrap();
    assert!(
        overview
            .text
            .contains("Terminal 1 · First\nSummary in First")
    );
    assert!(
        overview
            .text
            .contains("Terminal 2 · Second\nSummary in Second")
    );

    let page = super::super::capture_page(&output, None, None, None).unwrap();
    assert!(page.status.notice().is_none());
    assert_eq!(page.records.len(), 6);
    assert_eq!(
        page.records[1].source.as_deref(),
        Some("Terminal 1 · First / Split A")
    );
    assert_eq!(
        page.records[4].source.as_deref(),
        Some("Terminal 2 · Second")
    );

    let snapshot = super::super::export::load_for_bundle(
        &root,
        &output,
        &journal.summary.id,
        journal.summary.deletion_identity.as_ref().unwrap(),
    )
    .unwrap();
    let mut members = BTreeMap::new();
    snapshot
        .write_html_bundle(
            &Default::default(),
            true,
            |name, bytes| {
                members.insert(name.to_owned(), bytes.to_vec());
                Ok(())
            },
            &|| false,
        )
        .unwrap();
    let html = members
        .iter()
        .find(|(name, _)| name.ends_with(".html"))
        .unwrap()
        .1;
    let html = String::from_utf8_lossy(html);
    assert!(html.contains("Terminal 1 · First / Split A"));
    assert!(html.contains("Note in Second"));
    assert!(
        screenshots
            .iter()
            .all(|row| members.contains_key(row.screenshot.as_deref().unwrap()))
    );
}

#[test]
fn journal_merge_refuses_live_or_changed_inputs_and_cleans_failed_stages() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let first = fixture(&root, "First", 1, true, true);
    let missing = fixture(&root, "Missing", 2, true, false);
    let live = fixture(&root, "Live", 3, false, true);
    assert!(Input::new(&super::super::read(&live).unwrap().summary).is_err());
    let first = input(&first);
    let pending = fixture(&root, "Closing", 4, true, true);
    let doc = fs::read_to_string(pending.join(DOCUMENT)).unwrap();
    fs::write(
        pending.join(DOCUMENT),
        doc.replace("</meta>", "<finishPending>true</finishPending></meta>"),
    )
    .unwrap();
    let error = closed(
        &root,
        &[first.clone(), input(&pending)],
        "Combined",
        &|| false,
    )
    .unwrap_err();
    assert!(error.to_string().contains("closing pass"));
    assert!(
        closed(
            &root,
            &[first.clone(), input(&missing)],
            "Combined",
            &|| false
        )
        .is_err()
    );
    assert_eq!(fs::read_dir(&root).unwrap().count(), 4);
    let changed = input(&missing);
    let doc = fs::read_to_string(missing.join(DOCUMENT)).unwrap();
    fs::write(
        missing.join(DOCUMENT),
        doc.replace("<title>Missing</title>", "<title>Edited</title>"),
    )
    .unwrap();
    assert!(closed(&root, &[first, changed], "Combined", &|| false).is_err());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 4);
}

#[test]
fn journal_merge_refines_only_summary_sections_and_preserves_source_opt_out() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let one = fixture(&root, "First", 1, true, true);
    let two = fixture(&root, "Second", 2, true, true);
    let one_xml = fs::read_to_string(one.join(DOCUMENT)).unwrap();
    let two_xml = fs::read_to_string(two.join(DOCUMENT)).unwrap();
    let (merged, refined) = closed_with_overview(
        &root,
        &[input(&one), input(&two)],
        "Combined",
        &|| false,
        |sections| {
            assert_eq!(sections.len(), 2);
            assert!(sections[0].ends_with("Summary in First"));
            assert!(sections[1].ends_with("Summary in Second"));
            assert!(sections.iter().all(|section| !section.contains("Output")));
            Some("Refined overview".into())
        },
    )
    .unwrap();
    assert!(refined);
    let xml = fs::read_to_string(merged.join(DOCUMENT)).unwrap();
    assert!(xml.contains("<text>Refined overview</text>"));
    assert!(xml.contains("<text>Summary in First</text>"));
    assert_eq!(fs::read_to_string(one.join(DOCUMENT)).unwrap(), one_xml);
    assert_eq!(fs::read_to_string(two.join(DOCUMENT)).unwrap(), two_xml);

    fs::write(
        two.join(DOCUMENT),
        two_xml.replace("</meta>", "<aiSummariesOff>true</aiSummariesOff></meta>"),
    )
    .unwrap();
    let (merged, refined) = closed_with_overview(
        &root,
        &[input(&one), input(&two)],
        "Combined without AI",
        &|| false,
        |_| panic!("a source opted out of AI summaries"),
    )
    .unwrap();
    assert!(!refined);
    let xml = fs::read_to_string(merged.join(DOCUMENT)).unwrap();
    assert!(xml.contains("<aiSummariesOff>true</aiSummariesOff>"));
    assert!(xml.contains("Terminal 1 · First\nSummary in First"));
}
