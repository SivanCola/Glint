import Darwin
// Independent Foundation query of the two fields used by the collector.
// Capture in a separate process so the reference cannot share URL caches.
import Foundation

let rounds = Int(CommandLine.arguments[1])!
for _ in 0..<rounds {
  try autoreleasepool {
    let url = URL(fileURLWithPath: "/System/Volumes/Data", isDirectory: true)
    let v = try url.resourceValues(forKeys: [.volumeTotalCapacityKey, .volumeAvailableCapacityKey])
    guard let total = v.volumeTotalCapacity, let free = v.volumeAvailableCapacity else { exit(2) }
    print(clock_gettime_nsec_np(CLOCK_MONOTONIC), total, free)
    fflush(stdout)
  }
  usleep(250_000)
}
