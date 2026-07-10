use anyhow::{anyhow, Result};
use std::path::Path;

pub struct FileParser;

impl FileParser {
    pub fn parse_content(filename: &str, content: &[u8]) -> Result<String> {
        let path = Path::new(filename);
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        match extension.as_str() {
            "pdf" => Self::parse_pdf(content),
            "xlsx" | "xls" => Self::parse_excel(content),
            "txt" | "md" | "rs" | "js" | "ts" | "py" | "json" | "html" | "css" => Self::parse_text(content),
            _ => {
                // Default to trying text parsing for unknown extensions
                Self::parse_text(content)
                    .map_err(|_| anyhow!("Unsupported file type or invalid text encoding: {}", filename))
            }
        }
    }

    fn parse_text(content: &[u8]) -> Result<String> {
        String::from_utf8(content.to_vec())
            .map_err(|e| anyhow!("Failed to parse as UTF-8 text: {}", e))
    }

    fn parse_pdf(content: &[u8]) -> Result<String> {
        let extracted_text = pdf_extract::extract_text_from_mem(content)
            .map_err(|e| anyhow!("Failed to parse PDF: {}", e))?;
        Ok(extracted_text)
    }

    fn parse_excel(content: &[u8]) -> Result<String> {
        use calamine::{open_workbook_auto_from_rs, Reader};
        use std::io::Cursor;

        let cursor = Cursor::new(content);
        let mut workbook = open_workbook_auto_from_rs(cursor)
            .map_err(|e| anyhow!("Failed to open Excel file: {}", e))?;

        let mut out = String::new();
        for sheet_name in workbook.sheet_names().to_vec() {
            if let Ok(range) = workbook.worksheet_range(&sheet_name) {
                out.push_str(&format!("\n--- Sheet: {} ---\n", sheet_name));
                for row in range.rows() {
                    let line: Vec<String> = row.iter().map(|c| c.to_string()).collect();
                    out.push_str(&line.join("\t"));
                    out.push('\n');
                }
            }
        }

        if out.trim().is_empty() {
            return Err(anyhow!("Excel file contained no readable data"));
        }
        Ok(out)
    }
}
