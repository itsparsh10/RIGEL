use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MetadataFilter {
    pub project_id: Option<String>,
    pub document_id: Option<String>,
    pub filename: Option<String>,
    pub file_type: Option<String>,
}

impl MetadataFilter {
    pub fn matches(
        &self,
        chunk_filename: &str,
        chunk_project_id: &str,
        chunk_document_id: &str,
    ) -> bool {
        if let Some(ref did) = self.document_id {
            if did != chunk_document_id {
                return false;
            }
        }
        if let Some(ref pid) = self.project_id {
            if pid != chunk_project_id {
                return false;
            }
        }
        if let Some(ref fname) = self.filename {
            if fname != chunk_filename {
                return false;
            }
        }
        if let Some(ref ftype) = self.file_type {
            if !chunk_filename.ends_with(ftype) {
                return false;
            }
        }
        true
    }
}
