//! One model on a thread of its own.
//!
//! The thread serves several conversations in the same pass over the weights,
//! and keeps what it has read, so the next question of a conversation reads
//! only what is new.

use crate::chat::{Cancel, ChatRequest, Delta, Reply, Stop, Thinking, ToolSpec, Usage};
use crate::prompt::{Layout, Part, Splitter};
use anyhow::{Context, Result, anyhow, ensure};
use smiley_core::kv::KvPrec;
use smiley_core::model::{Model, keep};
use smiley_core::serve::{Engine, Finish, SlotCfg, SlotId};
use smiley_core::template::Template;
use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Copy, Debug)]
pub struct EngineConfig {
    /// 0 uses every physical core.
    pub threads: usize,
    /// Tokens that one conversation can hold.
    pub context: usize,
    /// Conversations served at once.
    pub slots: usize,
    /// Lets a graphics processor read prompts when it is faster than the processor.
    pub gpu: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self { threads: 0, context: crate::catalog::CONTEXT, slots: 2, gpu: false }
    }
}

pub struct LocalEngine {
    jobs: Sender<Job>,
    model: Arc<Model>,
    layout: Layout,
    context: usize,
    device: Arc<Mutex<Option<String>>>,
}

struct Job {
    prompt: Vec<u32>,
    max_tokens: usize,
    /// Tokens of reasoning before the answer has to begin.
    budget: usize,
    starts_thinking: bool,
    tools: Vec<ToolSpec>,
    cancel: Cancel,
    out: Sender<Event>,
}

enum Event {
    Delta(Delta),
    Done(Box<Result<Reply, String>>),
}

/// What ends the reasoning when its budget is spent. The model then answers with what it has.
const TIME_IS_UP: &str = "\n\nI have thought long enough. I will answer now with the best result so far.\n</think>\n\n";

/// Notices when a text goes in circles: most of its last words, taken six at a time, stood in it before.
#[derive(Default)]
struct Circles {
    last: [u32; Self::RUN],
    seen: HashSet<[u32; Self::RUN]>,
    old: VecDeque<bool>,
    count: usize,
}

impl Circles {
    const RUN: usize = 6;
    const WINDOW: usize = 256;

    /// Takes the next token. True when the text has to stop.
    fn push(&mut self, token: u32) -> bool {
        self.last.rotate_left(1);
        self.last[Self::RUN - 1] = token;
        let old = !self.seen.insert(self.last);
        self.old.push_back(old);
        self.count += usize::from(old);
        if self.old.len() > Self::WINDOW {
            self.count -= usize::from(self.old.pop_front() == Some(true));
        }
        self.old.len() == Self::WINDOW && self.count * 5 >= Self::WINDOW * 4
    }
}

fn budget(t: Thinking) -> usize {
    match t {
        Thinking::Quick => 0,
        Thinking::Balanced => 1024,
        Thinking::Deep => 4096,
    }
}

impl LocalEngine {
    pub fn open(path: &Path, config: EngineConfig) -> Result<Self> {
        let model = keep::open_with(path, false).map_err(|e| anyhow!("{}: {e}", path.display()))?;
        smiley_core::check_compatible(model.gguf()).map_err(|e| anyhow!("{}: {e}", path.display()))?;
        let template = Template::detect(model.gguf()).map_err(|e| anyhow!(e))?;
        let layout = Layout::new(template, model.gguf().str("tokenizer.chat_template").unwrap_or(""));
        let machine_threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let cores = sysinfo::System::physical_core_count().unwrap_or(machine_threads).min(machine_threads);
        let threads = if config.threads == 0 { cores } else { config.threads.min(machine_threads) };
        let context = config.context.clamp(1024, model.cfg.ctx_train);
        let (jobs, queue) = channel();
        let m = model.clone();
        let said = Arc::new(Mutex::new(None));
        let says = said.clone();
        std::thread::Builder::new().name("local-model".into()).spawn(move || {
            let per_conversation = {
                let c = m.cfg;
                (c.n_layer * c.n_kv_head * c.head_dim * 4) * context
            };
            let mut engine = Engine::with_prefill_threads(
                m.clone(),
                threads,
                threads,
                context,
                config.slots,
                KvPrec::F16,
                per_conversation,
            );
            engine.turn_starts = m.tk.id_of(template.turn_start()).into_iter().collect();
            engine.speculate = true;
            // The first question should not wait for the disk.
            let ahead = m.clone();
            let _ = std::thread::Builder::new().name("read-ahead".into()).spawn(move || ahead.read_ahead());
            let (found, device) = channel();
            if config.gpu {
                open_device(m.clone(), context, found);
            }
            run(engine, &m, template, &queue, &device, &says);
        })?;
        Ok(Self { jobs, model, layout, context, device: said })
    }

