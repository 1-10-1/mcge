use std::{
    fmt,
    fs::{self, OpenOptions},
    io::IsTerminal,
    time::Instant,
};

use anyhow::{Context, Result};
use tracing::{
    field::{Field, Visit},
    Event, Level, Subscriber,
};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{
    fmt::{
        self as tracing_fmt,
        format::{FormatEvent, FormatFields, Writer},
        FmtContext,
    },
    layer::SubscriberExt,
    registry::LookupSpan,
    util::SubscriberInitExt,
    EnvFilter,
};

#[derive(Debug)]
pub struct LoggerGuard {
    _file_guard: WorkerGuard,
}

#[derive(Clone)]
struct EngineFormatter {
    started_at: Instant,
}

#[derive(Default)]
struct EventFields {
    message: Option<String>,
    fields: Vec<(String, String)>,
}

impl Visit for EventFields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.message = Some(format!("{value:?}"));
        } else {
            self.fields.push((field.name().to_owned(), format!("{value:?}")));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = Some(value.to_owned());
        } else {
            self.fields.push((field.name().to_owned(), value.to_owned()));
        }
    }
}

impl<S, N> FormatEvent<S, N> for EngineFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        _ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let metadata = event.metadata();

        let (label, color) = match *metadata.level() {
            Level::TRACE => ("TRACE", "\x1b[90m"),
            Level::DEBUG => ("DEBUG", "\x1b[34m"),
            Level::INFO => ("INFO", "\x1b[32m"),
            Level::WARN => ("WARN", "\x1b[33m"),
            Level::ERROR => ("ERROR", "\x1b[31;1m"),
        };

        if writer.has_ansi_escapes() {
            write!(writer, "{color}[{label}]\x1b[0m")?;
        } else {
            write!(writer, "[{label}]")?;
        }

        write!(writer, " [{}ms]", self.started_at.elapsed().as_millis())?;

        if cfg!(debug_assertions) {
            let file = metadata.file().unwrap_or("<unknown>");

            let line = metadata
                .line()
                .map_or_else(|| "?".to_owned(), |line| line.to_string());

            write!(writer, " {file}:{line} {}", metadata.target())?;
        }

        let mut fields = EventFields::default();

        event.record(&mut fields);

        if let Some(message) = fields.message {
            write!(writer, "\n-> {message}")?;
        }

        for (name, value) in fields.fields {
            write!(writer, "\n   {name}: {value}")?;
        }

        writeln!(writer, "\n")
    }
}

pub fn init() -> Result<LoggerGuard> {
    let directory = std::env::current_dir()
        .context("get current directory for logs")?
        .join("logs");

    fs::create_dir_all(&directory).context("create log directory")?;

    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(directory.join("origin.log"))
        .context("open log file")?;

    let formatter = EngineFormatter { started_at: Instant::now() };

    let stdout = tracing_fmt::layer()
        .with_writer(std::io::stdout)
        .with_ansi(std::io::stdout().is_terminal())
        .event_format(formatter.clone());

    let (writer, guard) = tracing_appender::non_blocking(file);

    let file = tracing_fmt::layer()
        .with_writer(writer)
        .with_ansi(false)
        .event_format(formatter);

    let default = if cfg!(debug_assertions) {
        "trace"
    } else {
        "info"
    };

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(default));

    tracing_subscriber::registry()
        .with(filter)
        .with(stdout)
        .with(file)
        .try_init()
        .context("initialize tracing subscriber")?;

    Ok(LoggerGuard { _file_guard: guard })
}
