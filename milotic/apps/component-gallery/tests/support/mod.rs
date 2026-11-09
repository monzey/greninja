#![allow(dead_code)]
use component_gallery::{
    fonts::collect_fonts,
    gallery::{Gallery, Message},
};
use iced::{
    Element, Event, Rectangle, Size, Task, Theme,
    advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, renderer,
        widget::{Operation, Tree},
    },
};
use iced_test::{
    Emulator, Instruction, emulator, futures::futures::channel::mpsc, program::Program,
};
use std::{
    borrow::Cow,
    path::Path,
    sync::Once,
    time::{Duration, Instant},
};

pub fn settings() -> iced::Settings {
    let directory = std::env::var("MILOTIC_SANS_DIR").expect("Run tests from devenv shell");
    let mut data = Vec::new();
    collect_fonts(Path::new(&directory), &mut data).expect("Milotic fonts must be available");
    assert!(!data.is_empty(), "No Milotic fonts loaded");
    iced::Settings {
        default_font: iced::Font::with_name("Instrument Sans"),
        fonts: data.into_iter().map(Cow::Owned).collect(),
        ..Default::default()
    }
}

fn load_fonts() {
    static LOAD: Once = Once::new();
    LOAD.call_once(|| {
        use iced::advanced::renderer::Headless;
        let renderer = iced_test::futures::futures::executor::block_on(iced::Renderer::new(
            iced::Font::with_name("Instrument Sans"),
            16.into(),
            Some(
                std::env::var("ICED_TEST_BACKEND")
                    .as_deref()
                    .unwrap_or("tiny-skia"),
            ),
        ))
        .expect("Headless software renderer");
        assert_eq!(
            renderer.name(),
            std::env::var("ICED_TEST_BACKEND").unwrap_or_else(|_| "tiny-skia".into()),
            "Visual tests must use the requested backend"
        );
        let mut system = iced_test::renderer::graphics::text::font_system()
            .write()
            .unwrap();
        for font in settings().fonts {
            system.load_font(font);
        }
    });
}

pub struct TestProgram;
impl Program for TestProgram {
    type State = Gallery;
    type Message = Message;
    type Theme = Theme;
    type Renderer = iced::Renderer;
    type Executor = iced::executor::Default;
    fn name() -> &'static str {
        "milotic_headless"
    }
    fn settings(&self) -> iced::Settings {
        settings()
    }
    fn window(&self) -> Option<iced::window::Settings> {
        None
    }
    fn boot(&self) -> (Gallery, Task<Message>) {
        (Gallery::default(), Task::none())
    }
    fn update(&self, state: &mut Gallery, message: Message) -> Task<Message> {
        state.update(message)
    }
    fn view<'a>(&self, state: &'a Gallery, _: iced::window::Id) -> Element<'a, Message> {
        Element::new(ForwardEvents(state.view()))
    }
    fn theme(&self, state: &Gallery, _: iced::window::Id) -> Option<Theme> {
        Some(state.theme())
    }
}

