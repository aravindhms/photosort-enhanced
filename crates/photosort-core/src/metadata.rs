use crate::config::DateFallbackPolicy;
use chrono::{DateTime, Local, NaiveDateTime, TimeZone, Utc};
use exif::{In, Reader as ExifReader, Tag};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// QuickTime/MP4 epoch starts at 1904-01-01 00:00:00 UTC.
const QUICKTIME_EPOCH_OFFSET_SECS: i64 = 2_082_844_800;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DateSource {
    Exif,
    VideoAtom,
    PngChunk,
    ModifiedTime,
    CurrentTime,
    Unknown,
}

impl DateSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Exif => "EXIF",
            Self::VideoAtom => "Video Atom",
            Self::PngChunk => "PNG Chunk",
            Self::ModifiedTime => "Modified Time",
            Self::CurrentTime => "Current Time",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaMetadata {
    pub date_taken: Option<NaiveDateTime>,
    pub date_source: DateSource,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
}

pub fn extract_metadata(path: &Path, policy: DateFallbackPolicy) -> MediaMetadata {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let (mut date_taken, mut date_source, camera_make, camera_model) =
        if let Some(exif_meta) = try_read_exif(path) {
            (
                exif_meta.date,
                if exif_meta.date.is_some() {
                    DateSource::Exif
                } else {
                    DateSource::Unknown
                },
                exif_meta.make,
                exif_meta.model,
            )
        } else {
            (None, DateSource::Unknown, None, None)
        };

    if date_taken.is_none() && matches!(ext.as_str(), "mp4" | "mov" | "m4v" | "3gp") {
        if let Some(dt) = try_read_quicktime_creation_time(path) {
            date_taken = Some(dt);
            date_source = DateSource::VideoAtom;
        }
    }

    if date_taken.is_none() && ext == "png" {
        if let Some(dt) = try_read_png_text_date(path) {
            date_taken = Some(dt);
            date_source = DateSource::PngChunk;
        }
    }

    if date_taken.is_none() {
        match policy {
            DateFallbackPolicy::ExifOnlyElseUnsorted => {}
            DateFallbackPolicy::ExifThenMtimeThenUnknown => {
                if let Some(dt) = get_modified_time(path) {
                    date_taken = Some(dt);
                    date_source = DateSource::ModifiedTime;
                }
            }
            DateFallbackPolicy::ExifThenMtimeThenNow => {
                if let Some(dt) = get_modified_time(path) {
                    date_taken = Some(dt);
                    date_source = DateSource::ModifiedTime;
                } else {
                    date_taken = Some(Local::now().naive_local());
                    date_source = DateSource::CurrentTime;
                }
            }
        }
    }

    MediaMetadata {
        date_taken,
        date_source,
        camera_make,
        camera_model,
    }
}

struct ExifExtract {
    date: Option<NaiveDateTime>,
    make: Option<String>,
    model: Option<String>,
}

fn try_read_exif(path: &Path) -> Option<ExifExtract> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let exif = ExifReader::new().read_from_container(&mut reader).ok()?;

    let date = [Tag::DateTimeOriginal, Tag::DateTimeDigitized, Tag::DateTime]
        .into_iter()
        .find_map(|tag| {
            exif.get_field(tag, In::PRIMARY)
                .and_then(|f| parse_exif_datetime(&f.display_value().to_string()))
        });

    let make = exif
        .get_field(Tag::Make, In::PRIMARY)
        .map(|f| clean_exif_string(&f.display_value().with_unit(&exif).to_string()))
        .filter(|s| !s.is_empty());

    let model = exif
        .get_field(Tag::Model, In::PRIMARY)
        .map(|f| clean_exif_string(&f.display_value().with_unit(&exif).to_string()))
        .filter(|s| !s.is_empty());

    Some(ExifExtract { date, make, model })
}

fn clean_exif_string(raw: &str) -> String {
    raw.trim().trim_matches('"').trim().to_string()
}

