//! The text that each model family was trained on, and the way back from text to tool calls.
//!
//! The layouts follow the templates inside the model files. Small models often
//! write a call that is almost right, so [`Splitter`] also reads the common
//! mistakes: a call without its closing mark, a call in a code block, and
//! Python-style quotes.

use crate::chat::{Message, Role, ToolCall, ToolSpec};
use serde_json::{Map, Value, json};
use smiley_core::template::Template;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    template: Template,
    /// The template opens the reasoning itself, and the model cannot do without it.
    always_thinks: bool,
    /// Nanbeige: the template opens the reasoning itself, and every earlier answer has a reasoning block.
    nanbeige: bool,
}

const JSON_TOOLS: &str = "\n</tools>\n\nFor each function call, return a json object with function name and arguments within <tool_call></tool_call> XML tags:\n<tool_call>\n{\"name\": <function-name>, \"arguments\": <args-json-object>}\n</tool_call>";
const XML_TOOLS: &str = "\n</tools>\n\nTool usage guidelines:\n- You may call zero or more functions. If no function calls are needed, just answer normally and do not include any <function ... </function>.\n- When calling a function, return an XML object within <function ... </function> using:\n<function name=\"function-name\"><param name=\"param-name\">param-value</param></function>\n- param-value may be multi-line. If it contains <, & or newline characters, wrap it in a CDATA block: <param name=\"param-name\"><![CDATA[...multi-line value...]]></param>";

impl Layout {
    /// `source` is the template inside the model file.
    pub fn new(template: Template, source: &str) -> Self {
        Self {
            template,
            always_thinks: source.contains(r"<|im_start|>assistant\n<think>\n"),
            nanbeige: source.contains("tool_call_format"),
        }
    }

    /// Whether the model starts in its reasoning, so that the first words are not the answer.
    pub fn opens_thinking(&self, thinking: bool) -> bool {
        self.always_thinks || (thinking && (self.nanbeige || self.template == Template::MiniCpm5))
    }

    pub fn can_skip_thinking(&self) -> bool {
        !self.always_thinks && matches!(self.template, Template::MiniCpm5 | Template::Qwen3)
    }

    fn xml(&self) -> bool {
        self.template == Template::MiniCpm5
    }

    pub fn render(&self, messages: &[Message], tools: &[ToolSpec], thinking: bool) -> String {
        if self.template == Template::Llama3 {
            return self.llama3(messages);
        }
        let mut s = String::from(if self.xml() { "<s>" } else { "" });
        let system = messages.first().filter(|m| m.role == Role::System);
        let mut head = system.map(|m| m.text.clone()).unwrap_or_default();
        if !tools.is_empty() {
            if !head.is_empty() {
                head.push_str("\n\n");
            }
            head.push_str("# Tools\n\n");
            head.push_str(if self.xml() {
                "You are provided with function signatures within <tools></tools> XML tags:\n<tools>"
            } else {
                "You may call one or more functions to assist with the user query.\n\nYou are provided with function signatures within <tools></tools> XML tags:\n<tools>"
            });
            for t in tools {
                head.push_str(&format!(
                    "\n{{\"type\": \"function\", \"function\": {{\"name\": {}, \"description\": {}, \"parameters\": {}}}}}",
                    spaced(&json!(t.name)),
                    spaced(&json!(t.description)),
                    spaced(&t.parameters)
                ));
            }
            head.push_str(if self.xml() { XML_TOOLS } else { JSON_TOOLS });
        }
        if !head.is_empty() {
            s.push_str(&format!("<|im_start|>system\n{head}<|im_end|>\n"));
        }
        // Reasoning goes back to the model only inside the turn that produced it.
        let turn = messages.iter().rposition(|m| m.role == Role::User).unwrap_or(0);
        for (i, m) in messages.iter().enumerate().skip(system.is_some() as usize) {
            match m.role {
                Role::System | Role::User => {
                    let role = if m.role == Role::User { "user" } else { "system" };
                    s.push_str(&format!("<|im_start|>{role}\n{}<|im_end|>\n", m.text));
                }
                Role::Assistant => {
                    s.push_str("<|im_start|>assistant\n");
                    let reasoning = if i > turn { m.reasoning.trim_matches('\n') } else { "" };
                    if !reasoning.is_empty() {
                        s.push_str(&format!("<think>\n{reasoning}\n</think>\n\n"));
                    } else if self.xml() || self.nanbeige {
                        s.push_str("<think>\n\n</think>\n\n");
                    }
                    s.push_str(m.text.trim_start_matches('\n'));
                    for (n, c) in m.calls.iter().enumerate() {
                        if n > 0 || !m.text.is_empty() {
                            s.push('\n');
                        }
                        s.push_str(&if self.xml() { xml_call(c) } else { json_call(c) });
                    }
                    s.push_str("<|im_end|>\n");
                }
                Role::Tool => {
                    if i == 0 || messages[i - 1].role != Role::Tool {
                        s.push_str("<|im_start|>user");
                    }
                    s.push_str(&format!("\n<tool_response>\n{}\n</tool_response>", m.text));
                    if messages.get(i + 1).is_none_or(|n| n.role != Role::Tool) {
                        s.push_str("<|im_end|>\n");
                    }
                }
            }
        }
        s.push_str("<|im_start|>assistant\n");
        if self.opens_thinking(thinking) {
            s.push_str("<think>\n");
        } else if !thinking && self.can_skip_thinking() {
            s.push_str("<think>\n\n</think>\n\n");
        }
        s
    }

