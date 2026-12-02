"""Fast document-to-Markdown conversion, powered by markitdown-rs."""

from ._ripmd import (
    HAS_LLM,
    ConversionResult,
    MarkItDown,
    MarkItDownError,
    UnsupportedFormatError,
)

__all__ = [
    "ConversionResult",
    "MarkItDown",
    "MarkItDownError",
    "UnsupportedFormatError",
    "convert",
]

_default = MarkItDown()


def convert(source, *, file_extension=None):
    """Convert a path, bytes, or binary file object to Markdown text."""
    return _default.convert(source, file_extension=file_extension).text_content
