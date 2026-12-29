// Observe a nonempty frame belonging to the test PID. No desktop capture is
// saved.
#import <AppKit/AppKit.h>
#include <time.h>
#include <unistd.h>

static BOOL painted(pid_t pid) {
  NSArray *rows = CFBridgingRelease(CGWindowListCopyWindowInfo(
      kCGWindowListOptionOnScreenOnly, kCGNullWindowID));
  for (NSDictionary *row in rows) {
    if ([row[(id)kCGWindowOwnerPID] intValue] != pid)
      continue;
    CGWindowID window = [row[(id)kCGWindowNumber] unsignedIntValue];
    CGImageRef frame =
        CGWindowListCreateImage(CGRectNull, kCGWindowListOptionIncludingWindow,
                                window, kCGWindowImageBoundsIgnoreFraming);
    if (!frame)
      continue;
    unsigned char pixel[4] = {0};
    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
    CGContextRef ctx = CGBitmapContextCreate(
        pixel, 1, 1, 8, 4, space, (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
    CGContextSetInterpolationQuality(ctx, kCGInterpolationHigh);
    CGContextDrawImage(ctx, CGRectMake(0, 0, 1, 1), frame);
    CGContextRelease(ctx);
    CGColorSpaceRelease(space);
    CGImageRelease(frame);
    if (pixel[3] > 50)
      return YES;
  }
  return NO;
}
int main(int argc, char **argv) {
  @autoreleasepool {
    if (argc != 3)
      return 2;
    NSString *dir = @(argv[2]);
    puts("run,first_frame_ms,memory_ms,cpu_ms");
    for (int i = 0; i < 6; i++)
      @autoreleasepool {
        NSTask *task = [NSTask new];
        task.executableURL = [NSURL fileURLWithPath:@(argv[1])];
        NSMutableDictionary *env =
            [NSProcessInfo.processInfo.environment mutableCopy];
        env[@"GLINT_TEST_HOME"] = dir;
        env[@"RUNE_CPU_FIRST"] = @"only";
        NSString *trace = [dir
            stringByAppendingPathComponent:[NSString
                                               stringWithFormat:@"trace-%d.csv",
                                                                i]];
        env[@"GLINT_TRACE"] = trace;
        task.environment = env;
        task.standardError = [NSFileHandle fileHandleWithNullDevice];
        double start = [NSDate date].timeIntervalSince1970;
        uint64_t begin = clock_gettime_nsec_np(CLOCK_MONOTONIC);
        if (![task launchAndReturnError:nil])
          return 3;
        double frame = -1, mem = -1, cpu = -1;
        for (int n = 0; n < 600 && task.running; n++)
          @autoreleasepool {
            if (frame < 0 && painted(task.processIdentifier))
              frame = (clock_gettime_nsec_np(CLOCK_MONOTONIC) - begin) / 1e6;
            NSString *text =
                [NSString stringWithContentsOfFile:trace
                                          encoding:NSUTF8StringEncoding
                                             error:nil];
            for (NSString *line in [text componentsSeparatedByString:@"\n"]) {
              NSArray *cols = [line componentsSeparatedByString:@","];
              if (cols.count != 6)
                continue;
              double ms = ([cols[0] doubleValue] - start) * 1000;
              if (mem < 0 && [cols[2] doubleValue] >= 0)
                mem = ms;
              if (cpu < 0 && [cols[1] doubleValue] >= 0)
                cpu = ms;
            }
            if (frame >= 0 && cpu >= 0 && mem >= 0)
              break;
            usleep(frame < 0 ? 4000 : 30000);
          }
        [task terminate];
        [task waitUntilExit];
        if (frame < 0 || cpu < 0 || mem < 0)
          return 4;
        printf("%d,%.2f,%.2f,%.2f\n", i, frame, mem, cpu);
        fflush(stdout);
      }
  }
}
