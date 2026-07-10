pub struct Chunker;

impl Chunker {
    pub fn chunk_text(text: &str, chunk_size_chars: usize, overlap_chars: usize) -> Vec<String> {
        let mut chunks = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        let total_chars = chars.len();
        
        if total_chars == 0 {
            return chunks;
        }

        let mut start = 0;
        
        while start < total_chars {
            let mut end = start + chunk_size_chars;
            
            if end >= total_chars {
                end = total_chars;
            } else {
                // Try to find a natural boundary (newline or space) to break on, looking backwards up to 100 chars
                let mut found_boundary = false;
                for i in (start..end).rev() {
                    if end - i > 100 {
                        break;
                    }
                    if chars[i] == '\n' || chars[i] == ' ' || chars[i] == '.' {
                        end = i + 1; // Include the boundary char
                        found_boundary = true;
                        break;
                    }
                }
                
                if !found_boundary {
                    // Fall back to exact size if no boundary found
                }
            }
            
            let chunk: String = chars[start..end].iter().collect();
            let chunk = chunk.trim().to_string();
            
            if !chunk.is_empty() {
                chunks.push(chunk);
            }
            
            if end == total_chars {
                break;
            }
            
            // Advance start, but keep overlap
            if end > overlap_chars {
                start = end - overlap_chars;
            } else {
                start = end;
            }
        }
        
        chunks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_text() {
        let text = "This is a simple test sentence that we will split into chunks.";
        let chunks = Chunker::chunk_text(text, 25, 5);
        assert_eq!(chunks.len(), 4);
        assert!(chunks[0].starts_with("This is"));
    }
}