// iced_test 0.14 does not broadcast input to event subscriptions. Forward the same
// raw events as main.rs's listen_with, while keeping tasks and widget state real.
struct ForwardEvents<'a>(Element<'a, Message>);
impl Widget<Message, Theme, iced::Renderer> for ForwardEvents<'_> {
    fn size(&self) -> Size<iced::Length> {
        self.0.as_widget().size()
    }
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        self.0.as_widget().tag()
    }
    fn state(&self) -> iced::advanced::widget::tree::State {
        self.0.as_widget().state()
    }
    fn children(&self) -> Vec<Tree> {
        self.0.as_widget().children()
    }
    fn diff(&self, tree: &mut Tree) {
        self.0.as_widget().diff(tree);
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        r: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.0.as_widget_mut().layout(tree, r, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        l: Layout<'_>,
        r: &iced::Renderer,
        op: &mut dyn Operation,
    ) {
        self.0.as_widget_mut().operate(tree, l, r, op);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        e: &Event,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        r: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.0
            .as_widget_mut()
            .update(tree, e, l, cursor, r, clipboard, shell, viewport);
        if !matches!(e, Event::Window(iced::window::Event::RedrawRequested(_))) {
            shell.publish(Message::Event(e.clone()));
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.0
            .as_widget()
            .draw(tree, r, theme, style, l, cursor, viewport);
    }
}

pub struct Recipe {
    emulator: Emulator<TestProgram>,
    receiver: mpsc::Receiver<emulator::Event<TestProgram>>,
    size: Size,
}
impl Recipe {
    pub fn new(size: Size) -> Self {
        load_fonts();
        let (sender, receiver) = mpsc::channel(100);
        let emulator = Emulator::new(sender, &TestProgram, emulator::Mode::Zen, size);
        let mut recipe = Self {
            emulator,
            receiver,
            size,
        };
        recipe.ready();
        recipe.emulator.update(
            &TestProgram,
            Message::Event(Event::Window(iced::window::Event::Resized(size))),
        );
        recipe
    }
    fn ready(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match self.receiver.try_recv() {
                Ok(emulator::Event::Action(action)) => self.emulator.perform(&TestProgram, action),
                Ok(emulator::Event::Ready) => return,
                Ok(emulator::Event::Failed(step)) => panic!("Headless E2E failed: {step}"),
                _ => {
                    assert!(Instant::now() < deadline, "Headless runtime timed out");
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
    pub fn step(&mut self, instruction: &str) {
        self.emulator.run(
            &TestProgram,
            Instruction::parse(instruction).expect("Valid test instruction"),
        );
        self.ready();
    }
    pub fn type_text(&mut self, text: &str) {
        // 0.14 batches one instruction's messages before rebuilding the editor.
        for c in text.chars() {
            self.step(&format!("type \"{c}\""));
        }
    }
    pub fn configure(&mut self, message: Message) {
        self.emulator.update(&TestProgram, message);
    }
    pub fn screenshot(&mut self, scale: f32) -> iced::window::Screenshot {
        let theme = self.emulator.theme(&TestProgram).unwrap();
        self.emulator.screenshot(&TestProgram, &theme, scale)
    }
    // shortcut: id lookup rebuilds an unscrolled view; use it only before scrolling.
    pub fn click_at(&mut self, id: &str, fraction: f32) {
        let point = {
            let mut ui = iced_test::Simulator::with_size(
                settings(),
                self.size,
                self.emulator.view(&TestProgram),
            );
            let target = ui
                .find(iced_test::selector::id(id.to_owned()))
                .expect("Widget id exists");
            let bounds = target.visible_bounds().expect("Target is visible");
            iced::Point::new(bounds.x + bounds.width * fraction, bounds.center_y())
        };
        self.emulator.run(
            &TestProgram,
            Instruction::Interact(iced_test::instruction::Interaction::Mouse(
                iced_test::instruction::Mouse::Click {
                    button: iced::mouse::Button::Left,
                    target: Some(iced_test::instruction::Target::Point(point)),
                },
            )),
        );
        self.ready();
    }
    pub fn finish(self) -> Gallery {
        self.emulator.into_state().0
    }
}

// Process isolation fixes the renderer and disconnects display/portal access without
// mutating process-wide environment variables while Rust tests run in parallel.
pub fn isolated(test: &str) -> bool {
    isolated_backend(test, "tiny-skia")
}

pub fn isolated_backend(test: &str, backend: &str) -> bool {
    if std::env::var("MILOTIC_HEADLESS_WORKER").as_deref() == Ok(test) {
        return false;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--include-ignored", "--nocapture"])
        .env("MILOTIC_HEADLESS_WORKER", test)
        .env("ICED_TEST_BACKEND", backend)
        .env(
            "WGPU_BACKEND",
            if backend == "wgpu" { "vulkan" } else { "" },
        )
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .status()
        .expect("Start isolated headless test");
    assert!(status.success(), "Isolated headless test failed: {test}");
    true
}
