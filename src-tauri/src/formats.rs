use serde::{Deserialize, Serialize};
use std::{fs::File, path::Path};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    #[default]
    Pdf,
    Pptx,
    Docx,
    Xlsx,
    Image,
    Text,
    Markdown,
}

impl Kind {
    pub fn supports_pdf_markup(self) -> bool {
        self == Self::Pdf || self.office().is_some()
    }

    pub fn detect(path: &Path, header: &[u8], size: u64) -> Result<Self, String> {
        let extension = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let kind =
            match extension.as_str() {
                "pptx" => Self::Pptx,
                "docx" => Self::Docx,
                "xlsx" => Self::Xlsx,
                "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" => Self::Image,
                "txt" => Self::Text,
                "md" | "markdown" => Self::Markdown,
                _ if is_pdf(header) => Self::Pdf,
                "pdf" => return Err("This file does not contain a valid PDF header.".into()),
                _ => return Err(
                    "Unsupported file type. Choose a PDF, Office document, image, or text file."
                        .into(),
                ),
            };
        let (valid, limit) = match kind {
            Self::Pdf => (true, u64::MAX),
            Self::Text | Self::Markdown => (true, 4 * 1024 * 1024),
            Self::Pptx | Self::Docx | Self::Xlsx => {
                (header.starts_with(b"PK\x03\x04"), 128 * 1024 * 1024)
            }
            Self::Image => (
                match extension.as_str() {
                    "png" => header.starts_with(b"\x89PNG\r\n\x1a\n"),
                    "jpg" | "jpeg" => header.starts_with(&[0xff, 0xd8, 0xff]),
                    "gif" => header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a"),
                    "webp" => header.starts_with(b"RIFF") && header.get(8..12) == Some(b"WEBP"),
                    "bmp" => header.starts_with(b"BM"),
                    _ => false,
                },
                64 * 1024 * 1024,
            ),
        };
        if !valid {
            return Err(
                "The file contents do not match its extension, or the file is protected.".into(),
            );
        }
        if size > limit {
            return Err(format!(
                "This preview supports files up to {} MiB.",
                limit / 1024 / 1024
            ));
        }
        Ok(kind)
    }

    pub fn office(self) -> Option<(&'static str, &'static str, &'static str)> {
        match self {
            Self::Pptx => Some(("pptx", "ppt/presentation.xml", "impress_pdf_Export")),
            Self::Docx => Some(("docx", "word/document.xml", "writer_pdf_Export")),
            Self::Xlsx => Some(("xlsx", "xl/workbook.xml", "calc_pdf_Export")),
            _ => None,
        }
    }
}

pub(crate) fn is_pdf(header: &[u8]) -> bool {
    header.windows(5).any(|bytes| bytes == b"%PDF-")
}

pub(crate) struct Converted {
    pub file: File,
    pub size: u64,
    pub _workspace: tempfile::TempDir,
}
