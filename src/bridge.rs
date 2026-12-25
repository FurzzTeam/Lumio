use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    task::{Context as TaskContext, Waker},
    time::{Duration, Instant},
};

use blitz_dom::{
    BaseDocument, DocGuard, DocGuardMut, Document, EventDriver, EventHandler, LocalName, NodeId,
    QualName, ScrollBehavior, ns,
};
use blitz_traits::events::{
    BlitzImeEvent, BlitzPointerEvent, BlitzPointerId, DomEvent, DomEventData, EventDispatchSource,
    EventState, MouseEventButton, MouseEventButtons, PointerCoords, UiEvent, UiEventData,
};
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde::{Deserialize, Serialize};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Mutation {
    Create {
        id: u32,
        tag: Option<String>,
        text: String,
    },
    Insert {
        id: u32,
        parent: u32,
        before: Option<u32>,
    },
    Remove {
        id: u32,
    },
    Text {
        id: u32,
        text: String,
    },
    Attr {
        id: u32,
        name: String,
        value: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "command", content = "value", rename_all = "snake_case")]
enum WindowCommand {
    SetTitle(String),
    CopyText(String),
    Chrome(String),
}

#[derive(Serialize)]
struct HostEvent<'a> {
    name: &'a str,
    ids: Vec<u32>,
    value: Option<&'a str>,
    key: Option<String>,
    composing: bool,
    cancelable: bool,
}

struct Script {
    context: Context,
}

impl Script {
    fn new(bundle: &str, setup: crate::ScriptSetup) -> Result<Self> {
        let runtime = Runtime::new()?;
        runtime.set_memory_limit(32_000_000);

        let context = Context::full(&runtime)?;
        context.with(|ctx| -> Result<()> {
            ctx.globals().set(
                "__lumioLog",
                Function::new(ctx.clone(), |message: rquickjs::Coerced<String>| {
                    eprintln!("{}", message.0);
                })?,
            )?;
            setup(&ctx)?;
            ctx.eval::<(), _>(bundle)
                .catch(&ctx)
                .map_err(|error| error.to_string())?;
            Ok(())
        })?;
        Ok(Self { context })
    }

    fn dispatch(&self, event: HostEvent<'_>) -> Result<bool> {
        let payload = serde_json::to_string(&event)?;
        self.context.with(|ctx| -> Result<bool> {
            let dispatch: Function = ctx.globals().get("__lumioDispatch")?;
            Ok(dispatch
                .call((payload,))
                .catch(&ctx)
                .map_err(|error| error.to_string())?)
        })
    }

    fn window_commands(&self) -> Result<Vec<WindowCommand>> {
        self.context.with(|ctx| -> Result<_> {
            let take: Function = ctx.globals().get("__lumioTakeWindowCommands")?;
            let payload: String = take
                .call(())
                .catch(&ctx)
                .map_err(|error| error.to_string())?;
            Ok(serde_json::from_str(&payload)?)
        })
    }

    fn advance(&self) -> Result<(Vec<Mutation>, Option<Duration>)> {
        self.context.with(|ctx| -> Result<_> {
            let run_timers: Function = ctx.globals().get("__lumioRunTimers")?;
            run_timers
                .call::<_, ()>(())
                .catch(&ctx)
                .map_err(|error| error.to_string())?;
            ctx.drain_jobs().map_err(|error| error.to_string())?;
            let mutations: Function = ctx.globals().get("__lumioMutations")?;
            let batch: String = mutations
                .call(())
                .catch(&ctx)
                .map_err(|error| error.to_string())?;
            let batch = if batch.is_empty() {
                Vec::new()
            } else {
                serde_json::from_str(&batch)?
            };
            let next_timer: Function = ctx.globals().get("__lumioNextTimer")?;
            let millis: i32 = next_timer.call(())?;
            let delay = (millis >= 0).then(|| Duration::from_millis(millis as u64));
            Ok((batch, delay))
        })
    }
}

#[derive(Default)]
struct TimerWake {
    sender: Option<Sender<Option<(Instant, Waker)>>>,
}

