//! Append-only JSONL files that several processes write at once.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::error::SkogaiError;

/// Hooks run in parallel, and a PreModelSwitch hook that hangs blocks the switch, so a lock
/// nobody lets go of becomes an error.
const LOCK_TIMEOUT: Duration = Duration::from_secs(5);
const CHUNK: u64 = 64 * 1024;

/// Append `rows` in one write, holding the same `flock` the runner and the hooks use.
pub fn append<T: Serialize>(path: &Path, rows: &[T]) -> Result<(), SkogaiError> {
    let mut text = Vec::new();
    for row in rows {
        serde_json::to_writer(&mut text, row)?;
        text.push(b'\n');
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| SkogaiError::io(dir, e))?;
    }
    let mut file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(path)
        .map_err(|e| SkogaiError::io(path, e))?;
    lock(&file, path)?;
    if ends_mid_line(&mut file).map_err(|e| SkogaiError::io(path, e))? {
        text.insert(0, b'\n');
    }
    file.write_all(&text).map_err(|e| SkogaiError::io(path, e))
}

/// A writer that was killed leaves half a row. The next row starts on its own line, so only
/// the broken one is lost; skogai-runner does the same.
fn ends_mid_line(file: &mut File) -> io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(false);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0];
    file.read_exact(&mut last)?;
    Ok(last != *b"\n")
}

    file.write_all(&text).map_err(|e| SkogaiError::io(path, e))
}

/// A writer that was killed leaves half a row. The next row starts on its own line, so only
/// the broken one is lost; skogai-runner does the same.
fn ends_mid_line(file: &mut File) -> io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(false);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0];
    file.read_exact(&mut last)?;
    Ok(last != *b"\n")
}

fn lock(file: &File, path: &Path) -> Result<(), SkogaiError> {
    let deadline = Instant::now() + LOCK_TIMEOUT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(SkogaiError::Runtime(format!(
                    "{} stayed locked for {}s",
                    path.display(),
                    LOCK_TIMEOUT.as_secs()
                )));
            }
            // A filesystem without locks still takes one small append.
            Err(TryLockError::Error(_)) => return Ok(()),
        }
    }
}

/// The rows that hold `needle` somewhere, oldest first, each with its line as written.
/// Lines that are not JSON are skipped.
pub fn containing(path: &Path, needle: &str) -> io::Result<Vec<(String, Value)>> {
    let mut reader = BufReader::new(File::open(path)?);
    let mut rows = Vec::new();
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        // Looking for the text first saves parsing rows that can be megabytes each.
        if let Ok(text) = std::str::from_utf8(&line)
            && text.contains(needle)
            && let Ok(row) = serde_json::from_str(text)
        {
            rows.push((text.trim_end().to_string(), row));
        }
        line.clear();
    }
    Ok(rows)
}

/// The lines of a file from the last to the first, so the end of a long log is cheap.
pub struct FromEnd {
    file: File,
    /// Start of `pending` in the file.
    pos: u64,
    pending: Vec<u8>,
    chunk: u64,
}

impl FromEnd {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let pos = file.metadata()?.len();
        Ok(Self {
            file,
            pos,
            pending: Vec::new(),
            chunk: CHUNK,
        })
    }

    fn read_more(&mut self) -> io::Result<()> {
        let size = self.chunk.min(self.pos);
        self.pos -= size;
        self.file.seek(SeekFrom::Start(self.pos))?;
        let mut head = Vec::new();
        Read::by_ref(&mut self.file)
            .take(size)
            .read_to_end(&mut head)?;
        head.append(&mut self.pending);
        self.pending = head;
        // A line longer than a chunk: read more at a time, so it isn't copied over and over.
        self.chunk *= 2;
        Ok(())
    }
}

impl Iterator for FromEnd {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        loop {
            let line = if let Some(at) = self.pending.iter().rposition(|b| *b == b'\n') {
                let line = self.pending.split_off(at + 1);
                self.pending.pop();
                self.chunk = CHUNK;
                line
            } else if self.pos > 0 {
                self.read_more().ok()?;
                continue;
            } else if self.pending.is_empty() {
                return None;
            } else {
                std::mem::take(&mut self.pending)
            };
            if !line.is_empty() {
                return Some(String::from_utf8_lossy(&line).into_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn reads_lines_from_the_end() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("log");
        let long = "x".repeat(3 * CHUNK as usize + 7);
        for (text, want) in [
            (String::new(), vec![]),
            ("\n\n".to_string(), vec![]),
            ("a\nb\n".to_string(), vec!["b", "a"]),
            ("a\n\nno newline".to_string(), vec!["no newline", "a"]),
            (
                format!("first\n{long}\nlast\n"),
                vec!["last", &long, "first"],
            ),
        ] {
            fs::write(&path, &text).unwrap();
            let got: Vec<String> = FromEnd::open(&path).unwrap().collect();
            assert_eq!(got, want);
        }
    }

    #[test]
    fn append_starts_a_new_line_after_half_a_row() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("log");
        fs::write(&path, "{\"half\":").unwrap();
        append(&path, &[1]).unwrap();
        append(&path, &[2]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"half\":\n1\n2\n");
    }

    #[test]
    fn parallel_appends_keep_rows_whole() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("nested/log.jsonl");
        std::thread::scope(|scope| {
            for n in 0..8 {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..20 {
                        append(
                            path,
                            &[serde_json::json!({"n": n, "pad": "y".repeat(9000)})],
                        )
                        .unwrap();
                    }
                });
            }
        });
        assert_eq!(containing(&path, "\"n\":").unwrap().len(), 160);
    }
}
