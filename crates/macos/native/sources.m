#import <Foundation/Foundation.h>
#import <dispatch/dispatch.h>
#import <stdatomic.h>

static _Atomic unsigned subscriptions;

// Each pressure observer owns a private serial queue. Cancel and drain it
// before releasing the block so no handler can outlive its Rust owner.
@interface PressureWatch : NSObject
@property(strong) dispatch_source_t source;
@property(strong) dispatch_queue_t queue;
@property(strong) dispatch_semaphore_t done;
@end
@implementation PressureWatch
@end
void *mon_watch(void (*changed)(void *, unsigned), void *context) {
  @autoreleasepool {
    PressureWatch *watch = [PressureWatch new];
    watch.queue = dispatch_queue_create("monitor.pressure", DISPATCH_QUEUE_SERIAL);
    watch.done = dispatch_semaphore_create(0);
    watch.source = dispatch_source_create(DISPATCH_SOURCE_TYPE_MEMORYPRESSURE, 0,
      DISPATCH_MEMORYPRESSURE_NORMAL | DISPATCH_MEMORYPRESSURE_WARN |
      DISPATCH_MEMORYPRESSURE_CRITICAL, watch.queue);
    if (!watch.source) return NULL;
    __weak dispatch_source_t source = watch.source;
    dispatch_semaphore_t done = watch.done;
    dispatch_source_set_event_handler(watch.source, ^{
      unsigned flags = (unsigned)dispatch_source_get_data(source);
      changed(context, flags);
    });
    dispatch_source_set_cancel_handler(watch.source, ^{dispatch_semaphore_signal(done);});
    atomic_fetch_add(&subscriptions, 1);
    dispatch_activate(watch.source);
    return (__bridge_retained void *)watch;
  }
}
void mon_unwatch(void *handle) {
  PressureWatch *watch = (__bridge_transfer PressureWatch *)handle;
  dispatch_source_cancel(watch.source);
  dispatch_semaphore_wait(watch.done, DISPATCH_TIME_FOREVER);
  atomic_fetch_sub(&subscriptions, 1);
}
unsigned mon_subscriptions(void) {return atomic_load(&subscriptions);}

// Avoid Finder's purgeable-space estimate, query just the startup data volume.
int mon_capacity(uint64_t *out) {
  @autoreleasepool {
    NSURL *url = [NSURL fileURLWithPath:@"/System/Volumes/Data" isDirectory:YES];
    NSError *error = nil;
    NSDictionary *values = [url resourceValuesForKeys:@[NSURLVolumeTotalCapacityKey,
        NSURLVolumeAvailableCapacityKey] error:&error];
    if (!values) return error.code == NSFileReadNoPermissionError ? 2 : 1;
    NSNumber *total = values[NSURLVolumeTotalCapacityKey];
    NSNumber *available = values[NSURLVolumeAvailableCapacityKey];
    if (![total isKindOfClass:NSNumber.class] || ![available isKindOfClass:NSNumber.class] ||
        total.longLongValue <= 0 || available.longLongValue < 0) return 3;
    out[0] = total.unsignedLongLongValue;
    out[1] = available.unsignedLongLongValue;
    return 0;
  }
}
