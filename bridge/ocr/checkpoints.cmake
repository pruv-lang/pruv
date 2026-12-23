# Patch only extracted sources, retaining pristine inputs across reconfiguration.
function(ocr_checkpoint file)
  set(path "${root}/tesseract/src/${file}.cpp")
  if(NOT EXISTS "${path}.orig")
    configure_file("${path}" "${path}.orig" COPYONLY)
  endif()
  file(READ "${path}.orig" content)
  set(i 1)
  while(i LESS ARGC)
    set(before "${ARGV${i}}")
    math(EXPR i "${i}+1")
    set(after "${ARGV${i}}")
    math(EXPR i "${i}+1")
    string(FIND "${content}" "${before}" pos)
    if(pos LESS 0)
      message(FATAL_ERROR "Missing checkpoint anchor in ${file}: ${before}")
    endif()
    string(REPLACE "${before}" "${after}" content "${content}")
  endwhile()
  file(READ "${path}" old)
  set(content "// Pruv: cooperative LSTM cancellation.\n#include \"pruv_monitor.h\"\n${content}")
  if(NOT old STREQUAL content)
    file(WRITE "${path}" "${content}")
  endif()
endfunction()

configure_file("${CMAKE_CURRENT_LIST_DIR}/monitor.h" "${CMAKE_BINARY_DIR}/pruv_monitor.h" COPYONLY)
ocr_checkpoint(api/capi
  "return handle->Recognize(monitor);"
  "pruv_ocr::Scope scope(monitor); return handle->Recognize(monitor);")
ocr_checkpoint(lstm/lstm
  "int t = src_index.t();" "int t = src_index.t(); pruv_ocr::checkpoint(t);")
ocr_checkpoint(lstm/fullyconnected
  "TFloat *temp_line = temp_lines[thread_id];"
  "pruv_ocr::checkpoint(t); TFloat *temp_line = temp_lines[thread_id];")
ocr_checkpoint(lstm/recodebeam
  "ComputeTopN(output.f(t)," "if (pruv_ocr::stopped()) return; ComputeTopN(output.f(t),")
ocr_checkpoint(lstm/lstmrecognizer
  "network_->Forward(debug, *inputs, nullptr, &scratch_space_, outputs);"
  "try { network_->Forward(debug, *inputs, nullptr, &scratch_space_, outputs); } catch (const pruv_ocr::Stopped &) { pix.destroy(); return false; }"
  "network_->Forward(debug, inv_inputs, nullptr, &scratch_space_, &inv_outputs);"
  "try { network_->Forward(debug, inv_inputs, nullptr, &scratch_space_, &inv_outputs); } catch (const pruv_ocr::Stopped &) { pix.destroy(); return false; }"
  "search_->ExtractBestPathAsWords(" "if (pruv_ocr::stopped()) return; search_->ExtractBestPathAsWords(")

# Layout runs before the first word callback. Leave only between complete
# processing stages. FindLines propagates interruption before consuming
# partial layout and the checked caller clears the page on every error.
ocr_checkpoint(api/baseapi
  "tesseract_->set_pix_thresholds(thresholder_->GetPixRectThresholds());"
  "if (pruv_ocr::stopped()) return false;\n      tesseract_->set_pix_thresholds(thresholder_->GetPixRectThresholds());"
  "tesseract_->PrepareForPageseg();"
  "if (pruv_ocr::stopped()) return -1;\n  tesseract_->PrepareForPageseg();"
  "tesseract_->PrepareForTessOCR(block_list_, osd_tess, &osr);"
  "if (pruv_ocr::stopped()) return -1;\n  tesseract_->PrepareForTessOCR(block_list_, osd_tess, &osr);")
