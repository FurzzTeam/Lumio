mod bridge;

use std::{fs, path::PathBuf};

use anyrender_vello_cpu::VelloCpuWindowRenderer;
use blitz_dom::{BaseDocument, DocumentConfig, QualName, local_name, ns};
use blitz_html::HtmlDocument;
use blitz_shell::{BlitzApplication, BlitzShellProxy, WindowConfig, create_default_event_loop};
use bridge::{LumioDocument, Result};
use serde::Deserialize;
use winit::{dpi::LogicalSize, window::WindowAttributes};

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

    fn document(&self) -> Result<LumioDocument> {
        let mut base: BaseDocument = HtmlDocument::from_html(
            "<!doctype html><html><head><meta charset=\"utf-8\"></head><body></body></html>",
            DocumentConfig::default(),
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
        LumioDocument::new(base, &self.bundle)
    }
}

fn main() -> Result<()> {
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

    let mut document = app.document()?;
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
    let attributes = WindowAttributes::default()
        .with_title(app.window.title)
        .with_surface_size(LogicalSize::new(app.window.width, app.window.height));

    application.add_window(WindowConfig::with_attributes(
        Box::new(document),
        VelloCpuWindowRenderer::new(),
        attributes,
    ));
    event_loop.run_app(Box::new(application))?;
    Ok(())
}
