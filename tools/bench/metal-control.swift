// Diagnostic only. No AppKit, no Rune, no visible surface. Compare the process
// footprint to what the device reports as explicit allocations.
import Foundation
import Metal

func sample(_ phase: String, _ device: MTLDevice) {
  var usage = rusage_info_v0()
  let code = withUnsafeMutablePointer(to: &usage) {
    $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) {
      proc_pid_rusage(getpid(), RUSAGE_INFO_V0, $0)
    }
  }
  precondition(code == 0)
  print("\(phase),\(usage.ri_phys_footprint),\(device.currentAllocatedSize)")
}

guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue() else {
  exit(1)
}
let desc = MTLTextureDescriptor.texture2DDescriptor(
  pixelFormat: .bgra8Unorm,
  width: 520, height: 100, mipmapped: false)
desc.usage = .renderTarget
desc.storageMode = .private
let texture = device.makeTexture(descriptor: desc)!
print("phase,footprint_bytes,metal_allocated_bytes")
sleep(3)
sample("initial", device)
for i in 1...10 {
  autoreleasepool {
    let pass = MTLRenderPassDescriptor()
    let target = pass.colorAttachments[0]!
    target.texture = texture
    target.loadAction = .clear
    target.storeAction = .store
    target.clearColor = MTLClearColorMake(Double(i) / 12, 0.2, 0.3, 1)
    let command = queue.makeCommandBuffer()!
    command.makeRenderCommandEncoder(descriptor: pass)!.endEncoding()
    command.commit()
    command.waitUntilCompleted()
    precondition(command.status == .completed)
  }
  usleep(500000)
  sample("clear-\(i)", device)
  usleep(500000)
}
sleep(3)
sample("rest", device)
