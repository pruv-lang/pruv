# Document package

A Pruv package for reading and indexing documents. The public functions are in
[`root.pruv`](root.pruv); the table below names the main ones. "Host" means the
program that calls the package.

There are two ways to read a spreadsheet, Word or PDF file:

- **Direct:** `read_xlsx`, `read_word` and `read_pdf` parse the format
  themselves. Each accepts only the restricted form given in the table and
  returns `None` for everything else, including damaged files.
- **Decoded by the host:** when a direct reader returns `None`, the host can
  decode the file with a full decoder and pass the result to the other
  functions in the table. This package does not include a full decoder.

| Task | Functions | What they do |
|---|---|---|
| Plain text | `read_text` | Takes a file's bytes, detects the encoding and splits the text into chunks |
| Plain text | `decode_window` | Decodes a range of bytes to a string and does nothing else |
| CSV and TSV | `read_csv` | Parses UTF-8 bytes into a workbook |
| Spreadsheets, direct | `read_xlsx` | Takes the workbook's metadata XML and one worksheet's XML, already unpacked from the .xlsx file. Accepts one sheet with rows of equal width and cells that are inline strings or unsigned integers; no styles, formulas or shared strings |
| Spreadsheets, decoded by the host | `start_book`, then for each sheet `start_sheet`, `feed_row`, `finish_sheet` | Take the decoded rows. Call `feed_row` once per row for as long as it returns true |
| Word, direct | `read_word` | Takes the document's XML, already unpacked from the .docx file. Accepts only unformatted paragraphs of plain text |
| Word, decoded by the host | `read_rich` | Takes the HTML that a DOCX-to-HTML converter made from the file |
| PDF, direct | `read_pdf` | Takes the bytes of the whole file. Accepts PDF 1.0 to 1.7 with a classic cross-reference table, a one-level page tree and unfiltered text streams |
| PDF, decoded by the host | `start_pdf`, then `pdf_step` repeatedly | `start_pdf` creates a job. Each `pdf_step` call hands in what the job asked for last (a page's text, its list of images or OCR results), until the job says it is finished |
| Writing PNG | `pixels` | Takes decoded pixels and returns the uncompressed pixel rows of a PNG; the host compresses them into the file |
| JPEG | `jpeg_orientation` | Reads the EXIF orientation from the bytes of a JPEG file |
| JPEG | `jpeg_pixels` | Takes the decoded RGB pixels of a JPEG, shrinks them to at most 2000 pixels on the long side and turns the picture upright |
| OCR results | `read_ocr` | Takes text that OCR has already recognized and its confidence score, cleans the text and marks the result blurry if the confidence is low |
| OCR results | `read_image` | Does the same and also splits the text into chunks; for an image file that is a document by itself |
| Search | `query_terms` | Lowercases a query and splits it into terms |
| Search | `recent_index` | Reads the document lengths and the entries for the given terms from a search index that was just built |
| Search | `collect_hits` | Scores one source and collects the hits above a minimum score |
| Search | `rank` | Sorts the hits by score and keeps those that fit the limits |

`read_ocr` and `read_image` do not recognize text themselves;
[`bridge/ocr`](../../bridge/ocr) does that.
