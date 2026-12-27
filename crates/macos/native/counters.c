// Keep Darwin ABI details in the SDK. No kernel buffers escape these calls.
#include <mach/mach.h>
#include <net/if.h>
#include <net/if_types.h>
#include <net/route.h>
#include <stdlib.h>
#include <string.h>
#include <sys/sysctl.h>
#include <time.h>

uint64_t mon_time(void) { return clock_gettime_nsec_np(CLOCK_MONOTONIC); }

unsigned mon_ticks(uint32_t *out, unsigned capacity) {
  host_t host = mach_host_self();
  processor_info_array_t info = NULL;
  mach_msg_type_number_t words = 0;
  natural_t cores = 0;
  kern_return_t kr =
      host_processor_info(host, PROCESSOR_CPU_LOAD_INFO, &cores, &info, &words);
  mach_port_deallocate(mach_task_self(), host);
  if (kr != KERN_SUCCESS)
    return 0;
  if (cores > capacity || words != cores * CPU_STATE_MAX || CPU_STATE_MAX != 4)
    cores = 0;
  else
    memcpy(out, info, words * sizeof(integer_t));
  vm_deallocate(mach_task_self(), (vm_address_t)info,
                words * sizeof(integer_t));
  return cores;
}

int mon_pages(uint64_t out[5]) {
  vm_statistics64_data_t vm;
  mach_msg_type_number_t count = HOST_VM_INFO64_COUNT;
  size_t size = sizeof(uint64_t);
  if (sysctlbyname("hw.memsize", out, &size, NULL, 0) != 0)
    return 0;
  host_t host = mach_host_self();
  kern_return_t kr =
      host_statistics64(host, HOST_VM_INFO64, (host_info64_t)&vm, &count);
  mach_port_deallocate(mach_task_self(), host);
  if (kr != KERN_SUCCESS)
    return 0;
  out[1] = vm_page_size;
  out[2] = vm.active_count;
  out[3] = vm.wire_count;
  out[4] = vm.compressor_page_count;
  return 1;
}

typedef void (*receiver)(void *, uint32_t, const char *, uint64_t, uint64_t);

int mon_network(receiver add, void *context) {
  int mib[] = {CTL_NET, PF_ROUTE, 0, 0, NET_RT_IFLIST2, 0};
  size_t size = 0;
  if (sysctl(mib, 6, NULL, &size, NULL, 0) != 0 || !size)
    return 0;
  unsigned char *buffer = malloc(size);
  if (!buffer)
    return 0;
  int ok = sysctl(mib, 6, buffer, &size, NULL, 0) == 0;
  size_t offset = 0;
  while (ok && offset < size) {
    struct if_msghdr2 h;
    size_t remaining = size - offset;
    if (remaining < 4) {
      ok = 0;
      break;
    }
    memcpy(&h, buffer + offset, 4);
    if (h.ifm_msglen < 4 || h.ifm_msglen > remaining) {
      ok = 0;
      break;
    }
    if (h.ifm_type == RTM_IFINFO2 && h.ifm_msglen >= sizeof(h)) {
      memcpy(&h, buffer + offset, sizeof(h));
      char name[IF_NAMESIZE];
      if ((h.ifm_flags & IFF_UP) && h.ifm_data.ifi_type == IFT_ETHER &&
          if_indextoname(h.ifm_index, name))
        add(context, h.ifm_index, name, h.ifm_data.ifi_ibytes,
            h.ifm_data.ifi_obytes);
    }
    offset += h.ifm_msglen;
  }
  free(buffer);
  return ok;
}
