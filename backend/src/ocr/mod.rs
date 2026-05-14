use async_trait::async_trait;

#[allow(dead_code)]
#[async_trait]
pub trait OcrProvider: Send + Sync {
    async fn extract_text(&self, image_bytes: &[u8]) -> Result<String, OcrProviderError>;
}

#[allow(dead_code)]
#[derive(Debug, thiserror::Error)]
pub enum OcrProviderError {
    #[error("image bytes are empty")]
    EmptyImage,
    #[error("{0}")]
    Unavailable(String),
}

#[allow(dead_code)]
pub struct TesseractLocalProvider;

#[allow(dead_code)]
pub struct FutureAiEnhancedProvider;

#[allow(dead_code)]
pub struct FutureCloudOcrProvider;

#[async_trait]
impl OcrProvider for TesseractLocalProvider {
    async fn extract_text(&self, image_bytes: &[u8]) -> Result<String, OcrProviderError> {
        if image_bytes.is_empty() {
            return Err(OcrProviderError::EmptyImage);
        }

        Err(OcrProviderError::Unavailable(
            "backend local Tesseract execution is not wired yet; frontend OCR sends extracted text for review drafts".to_string(),
        ))
    }
}
