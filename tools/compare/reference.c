// Independent host totals and BSD interface counters, no addresses or user
// data.
#include <ifaddrs.h>
#include <mach/mach.h>
#include <net/if.h>
#include <net/if_types.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/sysctl.h>
#include <time.h>
#include <unistd.h>

int main(void) {
  host_t host = mach_host_self();
  for (;;) {
    host_cpu_load_info_data_t cpu;
    mach_msg_type_number_t count = HOST_CPU_LOAD_INFO_COUNT;
    if (host_statistics(host, HOST_CPU_LOAD_INFO, (host_info_t)&cpu, &count))
      return 1;
    struct ifaddrs *head;
    if (getifaddrs(&head))
      return 2;
    uint64_t down = 0, up = 0;
    unsigned links = 0;
    for (struct ifaddrs *a = head; a; a = a->ifa_next) {
      if (!a->ifa_addr || a->ifa_addr->sa_family != AF_LINK ||
          !(a->ifa_flags & IFF_UP) || strncmp(a->ifa_name, "en", 2) ||
          !a->ifa_name[2] ||
          strspn(a->ifa_name + 2, "0123456789") != strlen(a->ifa_name + 2) ||
          !a->ifa_data)
        continue;
      struct if_data *net = a->ifa_data;
      if (net->ifi_type != IFT_ETHER)
        continue;
      down += net->ifi_ibytes;
      up += net->ifi_obytes;
      links++;
    }
    freeifaddrs(head);
    uint64_t t = clock_gettime_nsec_np(CLOCK_MONOTONIC);
    int pressure = 0;
    size_t size = sizeof(pressure);
    sysctlbyname("kern.memorystatus_vm_pressure_level", &pressure, &size, NULL,
                 0);
    struct statfs fs;
    if (statfs("/System/Volumes/Data", &fs))
      return 3;
    printf("%llu,%u,%u,%u,%u,%llu,%llu,%u,%d,%llu,%llu\n", t, cpu.cpu_ticks[0],
           cpu.cpu_ticks[1], cpu.cpu_ticks[2], cpu.cpu_ticks[3], down, up,
           links, pressure, fs.f_blocks * fs.f_bsize, fs.f_bavail * fs.f_bsize);
    fflush(stdout);
    usleep(40000);
  }
}