    pub fn context(&self) -> usize {
        self.context
    }

    /// What the graphics processor does for this model, for people. `None` when there is none.
    pub fn device(&self) -> Option<String> {
        self.device.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn count(&self, text: &str) -> usize {
        self.model.tk.encode(text).len()
    }

    /// Answers a conversation. `on` sees each piece as it is written.
    pub fn chat(&self, req: &ChatRequest, cancel: &Cancel, mut on: impl FnMut(Delta)) -> Result<Reply> {
        // With nothing left to think with, a model that can skip it does not begin.
        let think = req.thinking != Thinking::Quick && req.reasoning_limit != Some(0);
        let starts_thinking = self.layout.opens_thinking(think);
        let prompt = self.model.tk.encode(&self.layout.render(&req.messages, &req.tools, think));
        let room = self.context.saturating_sub(prompt.len());
        ensure!(
            room >= 256,
            "this conversation has {} tokens and the local model holds {}. Start a new one, or raise the context in the AI settings",
            prompt.len(),
            self.context
        );
        // A model that cannot skip its reasoning gets a short one.
        let budget = req.reasoning_limit.unwrap_or(budget(req.thinking)).max(if self.layout.can_skip_thinking() {
            0
        } else {
            512
        });
        let (out, events) = channel();
        let max_tokens = if req.max_tokens == 0 { 2048 } else { req.max_tokens };
        // At least a third of the room is for the answer.
        let budget = budget.min(room * 2 / 3);
        let job =
            Job { prompt, max_tokens, budget, starts_thinking, tools: req.tools.clone(), cancel: cancel.clone(), out };
        self.jobs.send(job).ok().context("the local model has stopped. Restart the assistant")?;
        for e in events {
            match e {
                Event::Delta(d) => on(d),
                Event::Done(r) => return r.map_err(|e| anyhow!(e)),
            }
        }
        Err(anyhow!("the local model has stopped. Restart the assistant"))
    }
}

struct Active {
    id: SlotId,
    job: Job,
    splitter: Splitter,
    circles: Circles,
    /// Everything written so far, for a prompt that goes on after the reasoning was cut.
    written: Vec<u32>,
    reasoning: usize,
    answer: usize,
    cut: bool,
    usage: Usage,
}

type Device = Box<dyn smiley_core::offload::Offload>;

/// Puts the model on the graphics processor while the processor already answers.
fn open_device(model: Arc<Model>, context: usize, found: Sender<Result<Device, String>>) {
    #[cfg(feature = "gpu")]
    {
        let any = std::env::var_os("GP_ANY_DEVICE").is_some();
        let _ = std::thread::Builder::new().name("graphics".into()).spawn(move || {
            let device = crate::gpu::Gpu::open(&model, context, any);
            let _ = found.send(device.map(|d| Box::new(d) as Device).map_err(|e| format!("{e:#}")));
        });
    }
    #[cfg(not(feature = "gpu"))]
    drop((model, context, found));
}

fn describe(engine: &Engine) -> Option<String> {
    let d = engine.offload()?;
    let (device, processor) = d.speeds();
    let rate = |ns: f64| format!("{:.0} tokens a second", 1e9 / ns);
    Some(match (&d.failed, device, processor) {
        (Some(e), ..) => format!("{} stopped ({e}), so the processor does everything", d.name()),
        (_, Some(g), Some(p)) if g < p => {
            format!("{} reads prompts, {} against {}", d.name(), rate(g), rate(p))
        }
        (_, Some(g), Some(p)) => {
            format!("{} is slower ({} against {}), so the processor does everything", d.name(), rate(g), rate(p))
        }
        _ => format!("{} is being tried", d.name()),
    })
}

fn run(
    mut engine: Engine,
    model: &Model,
    template: Template,
    queue: &Receiver<Job>,
    device: &Receiver<Result<Device, String>>,
    says: &Mutex<Option<String>>,
) {
    let stop = template.stop_ids(&model.tk);
    let mut active: Vec<Active> = vec![];
    loop {
        while engine.has_room() {
            let job = if active.is_empty() {
                let Ok(job) = queue.recv() else { return };
                job
            } else {
                let Ok(job) = queue.try_recv() else { break };
                job
            };
            let cfg = slot(&job, &stop, job.budget + job.max_tokens);
            match engine.admit(job.prompt.clone(), cfg) {
                Ok(id) => active.push(Active {
                    id,
                    splitter: Splitter::new(job.starts_thinking),
                    written: vec![],
                    reasoning: 0,
                    answer: 0,
                    cut: false,
                    circles: Circles::default(),
                    usage: Usage { input: job.prompt.len() as u64, ..Usage::default() },
                    job,
                }),
                Err((_, e)) => {
                    let _ = job.out.send(Event::Done(Box::new(Err(e))));
                }
            }
        }
        let mut i = 0;
        while i < active.len() {
            if active[i].job.cancel.is_cancelled() {
                let a = active.swap_remove(i);
                engine.cancel(a.id);
                finish(a, Ok(Stop::Cancelled));
            } else {
                i += 1;
            }
        }
        let said = match device.try_recv() {
            Ok(Ok(d)) => {
                engine.set_offload(d, true);
                describe(&engine)
            }
            Ok(Err(e)) => Some(format!("not used: {e}")),
            Err(_) => describe(&engine),
        };
        if said.is_some() {
            *says.lock().unwrap_or_else(PoisonError::into_inner) = said;
        }
        for e in engine.step() {
            let Some(at) = active.iter().position(|a| a.id == e.slot) else { continue };
            let a = &mut active[at];
            if e.finish.is_none() || !stop.contains(&e.token) {
                a.written.push(e.token);
                let was_thinking = a.splitter.is_thinking();
                let out = &a.job.out;
                a.splitter.push(&e.text, |p, t| {
                    let _ = out.send(Event::Delta(delta(p, t)));
                });
                if was_thinking {
                    a.reasoning += 1
                } else {
                    a.answer += 1
                }
                let circles = a.circles.push(e.token);
                if circles && a.splitter.is_thinking() && !a.cut {
                    // It has nothing new to think, so the answer may begin.
                    a.job.budget = a.reasoning;
                    a.circles = Circles::default();
                } else if circles && e.finish.is_none() {
                    if let Some(c) = engine.cost(a.id) {
                        a.usage.read_s += c.prefill_s;
                        a.usage.write_s += c.decode_s;
                    }
                    engine.cancel(a.id);
                    finish(active.swap_remove(at), Ok(Stop::Circles));
                    continue;
                }
            }
            if let Some(c) = &e.cost {
                // A prompt that goes on after a cut is not a new input.
                if !a.cut {
                    a.usage.cached = c.prompt_tokens.saturating_sub(c.prefilled + 1) as u64;
                }
                a.usage.read_s += c.prefill_s;
                a.usage.write_s += c.decode_s;
            }
            if let Some(f) = e.finish {
                let a = active.swap_remove(at);
                finish(
                    a,
                    match f {
                        Finish::Stop => Ok(Stop::Done),
                        Finish::Length | Finish::Context => Ok(Stop::Length),
                        Finish::Error(e) => Err(e),
                    },
                );
                continue;
            }
            let over = a.splitter.is_thinking() && a.reasoning >= a.job.budget && !a.cut;
            if over {
                if let Some(c) = engine.cost(a.id) {
                    a.usage.cached = c.prompt_tokens.saturating_sub(c.prefilled + 1) as u64;
                    a.usage.read_s += c.prefill_s;
                    a.usage.write_s += c.decode_s;
                }
                engine.cancel(a.id);
                let out = &a.job.out;
                a.splitter.push(TIME_IS_UP, |p, t| {
                    let _ = out.send(Event::Delta(delta(p, t)));
                });
                a.cut = true;
                let mut prompt = a.job.prompt.clone();
                prompt.extend(&a.written);
                prompt.extend(model.tk.encode(TIME_IS_UP));
                match engine.admit(prompt, slot(&a.job, &stop, a.job.max_tokens)) {
                    Ok(id) => a.id = id,
                    Err((_, e)) => finish(active.swap_remove(at), Err(e)),
                }
            }
        }
        for a in &active {
            if let Some((done, all)) = engine.reading(a.id) {
                let _ = a.job.out.send(Event::Delta(Delta::Reading(done, all)));
            }
        }
    }
}

fn delta(p: Part, t: &str) -> Delta {
    match p {
        Part::Reasoning => Delta::Reasoning(t.to_owned()),
        Part::Text => Delta::Text(t.to_owned()),
    }
}

fn slot(job: &Job, stop: &[u32], max_tokens: usize) -> SlotCfg {
    // The makers advise against the greedy choice, which makes small models repeat
    // themselves. The seed is fixed, so the same question gets the same answer.
    let seed = job.prompt.iter().fold(42u64, |h, t| h.wrapping_mul(0x100_0000_01b3) ^ u64::from(*t));
    SlotCfg {
        temperature: 0.6,
        top_p: 0.95,
        top_k: 0,
        min_p: 0.0,
        seed,
        max_tokens,
        stop: stop.to_vec(),
        ..SlotCfg::default()
    }
}

fn finish(a: Active, how: Result<Stop, String>) {
    let out = a.job.out.clone();
    let done = how.map(|stop| {
        let mut message = a.splitter.finish(&a.job.tools, |p, t| {
            let _ = out.send(Event::Delta(delta(p, t)));
        });
        // The conversation must not keep our own words, or a small model repeats them in its next answer.
        let ours = TIME_IS_UP.trim().trim_end_matches("</think>").trim();
        if let Some(own) = message.reasoning.strip_suffix(ours) {
            message.reasoning = own.trim_end().to_owned();
        }
        let stop = if stop == Stop::Done && !message.calls.is_empty() { Stop::Tools } else { stop };
        let usage = Usage { output: (a.reasoning + a.answer) as u64, ..a.usage };
        Reply { message, stop, usage }
    });
    let _ = a.job.out.send(Event::Done(Box::new(done)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_in_circles_is_noticed_and_a_normal_one_is_not() {
        let stops = |text: Vec<u32>| {
            let mut c = Circles::default();
            text.into_iter().position(|t| c.push(t))
        };
        // Words drawn from a small vocabulary, as in a table of numbers.
        let mut s = 7u32;
        let mut word = || {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            s >> 24
        };
        assert_eq!(stops((0..4000).map(|_| word()).collect()), None);
        // The same sentence again and again, with a number that changes now and then.
        let at = stops((0..4000).map(|i| if i % 97 == 0 { i } else { i % 24 }).collect()).unwrap();
        assert!(at < 600, "{at}");
    }
}