    fn llama3(&self, messages: &[Message]) -> String {
        let t = self.template;
        let today = smiley_core::template::today_llama3();
        let system = messages.first().filter(|m| m.role == Role::System);
        let mut s = t.system_block(system.map(|m| m.text.as_str()), &today);
        for m in messages.iter().skip(system.is_some() as usize) {
            s.push_str(&match m.role {
                Role::Assistant => t.assistant_turn(&m.text),
                _ => t.user_turn(&m.text),
            });
        }
        s
    }
}

fn xml_call(c: &ToolCall) -> String {
    let mut s = format!("<function name=\"{}\">", c.name);
    for (k, v) in c.args.as_object().into_iter().flatten() {
        let v = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
        let v = if v.contains(['<', '&', '\n']) { format!("<![CDATA[{v}]]>") } else { v };
        s.push_str(&format!("<param name=\"{k}\">{v}</param>"));
    }
    s + "</function>"
}

fn json_call(c: &ToolCall) -> String {
    format!("<tool_call>\n{{\"name\": {}, \"arguments\": {}}}\n</tool_call>", json!(c.name), c.args)
}

/// What a piece of the stream belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Reasoning,
    Text,
}

const MARKS: [&str; 4] = ["<think>", "</think>", "<tool_call>", "<function"];

/// Separates a stream into reasoning, answer and tool calls while it arrives.
pub struct Splitter {
    thinking: bool,
    /// Text that may be the beginning of a mark.
    held: String,
    calls: Option<String>,
    reasoning: String,
    text: String,
}

impl Splitter {
    pub fn new(starts_thinking: bool) -> Self {
        Self {
            thinking: starts_thinking,
            held: String::new(),
            calls: None,
            reasoning: String::new(),
            text: String::new(),
        }
    }

    pub fn is_thinking(&self) -> bool {
        self.thinking
    }

    pub fn push(&mut self, piece: &str, mut out: impl FnMut(Part, &str)) {
        if let Some(c) = &mut self.calls {
            c.push_str(piece);
            return;
        }
        self.held.push_str(piece);
        loop {
            // In its reasoning a model may mention a call without making it.
            let found = MARKS.iter().filter(|m| !self.thinking || m.contains("think"));
            let found = found.filter_map(|m| Some((self.held.find(m)?, *m))).min();
            let Some((at, mark)) = found else { break };
            let before: String = self.held.drain(..at).collect();
            self.emit(&before, &mut out);
            match mark {
                "<think>" | "</think>" => {
                    self.thinking = mark == "<think>";
                    self.held.drain(..mark.len());
                }
                _ => {
                    self.calls = Some(std::mem::take(&mut self.held));
                    return;
                }
            }
        }
        // Keep back what could still become a mark.
        let keep = (1..self.held.len().min(12) + 1)
            .rev()
            .find(|n| {
                let at = self.held.len() - n;
                self.held.is_char_boundary(at) && MARKS.iter().any(|m| m.starts_with(&self.held[at..]))
            })
            .unwrap_or(0);
        let ready: String = self.held.drain(..self.held.len() - keep).collect();
        self.emit(&ready, &mut out);
    }

    fn emit(&mut self, s: &str, out: &mut impl FnMut(Part, &str)) {
        let (all, part) =
            if self.thinking { (&mut self.reasoning, Part::Reasoning) } else { (&mut self.text, Part::Text) };
        // Templates put empty lines between the parts.
        let s = if all.is_empty() { s.trim_start() } else { s };
        if !s.is_empty() {
            all.push_str(s);
            out(part, s);
        }
    }

