/// Standalone binary that pre-downloads the embedding model from HuggingFace
/// and exits. Used during Docker build to cache model files in the image.
///
/// Run with:
///   cargo run --bin download_model
fn main() -> anyhow::Result<()> {
    let model_name = std::env::var("EMBEDDING_MODEL")
        .unwrap_or_else(|_| "sentence-transformers/all-MiniLM-L6-v2".to_string());

    let cache_dir = std::env::var("MODEL_CACHE_DIR")
        .unwrap_or_else(|_| ".model_cache".to_string());

    println!("Downloading '{}' to '{}'...", model_name, cache_dir);

    let api = hf_hub::api::sync::ApiBuilder::new()
        .with_cache_dir(std::path::PathBuf::from(&cache_dir))
        .build()?;

    let repo = api.model(model_name.clone());

    // Files needed by candle BERT:
    //   config.json        → model architecture config
    //   tokenizer.json     → tokenizer vocab and rules
    //   pytorch_model.bin  → model weights (PyTorch format, loaded by VarBuilder::from_pth)
    for file in &["config.json", "tokenizer.json", "pytorch_model.bin"] {
        println!("  fetching {}...", file);
        repo.get(file)?;
        println!("  done.");
    }

    println!("Model '{}' downloaded successfully.", model_name);
    Ok(())
}
