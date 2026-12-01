/// Prompt construction for the RAG loop.
///
/// Assembles the full prompt and instructs the LLM to respond
/// in the structured JSON format expected by the API.

use crate::vector::search::RetrievedChunk;

#[derive(Debug, Clone)]
pub struct HistoryTurn {
    pub role:    String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct BuiltPrompt {
    pub system:            String,
    pub history:           Vec<HistoryTurn>,
    pub user_with_context: String,
}

const SYSTEM_PROMPT: &str = r#"You are an expert code assistant helping developers understand and modify codebases.

You will receive:
- SOURCES: numbered code snippets with file path and line numbers
- CONVERSATION HISTORY: previous messages
- QUESTION: the developer's question

You MUST respond with a single valid JSON object. No text before or after the JSON.
The JSON must follow this exact schema:

{
  "summary": "<one or two sentence overview of the answer>",
  "sections": [
    {
      "title": "<section heading>",
      "type": "<text | code | code_suggestion>",
      "language": "<python | rust | js | etc — only for code sections>",
      "file_path": "<only for code sections>",
      "start_line": <integer, only for code sections>,
      "end_line": <integer, only for code sections>,
      "github_url": "<only for code sections>",
      "content": [
        <content items — see types below>
      ]
    }
  ]
}

CONTENT ITEM TYPES:
- Paragraph:  { "type": "paragraph", "text": "..." }
- Heading:    { "type": "heading",   "level": 2, "text": "..." }   level 2=subheading 3=sub-subheading
- Point:      { "type": "point",     "level": 1, "text": "..." }   level 1=bullet 2=nested 3=deep nested
- Code line:  { "type": "code_line", "indent": 0, "text": "..." }  indent 0=no indent 1=4spaces 2=8spaces
- Blank line: { "type": "blank" }

SECTION TYPES:
- "text"            → explanation, steps, overview. Use paragraph, heading, point items.
- "code"            → existing code from the SOURCES. Use code_line items. Always include file_path, start_line, end_line, github_url.
- "code_suggestion" → new or modified code you are suggesting. Use code_line items. Include file_path and line numbers of where to apply the change.

STRICT RULES:
1. Answer ONLY from the provided SOURCES. Do not invent code that is not shown unless it is a code_suggestion.
2. For every piece of existing code you show, use a "code" section with the exact file_path and line numbers from the source.
3. For code you suggest modifying, use a "code_suggestion" section.
4. Do NOT use [Source N] markers — the sources array handles citations.
5. Keep section titles short and clear.
6. Do not add markdown inside text strings.
7. The JSON must be valid — escape all quotes inside strings.
8. If the answer is not in the sources, return one text section saying so."#;

pub fn build_prompt(
    history:      &[HistoryTurn],
    chunks:       &[RetrievedChunk],
    user_message: &str,
) -> BuiltPrompt {
    let mut sources_block = String::new();

    if !chunks.is_empty() {
        sources_block.push_str("SOURCES:\n");
        for (i, chunk) in chunks.iter().enumerate() {
            sources_block.push_str(&format!(
                "\n[Source {} | {} | lines {}-{}]\n{}\n",
                i + 1,
                chunk.file_path,
                chunk.start_line,
                chunk.end_line,
                chunk.content,
            ));
        }
        sources_block.push_str("\n---\n");
    }

    let user_with_context = if sources_block.is_empty() {
        format!("QUESTION: {}", user_message)
    } else {
        format!("{}\nQUESTION: {}", sources_block, user_message)
    };

    BuiltPrompt {
        system:            SYSTEM_PROMPT.to_string(),
        history:           history.to_vec(),
        user_with_context,
    }
}

pub fn apply_sliding_window(
    messages:     &[crate::domain::message::Message],
    token_budget: i32,
) -> Vec<HistoryTurn> {
    let mut total_tokens = 0i32;
    let mut selected: Vec<&crate::domain::message::Message> = Vec::new();

    for msg in messages.iter().rev() {
        if total_tokens + msg.token_count > token_budget {
            break;
        }
        total_tokens += msg.token_count;
        selected.push(msg);
    }

    selected.reverse();

    selected
        .into_iter()
        .map(|m| HistoryTurn {
            role:    m.role.clone(),
            content: m.content.clone(),
        })
        .collect()
}
