/// Embedding generation using Candle (pure Rust ML framework).
///
/// Uses a sentence-transformers BERT model via candle-transformers.
/// No ONNX Runtime, no DLL issues.
/// Model weights downloaded once via hf-hub and cached locally.

use anyhow::{Context, Result};
use candle_core::{Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config as BertConfig, DTYPE};
use hf_hub::{api::sync::ApiBuilder, Cache};
use std::path::PathBuf;
use std::sync::Mutex;
use tokenizers::Tokenizer;

pub struct Embedder {
    model:         Mutex<BertModel>,
    tokenizer:     Tokenizer,
    device:        Device,
    pub dimension: usize,
}

impl Embedder {
    /// Load a sentence-transformers BERT model.
    /// `model_name` — HuggingFace repo e.g. "sentence-transformers/paraphrase-MiniLM-L3-v2"
    /// `cache_dir`  — local directory to cache downloaded files
    pub fn load(model_name: &str, cache_dir: &str) -> Result<Self> {
        tracing::info!("loading embedding model '{}' via candle…", model_name);

        let device = Device::Cpu;

        // Build hf-hub API with custom cache directory.
        let cache = Cache::new(PathBuf::from(cache_dir));
        let api   = ApiBuilder::from_cache(cache)
            .with_progress(true)
            .build()
            .context("failed to create hf-hub API client")?;

        let repo = api.model(model_name.to_string());

        tracing::info!("fetching model files for '{}'…", model_name);

        let config_path = repo
            .get("config.json")
            .context("failed to download config.json")?;

        let tokenizer_path = repo
            .get("tokenizer.json")
            .context("failed to download tokenizer.json")?;

        // Try safetensors first, fall back to pytorch_model.bin
        let weights_path = repo
            .get("model.safetensors")
            .or_else(|_| repo.get("pytorch_model.bin"))
            .context("failed to download model weights")?;

        tracing::info!("loading tokenizer…");
        let tokenizer = Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| anyhow::anyhow!("failed to load tokenizer: {}", e))?;

        tracing::info!("loading model config…");
        let config_str = std::fs::read_to_string(&config_path)
            .context("failed to read config.json")?;
        let config: BertConfig = serde_json::from_str(&config_str)
            .context("failed to parse BERT config")?;

        let dimension = config.hidden_size;

        tracing::info!("loading model weights (dimension={})…", dimension);

        let vb = if weights_path.extension().and_then(|e| e.to_str()) == Some("bin") {
            VarBuilder::from_pth(&weights_path, DTYPE, &device)
                .context("failed to load pytorch weights")?
        } else {
            unsafe {
                VarBuilder::from_mmaped_safetensors(&[weights_path], DTYPE, &device)
                    .context("failed to load safetensors weights")?
            }
        };

        let model = BertModel::load(vb, &config)
            .context("failed to build BERT model")?;

        tracing::info!(
            "embedding model '{}' loaded — dimension: {}",
            model_name, dimension
        );

        Ok(Self {
            model: Mutex::new(model),
            tokenizer,
            device,
            dimension,
        })
    }

    /// Embed a batch of text strings.
    /// Processes each text individually — candle CPU does not benefit
    /// from batching due to variable sequence lengths.
    pub fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(vec![]);
        }
        texts.iter().map(|t| self.embed_single(t)).collect()
    }

    /// Embed a single string.
    pub fn embed_single(&self, text: &str) -> Result<Vec<f32>> {
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| anyhow::anyhow!("tokenization failed: {}", e))?;

        let input_ids      = encoding.get_ids().to_vec();
        let token_type_ids = encoding.get_type_ids().to_vec();
        let attention_mask = encoding.get_attention_mask().to_vec();

        let input_ids_t = Tensor::new(input_ids.as_slice(), &self.device)
            .context("input_ids tensor")?
            .unsqueeze(0)?;

        let token_type_ids_t = Tensor::new(token_type_ids.as_slice(), &self.device)
            .context("token_type_ids tensor")?
            .unsqueeze(0)?;

        let attention_mask_t = Tensor::new(attention_mask.as_slice(), &self.device)
            .context("attention_mask tensor")?
            .unsqueeze(0)?;

        let model  = self.model.lock().unwrap();
        let output = model
            .forward(&input_ids_t, &token_type_ids_t, Some(&attention_mask_t))
            .context("model forward pass failed")?;

        let pooled     = mean_pool(&output, &attention_mask_t)?;
        let normalized = normalize_l2(&pooled)?;

        normalized
            .squeeze(0)?
            .to_vec1::<f32>()
            .context("extract embedding as Vec<f32>")
    }
}

fn mean_pool(output: &Tensor, attention_mask: &Tensor) -> Result<Tensor> {
    let mask = attention_mask
        .unsqueeze(2)?
        .broadcast_as(output.shape())?
        .to_dtype(output.dtype())?;

    let sum      = (output * &mask)?.sum(1)?;
    let mask_sum = mask.sum(1)?.clamp(1e-9_f64, f64::MAX)?;

    Ok((sum / mask_sum)?)
}

fn normalize_l2(tensor: &Tensor) -> Result<Tensor> {
    let norm = tensor
        .sqr()?
        .sum_keepdim(1)?
        .sqrt()?
        .clamp(1e-12_f64, f64::MAX)?;

    Ok(tensor.broadcast_div(&norm)?)
}
