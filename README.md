# ripmd

Fast document-to-Markdown for Python, built on [markitdown-rs](https://github.com/uhobnil/markitdown-rs): convert PDF, DOCX, PPTX, XLSX, CSV, HTML, RSS/Atom, images and ZIP archives to Markdown, in Rust.

## Install (local)

```sh
uv venv && uv pip install maturin
uv run --no-project maturin develop --release   # build into .venv
# or build a wheel:
uv run --no-project maturin build --release      # -> target/wheels/*.whl
```

## Usage

```python
from ripmd import MarkItDown, convert

md = MarkItDown()

r = md.convert("report.pdf")            # str or pathlib.Path
print(r.text_content)                    # also r.markdown, str(r)
print(r.title)                           # Optional[str]

md.convert(open("deck.pptx", "rb"))      # binary file object
md.convert(pdf_bytes)                    # bytes: type is sniffed from content
md.convert_bytes(csv_bytes, file_extension="csv")  # hint for text formats

# Parallel batch in a Rust thread pool
results = md.convert_many(paths)
results = md.convert_many(paths, raise_on_error=False)  # errors returned in place

convert("notes.docx")                    # one-liner, returns str
```

All conversions release the GIL, so `ThreadPoolExecutor` scales across cores too.

### Errors

- `MarkItDownError`: conversion failed (I/O, corrupt file, or a crash inside a converter).
- `UnsupportedFormatError` (subclass): no converter handled the input.

### Image captions with an LLM

Off by default, since it roughly doubles the dependency tree. Build with the `llm` feature:

```sh
uv run --no-project maturin develop --release --features llm
```

```python
import ripmd
assert ripmd.HAS_LLM
md = MarkItDown(llm_client="openai", llm_model="gpt-4o")  # or "gemini", "deepseek"
```

Without the feature, passing `llm_client` raises `ValueError`.

API keys come from the environment variables upstream's `rig-core` reads (`OPENAI_API_KEY`, `GEMINI_API_KEY`, `DEEPSEEK_API_KEY`).

## Notes

- Built on a hardened fork, [darhnoel/markitdown-rs@python-hardening](https://github.com/darhnoel/markitdown-rs/tree/python-hardening), of [uhobnil/markitdown-rs](https://github.com/uhobnil/markitdown-rs) 0.1.11. Compared with upstream, the fork:
  - fixes a zip-slip bug: converting a crafted `.zip` by path could overwrite and delete any writable file;
  - stops zip entries being typed by reading attacker-named files from disk, and caps decompressed entry size;
  - fixes a hang (100% CPU forever) on truncated PPTX slide XML, and keeps `&amp;` etc. in slide text;
  - upgrades `pdf-extract`, `calamine`, `zip`, `quick-xml`, `feed-rs` and `docx-rust` to versions with RustSec fixes (the PDF extractor also stops truncating text);
  - removes debug `println!` output and makes LLM captions and the CLI optional Cargo features.
- `Cargo.lock` pins the fork to an exact commit and holds `html2md` at 0.2.15, because 0.2.17 percent-decodes link URLs. Keep the lockfile.
- CSV output is comma-joined rows (upstream behavior), not a Markdown table like Microsoft markitdown.
- LLM image captions only work when converting by path (upstream passes no image data for bytes input).
- LTO is off: with it on, Apple ld 27106 produces a module that macOS refuses to load.

## Tests

```sh
uv run --no-project pytest
```
