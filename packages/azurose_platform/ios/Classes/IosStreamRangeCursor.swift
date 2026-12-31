import Foundation

/// Tracks which bytes of a streamed HTTP body are still wanted, so data can be handed on while it
/// downloads. A `206` body starts at the requested offset; a server that ignores `Range` answers
/// `200` from byte 0, and everything before the requested offset is dropped.
struct IosStreamRangeCursor {
    /// Absolute offset of the next byte to hand on.
    private(set) var next: Int64
    private var bodyPosition: Int64
    private let start: Int64

    init(start: Int64, statusCode: Int) {
        self.start = start
        self.next = start
        self.bodyPosition = statusCode == 200 ? 0 : start
    }

    var deliveredAny: Bool { next > start }

    /// The new part of `data`, with its absolute offset, or `nil` when all of it is before `next`.
    mutating func take(_ data: Data) -> (offset: Int64, bytes: Data)? {
        let base = bodyPosition
        bodyPosition += Int64(data.count)
        guard bodyPosition > next else { return nil }
        let skip = Int(next - base)
        let bytes = skip == 0 ? data : data.subdata(in: (data.startIndex + skip)..<data.endIndex)
        let offset = next
        next += Int64(bytes.count)
        return (offset, bytes)
    }
}
