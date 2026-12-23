// Additional checkpoints for the pinned single-threaded LSTM recognizer.
// Each call borrows the same monitor that Tesseract uses between words.
#pragma once
#include <tesseract/ocrclass.h>
#ifdef _OPENMP
#error "OCR monitor requires single-threaded inference"
#endif
namespace pruv_ocr {
inline thread_local tesseract::ETEXT_DESC *current = nullptr;
struct Scope {
  tesseract::ETEXT_DESC *previous = current;
  explicit Scope(tesseract::ETEXT_DESC *monitor) { current = monitor; }
  ~Scope() { current = previous; }
};
// The same two stop conditions Tesseract checks between words: its deadline and the cancel callback.
inline bool stopped() {
  return current && (current->deadline_exceeded() ||
                     (current->cancel && current->cancel(current->cancel_this, 0)));
}
// Only thrown inside network_->Forward. The caller catches it before
// returning to the line classifier, which handles a failed line normally.
struct Stopped {};
inline void checkpoint(int t) {
  if ((t & 7) == 0 && stopped()) throw Stopped{};
}
} // namespace pruv_ocr