    pub fn finish(mut self, tools: &[ToolSpec], mut out: impl FnMut(Part, &str)) -> Message {
        let rest = std::mem::take(&mut self.held);
        self.emit(&rest, &mut out);
        let mut m = Message::assistant("");
        m.calls = match &self.calls {
            Some(raw) => parse_calls(raw, tools),
            None => parse_calls(&self.text, tools),
        };
        if self.calls.is_none() && !m.calls.is_empty() {
            // The call stood in the answer as a code block. Only what came before it is for the reader.
            let end = self.text.find("```").or_else(|| self.text.find('{')).unwrap_or(0);
            self.text.truncate(end);
        }
        m.reasoning = self.reasoning.trim().to_owned();
        m.text = self.text.trim().to_owned();
        m
    }
}

/// Every call of a known tool in `raw`, in any of the forms that small models write.
pub fn parse_calls(raw: &str, tools: &[ToolSpec]) -> Vec<ToolCall> {
    let known = |n: &str| tools.iter().find(|t| t.name == n);
    let mut calls = vec![];
    let mut add = |name: &str, args: Value| {
        if let Some(t) = known(name) {
            let args = typed(args, &t.parameters);
            calls.push(ToolCall { id: format!("call_{}", calls.len() + 1), name: name.to_owned(), args });
        }
    };
    let mut rest = raw;
    while let Some(at) = rest.find("<function") {
        rest = &rest[at + 9..];
        let body = &rest[..rest.find("</function>").unwrap_or(rest.len())];
        let Some((head, params)) = body.split_once('>') else { break };
        let name = head.trim().trim_start_matches("name").trim_matches([' ', '=', '"', '\'']);
        let mut args = Map::new();
        let mut p = params;
        while let Some(i) = p.find("<param") {
            p = &p[i + 6..];
            let Some((key, after)) = p.split_once('>') else { break };
            let key =
                key.trim_start_matches("eter").trim().trim_start_matches("name").trim_matches([' ', '=', '"', '\'']);
            let (value, next) = match after.strip_prefix("<![CDATA[") {
                Some(c) => c.split_once("]]>").unwrap_or((c, "")),
                None => {
                    let end = after.find("</param").or_else(|| after.find("<param")).unwrap_or(after.len());
                    after.split_at(end)
                }
            };
            // Nanbeige writes a value on lines of its own.
            let value = value.strip_prefix('\n').map_or(value, |v| v.strip_suffix('\n').unwrap_or(v));
            args.insert(key.to_owned(), Value::String(value.to_owned()));
            p = next;
        }
        if params.trim_start().starts_with('{')
            && let Some(Value::Object(o)) = loose_json(params)
        {
            args = o;
        }
        add(name, Value::Object(args));
    }
    if calls.is_empty() {
        let mut rest = raw;
        while let Some(at) = rest.find('{') {
            rest = &rest[at..];
            let Some((v, used)) = loose_prefix(rest) else {
                rest = &rest[1..];
                continue;
            };
            let call = v.get("function").filter(|f| f.is_object()).unwrap_or(&v);
            let args = call.get("arguments").or_else(|| call.get("parameters")).cloned().unwrap_or(json!({}));
            // Some models write the arguments as a string that holds JSON.
            let args = args.as_str().and_then(loose_json).unwrap_or(args);
            if let Some(t) = call["name"].as_str().and_then(known) {
                let args = typed(args, &t.parameters);
                calls.push(ToolCall { id: format!("call_{}", calls.len() + 1), name: t.name.clone(), args });
            }
            rest = &rest[used..];
        }
    }
    calls
}

/// XML carries only text. The schema says which values are numbers, lists or objects.
fn typed(args: Value, schema: &Value) -> Value {
    let Value::Object(o) = args else { return json!({}) };
    let fix = |(k, v): (String, Value)| {
        let kind = schema["properties"][&k]["type"].as_str().unwrap_or("string");
        let v = match (&v, kind) {
            (Value::String(s), "string") => Value::String(s.clone()),
            (Value::String(s), _) => loose_json(s.trim()).unwrap_or(v),
            (Value::Object(_) | Value::Array(_), "string") => Value::String(v.to_string()),
            _ => v,
        };
        (k, v)
    };
    Value::Object(o.into_iter().map(fix).collect())
}

