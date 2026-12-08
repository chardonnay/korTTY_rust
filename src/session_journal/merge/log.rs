use std::io;

use jiff::Timestamp;
use serde_json::json;

use crate::private_files::Directory;

use super::super::{CaptureKind, CaptureRecord, LogFormat, invalid};
use super::{MAX_OUTPUT_PARTS, label_text};

const PART_BYTES: usize = 2 * 1024 * 1024;
const MAX_RECORD_BYTES: usize = 256 * 1024;
const FOOTER: &[u8] = b"{\"type\":\"end\"}\n";

pub(super) struct Writer<'a> {
    directory: &'a Directory,
    id: &'a str,
    part: u32,
    sequence: u64,
    count: u64,
    bytes: Vec<u8>,
}

pub(super) struct Stats {
    pub(super) parts: u32,
    pub(super) records: u64,
    pub(super) last: u64,
}

impl<'a> Writer<'a> {
    pub(super) fn new(directory: &'a Directory, id: &'a str) -> Self {
        Self {
            directory,
            id,
            part: 0,
            sequence: 0,
            count: 0,
            bytes: Vec::new(),
        }
    }

    pub(super) fn sequence(&self) -> u64 {
        self.sequence
    }

    pub(super) fn advance(&mut self, sequence: u64) {
        self.sequence = self.sequence.max(sequence);
    }

    pub(super) fn begin_source(
        &mut self,
        sequence: u64,
        time: Timestamp,
        label: &str,
    ) -> io::Result<u32> {
        self.next_part(time)?;
        self.push(
            sequence,
            time,
            json!({
                "seq": sequence, "t": time.to_string(), "k": "note", "x": label, "source": label
            }),
        )
    }

    pub(super) fn record(
        &mut self,
        record: &CaptureRecord,
        offset: u64,
        label: &str,
        file: Option<&str>,
    ) -> io::Result<u32> {
        let sequence = offset
            .checked_add(record.sequence)
            .ok_or_else(|| invalid("The capture sequence is too large to merge"))?;
        let source = match &record.source {
            Some(original) => format!("{label} / {original}"),
            None => label.to_owned(),
        };
        let kind = match record.kind {
            CaptureKind::Output => "out",
            CaptureKind::Input => "in",
            CaptureKind::Seed => "seed",
            CaptureKind::Screenshot => "screenshot",
            CaptureKind::Note => "note",
        };
        let mut row = json!({
            "seq": sequence, "t": record.timestamp.to_string(), "k": kind,
            "x": record.text, "source": label_text(&source, 128),
            "redacted": record.redacted, "partial": record.partial, "repeat": record.repeat
        });
        if let Some(file) = file {
            row["file"] = json!(file);
            if kind == "screenshot" && super::super::screenshot_reference(&record.text).is_some() {
                row["x"] = json!("");
            }
        }
        self.push(sequence, record.timestamp, row)
    }

    fn push(&mut self, sequence: u64, time: Timestamp, row: serde_json::Value) -> io::Result<u32> {
        let mut bytes = serde_json::to_vec(&row).map_err(io::Error::other)?;
        bytes.push(b'\n');
        if bytes.len() > MAX_RECORD_BYTES {
            return Err(invalid("A merged capture record exceeds the line limit"));
        }
        if self.bytes.len() + bytes.len() + FOOTER.len() > PART_BYTES {
            self.next_part(time)?;
        }
        self.bytes.extend_from_slice(&bytes);
        self.advance(sequence);
        self.count += 1;
        Ok(self.part)
    }

    fn seal(&mut self) -> io::Result<()> {
        if self.part != 0 {
            self.bytes.extend_from_slice(FOOTER);
            self.directory
                .publish_copy(&LogFormat::Json.part_name(self.part), &self.bytes)?;
            self.bytes.clear();
        }
        Ok(())
    }

    fn next_part(&mut self, time: Timestamp) -> io::Result<()> {
        if self.part == MAX_OUTPUT_PARTS {
            return Err(invalid("The combined journal has too many capture parts"));
        }
        self.seal()?;
        self.part += 1;
        serde_json::to_writer(
            &mut self.bytes,
            &json!({
                "type": "meta", "formatVersion": 1, "journalId": self.id,
                "part": self.part, "startedAt": time.to_string()
            }),
        )
        .map_err(io::Error::other)?;
        self.bytes.push(b'\n');
        Ok(())
    }

    pub(super) fn finish(mut self) -> io::Result<Stats> {
        self.seal()?;
        Ok(Stats {
            parts: self.part,
            records: self.count,
            last: self.sequence,
        })
    }
}
