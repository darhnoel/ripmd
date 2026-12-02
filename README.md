# ripmd

Fast document-to-Markdown conversion for Python, written in Rust.

```sh
pip install ripmd
```

```python
import ripmd

print(ripmd.convert("report.pdf"))
```

Supports **PDF, DOCX, PPTX, XLSX, CSV, HTML, RSS/Atom, JPEG (EXIF) and ZIP archives** (each file inside is converted). Prebuilt wheels for Linux (glibc and musl, x86-64 and ARM64), macOS (Intel and Apple Silicon) and Windows x64, Python 3.9+. Other platforms build from the source package (needs a Rust toolchain). No Python dependencies.

## Why

ripmd is built on [markitdown-rs](https://github.com/uhobnil/markitdown-rs), a Rust port of Microsoft's [markitdown](https://github.com/microsoft/markitdown). On the project's sample files it converts PDFs about 60× faster and Office files 45–95× faster than Microsoft's Python implementation. It releases the GIL, so batches run in parallel.

## Usage

```python
from ripmd import MarkItDown

md = MarkItDown()

r = md.convert("report.pdf")             # str or pathlib.Path
r.text_content                            # the Markdown (also r.markdown, str(r))
r.title                                   # str | None

md.convert(open("deck.pptx", "rb"))       # binary file object
md.convert(pdf_bytes)                     # bytes: type detected from content
md.convert_bytes(csv_bytes, file_extension="csv")  # text formats need a hint

# Convert many files in parallel (Rust thread pool)
results = md.convert_many(paths)
results = md.convert_many(paths, raise_on_error=False)  # failures returned in place
```

Python threads also scale across cores, because conversions release the GIL.

### Errors

- `ripmd.MarkItDownError`: the conversion failed (I/O error, corrupt file, or a crash inside a converter, which is turned into this exception).
- `ripmd.UnsupportedFormatError` (subclass): no converter could handle the input.

## Differences from Microsoft markitdown

- CSV is emitted as comma-separated rows, not a Markdown table.
- Paragraphs inside one PowerPoint text box are joined without line breaks.
- No audio transcription, no URL fetching, and no LLM image captions in the published wheels (`ripmd.HAS_LLM` is `False`).

## Safety

ripmd is meant to handle documents from untrusted sources. Its conversion engine, [darhnoel/markitdown-rs](https://github.com/darhnoel/markitdown-rs), is a hardened fork of markitdown-rs 0.1.11 that:

- converts ZIP entries in memory (upstream wrote them to disk under their archive names, so a crafted `../` entry could overwrite and delete files), never reads the filesystem based on entry names, and caps decompressed entry size;
- fixes an infinite loop on truncated PowerPoint files;
- upgrades parsers with known RustSec advisories (`pdf-extract`/`lopdf`, `calamine`, `zip`, `quick-xml`, `feed-rs`).

Parsers for complex formats can still have unknown bugs. For hostile input, run conversions in a subprocess with a timeout and memory limit.

## License

MIT. Includes [markitdown-rs](https://github.com/uhobnil/markitdown-rs) by uhobnil (MIT); see `LICENSE-markitdown-rs`.

## Development

```sh
uv venv && uv pip install maturin pytest
uv run --no-project maturin develop --release
uv run --no-project pytest
```

- Image captions: build with `--features llm`, then use `MarkItDown(llm_client="openai" | "gemini" | "deepseek", llm_model=...)`. API keys are read from `OPENAI_API_KEY`, `GEMINI_API_KEY` or `DEEPSEEK_API_KEY`. Captions only work when converting by path.
- `Cargo.lock` pins the fork to an exact commit and holds `html2md` at 0.2.15, because 0.2.17 percent-decodes link URLs. Keep the lockfile.
- LTO is off: with it on, Apple ld 27106 produces a module that macOS refuses to load.
- Never upload a locally built wheel: it embeds local build paths (your home directory) in the binary and SBOM. Release only through CI.
- Releases: push a `vX.Y.Z` tag. `.github/workflows/release.yml` builds the wheels and publishes them through PyPI trusted publishing. Run the workflow manually to publish to TestPyPI first.
