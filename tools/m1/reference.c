// Cross-check using aggregate host CPU ticks, VM and BSD link counters.
// No collection of addresses or process names.
#include <ifaddrs.h>
#include <mach/mach.h>
#include <net/if.h>
#include <net/if_types.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/sysctl.h>
#include <time.h>
#include <unistd.h>
int main(int argc, char **argv) {
  if (argc != 2)
    return 1;
  int count = atoi(argv[1]);
  host_t host = mach_host_self();
  uint64_t mem = 0;
  size_t size = sizeof(mem);
  if (sysctlbyname("hw.memsize", &mem, &size, NULL, 0))
    return 2;
  for (int i = 0; i < count; i++) {
    host_cpu_load_info_data_t cpu;
    mach_msg_type_number_t n = HOST_CPU_LOAD_INFO_COUNT;
    if (host_statistics(host, HOST_CPU_LOAD_INFO, (host_info_t)&cpu, &n))
      return 3;
    vm_statistics64_data_t vm;
    n = HOST_VM_INFO64_COUNT;
    if (host_statistics64(host, HOST_VM_INFO64, (host_info64_t)&vm, &n))
      return 4;
    double percent =
        (vm.wire_count + vm.active_count + vm.compressor_page_count) * 100.0 *
        vm_page_size / mem;
    struct ifaddrs *head;
    if (getifaddrs(&head))
      return 5;
    uint64_t rx = 0, tx = 0;
    for (struct ifaddrs *a = head; a; a = a->ifa_next) {
      if (!a->ifa_addr || a->ifa_addr->sa_family != AF_LINK ||
          !(a->ifa_flags & IFF_UP) || strncmp(a->ifa_name, "en", 2) ||
          !a->ifa_data)
        continue;
      struct if_data *net = a->ifa_data;
      if (net->ifi_type != IFT_ETHER)
        continue;
      rx += net->ifi_ibytes;
      tx += net->ifi_obytes;
    }
    freeifaddrs(head);
    printf("%.5f,%u,%u,%u,%u,%.5f,%llu,%llu\n",
           clock_gettime_nsec_np(CLOCK_REALTIME) / 1e9, cpu.cpu_ticks[0],
           cpu.cpu_ticks[1], cpu.cpu_ticks[2], cpu.cpu_ticks[3], percent, rx,
           tx);
    fflush(stdout);
    usleep(999000);
  }
  mach_port_deallocate(mach_task_self(), host);
}