# Both Otsu passes scan the page. Stop counting early and discard the
# partial histogram through the existing sticky cancellation checks.
ocr_checkpoint(ccstruct/otsuthr
  "for (int y = top; y < bottom; ++y) {"
  [=[// Count whole grayscale words in independent bins. Byte order is
  // immaterial to the histogram. Exclude row padding and count the tail.
  if (num_channels == 1 && left == 0) {
    int bins[4][kHistogramSize] = {};
    for (int y = top; y < bottom; y++) {
      if ((y & 31) == 0 && pruv_ocr::stopped()) return;
      const l_uint32 *line = srcdata + y * src_wpl;
      for (int i = 0; i < width / 4; ++i) {
        l_uint32 word = line[i];
        ++bins[0][word & 255];
        ++bins[1][(word >> 8) & 255];
        ++bins[2][(word >> 16) & 255];
        ++bins[3][word >> 24];
      }
      for (int x = width / 4 * 4; x < width; ++x) ++histogram[GET_DATA_BYTE(line, x)];
    }
    for (int i = 0; i < kHistogramSize; ++i)
      histogram[i] += bins[0][i] + bins[1][i] + bins[2][i] + bins[3][i];
    return;
  }
  for (int y = top; y < bottom; ++y) {]=]
  "for (int y = top; y < bottom; ++y) {"
  "for (int y = top; y < bottom; ++y) {\n    if ((y & 31) == 0 && pruv_ocr::stopped()) return;")
ocr_checkpoint(textord/wordseg
  "textord->to_spacing(page_tr, port_blocks);"
  "if (pruv_ocr::stopped()) return;\n  textord->to_spacing(page_tr, port_blocks);\n  if (pruv_ocr::stopped()) return;")
ocr_checkpoint(textord/textord
  "make_words(this, page_tr_, *gradient, blocks, to_blocks);"
  "if (pruv_ocr::stopped()) return;\n    make_words(this, page_tr_, *gradient, blocks, to_blocks);\n    if (pruv_ocr::stopped()) return;"
  "find_components(binary_pix, blocks, to_blocks);"
  "find_components(binary_pix, blocks, to_blocks);\n    if (pruv_ocr::stopped()) return;"
  "to_block->ComputeEdgeOffsets(thresholds_pix, grey_pix);"
  "to_block->ComputeEdgeOffsets(thresholds_pix, grey_pix);\n      if (pruv_ocr::stopped()) return;"
  "*gradient = make_rows(page_tr_, to_blocks);"
  "*gradient = make_rows(page_tr_, to_blocks);\n    if (pruv_ocr::stopped()) return;"
  "baseline_detector.ComputeStraightBaselines(use_box_bottoms);"
  "baseline_detector.ComputeStraightBaselines(use_box_bottoms);\n  if (pruv_ocr::stopped()) return;")

# When interrupted, close open outlines with the normal white sentinel row
# before releasing free_cracks. Discard the outlines before building blobs.
ocr_checkpoint(textord/scanedg
  "if (y >= bleft.y() && y < tright.y()) {"
  "bool stop = (y & 31) == 0 && pruv_ocr::stopped();\n    if (!stop && y >= bleft.y() && y < tright.y()) {"
  "               outline_it);"
  "               outline_it);\n    if (stop) break;")
ocr_checkpoint(textord/edgblob
  "while (!bucket_it.empty()) {"
  "while (!bucket_it.empty()) {\n    if (pruv_ocr::stopped()) return;"
  "block_edges(pix, &(block->pdblk), &out_it);"
  "block_edges(pix, &(block->pdblk), &out_it);\n  if (pruv_ocr::stopped()) return;")
ocr_checkpoint(textord/tordmain
  "extract_edges(pix, block);"
  "extract_edges(pix, block);\n      if (pruv_ocr::stopped()) return;")
# All four raw pixel loops increment y first. Avoid forming a pointer
# past one-past-end when the final row has no trailing stride padding.
ocr_checkpoint(ccmain/thresholder
  "Image pix_thresholds = pixCreate(width, height, 8);"
  "if (pruv_ocr::stopped()) return nullptr;\n  Image pix_thresholds = pixCreate(width, height, 8);"
  "SetImage(pix, exif, angle);"
  "if (bpp == 32) { pixSetSpp(pix, 4); Image flat = pixRemoveAlpha(pix); pix.destroy(); pix = flat; }\n  SetImage(pix, exif, angle);"
  "imagedata += bytes_per_line" "imagedata += (y < height ? bytes_per_line : 0)"
  "for (int y = 0; y < rect_height_; ++y) {"
  "for (int y = 0; y < rect_height_; ++y) {\n    if ((y & 31) == 0 && pruv_ocr::stopped()) return;")
ocr_checkpoint(ccstruct/blobbox
  "// Get the threshold that applies to this blob."
  "if (pruv_ocr::stopped()) return; // Get the threshold that applies to this blob.")

# Automatic segmentation expects one block unless component extraction
# was interrupted. The caller already releases masks on a null finder.
ocr_checkpoint(ccmain/pagesegmain
  "textord_.find_components(pix_binary_, blocks, to_blocks);"
  "textord_.find_components(pix_binary_, blocks, to_blocks);\n  if (pruv_ocr::stopped()) return nullptr;")

# MSVC's NEON types do not accept aggregate lane initializers.
if(PRUV_MSVC_ARM64)
  ocr_checkpoint(arch/intsimdmatrixneon
    "{0, 0, 0, 0};" "vdupq_n_s32(0);"
    "{127, 127, 127, 127, 127, 127, 127, 127};" "vdup_n_s8(127);")
endif()
