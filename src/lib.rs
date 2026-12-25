mod bridge;

pub use blitz_dom::DocumentConfig;
pub use blitz_traits::net;
pub use bridge::Result;
pub use rquickjs;
pub use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
#[cfg(windows)]
pub use winit::platform::windows::{CornerPreference, WindowAttributesWindows};
pub type ScriptSetup = fn(&rquickjs::Ctx<'_>) -> Result<()>;

use std::{fs, path::PathBuf};

use anyrender_vello_cpu::VelloCpuWindowRenderer;
use blitz_dom::{BaseDocument, QualName, local_name, ns};
use blitz_html::HtmlDocument;
use blitz_shell::{BlitzApplication, BlitzShellProxy, WindowConfig, create_default_event_loop};
use blitz_traits::shell::Viewport;
use bridge::LumioDocument;
use serde::Deserialize;
use winit::window::WindowAttributes;

/// Register an uncompressed embedded TTF/OTF without copying it into the heap.
/// The executable mapping keeps these immutable bytes alive for every font user.
pub fn embedded_font_context(data: &'static [u8]) -> blitz_dom::FontContext {
    use parley::fontique::{Blob, Collection, CollectionOptions, GenericFamily, SourceCache};
    use std::sync::Arc;

    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    let fonts = collection.register_fonts(Blob::new(Arc::new(data)), None);
    for family in [
        GenericFamily::SansSerif,
        GenericFamily::Serif,
        GenericFamily::Monospace,
        GenericFamily::SystemUi,
    ] {
        collection.append_generic_families(family, fonts.iter().map(|(id, _)| *id));
    }
    blitz_dom::FontContext {
        collection,
        source_cache: SourceCache::new_shared(),
    }
}

const APP_FORMAT: u32 = 1;

#[derive(Deserialize)]
struct Manifest {
    format: u32,
    title: String,
    width: u32,
    height: u32,
}

struct App {
    window: Manifest,
    bundle: String,
    style: String,
}

impl App {
    fn load(directory: PathBuf) -> Result<Self> {
        let window: Manifest = serde_json::from_slice(&fs::read(directory.join("manifest.json"))?)?;
        if window.format != APP_FORMAT {
            return Err(format!("unsupported Lumio application format {}", window.format).into());
        }

        Ok(Self {
            window,
            bundle: fs::read_to_string(directory.join("main.js"))?,
            style: fs::read_to_string(directory.join("main.css"))?,
        })
    }

    fn document(&self, setup: ScriptSetup, mut config: DocumentConfig) -> Result<LumioDocument> {
        config.viewport.get_or_insert_with(|| Viewport {
            window_size: (self.window.width, self.window.height),
            ..Viewport::default()
        });
        let mut base: BaseDocument = HtmlDocument::from_html(
            "<!doctype html><html><head><meta charset=\"utf-8\"></head><body></body></html>",
            config,
        )
        .into_inner();

        if !self.style.is_empty() {
            let head = base.find_head_node().ok_or("missing head")?.id;
            {
                let mut mutator = base.mutate();
                let style = mutator.create_element(
                    QualName::new(None, ns!(html), local_name!("style")),
                    Vec::new(),
                );
                let css = mutator.create_text_node(&self.style);
                mutator.append_children(style, &[css]);
                mutator.append_children(head, &[style]);
            }
        }
        LumioDocument::new(base, &self.bundle, setup)
    }
}

pub fn run(setup: ScriptSetup) -> Result<()> {
    run_with_config(setup, DocumentConfig::default)
}

/// Launch Lumio with app-specific JavaScript bindings and document configuration.
pub fn run_with_config(setup: ScriptSetup, config: impl FnOnce() -> DocumentConfig) -> Result<()> {
    run_with_window(setup, config, |attributes| attributes)
}

pub fn run_with_window(
    setup: ScriptSetup,
    config: impl FnOnce() -> DocumentConfig,
    window: impl FnOnce(WindowAttributes) -> WindowAttributes,
) -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut directory = None;
    let mut check = false;
    let mut demo_check = false;
    let mut benchmark = false;
    #[cfg(feature = "demo")]
    let mut demo = None;

    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--app") => {
                directory = Some(PathBuf::from(
                    args.next().ok_or("--app requires a directory")?,
                ))
            }
            Some("--check") => check = true,
            Some("--demo-check") => demo_check = true,
            Some("--benchmark") => benchmark = true,
            Some("--help" | "-h") => {
                println!("Usage: lumio [--app <directory>] [--check]");
                return Ok(());
            }
            Some("--version") => {
                println!("Lumio {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            #[cfg(feature = "demo")]
            Some("react" | "vue") => demo = arg.into_string().ok(),
            _ => return Err(format!("unknown argument: {}", arg.to_string_lossy()).into()),
        }
    }

    #[cfg(feature = "demo")]
    let bundled = demo.as_deref().map(|framework| App {
        window: Manifest {
            format: APP_FORMAT,
            title: format!("Lumio · {framework}"),
            width: 800,
            height: 600,
        },
        bundle: if framework == "react" {
            include_str!("../frontend/dist/react.js")
        } else {
            include_str!("../frontend/dist/vue.js")
        }
        .to_owned(),
        style: include_str!("../frontend/style.css").to_owned(),
    });

    #[cfg(not(feature = "demo"))]
    let bundled: Option<App> = None;

    let app = match (directory, bundled) {
        (Some(directory), _) => App::load(directory)?,
        (None, Some(app)) => app,
        (None, None) => App::load(std::env::current_exe()?.with_file_name("app"))?,
    };

    let mut document = app.document(setup, config())?;
    drop((app.bundle, app.style));
    if check || demo_check {
        if demo_check {
            document.check()?;
        } else {
            document.check_mount()?;
        }
        println!("{} mounted successfully", app.window.title);
        return Ok(());
    }

    if benchmark {
        document.enable_benchmark();
    }

    let event_loop = create_default_event_loop();
    let (proxy, events) = BlitzShellProxy::new(event_loop.create_proxy());
    let mut application = BlitzApplication::new(proxy, events);
    let attributes = window(
        WindowAttributes::default()
            .with_title(app.window.title)
            .with_surface_size(LogicalSize::new(app.window.width, app.window.height)),
    );

    application.add_window(WindowConfig::with_attributes(
        Box::new(document),
        VelloCpuWindowRenderer::new(),
        attributes,
    ));
    event_loop.run_app(Box::new(application))?;
    Ok(())
}
