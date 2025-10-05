use opentelemetry::{
    global::{self},
    trace::TracerProvider,
};
use opentelemetry_otlp::{Protocol, WithExportConfig as _};
use opentelemetry_sdk::Resource;
use rand::{Rng, rng};
use tracing_subscriber::{
    EnvFilter,
    field::RecordFields,
    fmt::{self, FormatFields, format::Writer},
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

pub fn init_observability(
    service_name: &'static str,
    sensitive_fields: &'static [&'static str],
) {
    init_tracing_provider(service_name, sensitive_fields);
    if tastella_settings::SETTINGS.enabled_metric_provider {
        init_metric_provider(service_name)
    };
}

fn init_metric_provider(service_name: &'static str) {
    let exporter = opentelemetry_otlp::MetricExporter::builder()
        .with_tonic()
        .with_protocol(Protocol::Grpc)
        .with_timeout(Duration::from_secs(3))
        .build()
        .expect("Failed to instantiate metric exporter");

    let metric_resource = Resource::builder_empty()
        .with_service_name(service_name)
        .build();

    let provider = opentelemetry_sdk::metrics::SdkMeterProvider::builder()
        .with_periodic_exporter(exporter)
        .with_resource(metric_resource)
        .build();

    global::set_meter_provider(provider.clone());
}

fn init_tracing_provider(
    tracer_name: &'static str,
    sensitive_fields: &'static [&'static str],
) {
    let otlp_exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_protocol(Protocol::Grpc)
        .with_timeout(Duration::from_secs(3))
        .build()
        .expect("Failed to instantiate OTLP exporter.");

    let tracer_resource = Resource::builder().with_service_name(tracer_name).build();

    let tracer_provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
        .with_resource(tracer_resource)
        .with_batch_exporter(otlp_exporter)
        .build();

    let tracer = tracer_provider.tracer(tracer_name);

    global::set_tracer_provider(tracer_provider.clone());

    let opentelemetry = tracing_opentelemetry::layer().with_tracer(tracer);

    let logger = fmt::Layer::default()
        .with_level(true)
        .with_file(true)
        .with_line_number(true)
        .with_thread_names(true)
        .fmt_fields(RedactingFields {
            sensitive_fields: Arc::from(sensitive_fields),
        });

    tracing_subscriber::registry()
        .with(EnvFilter::from_default_env())
        .with(opentelemetry)
        .with(logger)
        .try_init()
        .expect("Failed to instantiated the tracing_subscriber registry");
}

pub fn init_tracing_for_test() {
    let _ = std::panic::catch_unwind(|| {
        tracing_subscriber::fmt()
            .with_env_filter("info")
            .with_test_writer()
            .init();
    });
}

pub fn tracing_test_wrapper<T>(f: impl FnOnce() -> T) {
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_line_number(true)
        .with_file(true)
        .with_span_events(tracing_subscriber::fmt::format::FmtSpan::CLOSE)
        .finish();

    tracing::subscriber::with_default(subscriber, f);
}

pub struct RedactingFields {
    pub sensitive_fields: Arc<[&'static str]>,
}

impl<'writer> FormatFields<'writer> for RedactingFields {
    fn format_fields<R: RecordFields>(
        &self,
        mut writer: Writer<'writer>,
        fields: R,
    ) -> std::fmt::Result {
        let mut visitor = MaskVisitor {
            output: Vec::new(),
            sensitive_fields: &self.sensitive_fields,
        };
        fields.record(&mut visitor);

        let mut message = None;
        let mut log_id = None;
        let mut writed = String::from("");

        for (i, (k, v)) in visitor.output.iter().enumerate() {
            if k.eq(&"message".to_string()) {
                message = Some(v);
            } else if k.eq(&"LogID".to_string())
                || k.eq(&"log_id".to_string())
                || k.eq(&"logId".to_string())
            {
                log_id = Some(v);
            } else {
                if i > 0 {
                    writed.push(' ');
                }
                writed.push_str(format!("{}={}", k, v).as_str());
            }
        }

        if let Some(log_id) = log_id {
            write!(writer, "[\x1b[36m{}\x1b[0m]", log_id)?;

            if message.is_some() {
                write!(writer, " ")?;
            }
        }

        if let Some(message) = message {
            write!(writer, "{{ {} }}", message)?;
        }

        write!(writer, "{}", writed)?;

        Ok(())
    }

    fn add_fields(
        &self,
        current: &'writer mut fmt::FormattedFields<Self>,
        fields: &span::Record<'_>,
    ) -> std::fmt::Result {
        if !current.fields.is_empty() {
            current.fields.push(' ');
        }
        self.format_fields(current.as_writer(), fields)
    }
}

use std::{sync::Arc, time::Duration};
use tracing::field::Visit;
use tracing::{field::Field, span};

struct MaskVisitor<'a> {
    output: Vec<(String, String)>,
    sensitive_fields: &'a [&'a str],
}

impl Visit for MaskVisitor<'_> {
    fn record_debug(
        &mut self,
        field: &Field,
        value: &dyn std::fmt::Debug,
    ) {
        if self.sensitive_fields.contains(&field.name()) {
            let lowercased_fieldname = &field.name().to_lowercase();

            if lowercased_fieldname.eq(&"password".to_string()) {
                self.output
                    .push((field.name().to_string(), MaskData::password_mask()));
            } else if lowercased_fieldname.eq(&"username".to_string()) {
                self.output.push((
                    field.name().to_string(),
                    MaskData::username_mask(format!("{:?}", value).as_str()),
                ));
            } else if lowercased_fieldname.eq(&"mobile_number") {
                self.output.push((
                    field.name().to_string(),
                    MaskData::phone_mask(format!("{:?}", value).as_str()),
                ));
            } else {
                self.output
                    .push((field.name().to_string(), "[REDACTED]".to_string()));
            }
        } else {
            let formatted = format!("{:?}", value);
            self.output.push((field.name().to_string(), formatted));
        }
    }
}

pub struct MaskData;

impl MaskData {
    pub fn password_mask() -> String {
        String::from("*****")
    }

    pub fn username_mask(username: &str) -> String {
        let hashed_user: Vec<String> = username
            .split(' ')
            .map(|word| {
                let prefix = &word[..std::cmp::min(3, word.len())];
                format!("{}***", prefix)
            })
            .collect();

        hashed_user.join(" ")
    }

    pub fn email_mask(email: &str) -> String {
        if let Some((first_part, domain)) = email.split_once('@') {
            let masked_user = mask_segment(first_part);
            let masked_domain = mask_segment(domain);
            format!("{}@{}", masked_user, masked_domain)
        } else {
            "***@***".to_string()
        }
    }

    pub fn phone_mask(msisdn: &str) -> String {
        if msisdn.len() > 5 {
            let first_part = &msisdn[..3];
            let last_part = &msisdn[msisdn.len() - 3..];
            format!("{}***{}", first_part, last_part)
        } else {
            "***".to_string()
        }
    }
}

fn mask_segment(segment: &str) -> String {
    let mut rng = rng();
    let len = segment.len();

    // decide how many chars to reveal and where
    let reveal_front = rng.random_range(1..=2.min(len));
    let reveal_back = rng.random_range(1..=2.min(len - reveal_front));

    // how many stars to insert in between (at least 4)
    let star_count = (len.saturating_sub(reveal_front + reveal_back)).max(4);

    let start = &segment[..reveal_front.min(len)];
    let end = &segment[len.saturating_sub(reveal_back)..];

    format!("{}{}{}", start, "*".repeat(star_count), end)
}
