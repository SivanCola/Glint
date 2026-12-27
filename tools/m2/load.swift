// Short, off-screen change of GPU workload. No shader compilation or files.
import Foundation
import Metal

guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue() else {
  exit(1)
}
let desc = MTLTextureDescriptor.texture2DDescriptor(
  pixelFormat: .bgra8Unorm, width: 3072, height: 3072, mipmapped: false)
desc.usage = .renderTarget
desc.storageMode = .private
let texture = device.makeTexture(descriptor: desc)!
let start = ProcessInfo.processInfo.systemUptime
var i = 0
while ProcessInfo.processInfo.systemUptime - start < 4 {
  autoreleasepool {
    let command = queue.makeCommandBuffer()!
    for _ in 0..<8 {
      let pass = MTLRenderPassDescriptor()
      let target = pass.colorAttachments[0]!
      target.texture = texture
      target.loadAction = .clear
      target.storeAction = .store
      target.clearColor = MTLClearColorMake(Double(i % 41) / 41, 0.2, 0.3, 1)
      command.makeRenderCommandEncoder(descriptor: pass)!.endEncoding()
      i += 1
    }
    command.commit()
    command.waitUntilCompleted()
    precondition(command.status == .completed)
  }
}
print(start, ProcessInfo.processInfo.systemUptime, i)
