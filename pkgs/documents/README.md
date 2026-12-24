# Document package

A Pruv package for reading and indexing documents. Entry points are in
[`root.pruv`](root.pruv):

| Input | Entry points |
|---|---|
| Plain text (with encoding detection) | `read_text`, `decode_window` |
| CSV and TSV | `read_csv` |
| Spreadsheets | `read_xlsx`, `start_book` / `feed_row` / `finish_sheet` |
| Word | `read_word`, `read_rich` (HTML from a DOCX converter) |
| PDF | `read_pdf`, `start_pdf` / `pdf_step` |
| PNG and JPEG | `pixels`, `jpeg_orientation`, `jpeg_pixels` |
| OCR | `read_ocr`, `read_image` (recognition through [`bridge/ocr`](../../bridge/ocr)) |
| Search | `query_terms`, `recent_index`, `collect_hits`, `rank` |

The direct Word, spreadsheet and PDF readers accept common simple files and
return `None` for anything else, so the caller can fall back to a full decoder.
