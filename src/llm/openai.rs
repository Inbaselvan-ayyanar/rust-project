/// OpenAI-compatible LLM client.
///
/// Supports both streaming (SSE) and non-streaming completion.
/// Works with OpenAI API and any OpenAI-compatible endpoint
/// (Groq, Together, local Ollama with OpenAI adapter, etc.)

use crate::llm::prompt::BuiltPrompt;
use anyhow::{Context, Result};
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatMessage {
    role:    String,
    content: String,
}

/// OpenAI chat completion client.
#[derive(Clone)]
pub struct LlmClient {
    client:   Client,
    api_key:  String,
    base_url: String,
    model:    String,
}

impl LlmClient {
    pub fn new(api_key: String, base_url: String, model: String) -> Result<Self> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .context("failed to build LLM HTTP client")?;

        Ok(Self { client, api_key, base_url, model })
    }

    /// Build the messages array from a BuiltPrompt.
    fn build_messages(&self, prompt: &BuiltPrompt) -> Vec<ChatMessage> {
        let mut messages = vec![
            ChatMessage {
                role:    "system".to_string(),
                content: prompt.system.clone(),
            },
        ];

        for turn in &prompt.history {
            messages.push(ChatMessage {
                role:    turn.role.clone(),
                content: turn.content.clone(),
            });
        }

        messages.push(ChatMessage {
            role:    "user".to_string(),
            content: prompt.user_with_context.clone(),
        });

        messages
    }

    /// Non-streaming completion — returns the full response at once.
    pub async fn complete(&self, prompt: &BuiltPrompt) -> Result<String> {
        let messages = self.build_messages(prompt);

        let body = json!({
            "model":    self.model,
            "messages": messages,
            "stream":   false,
        });

        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .context("LLM API request failed")?;

        let status = response.status();
        if !status.is_success() {
            let err = response.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!("LLM API error {}: {}", status, err));
        }

        let data: Value = response.json().await.context("failed to parse LLM response")?;

        let content = data["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();

        Ok(content)
    }

    /// Streaming completion — yields token chunks as they arrive.
    /// Each item in the stream is a text delta from the LLM.
    pub async fn complete_stream(
        &self,
        prompt: &BuiltPrompt,
    ) -> Result<impl futures::Stream<Item = Result<String>>> {
        let messages = self.build_messages(prompt);

        let body = json!({
            "model":    self.model,
            "messages": messages,
            "stream":   true,
        });

        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .context("LLM streaming request failed")?;

        let status = response.status();
        if !status.is_success() {
            let err = response.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!("LLM API error {}: {}", status, err));
        }

        // Parse the SSE stream from OpenAI.
        let stream = response.bytes_stream().map(|result| {
            let bytes = result.context("stream read error")?;
            let text  = String::from_utf8_lossy(&bytes).to_string();

            // OpenAI SSE lines look like: data: {"choices":[{"delta":{"content":"Hello"}}]}
            let mut delta = String::new();
            for line in text.lines() {
                if let Some(json_str) = line.strip_prefix("data: ") {
                    if json_str.trim() == "[DONE]" {
                        break;
                    }
                    if let Ok(val) = serde_json::from_str::<Value>(json_str) {
                        if let Some(content) =
                            val["choices"][0]["delta"]["content"].as_str()
                        {
                            delta.push_str(content);
                        }
                    }
                }
            }

            Ok(delta)
        });

        Ok(stream)
    }
}
