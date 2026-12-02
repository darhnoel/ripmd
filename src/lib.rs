//! Python bindings for the `markitdown` Rust crate.
//!
//! `markitdown::MarkItDown` holds `Box<dyn DocumentConverter>` without a `Send`
//! bound, so it can't cross the GIL-detached boundary. Its converters are unit
//! structs, so we build a fresh one per conversion (effectively free) inside the
//! GIL-free closure instead of storing it on the Python object.

use std::panic::{catch_unwind, AssertUnwindSafe};

use markitdown::model::ConversionOptions;
use markitdown::MarkItDown as RsMarkItDown;
use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use rayon::prelude::*;

create_exception!(ripmd, MarkItDownError, PyException);
create_exception!(ripmd, UnsupportedFormatError, MarkItDownError);

/// Conversion failure, kept GIL-free so it can be produced inside `Python::detach`.
enum Failure {
    Unsupported(String),
    Error(String),
}

impl Failure {
    fn into_pyerr(self) -> PyErr {
        match self {
            Failure::Unsupported(m) => UnsupportedFormatError::new_err(m),
            Failure::Error(m) => MarkItDownError::new_err(m),
        }
    }
}

/// Result of a conversion.
#[pyclass(module = "ripmd", frozen, get_all, skip_from_py_object)]
#[derive(Clone)]
pub struct ConversionResult {
    /// The converted Markdown.
    text_content: String,
    /// Document title, if the converter found one.
    title: Option<String>,
}

#[pymethods]
impl ConversionResult {
    /// Alias of `text_content`, matching Microsoft markitdown.
    #[getter]
    fn markdown(&self) -> &str {
        &self.text_content
    }

    fn __str__(&self) -> &str {
        &self.text_content
    }

    fn __repr__(&self) -> String {
        format!(
            "ConversionResult(title={:?}, text_content=<{} chars>)",
            self.title,
            self.text_content.chars().count()
        )
    }
}

#[derive(Clone)]
struct Opts {
    file_extension: Option<String>,
    llm_client: Option<String>,
    llm_model: Option<String>,
}

impl Opts {
    fn to_rs(&self) -> ConversionOptions {
        ConversionOptions {
            file_extension: self.file_extension.clone(),
            url: None,
            llm_client: self.llm_client.clone(),
            llm_model: self.llm_model.clone(),
        }
    }
}

/// Accept "pdf", ".pdf" or ".PDF" — upstream expects ".pdf".
fn normalize_ext(ext: Option<String>) -> Option<String> {
    ext.map(|e| {
        let e = e.trim().to_lowercase();
        if e.starts_with('.') {
            e
        } else {
            format!(".{e}")
        }
    })
}

enum Source {
    Path(String),
    Bytes(Vec<u8>),
}

fn run(source: &Source, opts: &Opts) -> Result<ConversionResult, Failure> {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let md = RsMarkItDown::new();
        // Upstream fills in file_extension by sniffing when it's None.
        let args = Some(opts.to_rs());
        match source {
            Source::Path(p) => md.convert(p, args),
            Source::Bytes(b) => md.convert_bytes(b, args),
        }
    }));

    let describe = || match source {
        Source::Path(p) => p.clone(),
        Source::Bytes(b) => format!("<{} bytes>", b.len()),
    };

    match outcome {
        Ok(Ok(Some(r))) => Ok(ConversionResult {
            text_content: r.text_content,
            title: r.title,
        }),
        Ok(Ok(None)) => Err(Failure::Unsupported(format!(
            "no converter could handle {}",
            describe()
        ))),
        Ok(Err(e)) => Err(Failure::Error(e.to_string())),
        Err(panic) => {
            let msg = panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".into());
            Err(Failure::Error(format!(
                "converter crashed on {}: {msg}",
                describe()
            )))
        }
    }
}

/// Extract a `Source` from str / os.PathLike / bytes-like / binary file object.
fn extract_source(obj: &Bound<'_, PyAny>) -> PyResult<Source> {
    if let Ok(b) = obj.cast::<PyBytes>() {
        return Ok(Source::Bytes(b.as_bytes().to_vec()));
    }
    if let Ok(s) = obj.extract::<String>() {
        return Ok(Source::Path(s));
    }
    let py = obj.py();
    let os = py.import("os")?;
    if obj.is_instance(&os.getattr("PathLike")?)? {
        let p: String = os.call_method1("fspath", (obj,))?.extract()?;
        return Ok(Source::Path(p));
    }
    if let Ok(v) = obj.extract::<Vec<u8>>() {
        // bytearray / memoryview
        return Ok(Source::Bytes(v));
    }
    if obj.hasattr("read")? {
        let data = obj.call_method0("read")?;
        let b = data.cast::<PyBytes>().map_err(|_| {
            pyo3::exceptions::PyTypeError::new_err(
                "stream must be opened in binary mode (read() returned non-bytes)",
            )
        })?;
        return Ok(Source::Bytes(b.as_bytes().to_vec()));
    }
    Err(pyo3::exceptions::PyTypeError::new_err(format!(
        "expected a path, bytes, or binary file object, got {}",
        obj.get_type().name()?
    )))
}