impl TimerWake {
    fn schedule(&mut self, delay: Option<Duration>, waker: &Waker) {
        if self.sender.is_none() && delay.is_none() {
            return;
        }
        let sender = self.sender.get_or_insert_with(|| {
            let (sender, receiver) = channel();
            std::thread::spawn(move || timer_loop(receiver));
            sender
        });
        let _ = sender.send(delay.map(|delay| (Instant::now() + delay, waker.clone())));
    }
}

fn timer_loop(receiver: Receiver<Option<(Instant, Waker)>>) {
    let mut pending: Option<(Instant, Waker)> = None;
    loop {
        pending = match pending {
            Some((deadline, waker)) => {
                match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(next) => next,
                    Err(RecvTimeoutError::Timeout) => {
                        waker.wake();
                        None
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            None => match receiver.recv() {
                Ok(next) => next,
                Err(_) => return,
            },
        };
    }
}

struct Benchmark {
    deadline: Instant,
    step: u8,
}

pub struct LumioDocument {
    base: BaseDocument,
    script: Script,
    native_ids: HashMap<u32, NodeId>,
    script_ids: HashMap<NodeId, u32>,
    timer_wake: TimerWake,
    benchmark: Option<Benchmark>,
}

impl LumioDocument {
    pub fn new(base: BaseDocument, bundle: &str, setup: crate::ScriptSetup) -> Result<Self> {
        let root = base.find_body_node().ok_or("missing body")?.id;
        let mut document = Self {
            base,
            script: Script::new(bundle, setup)?,
            native_ids: HashMap::from([(0, root)]),
            script_ids: HashMap::from([(root, 0)]),
            timer_wake: TimerWake::default(),
            benchmark: None,
        };
        document.advance(None)?;
        Ok(document)
    }

    fn advance(&mut self, waker: Option<&Waker>) -> Result<bool> {
        let (batch, mut delay) = self.script.advance()?;
        if let Some(benchmark) = &self.benchmark {
            let remaining = benchmark.deadline.saturating_duration_since(Instant::now());
            delay = Some(delay.map_or(remaining, |delay| delay.min(remaining)));
        }
        if let Some(waker) = waker {
            self.timer_wake.schedule(delay, waker);
            self.apply_window_commands()?;
        } else if delay.is_some() {
            self.base.shell_provider.request_redraw();
        }
        let changed = !batch.is_empty();
        let mut dom = self.base.mutate();
        for mutation in batch {
            match mutation {
                Mutation::Create { id, tag, text } => {
                    let node = match tag.as_deref() {
                        Some("#comment") => dom.create_comment_node(&text),
                        Some(tag) => dom.create_element(
                            QualName::new(None, ns!(html), LocalName::from(tag)),
                            Vec::new(),
                        ),
                        None => dom.create_text_node(&text),
                    };
                    self.native_ids.insert(id, node);
                    self.script_ids.insert(node, id);
                }
                Mutation::Insert { id, parent, before } => {
                    let node = self.native_ids[&id];
                    if let Some(before) = before {
                        dom.insert_nodes_before(self.native_ids[&before], &[node]);
                    } else {
                        dom.append_children(self.native_ids[&parent], &[node]);
                    }
                }
                Mutation::Remove { id } => {
                    let node = self.native_ids[&id];
                    dom.remove_and_drop_node_with(node, &mut |removed| {
                        if let Some(id) = self.script_ids.remove(&removed) {
                            self.native_ids.remove(&id);
                        }
                    });
                }
                Mutation::Text { id, text } => dom.set_node_text(self.native_ids[&id], &text),
                Mutation::Attr { id, name, value } => {
                    let name = QualName::new(None, ns!(), LocalName::from(name.as_str()));
                    if let Some(value) = value {
                        dom.set_attribute(self.native_ids[&id], name, &value);
                    } else {
                        dom.clear_attribute(self.native_ids[&id], name);
                    }
                }
            }
        }
        Ok(changed)
    }

    fn apply_window_commands(&self) -> Result<()> {
        let window = &self.base.shell_provider;
        for command in self.script.window_commands()? {
            match command {
                WindowCommand::SetTitle(title) => window.set_window_title(title),
                WindowCommand::CopyText(text) => {
                    let _ = window.set_clipboard_text(text);
                }
                WindowCommand::Chrome(command) => match command.as_str() {
                    "close" => window.request_window_close(),
                    "minimize" => window.set_window_minimized(true),
                    "maximize" => window.set_window_maximized(!window.is_window_maximized()),
                    "drag" => window.drag_window(),
                    _ => {}
                },
            }
        }
        Ok(())
    }

    pub fn enable_benchmark(&mut self) {
        self.benchmark = Some(Benchmark {
            deadline: Instant::now() + Duration::from_secs(3),
            step: 0,
        });
    }

    fn benchmark_step(&mut self) -> Result<bool> {
        let Some(mut benchmark) = self.benchmark.take() else {
            return Ok(false);
        };
        if Instant::now() < benchmark.deadline {
            self.benchmark = Some(benchmark);
            return Ok(false);
        }
        let list = self
            .base
            .get_fragment_target("tasks")
            .ok_or("missing list")?;
        if benchmark.step == 0 {
            let input = self
                .base
                .get_fragment_target("new-task")
                .ok_or("missing input")?;
            let add = self
                .base
                .get_fragment_target("add-task")
                .ok_or("missing add button")?;
            let load = self
                .base
                .get_fragment_target("load-sample")
                .ok_or("missing sample button")?;
            self.commit_text(input, "中文基准测试")?;
            self.click(add)?;
            self.click(load)?;
            if self.task_rows(list).len() != 1000 {
                return Err("the benchmark did not render 1,000 rows".into());
            }
            println!("benchmark loaded");
        } else if benchmark.step <= 20 {
            self.base
                .scroll_by(list, 0.0, 180.0, ScrollBehavior::Instant);
            if self
                .base
                .get_node(list)
                .is_none_or(|node| node.scroll_offset().y <= 0.0)
            {
                return Err("the benchmark list did not scroll".into());
            }
        } else {
            println!("benchmark finished");
            return Ok(false);
        }
        benchmark.step += 1;
        benchmark.deadline = Instant::now() + Duration::from_millis(150);
        self.benchmark = Some(benchmark);
        Ok(true)
    }

    pub fn check_mount(&mut self) -> Result<()> {
        self.base.resolve_at_time_origin();
        let root = self.native_ids[&0];
        let children = self.base.mutate().child_ids(root);
        if !children.into_iter().any(|id| {
            self.base
                .get_client_bounding_rect(id)
                .is_some_and(|rect| rect.width > 0.0 && rect.height > 0.0)
        }) {
            return Err("the app did not mount a visible root".into());
        }
        Ok(())
    }

    pub fn check(&mut self) -> Result<()> {
        self.base.resolve_at_time_origin();
        let input = self
            .base
            .get_fragment_target("new-task")
            .ok_or("missing input")?;
        let add = self
            .base
            .get_fragment_target("add-task")
            .ok_or("missing add button")?;
        let load = self
            .base
            .get_fragment_target("load-sample")
            .ok_or("missing sample button")?;
        let list = self
            .base
            .get_fragment_target("tasks")
            .ok_or("missing list")?;
        if self
            .base
            .get_client_bounding_rect(input)
            .is_none_or(|rect| rect.width <= 0.0)
        {
            return Err("input has no layout".into());
        }

        self.commit_text(input, "中文待办")?;
        self.click(add)?;
        let rows = self.task_rows(list);
        if rows.len() != 4 {
            return Err(format!("expected four tasks after adding, got {}", rows.len()).into());
        }

        let row = rows[3];
        let buttons = self.base.mutate().child_ids(row);
        self.click(buttons[0])?;
        let button = self
            .base
            .get_node(buttons[0])
            .and_then(|node| node.element_data());
        if button.and_then(|button| button.attr(LocalName::from("aria-pressed"))) != Some("true") {
            return Err("task did not toggle".into());
        }
        self.click(buttons[1])?;
        if self.task_rows(list).len() != 3 {
            return Err("task did not get removed".into());
        }

        self.click(load)?;
        if self.task_rows(list).len() != 1000 {
            return Err("the 1,000-row workload did not render".into());
        }
        self.base.resolve_at_time_origin();
        Ok(())
    }

    fn task_rows(&mut self, list: NodeId) -> Vec<NodeId> {
        let children = self.base.mutate().child_ids(list);
        children
            .into_iter()
            .filter(|id| {
                self.base
                    .get_node(*id)
                    .and_then(|node| node.element_data())
                    .is_some_and(|element| element.name.local == blitz_dom::local_name!("li"))
            })
            .collect()
    }

    fn commit_text(&mut self, target: NodeId, text: &str) -> Result<()> {
        if self.base.get_focussed_node_id() != Some(target) && !self.base.set_focus_to(target) {
            return Err("cannot focus the text input".into());
        }
        self.handle_ui_event(UiEvent::untimed(UiEventData::Ime(BlitzImeEvent::Commit(
            text.to_owned(),
        ))));
        Ok(())
    }

    fn click(&mut self, target: NodeId) -> Result<()> {
        let pointer = BlitzPointerEvent {
            id: BlitzPointerId::MOUSE,
            is_primary: true,
            coords: PointerCoords {
                page_x: 0.0,
                page_y: 0.0,
                screen_x: 0.0,
                screen_y: 0.0,
                client_x: 0.0,
                client_y: 0.0,
            },
            button: Default::default(),
            buttons: MouseEventButtons::empty(),
            mods: Default::default(),
            details: Default::default(),
            element: Default::default(),
            active_pointers: Default::default(),
        };
        let event = DomEvent::new(
            target,
            DomEventData::Click(pointer),
            EventDispatchSource::Script,
            self.base.frame_time(),
        );
        let handler = ScriptEvents {
            script: &self.script,
            ids: &self.script_ids,
        };
        EventDriver::new(&mut self.base, handler).handle_dom_event(event);
        self.advance(None)?;
        Ok(())
    }
}

impl Document for LumioDocument {
    fn inner(&self) -> DocGuard<'_> {
        DocGuard::Ref(&self.base)
    }

    fn inner_mut(&mut self) -> DocGuardMut<'_> {
        DocGuardMut::Ref(&mut self.base)
    }

    fn handle_ui_event(&mut self, event: UiEvent) {
        let handler = ScriptEvents {
            script: &self.script,
            ids: &self.script_ids,
        };
        EventDriver::new(&mut self.base, handler).handle_ui_event(event);
        if let Err(error) = self
            .advance(None)
            .and_then(|_| self.apply_window_commands())
        {
            eprintln!("Lumio UI update: {error}");
        }
    }

    fn poll(&mut self, context: Option<TaskContext>) -> bool {
        let pending = self.base.has_pending_events();
        if pending {
            let handler = ScriptEvents {
                script: &self.script,
                ids: &self.script_ids,
            };
            EventDriver::new(&mut self.base, handler).flush_pending_events();
        }
        let benchmark_changed = match self.benchmark_step() {
            Ok(changed) => changed,
            Err(error) => {
                eprintln!("Lumio benchmark: {error}");
                false
            }
        };
        match self.advance(context.as_ref().map(TaskContext::waker)) {
            Ok(changed) => pending || changed || benchmark_changed,
            Err(error) => {
                eprintln!("Lumio UI update: {error}");
                pending
            }
        }
    }
}

struct ScriptEvents<'a> {
    script: &'a Script,
    ids: &'a HashMap<NodeId, u32>,
}

impl EventHandler for ScriptEvents<'_> {
    fn handle_event(
        &mut self,
        chain: &[NodeId],
        event: &mut DomEvent,
        _document: &mut dyn Document,
        state: &mut EventState,
    ) {
        let (value, key, composing) = match &event.data {
            DomEventData::Input(event) => (Some(event.value.as_str()), None, false),
            DomEventData::KeyDown(event) => (None, Some(event.key.to_string()), event.is_composing),
            DomEventData::Click(_) | DomEventData::DoubleClick(_) => (None, None, false),
            DomEventData::PointerDown(event) if event.button == MouseEventButton::Main => {
                (None, None, false)
            }
            _ => return,
        };
        let ids = chain
            .iter()
            .filter_map(|id| self.ids.get(id).copied())
            .collect();
        let event = HostEvent {
            name: event.name(),
            ids,
            value,
            key,
            composing,
            cancelable: event.cancelable,
        };
        match self.script.dispatch(event) {
            Ok(true) => state.prevent_default(),
            Ok(false) => {}
            Err(error) => eprintln!("Lumio UI event: {error}"),
        }
    }
}
