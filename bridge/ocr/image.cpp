// The pinned fork exposes EXIF on the C++ overload only. Preserve its exact
// alpha and orientation handling when the input is memory-backed.
#include <tesseract/baseapi.h>
#include <tesseract/ocrclass.h>
extern "C" void PruvSetImage(tesseract::TessBaseAPI *api, Pix *pix, int exif) {
  api->SetImage(pix, exif);
}

// The C API sets a monitor deadline but has no getter for it.
extern "C" bool PruvMonitorLate(const tesseract::ETEXT_DESC *monitor) {
  return monitor->deadline_exceeded();
}
