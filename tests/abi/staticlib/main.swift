if CommandLine.arguments.last == "fail" {
    print(lraw__pruv_abi_checked_rows(0))
}
var bytes: [UInt8] = [76,82,65,87,2,0,0,0,3,0,0,0,3] + Array(repeating: 0, count: 22)
var codes = [lraw__pruv_abi_lraw_status(bytes, 34), lraw__pruv_abi_lraw_status(bytes, 15)]
bytes[0] = 0
codes.append(lraw__pruv_abi_lraw_status(bytes, 34))
bytes[0] = 76
bytes[4] = 0
codes.append(lraw__pruv_abi_lraw_status(bytes, 34))
bytes[4] = 2
bytes[12] = 2
codes.append(lraw__pruv_abi_lraw_status(bytes, 34))
bytes[12] = 3
codes += [lraw__pruv_abi_lraw_status(bytes, 33), lraw__pruv_abi_lraw_status(bytes, 35),
          lraw__pruv_abi_lraw_status(nil, 0)]
print(codes.map(String.init).joined(separator: " "))
var header = [Int64](repeating: 0, count: 5)
lraw__pruv_abi_lraw_header(bytes, 34, &header)
print(header.map(String.init).joined(separator: " "), lraw__pruv_abi_vision_revision())
struct Languages {
    var data: UnsafePointer<UInt8>? = nil
    var count: Int64 = 0
}
var languages = Languages()
lraw__pruv_abi_vision_languages(&languages)
print(String(decoding: UnsafeBufferPointer(start: languages.data, count: Int(languages.count)), as: UTF8.self))