fn loose_json(s: &str) -> Option<Value> {
    serde_json::from_str(s.trim()).ok().or_else(|| loose_prefix(s.trim()).map(|(v, _)| v))
}

/// The JSON value at the start of `s`, and its length. Also accepts Python's quotes and a missing end.
fn loose_prefix(s: &str) -> Option<(Value, usize)> {
    let mut stream = serde_json::Deserializer::from_str(s).into_iter::<Value>();
    if let Some(Ok(v)) = stream.next() {
        return Some((v, stream.byte_offset()));
    }
    let (mut open, mut quote, mut escaped, mut fixed) = (vec![], None, false, String::new());
    let mut end = s.len();
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(_), _) if escaped => escaped = false,
            (Some(_), '\\') => escaped = true,
            (Some(q), c) if c == q => {
                quote = None;
                fixed.push('"');
                continue;
            }
            (Some('\''), '"') => fixed.push('\\'),
            (Some(_), '\n') => {
                fixed.push_str("\\n");
                continue;
            }
            (None, '"' | '\'') => {
                quote = Some(c);
                fixed.push('"');
                continue;
            }
            (None, '{') => open.push('}'),
            (None, '[') => open.push(']'),
            (None, '}' | ']') => {
                open.pop();
            }
            // The end of the block that holds the call.
            (None, '<' | '`') => {
                end = i;
                break;
            }
            _ => {}
        }
        fixed.push(c);
        if open.is_empty() && quote.is_none() {
            end = i + c.len_utf8();
            break;
        }
    }
    if quote.is_some() {
        fixed.push('"');
    }
    fixed.extend(open.iter().rev());
    Some((serde_json::from_str(&fixed).ok()?, end.max(1)))
}