pub fn parse_exif_datetime(raw: &str) -> Option<NaiveDateTime> {
    let cleaned = raw.trim().trim_matches('"').trim();
    // Standard EXIF format: "YYYY:MM:DD HH:MM:SS" or "YYYY-MM-DD HH:MM:SS"
    for fmt in [
        "%Y:%m:%d %H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
        "%Y:%m:%d %H:%M:%S%.f",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(cleaned, fmt) {
            return Some(dt);
        }
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(cleaned) {
        return Some(dt.with_timezone(&Local).naive_local());
    }
    None
}

/// Parses ISO BMFF / QuickTime `moov -> mvhd` creation_time without external libraries.
fn try_read_quicktime_creation_time(path: &Path) -> Option<NaiveDateTime> {
    let mut file = File::open(path).ok()?;
    let file_len = file.metadata().ok()?.len();
    find_box_and_read_mvhd(&mut file, 0, file_len, 0)
}

fn find_box_and_read_mvhd(
    file: &mut File,
    start: u64,
    end: u64,
    depth: u8,
) -> Option<NaiveDateTime> {
    if depth > 4 || start >= end {
        return None;
    }

    let mut pos = start;
    while pos + 8 <= end {
        file.seek(SeekFrom::Start(pos)).ok()?;
        let mut header = [0u8; 8];
        if file.read_exact(&mut header).is_err() {
            break;
        }

        let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as u64;
        let box_type = &header[4..8];

        let (box_size, header_len) = if size32 == 1 {
            let mut ext = [0u8; 8];
            if file.read_exact(&mut ext).is_err() {
                break;
            }
            (u64::from_be_bytes(ext), 16u64)
        } else if size32 == 0 {
            (end - pos, 8u64)
        } else {
            (size32, 8u64)
        };

        if box_size < header_len || pos + box_size > end {
            break;
        }

        let payload_start = pos + header_len;
        let payload_end = pos + box_size;

        if box_type == b"moov" {
            if let Some(dt) = find_box_and_read_mvhd(file, payload_start, payload_end, depth + 1) {
                return Some(dt);
            }
        } else if box_type == b"mvhd" {
            return parse_mvhd_payload(file, payload_start, payload_end);
        }

        pos = payload_end;
    }

    None
}

fn parse_mvhd_payload(file: &mut File, start: u64, end: u64) -> Option<NaiveDateTime> {
    if end - start < 12 {
        return None;
    }
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut ver_flags = [0u8; 4];
    file.read_exact(&mut ver_flags).ok()?;
    let version = ver_flags[0];

    let qt_secs: u64 = if version == 1 {
        if end - start < 20 {
            return None;
        }
        let mut buf = [0u8; 8];
        file.read_exact(&mut buf).ok()?;
        u64::from_be_bytes(buf)
    } else {
        let mut buf = [0u8; 4];
        file.read_exact(&mut buf).ok()?;
        u32::from_be_bytes(buf) as u64
    };

    if qt_secs == 0 {
        return None;
    }

    let unix_secs = (qt_secs as i64).checked_sub(QUICKTIME_EPOCH_OFFSET_SECS)?;
    if unix_secs <= 0 {
        return None;
    }

    let utc_dt = Utc.timestamp_opt(unix_secs, 0).single()?;
    Some(utc_dt.with_timezone(&Local).naive_local())
}

/// Scans PNG tEXt chunks for standard creation date keys if eXIf wasn't present.
fn try_read_png_text_date(path: &Path) -> Option<NaiveDateTime> {
    let mut file = File::open(path).ok()?;
    let mut sig = [0u8; 8];
    file.read_exact(&mut sig).ok()?;
    if &sig != b"\x89PNG\r\n\x1a\n" {
        return None;
    }

    loop {
        let mut len_buf = [0u8; 4];
        if file.read_exact(&mut len_buf).is_err() {
            break;
        }
        let length = u32::from_be_bytes(len_buf) as usize;
        let mut chunk_type = [0u8; 4];
        if file.read_exact(&mut chunk_type).is_err() {
            break;
        }

        if &chunk_type == b"IEND" || &chunk_type == b"IDAT" {
            break;
        }

        if &chunk_type == b"tEXt" && length <= 4096 {
            let mut data = vec![0u8; length];
            if file.read_exact(&mut data).is_ok() {
                if let Some(null_pos) = data.iter().position(|&b| b == 0) {
                    let key = String::from_utf8_lossy(&data[..null_pos]).to_ascii_lowercase();
                    if key == "creation time" || key == "date:create" || key == "datetimeoriginal" {
                        let val = String::from_utf8_lossy(&data[null_pos + 1..]);
                        if let Some(dt) = parse_exif_datetime(&val) {
                            return Some(dt);
                        }
                    }
                }
            }
            // Skip 4-byte CRC
            file.seek(SeekFrom::Current(4)).ok()?;
        } else {
            file.seek(SeekFrom::Current(length as i64 + 4)).ok()?;
        }
    }

    None
}

pub fn get_modified_time(path: &Path) -> Option<NaiveDateTime> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let dt: DateTime<Local> = modified.into();
    Some(dt.naive_local())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn parses_multiple_exif_datetime_formats() {
        assert_eq!(
            parse_exif_datetime("2024:07:04 18:30:15")
                .unwrap()
                .format("%Y-%m-%d %H:%M:%S")
                .to_string(),
            "2024-07-04 18:30:15"
        );
        assert_eq!(
            parse_exif_datetime("\"2023-12-25T08:00:00\"")
                .unwrap()
                .year(),
            2023
        );
        assert!(parse_exif_datetime("not-a-date").is_none());
    }

    #[test]
    fn parses_64bit_mvhd_v1_box_and_ignores_zero_timestamp() {
        // Version 1 mvhd (64-bit timestamp)
        let unix_secs: u64 = 1_700_000_000;
        let qt_secs: u64 = unix_secs + QUICKTIME_EPOCH_OFFSET_SECS as u64;
        let mut payload = vec![0u8; 32];
        payload[0] = 1; // version 1
        payload[4..12].copy_from_slice(&qt_secs.to_be_bytes());
        let mvhd_size = (8 + payload.len()) as u32;
        let moov_size = 8 + mvhd_size;

        let mut mp4 = Vec::new();
        mp4.extend_from_slice(&moov_size.to_be_bytes());
        mp4.extend_from_slice(b"moov");
        mp4.extend_from_slice(&mvhd_size.to_be_bytes());
        mp4.extend_from_slice(b"mvhd");
        mp4.extend_from_slice(&payload);

        let mut f = NamedTempFile::with_suffix(".mov").unwrap();
        f.write_all(&mp4).unwrap();
        let meta = extract_metadata(f.path(), DateFallbackPolicy::ExifOnlyElseUnsorted);
        assert_eq!(meta.date_source, DateSource::VideoAtom);
        assert_eq!(meta.date_taken.unwrap().year(), 2023);

        // Zero timestamp should fall back instead of returning 1904
        let mut zero_payload = vec![0u8; 24];
        zero_payload[0] = 0;
        let z_mvhd_size = (8 + zero_payload.len()) as u32;
        let z_moov_size = 8 + z_mvhd_size;
        let mut z_mp4 = Vec::new();
        z_mp4.extend_from_slice(&z_moov_size.to_be_bytes());
        z_mp4.extend_from_slice(b"moov");
        z_mp4.extend_from_slice(&z_mvhd_size.to_be_bytes());
        z_mp4.extend_from_slice(b"mvhd");
        z_mp4.extend_from_slice(&zero_payload);

        let mut fz = NamedTempFile::with_suffix(".mp4").unwrap();
        fz.write_all(&z_mp4).unwrap();
        let z_meta = extract_metadata(fz.path(), DateFallbackPolicy::ExifOnlyElseUnsorted);
        assert_eq!(z_meta.date_source, DateSource::Unknown);
        assert!(z_meta.date_taken.is_none());
    }

    #[test]
    fn exif_then_mtime_then_now_populates_current_date() {
        let f = NamedTempFile::with_suffix(".jpg").unwrap();
        let meta = extract_metadata(f.path(), DateFallbackPolicy::ExifThenMtimeThenNow);
        assert!(meta.date_taken.is_some());
        assert_eq!(meta.date_source, DateSource::ModifiedTime);
    }
}
