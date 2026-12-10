//! PDF output through an embedded Typst: a Typst `World` over virtual roots, the font set, and
//! the composition of `main.typ` from the theme template, the document values and the body.

mod diag;
mod fonts;
mod main_typ;
mod world;

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_theme::{Roots, TemplateInputs, Theme};
use typst::foundations::Datetime;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandards, Timestamp};

pub use fonts::FontSet;

use world::PuzzleWorld;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PdfStandard {
    A2b,
    A3b,
}

#[derive(Debug)]
pub struct PdfJob<'a> {
    /// Typst markup appended to the template call.
    pub body: &'a str,
    pub inputs: &'a TemplateInputs,
    pub theme: &'a Theme,
    pub fonts: &'a FontSet,
    pub roots: Roots<'a>,
    pub standard: Option<PdfStandard>,
    /// Creation time as Unix seconds. `None` is the current time. The caller reads
    /// `SOURCE_DATE_EPOCH`; this crate reads no environment variables.
    pub timestamp: Option<i64>,
}

#[derive(Debug)]
pub struct Pdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
    /// The composed `main.typ`.
    pub main: String,
    /// Typst warnings (`W_PDF_COMPILE`).
    pub warnings: Diagnostics,
}

/// The text of `main.typ` for this job. Public so that a caller can keep it for diagnostics
/// that point into it, even when [`render`] fails.
pub fn compose(job: &PdfJob) -> String {
    main_typ::compose(job)
}

pub fn render(job: &PdfJob) -> Result<Pdf, Diagnostics> {
    job.inputs.check(job.theme)?;

    let missing: Diagnostics = job
        .inputs
        .fonts
        .all()
        .iter()
        .filter(|name| !job.fonts.has_family(name))
        .map(|name| job.fonts.missing(name))
        .collect();
    if !missing.is_empty() {
        return Err(missing);
    }

    if let Some(logo) = job.inputs.logo.as_deref().filter(|l| !l.is_empty()) {
        let path = job.roots.workspace.join(logo.trim_start_matches('/'));
        if !path.is_file() {
            return Err(Diagnostic::new(
                codes::E_PDF_COMPILE,
                format!("logo not found: {}", path.display()),
            )
            .into());
        }
    }

    let main = compose(job);
    let now = datetime(job.timestamp)?;
    let world = PuzzleWorld::new(
        job.theme,
        job.fonts,
        job.roots,
        main.clone(),
        [
            job.inputs.colors.highlight_theme(),
            job.inputs.colors.highlight_theme_dark(),
        ],
        now,
    );

    let to_diagnostics = |errors: &[typst::diag::SourceDiagnostic]| -> Diagnostics {
        errors.iter().map(|e| diag::convert(&world, e)).collect()
    };

    let warned = typst::compile::<PagedDocument>(&world);
    let warnings = to_diagnostics(&warned.warnings);
    let document = warned.output.map_err(|errors| to_diagnostics(&errors))?;

    let standards = match job.standard {
        None => PdfStandards::default(),
        Some(s) => {
            let standard = match s {
                PdfStandard::A2b => typst_pdf::PdfStandard::A_2b,
                PdfStandard::A3b => typst_pdf::PdfStandard::A_3b,
            };
            PdfStandards::new(&[standard]).map_err(|e| {
                Diagnostics::from(Diagnostic::new(
                    codes::E_PDF_COMPILE,
                    e.message().to_string(),
                ))
            })?
        }
    };
    let options = PdfOptions {
        timestamp: Some(Timestamp::new_utc(now)),
        standards,
        ..Default::default()
    };
    let bytes = typst_pdf::pdf(&document, &options).map_err(|errors| to_diagnostics(&errors))?;
    comemo::evict(10);

    Ok(Pdf {
        bytes,
        pages: document.pages().len(),
        main,
        warnings,
    })
}

/// The job's clock: whole seconds, UTC.
fn datetime(timestamp: Option<i64>) -> Result<Datetime, Diagnostics> {
    let invalid = |why: String| Diagnostics::from(Diagnostic::new(codes::E_PDF_COMPILE, why));
    let t = match timestamp {
        Some(epoch) => time::OffsetDateTime::from_unix_timestamp(epoch)
            .map_err(|_| invalid(format!("timestamp {epoch} is out of range")))?,
        None => time::OffsetDateTime::now_utc(),
    };
    Datetime::from_ymd_hms(
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
    )
    .ok_or_else(|| invalid(format!("timestamp {t} cannot be represented")))
}