/// JSON spelled as the models saw it in training: a space after `:` and `,`, and `type` first.
fn spaced(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(spaced).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => {
            let mut pairs: Vec<_> = o.iter().collect();
            pairs.sort_by_key(|(k, v)| !(*k == "type" && v.is_string()));
            let pairs: Vec<_> = pairs.iter().map(|(k, v)| format!("{}: {}", json!(k), spaced(v))).collect();
            format!("{{{}}}", pairs.join(", "))
        }
        v => v.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools() -> Vec<ToolSpec> {
        vec![ToolSpec {
            name: "run_scene".into(),
            description: "Runs a scene".into(),
            parameters: json!({"type": "object", "properties": {"scene": {"type": "string"}, "t": {"type": "number"}, "params": {"type": "object"}}}),
        }]
    }

    fn read(stream: &str, starts: bool) -> (Message, Vec<(Part, String)>) {
        let mut s = Splitter::new(starts);
        let mut seen: Vec<(Part, String)> = vec![];
        let mut out = |p: Part, t: &str| match seen.last_mut() {
            Some((q, all)) if *q == p => all.push_str(t),
            _ => seen.push((p, t.to_owned())),
        };
        // One character at a time is the hardest case for marks that arrive in pieces.
        for c in stream.chars() {
            s.push(&c.to_string(), &mut out);
        }
        let m = s.finish(&tools(), &mut out);
        (m, seen)
    }

    #[test]
    fn minicpm5_matches_its_template() {
        let l = Layout::new(Template::MiniCpm5, "");
        let call = ToolCall { id: "1".into(), name: "run_scene".into(), args: json!({"scene": "orbit", "t": 2}) };
        let mut a = Message::assistant("");
        a.reasoning = "Look it up.".into();
        a.calls = vec![call.clone()];
        let m = [
            Message::system("Be brief."),
            Message::user("Hi"),
            Message::assistant("Hello."),
            Message::user("Run it"),
            a,
            Message::tool(&call, "{}"),
        ];
        let s = l.render(&m, &[], true);
        assert_eq!(
            s,
            "<s><|im_start|>system\nBe brief.<|im_end|>\n<|im_start|>user\nHi<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\nHello.<|im_end|>\n\
             <|im_start|>user\nRun it<|im_end|>\n<|im_start|>assistant\n<think>\nLook it up.\n</think>\n\n<function name=\"run_scene\"><param name=\"scene\">orbit</param><param name=\"t\">2</param></function><|im_end|>\n\
             <|im_start|>user\n<tool_response>\n{}\n</tool_response><|im_end|>\n<|im_start|>assistant\n<think>\n"
        );
        assert!(
            l.render(&m, &tools(), false).contains("<tools>\n{\"type\": \"function\", \"function\": {\"name\": \"")
        );
    }

    #[test]
    fn a_model_that_always_thinks_is_recognized() {
        let l = Layout::new(Template::ChatMl, r"{{- '<|im_start|>assistant\n<think>\n' }}");
        assert!(l.opens_thinking(false) && !l.can_skip_thinking());
        assert!(l.render(&[Message::user("x")], &[], false).ends_with("<|im_start|>assistant\n<think>\n"));
    }

    #[test]
    fn nanbeige_matches_its_template() {
        let l = Layout::new(Template::Qwen3, "{%- set tool_call_format = tool_call_format if ... enable_thinking");
        let call = ToolCall { id: "1".into(), name: "run_scene".into(), args: json!({"scene": "orbit"}) };
        let mut a = Message::assistant("");
        a.reasoning = "Look.".into();
        a.calls = vec![call.clone()];
        let m = [
            Message::system("S"),
            Message::user("Hi"),
            Message::assistant("Hello."),
            Message::user("Run"),
            a,
            Message::tool(&call, "{}"),
        ];
        assert_eq!(
            l.render(&m, &[], true),
            "<|im_start|>system\nS<|im_end|>\n<|im_start|>user\nHi<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\nHello.<|im_end|>\n\
             <|im_start|>user\nRun<|im_end|>\n<|im_start|>assistant\n<think>\nLook.\n</think>\n\n<tool_call>\n{\"name\": \"run_scene\", \"arguments\": {\"scene\":\"orbit\"}}\n</tool_call><|im_end|>\n\
             <|im_start|>user\n<tool_response>\n{}\n</tool_response><|im_end|>\n<|im_start|>assistant\n<think>\n"
        );
        assert!(l.render(&m[..2], &[], false).ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
    }

    #[test]
    fn reasoning_answer_and_calls_are_separated() {
        let (m, seen) = read(
            "I need a <b>run</b>.\n</think>\n\nRunning.\n<function name=\"run_scene\"><param name=\"scene\">orbit</param><param name=\"t\">2.5</param></function>",
            true,
        );
        assert_eq!(m.reasoning, "I need a <b>run</b>.");
        assert_eq!(m.text, "Running.");
        assert_eq!(m.calls[0].args, json!({"scene": "orbit", "t": 2.5}));
        assert_eq!(seen[0].0, Part::Reasoning);
        assert!(!seen.iter().any(|(_, t)| t.contains("think>") || t.contains("<function")));
    }

    #[test]
    fn nearly_right_calls_are_read() {
        let want = json!({"scene": "orbit", "params": {"e": 0.5}});
        for s in [
            "<tool_call>\n{\"name\": \"run_scene\", \"arguments\": {\"scene\": \"orbit\", \"params\": {\"e\": 0.5}}}\n</tool_call>",
            "<tool_call>{'name': 'run_scene', 'arguments': {'scene': 'orbit', 'params': {'e': 0.5}}}</tool_call>",
            "<tool_call>{\"name\": \"run_scene\", \"arguments\": {\"scene\": \"orbit\", \"params\": {\"e\": 0.5}",
            "```json\n{\"name\": \"run_scene\", \"arguments\": {\"scene\": \"orbit\", \"params\": {\"e\": 0.5}}}\n```",
            "<function name=\"run_scene\"><param name=\"scene\">orbit</param><param name=\"params\">{\"e\": 0.5}</param></function>",
            "<function=run_scene><parameter=scene>orbit</parameter><parameter=params>{\"e\": 0.5}</parameter></function>",
            "<tool_call>\n<function=run_scene>\n<parameter=scene>\norbit\n</parameter>\n<parameter=params>\n{\"e\": 0.5}\n</parameter>\n</function>\n</tool_call>",
            "<function name=\"run_scene\">{\"scene\": \"orbit\", \"params\": {\"e\": 0.5}}</function>",
        ] {
            let (m, _) = read(s, false);
            assert_eq!(m.calls.len(), 1, "{s}");
            assert_eq!(m.calls[0].args, want, "{s}");
            assert_eq!(m.text, "", "{s}");
        }
    }

    #[test]
    fn text_that_is_no_call_stays_text() {
        for s in ["f = {x : x > 0} and a < b", "```json\n{\"id\": \"a\"}\n```", "1 < 2 <", "{\"name\": \"other\"}"] {
            let (m, _) = read(s, false);
            assert!(m.calls.is_empty());
            assert_eq!(m.text, s);
        }
    }
}