/// Converts documents (PDF, DOCX, PPTX, XLSX, CSV, HTML, RSS/Atom, images, ZIP) to Markdown.
#[pyclass(module = "ripmd", frozen)]
pub struct MarkItDown {
    llm_client: Option<String>,
    llm_model: Option<String>,
}

#[pymethods]
impl MarkItDown {
    #[new]
    #[pyo3(signature = (*, llm_client=None, llm_model=None))]
    fn new(llm_client: Option<String>, llm_model: Option<String>) -> PyResult<Self> {
        if (llm_client.is_some() || llm_model.is_some()) && !cfg!(feature = "llm") {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "llm_client/llm_model need a build with the `llm` feature \
                 (maturin develop --release --features llm)",
            ));
        }
        Ok(Self {
            llm_client,
            llm_model,
        })
    }

    /// Convert a file path, bytes, or binary file object to Markdown.
    #[pyo3(signature = (source, *, file_extension=None))]
    fn convert(
        &self,
        py: Python<'_>,
        source: &Bound<'_, PyAny>,
        file_extension: Option<String>,
    ) -> PyResult<ConversionResult> {
        let src = extract_source(source)?;
        let opts = self.opts(file_extension);
        py.detach(|| run(&src, &opts))
            .map_err(Failure::into_pyerr)
    }

    /// Convert in-memory bytes. Pass `file_extension` when the type can't be sniffed (CSV, HTML, ...).
    #[pyo3(signature = (data, *, file_extension=None))]
    fn convert_bytes(
        &self,
        py: Python<'_>,
        data: Vec<u8>,
        file_extension: Option<String>,
    ) -> PyResult<ConversionResult> {
        let src = Source::Bytes(data);
        let opts = self.opts(file_extension);
        py.detach(|| run(&src, &opts))
            .map_err(Failure::into_pyerr)
    }

    /// Convert many paths in parallel (Rust thread pool, GIL released).
    ///
    /// With `raise_on_error=False`, failed items are returned as `MarkItDownError`
    /// instances in place of results instead of raising.
    #[pyo3(signature = (paths, *, raise_on_error=true))]
    fn convert_many(
        &self,
        py: Python<'_>,
        paths: Vec<Bound<'_, PyAny>>,
        raise_on_error: bool,
    ) -> PyResult<Vec<Py<PyAny>>> {
        let sources = paths
            .iter()
            .map(extract_source)
            .collect::<PyResult<Vec<_>>>()?;
        let opts = self.opts(None);
        let results: Vec<Result<ConversionResult, Failure>> =
            py.detach(|| sources.par_iter().map(|s| run(s, &opts)).collect());

        results
            .into_iter()
            .map(|r| match r {
                Ok(v) => Ok(Py::new(py, v)?.into_any()),
                Err(f) if raise_on_error => Err(f.into_pyerr()),
                Err(f) => Ok(f.into_pyerr().into_value(py).into_any()),
            })
            .collect()
    }

    fn __repr__(&self) -> String {
        format!(
            "MarkItDown(llm_client={:?}, llm_model={:?})",
            self.llm_client, self.llm_model
        )
    }
}

impl MarkItDown {
    fn opts(&self, file_extension: Option<String>) -> Opts {
        Opts {
            file_extension: normalize_ext(file_extension),
            llm_client: self.llm_client.clone(),
            llm_model: self.llm_model.clone(),
        }
    }
}

#[pymodule]
fn _ripmd(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // Silence Rust's default panic printout; panics surface as MarkItDownError.
    std::panic::set_hook(Box::new(|_| {}));
    m.add_class::<MarkItDown>()?;
    m.add_class::<ConversionResult>()?;
    m.add("HAS_LLM", cfg!(feature = "llm"))?;
    m.add("MarkItDownError", m.py().get_type::<MarkItDownError>())?;
    m.add(
        "UnsupportedFormatError",
        m.py().get_type::<UnsupportedFormatError>(),
    )?;
    Ok(())
}
