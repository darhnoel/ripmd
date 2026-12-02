import os
from typing import BinaryIO, Iterable, Literal, Optional, Union, overload

Source = Union[str, os.PathLike[str], bytes, bytearray, memoryview, BinaryIO]

HAS_LLM: bool
"""True when built with the `llm` feature (image captions)."""

class MarkItDownError(Exception): ...
class UnsupportedFormatError(MarkItDownError): ...

class ConversionResult:
    @property
    def text_content(self) -> str: ...
    @property
    def markdown(self) -> str: ...
    @property
    def title(self) -> Optional[str]: ...

class MarkItDown:
    def __init__(
        self,
        *,
        llm_client: Optional[Literal["openai", "gemini", "deepseek"]] = None,
        llm_model: Optional[str] = None,
    ) -> None: ...
    def convert(
        self, source: Source, *, file_extension: Optional[str] = None
    ) -> ConversionResult: ...
    def convert_bytes(
        self, data: bytes, *, file_extension: Optional[str] = None
    ) -> ConversionResult: ...
    @overload
    def convert_many(
        self,
        paths: Iterable[Source],
        *,
        raise_on_error: Literal[True] = ...,
    ) -> list[ConversionResult]: ...
    @overload
    def convert_many(
        self,
        paths: Iterable[Source],
        *,
        raise_on_error: Literal[False],
    ) -> list[Union[ConversionResult, MarkItDownError]]: ...

def convert(source: Source, *, file_extension: Optional[str] = None) -> str: ...
