import io
import threading
import zipfile
from pathlib import Path

import pytest

import ripmd
from ripmd import (
    ConversionResult,
    MarkItDown,
    MarkItDownError,
    UnsupportedFormatError,
)

FILES = Path(__file__).parent / "files"
DOCS = ["test.pdf", "test.docx", "test.pptx", "test.xlsx", "test.csv", "test_blog.html", "test.atom"]


@pytest.fixture(scope="module")
def md():
    return MarkItDown()


@pytest.mark.parametrize("name", DOCS)
def test_convert_path(md, name):
    r = md.convert(FILES / name)
    assert isinstance(r, ConversionResult)
    assert r.text_content.strip()
    assert r.markdown == r.text_content == str(r)


def test_str_path_and_pathlike_agree(md):
    assert md.convert(str(FILES / "test.docx")).text_content == md.convert(FILES / "test.docx").text_content


def test_csv_content(md):
    # Upstream emits comma-joined rows, not a Markdown table.
    assert "佐藤太郎,30,東京" in md.convert(FILES / "test.csv").text_content


def test_bytes_sniffed(md):
    data = (FILES / "test.docx").read_bytes()
    assert md.convert(data).text_content == md.convert_bytes(data).text_content
    assert md.convert(data).text_content.strip()


def test_bytes_with_extension_hint(md):
    data = (FILES / "test.csv").read_bytes()
    for ext in ("csv", ".csv", ".CSV"):
        assert "佐藤太郎" in md.convert_bytes(data, file_extension=ext).text_content


def test_binary_stream(md):
    with open(FILES / "test.pptx", "rb") as f:
        assert md.convert(f).text_content.strip()


def test_text_stream_rejected(md):
    with pytest.raises(TypeError):
        md.convert(io.StringIO("hello"))


def test_bad_type_rejected(md):
    with pytest.raises(TypeError):
        md.convert(123)


def test_zip(md):
    out = md.convert(FILES / "test.zip").text_content
    assert "## File:" in out


def test_missing_file_raises(md, tmp_path):
    with pytest.raises(MarkItDownError):
        md.convert(tmp_path / "nope.pdf")


def test_unsupported_raises_subclass(md):
    with pytest.raises(UnsupportedFormatError):
        md.convert_bytes(b"\x00\x01\x02 garbage", file_extension=".bin")
    assert issubclass(UnsupportedFormatError, MarkItDownError)


def test_convert_many_matches_single(md):
    paths = [FILES / n for n in DOCS]
    many = md.convert_many(paths)
    assert [r.text_content for r in many] == [md.convert(p).text_content for p in paths]


def test_convert_many_collects_errors(md, tmp_path):
    out = md.convert_many([FILES / "test.csv", tmp_path / "missing.pdf"], raise_on_error=False)
    assert isinstance(out[0], ConversionResult)
    assert isinstance(out[1], MarkItDownError)
    with pytest.raises(MarkItDownError):
        md.convert_many([tmp_path / "missing.pdf"])


def test_threads(md):
    errors = []

    def work():
        try:
            for name in DOCS:
                md.convert(FILES / name)
        except Exception as e:  # pragma: no cover
            errors.append(e)

    ts = [threading.Thread(target=work) for _ in range(8)]
    for t in ts:
        t.start()
    for t in ts:
        t.join()
    assert not errors


def test_no_stdout_noise(md, capfd):
    for name in ("test.pptx", "test.xlsx", "test.jpg"):
        md.convert(FILES / name)
    assert capfd.readouterr().out == ""


def test_llm_options_rejected_without_feature():
    if ripmd.HAS_LLM:
        pytest.skip("built with llm feature")
    with pytest.raises(ValueError, match="llm"):
        MarkItDown(llm_client="openai", llm_model="gpt-4o")


def test_zip_entry_cannot_touch_outside_files(md, tmp_path):
    victim = tmp_path / "victim.csv"
    victim.write_text("precious")
    evil = tmp_path / "in" / "evil.zip"
    evil.parent.mkdir()
    with zipfile.ZipFile(evil, "w") as z:
        z.writestr("../" * 32 + str(victim).lstrip("/"), "a,b\n1,2\n")
    out = md.convert(evil).text_content
    assert victim.read_text() == "precious"
    assert "1,2" in out


def _pptx(slide_xml: str) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr("[Content_Types].xml", "<Types/>")
        z.writestr("ppt/slides/slide1.xml", slide_xml)
    return buf.getvalue()


SLD = '<p:sld xmlns:a="a" xmlns:p="p">'


def test_truncated_pptx_does_not_hang(md):
    # Used to spin forever at 100% CPU.
    done = []
    t = threading.Thread(
        target=lambda: done.append(
            md.convert_bytes(_pptx(SLD + "<p:txBody><a:p><a:r><a:t>hi"), file_extension="pptx")
        ),
        daemon=True,
    )
    t.start()
    t.join(5)
    assert done, "conversion hung"


def test_pptx_entities(md):
    xml = SLD + "<p:txBody><a:p><a:r><a:t>Tom &amp; Jerry &lt;3</a:t></a:r></a:p></p:txBody></p:sld>"
    assert "Tom & Jerry <3" in md.convert_bytes(_pptx(xml), file_extension="pptx").text_content


def test_module_level_convert():
    assert ripmd.convert(FILES / "test.csv").strip()
